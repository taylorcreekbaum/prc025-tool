//! Where a curve passes a given time: the search behind `I_op(tau)` of
//! architecture 14.4. Private to the kernel; the entrance is
//! `FastestCharacteristic::current_for_time`.

use super::compare::is_above;
use super::custom::CustomCurve;
use super::error::{CurveError, CurveInput, Defect};
use super::time::{CurveLaw, ResolvedCurve, FIRST_MULTIPLE_ABOVE_PICKUP};
use super::tolerance::TimeMargin;

/// Where a curve passes a time `tau`: the least upper bound of the
/// multiples of pickup at which the element is slower than `tau` (it
/// operates later, or not at all). "Slower" is the strict comparison of
/// architecture 10.2: a time equal to `tau` is not slower.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum TimeBoundary {
    /// The element is slower than `tau` at every multiple: there is no
    /// boundary.
    NeverWithin,
    /// The element operates within `tau` at every multiple above pickup:
    /// the boundary is the pickup itself, `M = 1`.
    AtPickup,
    /// The boundary is `multiple` (greater than 1): slower below it, `tau`
    /// or faster from it on. For a `custom` curve whose last point is
    /// slower than `tau` this is the multiple of the last point, above
    /// which the element is taken to operate without delay (architecture
    /// 14.1, rule 2).
    At {
        /// The boundary, multiple of pickup.
        multiple: f64,
    },
}

/// Boundary of the curve made faster by `margin` (architecture 14.2):
/// least upper bound of the multiples `M` with
/// `max(0, t(M) x (1 - minusPercent/100) - minusSeconds) > time_s`.
/// `time_s` is finite and greater than 0. With [`TimeMargin::NONE`] this
/// is the boundary of the nominal curve.
///
/// Method: the ends of the range decide whether a boundary exists; it is
/// then found by bisection on the representable numbers between the pickup
/// and the largest number (or between two points of a custom curve), which
/// ends on two adjacent numbers after at most 64 evaluations.
///
/// Errors: the boundary rests on an operating time that is not
/// representable. Where the equation overflows with the values entered the
/// time is unknown, not long: it is never the reason for which the element
/// counts as slower than `time_s`.
pub(super) fn boundary_multiple(
    curve: &ResolvedCurve,
    margin: &TimeMargin,
    time_s: f64,
) -> Result<TimeBoundary, CurveError> {
    match curve.law() {
        CurveLaw::DefiniteTime { delay_s } => {
            if is_above(margin.fastest(*delay_s), time_s) {
                Ok(TimeBoundary::NeverWithin)
            } else {
                Ok(TimeBoundary::AtPickup)
            }
        }
        CurveLaw::Points { nominal, .. } => Ok(boundary_of_points(nominal, margin, time_s)),
        CurveLaw::InversePower { .. } | CurveLaw::Rational { .. } | CurveLaw::I2t { .. } => {
            // The time of these laws falls as the multiple rises.
            let nominal = |multiple: f64| curve.time_above_pickup(multiple).0;
            let is_slower = |multiple: f64| is_above(margin.fastest(nominal(multiple)), time_s);
            if !is_slower(FIRST_MULTIPLE_ABOVE_PICKUP) {
                return Ok(TimeBoundary::AtPickup);
            }
            // The boundary, and the largest multiple at which the element
            // was found slower than `time_s`: the largest number when it
            // is slower there, otherwise the number just below the
            // boundary.
            let (slower, boundary) = if is_slower(f64::MAX) {
                (f64::MAX, TimeBoundary::NeverWithin)
            } else {
                let (slower, multiple) =
                    bracket(FIRST_MULTIPLE_ABOVE_PICKUP, f64::MAX, is_slower);
                (slower, TimeBoundary::At { multiple })
            };
            // An overflow of the equation reads as an infinite time, which
            // counts as slower. That is sound while a finite time decides:
            // the time falls as the multiple rises, so every multiple
            // below a finite slower time is slower too. A result that the
            // overflow itself decides is refused: the time there is not
            // known, and with a large `minusSeconds` the fastest time can
            // be 0 s.
            if !nominal(slower).is_finite() {
                return Err(CurveError::of(CurveInput::Curve, Defect::NotRepresentable));
            }
            Ok(boundary)
        }
    }
}

