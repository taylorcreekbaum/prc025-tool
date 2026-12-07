//! The inverse of the operating time: the multiple of pickup at which a
//! curve operates in a given time (architecture 14.1; used by the Option 5b
//! test of 14.4 and by the plots of 17.5).

use super::custom::CustomCurve;
use super::error::{check_argument, finite_result, CurveError, CurveInput, ValueRange};
use super::time::{CurveLaw, ResolvedCurve, FIRST_MULTIPLE_ABOVE_PICKUP};
use super::tolerance::TimeMargin;

/// Where a curve passes a given time `tau`: the least upper bound of the
/// multiples of pickup at which the element does not operate within `tau`
/// (it operates later, or not at all). Below the boundary the element
/// cannot operate within `tau`; above it the element operates within
/// `tau`. For a curve that falls continuously this is the inverse of the
/// operating time, `t(M) = tau`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TimeBoundary {
    /// The element is slower than `tau` at every multiple: there is no
    /// boundary. A definite time longer than `tau`, or an equation family
    /// whose limit time (`TD x b`, `TD x A`) is not below `tau`.
    NeverWithin,
    /// The element operates within `tau` at every multiple above pickup:
    /// the boundary is the pickup itself, `M = 1`.
    AtPickup,
    /// The curve passes through `tau` at `multiple` (greater than 1):
    /// slower below it, `tau` or faster from it on. For the equation
    /// families `t(multiple) = tau` to the last representable digit.
    Crossing {
        /// The boundary, multiple of pickup.
        multiple: f64,
    },
    /// Custom curve, `tau` shorter than the time of the last point: the
    /// boundary is the multiple of the last point, above which the element
    /// is taken to operate without delay (architecture 14.1, rule 2). The
    /// curve does not pass through `tau`; it steps past it.
    AboveLastPoint {
        /// The multiple of pickup of the last point of the list read.
        multiple: f64,
    },
}

impl TimeBoundary {
    /// The boundary as a multiple of pickup: `None` when there is none
    /// ([`TimeBoundary::NeverWithin`]), 1 for [`TimeBoundary::AtPickup`].
    pub fn multiple(&self) -> Option<f64> {
        match self {
            Self::NeverWithin => None,
            Self::AtPickup => Some(1.0),
            Self::Crossing { multiple } | Self::AboveLastPoint { multiple } => Some(*multiple),
        }
    }
}

/// A [`TimeBoundary`] with the current it corresponds to.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CurrentBoundary {
    /// The boundary in multiples of the pickup.
    pub boundary: TimeBoundary,
    /// `pickup x multiple`, in the unit of the pickup passed in; `None`
    /// when there is no boundary.
    pub current: Option<f64>,
}

impl ResolvedCurve {
    /// The multiple of pickup at which the nominal curve operates in
    /// `time_s` seconds: the inverse of [`ResolvedCurve::time_at`] where
    /// the curve has one, and the boundary defined by [`TimeBoundary`]
    /// everywhere else (definite time, the held and stepped parts of a
    /// custom curve). Architecture 14.1.
    ///
    /// Method: the limit time of the family decides whether a boundary
    /// exists; the boundary is then bracketed between the pickup and the
    /// largest representable multiple (or between two points of a custom
    /// curve) and found by bisection on the representable numbers, which
    /// ends on two adjacent numbers after at most 64 evaluations. The
    /// upper one is returned: the smallest multiple at which the element
    /// operates within `time_s`.
    ///
    /// Errors: `time_s` not finite or negative.
    pub fn multiple_for_time(&self, time_s: f64) -> Result<TimeBoundary, CurveError> {
        let time_s = check_argument(CurveInput::Time, time_s, ValueRange::NON_NEGATIVE)?;
        Ok(boundary_multiple(self, &TimeMargin::NONE, time_s))
    }

    /// The current at which the nominal curve operates in `time_s`
    /// seconds for the pickup `pickup`: `pickup x` the multiple of
    /// [`ResolvedCurve::multiple_for_time`], in the unit of `pickup`.
    ///
    /// Errors: `time_s` not finite or negative; `pickup` not finite or not
    /// greater than 0; a current that is not representable.
    pub fn current_for_time(
        &self,
        time_s: f64,
        pickup: f64,
    ) -> Result<CurrentBoundary, CurveError> {
        let pickup = check_argument(CurveInput::Pickup, pickup, ValueRange::POSITIVE)?;
        let boundary = self.multiple_for_time(time_s)?;
        let current = match boundary.multiple() {
            None => None,
            Some(multiple) => Some(finite_result(CurveInput::Pickup, pickup * multiple)?),
        };
        Ok(CurrentBoundary { boundary, current })
    }
}

/// Boundary of the curve made faster by `margin` (architecture 14.2):
/// least upper bound of the multiples `M` with
/// `max(0, t(M) x (1 - minusPercent/100) - minusSeconds) > time_s`.
/// `time_s` is finite and not negative. With [`TimeMargin::NONE`] this is
/// the boundary of the nominal curve.
pub(super) fn boundary_multiple(
    curve: &ResolvedCurve,
    margin: &TimeMargin,
    time_s: f64,
) -> TimeBoundary {
    match curve.law() {
        CurveLaw::DefiniteTime { delay_s } => {
            if margin.fastest(*delay_s) > time_s {
                TimeBoundary::NeverWithin
            } else {
                TimeBoundary::AtPickup
            }
        }
        CurveLaw::Points { nominal, .. } => boundary_of_points(nominal, margin, time_s),
        CurveLaw::InversePower { .. } | CurveLaw::Rational { .. } | CurveLaw::I2t { .. } => {
            let fast = |multiple: f64| margin.fastest(curve.time_above_pickup(multiple).0);
            // An equation family is slower than its limit time at every
            // multiple. When the limit, made faster by the margin, is not
            // below `time_s`, there is no boundary. The comparison is made
            // on the limit itself because the evaluated equation reaches
            // it at very large multiples through rounding. An `i2t` curve
            // with a reference time of 0 s is not slower than its limit:
            // it operates in 0 s everywhere.
            let always_slower_than_limit = !matches!(
                curve.law(),
                CurveLaw::I2t { reference_time_s, .. } if *reference_time_s == 0.0
            );
            let limit = margin.before_limit_at_zero(curve.limit_time_s());
            if always_slower_than_limit && limit >= 0.0 && time_s <= limit {
                return TimeBoundary::NeverWithin;
            }
            if fast(FIRST_MULTIPLE_ABOVE_PICKUP) <= time_s {
                return TimeBoundary::AtPickup;
            }
            if fast(f64::MAX) > time_s {
                // Slower than `time_s` at every representable multiple.
                return TimeBoundary::NeverWithin;
            }
            TimeBoundary::Crossing {
                multiple: bisect(FIRST_MULTIPLE_ABOVE_PICKUP, f64::MAX, |multiple| {
                    fast(multiple) > time_s
                }),
            }
        }
    }
}

/// Boundary of a list of custom points made faster by `margin`, read by
/// the rules of architecture 14.1: the time of the first point held below
/// it, 0 s above the last point.
pub(super) fn boundary_of_points(
    points: &CustomCurve,
    margin: &TimeMargin,
    time_s: f64,
) -> TimeBoundary {
    if margin.fastest(points.first().time_s) <= time_s {
        return TimeBoundary::AtPickup;
    }
    if margin.fastest(points.last().time_s) > time_s {
        return TimeBoundary::AboveLastPoint {
            multiple: points.last().multiple,
        };
    }
    // The first point that is not slower than `time_s`, and the point
    // before it, bracket the boundary.
    let mut lower = points.first();
    for point in points.points() {
        let fastest = margin.fastest(point.time_s);
        if fastest == time_s {
            // The time asked for is the time of this point, and the curve
            // is slower before it: the boundary is the point itself.
            return TimeBoundary::Crossing {
                multiple: point.multiple,
            };
        }
        if fastest < time_s {
            return TimeBoundary::Crossing {
                multiple: bisect(lower.multiple, point.multiple, |multiple| {
                    margin.fastest(points.read(multiple).0) > time_s
                }),
            };
        }
        lower = *point;
    }
    // Not reachable: the last point was found not slower above.
    TimeBoundary::AboveLastPoint {
        multiple: points.last().multiple,
    }
}