/// Boundary of a list of custom points made faster by `margin`, read by
/// the rules of architecture 14.1: the time of the first point held below
/// it, 0 s above the last point. `time_s` is finite and greater than 0.
pub(super) fn boundary_of_points(
    points: &CustomCurve,
    margin: &TimeMargin,
    time_s: f64,
) -> TimeBoundary {
    let is_slower = |point_time_s: f64| is_above(margin.fastest(point_time_s), time_s);
    if !is_slower(points.first().time_s) {
        return TimeBoundary::AtPickup;
    }
    // The last point that is slower than `time_s` and the first that is
    // not bracket the boundary. No point is taken for the boundary itself:
    // a time limited at 0 s by the tolerance is reached inside a segment,
    // not at the point after it.
    let mut slower = points.first();
    for point in points.points() {
        if is_slower(point.time_s) {
            slower = *point;
        } else {
            return TimeBoundary::At {
                multiple: bisect(slower.multiple, point.multiple, |multiple| {
                    is_slower(points.read(multiple).0)
                }),
            };
        }
    }
    // Every point is slower: the element is taken to operate without delay
    // above the last one.
    TimeBoundary::At {
        multiple: points.last().multiple,
    }
}

/// Bisection on the representable numbers between `slow` and `fast`,
/// positive and finite with `slow < fast`, where `is_slower(slow)` is true
/// and `is_slower(fast)` is false. Returns two adjacent numbers: the
/// largest number found at which `is_slower` is true and, just above it,
/// the smallest found at which it is false. For positive numbers the order
/// of the bit patterns is the order of the values, so halving the distance
/// between the patterns ends in at most 64 steps on two adjacent numbers.
fn bracket(slow: f64, fast: f64, is_slower: impl Fn(f64) -> bool) -> (f64, f64) {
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
    (f64::from_bits(slow_bits), f64::from_bits(fast_bits))
}

/// The upper number of [`bracket`]: the smallest number found at which
/// `is_slower` is false. When `is_slower` changes once over the interval,
/// the number below it is the largest at which it is true.
pub(super) fn bisect(slow: f64, fast: f64, is_slower: impl Fn(f64) -> bool) -> f64 {
    bracket(slow, fast, is_slower).1
}

#[cfg(test)]
// Reference values are quoted with the digits of the 40-digit calculation
// they come from; the compiler rounds them to the nearest `f64`.
#[allow(clippy::excessive_precision)]
mod tests {
    use super::super::time::resolve_curve;
    use super::super::time::tests::{custom, definite, dial_curve, i2t, parametric};
    use super::*;
    use crate::model::CurveFamily as F;

    fn boundary(curve: &ResolvedCurve, time_s: f64) -> TimeBoundary {
        boundary_multiple(curve, &TimeMargin::NONE, time_s)
    }

    fn at(curve: &ResolvedCurve, time_s: f64) -> f64 {
        match boundary(curve, time_s) {
            TimeBoundary::At { multiple } => multiple,
            other => panic!("expected a boundary at {time_s} s, found {other:?}"),
        }
    }

    fn time(curve: &ResolvedCurve, multiple: f64) -> f64 {
        curve.time_at(multiple).unwrap().operation.time_s().unwrap()
    }

    fn close(actual: f64, expected: f64, tolerance: f64) {
        assert!(
            ((actual - expected) / expected).abs() < tolerance,
            "{actual} against {expected}"
        );
    }