/// Bisection on the representable numbers between `slow` and `fast`,
/// positive and finite with `slow < fast`, where `is_slower(slow)` is true
/// and `is_slower(fast)` is false. Returns the smallest number found at
/// which `is_slower` is false; when `is_slower` changes once over the
/// interval, the number below it is the largest at which it is true. For
/// positive numbers the order of the bit patterns is the order of the
/// values, so halving the distance between the patterns ends in at most 64
/// steps on two adjacent numbers.
pub(super) fn bisect(slow: f64, fast: f64, is_slower: impl Fn(f64) -> bool) -> f64 {
    let mut slow_bits = slow.to_bits();
    let mut fast_bits = fast.to_bits();
    for _ in 0..64 {
        if fast_bits <= slow_bits.saturating_add(1) {
            break;
        }
        let middle_bits = slow_bits + (fast_bits - slow_bits) / 2;
        if is_slower(f64::from_bits(middle_bits)) {
            slow_bits = middle_bits;
        } else {
            fast_bits = middle_bits;
        }
    }
    f64::from_bits(fast_bits)
}

#[cfg(test)]
// Reference values are quoted with the digits of the 40-digit calculation
// they come from; the compiler rounds them to the nearest `f64`.
#[allow(clippy::excessive_precision)]
mod tests {
    use super::super::time::tests::{custom, definite, dial_curve, i2t, parametric, ALL_FAMILIES};
    use super::super::time::{family_equation, resolve_curve, FamilyEquation};
    use super::*;
    use crate::model::CurveFamily as F;

    fn crossing(curve: &ResolvedCurve, time_s: f64) -> f64 {
        match curve.multiple_for_time(time_s).unwrap() {
            TimeBoundary::Crossing { multiple } => multiple,
            other => panic!("expected a crossing at {time_s} s, found {other:?}"),
        }
    }

    fn time(curve: &ResolvedCurve, multiple: f64) -> f64 {
        curve.time_at(multiple).unwrap().operation.time_s().unwrap()
    }

    fn previous(value: f64) -> f64 {
        f64::from_bits(value.to_bits() - 1)
    }

    /// Reference values from the closed form
    /// `M = (1 + a / (t/TD - b))^(1/p)` in 40-digit decimal arithmetic:
    /// family, time dial, time in seconds, multiple.
    #[test]
    fn inverse_matches_the_closed_form() {
        #[rustfmt::skip]
        let cases = [
            (F::IeeeVeryInverse, 1.0, 19.61 / 3.0 + 0.491, 2.00000000000000000000E+0),
            (F::IeeeModeratelyInverse, 3.0, 10.0, 2.21117662390892380825E+0),
            (F::IecStandardInverse, 0.3, 1.5, 3.97791714396367786958E+0),
            (F::IecVeryInverse, 0.5, 900.0, 1.00750000000000000000E+0),
            (F::IecExtremelyInverse, 1.0, 7.0, 3.52541790835801884673E+0),
            (F::SelU4, 4.0, 7.0, 2.07521277164191630818E+0),
            (F::SelU5, 2.0, 0.1, 3.26161574434509169782E+1),
        ];
        for (family, time_dial, time_s, expected) in cases {
            let curve = resolve_curve(&dial_curve(family, time_dial)).unwrap();
            let multiple = crossing(&curve, time_s);
            assert!(
                ((multiple - expected) / expected).abs() < 1e-12,
                "{family:?}: {multiple} against {expected}"
            );
        }
        // i2t: M = M_ref x sqrt(T_ref / t) = 6 x sqrt(10 / 2.5) = 12.
        let curve = resolve_curve(&i2t(10.0, 6.0)).unwrap();
        assert!((crossing(&curve, 2.5) - 12.0).abs() < 1e-12);
        // The current is the pickup times the multiple.
        let boundary = curve.current_for_time(2.5, 250.0).unwrap();
        assert!((boundary.current.unwrap() - 3000.0).abs() < 1e-9);
    }