    /// Reference values from the closed form
    /// `M = (1 + a / (t/TD - b))^(1/p)` in 40-digit decimal arithmetic:
    /// family, time dial, time in seconds, multiple. The equality rule of
    /// 10.2 moves the boundary by less than one part in 10^11.
    #[test]
    fn boundary_matches_the_closed_form() {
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
            close(at(&curve, time_s), expected, 1e-10);
        }
        // i2t: M = M_ref x sqrt(T_ref / t) = 6 x sqrt(10 / 2.5) = 12.
        let curve = resolve_curve(&i2t(10.0, 6.0)).unwrap();
        close(at(&curve, 2.5), 12.0, 1e-11);
    }

    /// The boundary against the forward function over a grid: just below
    /// the boundary the element is slower than the time, at it the element
    /// is not, and the boundary reproduces the multiple the time came from.
    #[test]
    fn boundary_agrees_with_the_forward_function_over_a_grid() {
        let curves = [
            dial_curve(F::IeeeModeratelyInverse, 0.05),
            dial_curve(F::IeeeExtremelyInverse, 1.0),
            dial_curve(F::IecLongTimeInverse, 12.0),
            dial_curve(F::SelU1, 1.0),
            dial_curve(F::GeIacVeryInverse, 1.0),
            dial_curve(F::GeAnsiNormallyInverse, 12.0),
            i2t(10.0, 6.0),
            i2t(0.2, 1.5),
            parametric(1.0, 0.0515, 0.114, 0.02),
            parametric(2.0, 44.6705, 0.0, 2.0938),
            parametric(0.4, 1.3, 0.05, 0.5),
        ];
        for curve in curves {
            let resolved = resolve_curve(&curve).unwrap();
            let steps = 400;
            for step in 0..=steps {
                // Forward: a multiple between 1.01 and 100.
                let asked = 1.01 * (100.0_f64 / 1.01).powf(f64::from(step) / f64::from(steps));
                let time_s = time(&resolved, asked);
                let multiple = at(&resolved, time_s);
                // The time at the boundary equals the time asked for by
                // the rule of 10.2, and a multiple one part in 10^9 lower
                // is slower. The tolerance of the round trip allows for
                // the loss of digits where the time hardly changes with
                // the multiple (exponent 0.02 at high multiples).
                assert!(!is_above(time(&resolved, multiple), time_s));
                assert!(time(&resolved, multiple * (1.0 - 1e-9)) > time_s);
                close(multiple, asked, 1e-9);
                close(time(&resolved, multiple), time_s, 1e-11);
            }
        }
    }

    #[test]
    fn the_time_a_family_approaches() {
        // IEEE very inverse, TD 2: the time approaches 2 x 0.491 = 0.982 s
        // from above and is slower than every shorter time.
        let curve = resolve_curve(&dial_curve(F::IeeeVeryInverse, 2.0)).unwrap();
        assert_eq!(boundary(&curve, 0.5), TimeBoundary::NeverWithin);
        assert_eq!(boundary(&curve, 0.981), TimeBoundary::NeverWithin);
        assert!(at(&curve, 0.9821) > 100.0);
        // At 0.982 s itself the time is equal to it by the rule of 10.2
        // from the multiple on at which 2 x 19.61 / (M^2 - 1) falls below
        // one part in 10^12 of 0.982 s: M = sqrt(39.22 / 0.982e-12) =
        // 6.32e6.
        close(at(&curve, 0.982), 6.32e6, 1e-2);
        // GE IAC inverse, TD 1: A = 0.2078 s.
        let curve = resolve_curve(&dial_curve(F::GeIacInverse, 1.0)).unwrap();
        assert_eq!(boundary(&curve, 0.2077), TimeBoundary::NeverWithin);
        assert!(at(&curve, 0.21) > 100.0);
        // IEC curves approach 0 s: every time has a boundary.
        let curve = resolve_curve(&dial_curve(F::IecExtremelyInverse, 1.0)).unwrap();
        assert!(at(&curve, 1e-6) > 1000.0);
    }

    #[test]
    fn i2t_boundaries() {
        // 10 s at 6 times pickup: at pickup the time would be 360 s.
        let curve = resolve_curve(&i2t(10.0, 6.0)).unwrap();
        assert_eq!(boundary(&curve, 360.0), TimeBoundary::AtPickup);
        assert_eq!(boundary(&curve, 1e6), TimeBoundary::AtPickup);
        close(at(&curve, 90.0), 2.0, 1e-11);
        // A reference time of 0 s: operation without delay everywhere.
        let curve = resolve_curve(&i2t(0.0, 6.0)).unwrap();
        assert_eq!(boundary(&curve, 1e-9), TimeBoundary::AtPickup);
    }

    #[test]
    fn definite_time_boundaries() {
        let curve = resolve_curve(&definite(0.5)).unwrap();
        assert_eq!(boundary(&curve, 0.4999), TimeBoundary::NeverWithin);
        assert_eq!(boundary(&curve, 0.5), TimeBoundary::AtPickup);
        assert_eq!(boundary(&curve, 30.0), TimeBoundary::AtPickup);
        let instantaneous = resolve_curve(&definite(0.0)).unwrap();
        assert_eq!(boundary(&instantaneous, 5e-324), TimeBoundary::AtPickup);
    }

    /// Points (2, 10 s), (4, 2.5 s), (10, 1 s): t = 40/M^2 then t = 10/M.
    /// By hand: 5 s at M = sqrt(8); 2 s at M = 5; 1.25 s at M = 8.
    #[test]
    fn custom_curve_boundaries() {
        let curve = resolve_curve(&custom(&[(2.0, 10.0), (4.0, 2.5), (10.0, 1.0)])).unwrap();
        close(at(&curve, 5.0), 2.82842712474619009760, 1e-11);
        close(at(&curve, 2.0), 5.0, 1e-11);
        close(at(&curve, 1.25), 8.0, 1e-11);
        // The time of a point: its multiple, reached from below.
        let boundary_at_point = at(&curve, 2.5);
        assert!(boundary_at_point <= 4.0);
        close(boundary_at_point, 4.0, 1e-11);
        // At or above the time of the first point: the held time applies
        // from pickup on.
        assert_eq!(boundary(&curve, 10.0), TimeBoundary::AtPickup);
        assert_eq!(boundary(&curve, 500.0), TimeBoundary::AtPickup);
        // Below the time of the last point: the step at the last point.
        assert_eq!(boundary(&curve, 0.5), TimeBoundary::At { multiple: 10.0 });
        // A flat part: the boundary is where the flat part begins.
        let flat =
            resolve_curve(&custom(&[(2.0, 30.0), (3.0, 8.0), (5.0, 8.0), (9.0, 1.0)])).unwrap();
        let begin = at(&flat, 8.0);
        assert!(begin <= 3.0);
        close(begin, 3.0, 1e-11);
        // Round trip over a grid of times between the last and the first
        // point.
        for step in 1..200 {
            let time_s = 1.0 * 10.0_f64.powf(f64::from(step) / 200.0);
            let multiple = at(&curve, time_s);
            assert!(!is_above(time(&curve, multiple), time_s));
            assert!(time(&curve, multiple * (1.0 - 1e-9)) > time_s);
            close(time(&curve, multiple), time_s, 1e-11);
        }
    }

    /// CURVES-01. Points (2, 1 s), (10, 0.01 s) with a time tolerance of
    /// 0.05 s: the fastest time is limited at 0 s from the multiple at
    /// which the nominal curve passes 0.05 s, inside the segment. On the
    /// line ln t = ln 1 + ln(0.01) x ln(M/2) / ln(5) that is
    /// M = 2 x 5^(ln 0.05 / ln 0.01) = 5.69797404340143715 (Python,
    /// decimal, 40 digits). For every time shorter than the tolerance
    /// leaves of the last point the boundary lies just below that
    /// multiple, never at the last point.
    #[test]
    fn a_time_limited_at_zero_is_reached_inside_the_segment() {
        let curve = resolve_curve(&custom(&[(2.0, 1.0), (10.0, 0.01)])).unwrap();
        let margin = TimeMargin {
            minus_percent: 0.0,
            minus_seconds: 0.05,
        };
        for time_s in [5e-324, 1e-300, 1e-12] {
            match boundary_of_points(curve_points(&curve), &margin, time_s) {
                TimeBoundary::At { multiple } => {
                    close(multiple, 5.69797404340143715, 1e-9);
                    assert!(multiple < 5.69797404340143715 * (1.0 + 1e-12));
                }
                other => panic!("expected a boundary, found {other:?}"),
            }
        }
    }

    fn curve_points(curve: &ResolvedCurve) -> &CustomCurve {
        match curve.law() {
            CurveLaw::Points { nominal, .. } => nominal,
            other => panic!("not a custom curve: {other:?}"),
        }
    }

    #[test]
    fn bisection_ends_on_adjacent_numbers() {
        let previous = |value: f64| f64::from_bits(value.to_bits() - 1);
        let boundary = bisect(1.0, f64::MAX, |x| x < 3.7);
        assert_eq!(boundary, 3.7);
        let boundary = bisect(1.0, 2.0, |x| x <= 1.5);
        assert_eq!(previous(boundary), 1.5);
        // Adjacent to begin with: the upper number.
        let upper = f64::from_bits(1.0_f64.to_bits() + 1);
        assert_eq!(bisect(1.0, upper, |x| x <= 1.0), upper);
    }
}