    /// The inverse against the forward function over a grid, for every
    /// family with an inverse: the multiple returned operates within the
    /// time, the representable number just below it does not, and the
    /// forward time at the multiple reproduces the time asked for.
    #[test]
    fn inverse_agrees_with_the_forward_function_over_a_grid() {
        for family in ALL_FAMILIES {
            let curves = match family_equation(family) {
                FamilyEquation::InversePower { .. } | FamilyEquation::Rational { .. } => {
                    vec![
                        dial_curve(family, 0.05),
                        dial_curve(family, 1.0),
                        dial_curve(family, 12.0),
                    ]
                }
                FamilyEquation::I2t => vec![i2t(10.0, 6.0), i2t(0.2, 1.5)],
                FamilyEquation::Parametric => vec![
                    parametric(1.0, 0.0515, 0.114, 0.02),
                    parametric(2.0, 44.6705, 0.0, 2.0938),
                    parametric(0.4, 1.3, 0.05, 0.5),
                ],
                FamilyEquation::DefiniteTime | FamilyEquation::Custom => continue,
            };
            for curve in curves {
                let resolved = resolve_curve(&curve).unwrap();
                let steps = 400;
                for step in 0..=steps {
                    // Forward: a multiple between 1.01 and 100.
                    let asked = 1.01 * (100.0_f64 / 1.01).powf(step as f64 / steps as f64);
                    let time_s = time(&resolved, asked);
                    let multiple = crossing(&resolved, time_s);
                    // Bracket: operates within the time at the multiple,
                    // and not at the number just below it.
                    assert!(time(&resolved, multiple) <= time_s, "{family:?} at {asked}");
                    assert!(
                        time(&resolved, previous(multiple)) > time_s,
                        "{family:?} at {asked}"
                    );
                    // Round trip. The tolerance allows for the loss of
                    // digits where the time hardly changes with the
                    // multiple (exponent 0.02 at high multiples).
                    assert!(
                        ((multiple - asked) / asked).abs() < 1e-9,
                        "{family:?}: asked {asked}, found {multiple}"
                    );
                    let back = time(&resolved, multiple);
                    assert!(((back - time_s) / time_s).abs() < 1e-12);
                }
            }
        }
    }

    #[test]
    fn times_at_or_below_the_limit_time_have_no_boundary() {
        // IEEE very inverse, TD 2: limit time 2 x 0.491 = 0.982 s.
        let curve = resolve_curve(&dial_curve(F::IeeeVeryInverse, 2.0)).unwrap();
        assert_eq!(curve.limit_time_s(), 2.0 * 0.491);
        for time_s in [0.0, 0.5, 0.982] {
            assert_eq!(
                curve.multiple_for_time(time_s).unwrap(),
                TimeBoundary::NeverWithin
            );
        }
        assert!(crossing(&curve, 0.9821) > 100.0);
        // GE IAC inverse, TD 1: limit time A = 0.2078 s.
        let curve = resolve_curve(&dial_curve(F::GeIacInverse, 1.0)).unwrap();
        assert_eq!(
            curve.multiple_for_time(0.2078).unwrap(),
            TimeBoundary::NeverWithin
        );
        assert!(crossing(&curve, 0.21) > 100.0);
        // IEC curves have no limit time: only 0 s has no boundary.
        let curve = resolve_curve(&dial_curve(F::IecExtremelyInverse, 1.0)).unwrap();
        assert_eq!(
            curve.multiple_for_time(0.0).unwrap(),
            TimeBoundary::NeverWithin
        );
        assert!(crossing(&curve, 1e-6) > 1000.0);
        // Exponent 0.02: just above the limit time the equation is still
        // slower at the largest representable multiple.
        let curve = resolve_curve(&dial_curve(F::IeeeModeratelyInverse, 1.0)).unwrap();
        assert_eq!(
            curve.multiple_for_time(0.114 + 1e-9).unwrap(),
            TimeBoundary::NeverWithin
        );
    }

    #[test]
    fn i2t_boundaries() {
        // 10 s at 6 times pickup: at pickup the time would be 360 s.
        let curve = resolve_curve(&i2t(10.0, 6.0)).unwrap();
        assert_eq!(
            curve.multiple_for_time(360.0).unwrap(),
            TimeBoundary::AtPickup
        );
        assert_eq!(
            curve.multiple_for_time(1e6).unwrap(),
            TimeBoundary::AtPickup
        );
        assert!((crossing(&curve, 90.0) - 2.0).abs() < 1e-12);
        assert_eq!(
            curve.multiple_for_time(0.0).unwrap(),
            TimeBoundary::NeverWithin
        );
        // A reference time of 0 s: operation without delay everywhere.
        let curve = resolve_curve(&i2t(0.0, 6.0)).unwrap();
        assert_eq!(
            curve.multiple_for_time(0.0).unwrap(),
            TimeBoundary::AtPickup
        );
    }

    #[test]
    fn definite_time_boundaries() {
        let curve = resolve_curve(&definite(0.5)).unwrap();
        assert_eq!(
            curve.multiple_for_time(0.4999).unwrap(),
            TimeBoundary::NeverWithin
        );
        assert_eq!(
            curve.multiple_for_time(0.5).unwrap(),
            TimeBoundary::AtPickup
        );
        assert_eq!(
            curve.multiple_for_time(30.0).unwrap(),
            TimeBoundary::AtPickup
        );
        let instantaneous = ResolvedCurve::instantaneous();
        assert_eq!(
            instantaneous.multiple_for_time(0.0).unwrap(),
            TimeBoundary::AtPickup
        );
        assert_eq!(TimeBoundary::AtPickup.multiple(), Some(1.0));
        assert_eq!(TimeBoundary::NeverWithin.multiple(), None);
        let boundary = curve.current_for_time(0.5, 480.0).unwrap();
        assert_eq!(boundary.current, Some(480.0));
        let boundary = curve.current_for_time(0.1, 480.0).unwrap();
        assert_eq!(boundary.current, None);
    }

    /// Points (2, 10 s), (4, 2.5 s), (10, 1 s): t = 40/M^2 then t = 10/M.
    /// By hand: 5 s at M = sqrt(8); 2 s at M = 5; 1.25 s at M = 8.
    #[test]
    fn custom_curve_boundaries() {
        let curve = resolve_curve(&custom(&[(2.0, 10.0), (4.0, 2.5), (10.0, 1.0)])).unwrap();
        assert!((crossing(&curve, 5.0) - 2.82842712474619009760).abs() < 1e-12);
        assert!((crossing(&curve, 2.0) - 5.0).abs() < 1e-12);
        assert!((crossing(&curve, 1.25) - 8.0).abs() < 1e-12);
        // Exactly the time of a point: exactly its multiple.
        assert_eq!(crossing(&curve, 2.5), 4.0);
        assert_eq!(crossing(&curve, 1.0), 10.0);
        // At or above the time of the first point: the held time applies
        // from pickup on.
        assert_eq!(
            curve.multiple_for_time(10.0).unwrap(),
            TimeBoundary::AtPickup
        );
        assert_eq!(
            curve.multiple_for_time(500.0).unwrap(),
            TimeBoundary::AtPickup
        );
        // Below the time of the last point: the step at the last point.
        assert_eq!(
            curve.multiple_for_time(0.5).unwrap(),
            TimeBoundary::AboveLastPoint { multiple: 10.0 }
        );
        assert_eq!(
            curve.multiple_for_time(0.0).unwrap(),
            TimeBoundary::AboveLastPoint { multiple: 10.0 }
        );
        // A flat part: the boundary is where the flat part begins.
        let flat =
            resolve_curve(&custom(&[(2.0, 30.0), (3.0, 8.0), (5.0, 8.0), (9.0, 1.0)])).unwrap();
        assert_eq!(crossing(&flat, 8.0), 3.0);
        // Round trip over a grid of times between the last and the first
        // point.
        for step in 1..200 {
            let time_s = 1.0 * 10.0_f64.powf(step as f64 / 200.0);
            let multiple = crossing(&curve, time_s);
            assert!(time(&curve, multiple) <= time_s);
            assert!(time(&curve, previous(multiple)) > time_s);
            assert!(((time(&curve, multiple) - time_s) / time_s).abs() < 1e-12);
        }
    }

    #[test]
    fn invalid_arguments_are_typed_errors() {
        let curve = resolve_curve(&dial_curve(F::IecVeryInverse, 1.0)).unwrap();
        for bad in [-1.0, f64::NAN, f64::INFINITY] {
            let error = curve.multiple_for_time(bad).unwrap_err();
            assert_eq!(error.issues()[0].input, CurveInput::Time);
            assert!(curve.current_for_time(bad, 100.0).is_err());
        }
        for bad in [0.0, -5.0, f64::NAN, f64::INFINITY] {
            let error = curve.current_for_time(1.0, bad).unwrap_err();
            assert_eq!(error.issues()[0].input, CurveInput::Pickup);
        }
        // A current that is not representable.
        assert!(curve.current_for_time(1e-300, 1e300).is_err());
    }

    #[test]
    fn bisection_ends_on_adjacent_numbers() {
        let boundary = bisect(1.0, f64::MAX, |x| x < 3.7);
        assert_eq!(boundary, 3.7);
        let boundary = bisect(1.0, 2.0, |x| x <= 1.5);
        assert_eq!(previous(boundary), 1.5);
        // Adjacent to begin with: the upper number.
        let upper = f64::from_bits(1.0_f64.to_bits() + 1);
        assert_eq!(bisect(1.0, upper, |x| x <= 1.0), upper);
    }
}
