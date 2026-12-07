//! Pickup and time tolerances, lowest pickup and fastest operating time:
//! architecture 14.2.

use crate::model::{PickupTolerance, TimeTolerance};

use super::custom::{CustomCurve, CustomReading};
use super::error::{
    check_argument, finite_result, CurveError, CurveInput, CurveIssue, Defect, Issues, ValueRange,
};
use super::inverse::{boundary_multiple, boundary_of_points, TimeBoundary};
use super::time::{Operation, ResolvedCurve, FIRST_MULTIPLE_ABOVE_PICKUP};

/// Range of `pickupTolerance.minusPercent` and `.plusPercent`, percent of
/// the setting (architecture 19.3): 0 or greater and less than 50.
pub const PICKUP_PERCENT_RANGE: ValueRange = ValueRange::NON_NEGATIVE.below(50.0);
/// Range of `pickupTolerance.noTripMultiple` and `.mustTripMultiple`,
/// multiples of the setting (architecture 19.3): greater than 0.
pub const PICKUP_MULTIPLE_RANGE: ValueRange = ValueRange::POSITIVE;
/// Range of `timeTolerance.minusPercent`, percent of the operating time
/// (architecture 19.3): 0 or greater and less than 50.
pub const TIME_PERCENT_RANGE: ValueRange = ValueRange::NON_NEGATIVE.below(50.0);
/// Range of `timeTolerance.minusSeconds`, seconds (architecture 19.3): 0 or
/// greater.
pub const TIME_SECONDS_RANGE: ValueRange = ValueRange::NON_NEGATIVE;

/// The form in which a bound of the pickup was stated.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PickupBoundRule {
    /// Percent of the setting: the factor is `1 - percent/100` for the
    /// lowest pickup and `1 + percent/100` for the highest.
    Percent {
        /// `minusPercent` for the lowest pickup, `plusPercent` for the
        /// highest, in percent of the pickup setting.
        percent: f64,
    },
    /// Multiple of the setting: the factor is `noTripMultiple` for the
    /// lowest pickup and `mustTripMultiple` for the highest.
    Band {
        /// `noTripMultiple` or `mustTripMultiple`, in multiples of the
        /// pickup setting.
        multiple: f64,
    },
}

/// A bound of the pickup current within the manufacturer tolerance, with
/// what the report needs to print the step (architecture 14.2, 17.5).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PickupBound {
    /// The pickup setting `I_pickup`, in the unit it was passed in.
    pub pickup: f64,
    /// How the tolerance was stated.
    pub rule: PickupBoundRule,
    /// The factor applied to the pickup, without unit.
    pub factor: f64,
    /// `pickup x factor`, in the unit of `pickup`.
    pub current: f64,
}

/// Lowest current at which the element can pick up (architecture 14.2):
/// `I_low = I_pickup x (1 - minusPercent/100)` for a `percent` tolerance,
/// `I_pickup x noTripMultiple` for a `band`. `pickup` is in any one unit of
/// current (in the engine: primary amperes at the relay location); the
/// result is in the same unit.
///
/// Errors: `pickup` not finite or not greater than 0; no tolerance entered
/// (missing `pickupTolerance`); `minusPercent` or `noTripMultiple` not
/// entered (missing) or outside its range; a band whose `noTripMultiple`
/// is greater than its `mustTripMultiple` (architecture 19.3, rule 4).
pub fn lowest_pickup(
    pickup: f64,
    tolerance: Option<&PickupTolerance>,
) -> Result<PickupBound, CurveError> {
    pickup_bound(pickup, tolerance, Side::Lowest)
}

/// Highest current at which the element picks up with certainty, used for
/// the `upperTolerance` series of the time-current plot (architecture
/// 17.5): `I_pickup x (1 + plusPercent/100)` for a `percent` tolerance,
/// `I_pickup x mustTripMultiple` for a `band`. Units as for
/// [`lowest_pickup`].
///
/// Errors: as for [`lowest_pickup`], with `plusPercent` and
/// `mustTripMultiple` as the values needed.
pub fn highest_pickup(
    pickup: f64,
    tolerance: Option<&PickupTolerance>,
) -> Result<PickupBound, CurveError> {
    pickup_bound(pickup, tolerance, Side::Highest)
}

#[derive(Clone, Copy, PartialEq)]
enum Side {
    Lowest,
    Highest,
}

fn pickup_bound(
    pickup: f64,
    tolerance: Option<&PickupTolerance>,
    side: Side,
) -> Result<PickupBound, CurveError> {
    let mut issues = Issues::new();
    let pickup = issues.checked(CurveInput::Pickup, pickup, ValueRange::POSITIVE);
    let rule = match tolerance {
        None => {
            issues.push(CurveIssue::new(
                CurveInput::PickupTolerance,
                Defect::Missing,
            ));
            None
        }
        Some(PickupTolerance::Percent {
            minus_percent,
            plus_percent,
        }) => {
            // RULE-GAP: architecture 14.2 gives I_low from `minusPercent`
            // and does not say what applies when a percent tolerance is
            // entered without it. It is a missing input here; it is not
            // taken as zero, which would raise the lowest pickup.
            let (input, value) = match side {
                Side::Lowest => (CurveInput::PickupMinusPercent, *minus_percent),
                Side::Highest => (CurveInput::PickupPlusPercent, *plus_percent),
            };
            issues
                .required(input, value, PICKUP_PERCENT_RANGE)
                .map(|percent| PickupBoundRule::Percent { percent })
        }
        Some(PickupTolerance::Band {
            no_trip_multiple,
            must_trip_multiple,
        }) => {
            let (input, value) = match side {
                Side::Lowest => (CurveInput::NoTripMultiple, *no_trip_multiple),
                Side::Highest => (CurveInput::MustTripMultiple, *must_trip_multiple),
            };
            let multiple = issues.required(input, value, PICKUP_MULTIPLE_RANGE);
            // Rule between the two fields, raised at the first one
            // (architecture 19.3, rule 4). Checked when both are usable
            // numbers.
            if let (Some(no_trip), Some(must_trip)) = (*no_trip_multiple, *must_trip_multiple) {
                if PICKUP_MULTIPLE_RANGE.contains(no_trip)
                    && PICKUP_MULTIPLE_RANGE.contains(must_trip)
                    && no_trip > must_trip
                {
                    issues.push(CurveIssue::new(
                        CurveInput::NoTripMultiple,
                        Defect::AboveMustTrip { no_trip, must_trip },
                    ));
                }
            }
            multiple.map(|multiple| PickupBoundRule::Band { multiple })
        }
    };
    let bound = pickup.zip(rule).map(|(pickup, rule)| {
        let factor = match (rule, side) {
            (PickupBoundRule::Percent { percent }, Side::Lowest) => 1.0 - percent / 100.0,
            (PickupBoundRule::Percent { percent }, Side::Highest) => 1.0 + percent / 100.0,
            (PickupBoundRule::Band { multiple }, _) => multiple,
        };
        PickupBound {
            pickup,
            rule,
            factor,
            current: pickup * factor,
        }
    });
    let bound = issues.finish(bound, CurveInput::PickupTolerance)?;
    if bound.current.is_finite() && bound.current > 0.0 {
        Ok(bound)
    } else {
        Err(CurveError::of(CurveInput::Pickup, Defect::NotRepresentable))
    }
}

/// The time tolerance on the fast side with both parts present: a part
/// that is not entered is zero (architecture 14.2; `TimeTolerance` of the
/// model).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TimeMargin {
    /// Percent of the operating time, 0 or greater and less than 50.
    pub minus_percent: f64,
    /// Seconds, 0 or greater.
    pub minus_seconds: f64,
}

impl TimeMargin {
    /// No tolerance: the fastest time is the nominal time.
    pub const NONE: Self = Self {
        minus_percent: 0.0,
        minus_seconds: 0.0,
    };

    /// Fastest operating time for a nominal time of `nominal_time_s`
    /// seconds (architecture 14.2):
    /// `max(0, t x (1 - minusPercent/100) - minusSeconds)`. Both parts of
    /// the tolerance are applied together.
    pub fn fastest(&self, nominal_time_s: f64) -> f64 {
        self.before_limit_at_zero(nominal_time_s).max(0.0)
    }

    /// `t x (1 - minusPercent/100) - minusSeconds`, before the limit at
    /// 0 s is applied; negative when the tolerance exceeds the time.
    pub(super) fn before_limit_at_zero(&self, nominal_time_s: f64) -> f64 {
        nominal_time_s * (1.0 - self.minus_percent / 100.0) - self.minus_seconds
    }
}

/// Reads a time tolerance of the model (architecture 14.2). At least one
/// of `minusPercent` and `minusSeconds` must be entered; the other is then
/// zero. Zero is a valid entry for both.
///
/// Errors: no tolerance entered, or neither part entered (missing
/// `timeTolerance`); a part outside its range.
pub fn time_margin(tolerance: Option<&TimeTolerance>) -> Result<TimeMargin, CurveError> {
    let Some(tolerance) = tolerance else {
        return Err(CurveError::of(CurveInput::TimeTolerance, Defect::Missing));
    };
    if tolerance.minus_percent.is_none() && tolerance.minus_seconds.is_none() {
        return Err(CurveError::of(CurveInput::TimeTolerance, Defect::Missing));
    }
    let mut issues = Issues::new();
    let minus_percent = match tolerance.minus_percent {
        None => Some(0.0),
        Some(value) => issues.checked(CurveInput::TimeMinusPercent, value, TIME_PERCENT_RANGE),
    };
    let minus_seconds = match tolerance.minus_seconds {
        None => Some(0.0),
        Some(value) => issues.checked(CurveInput::TimeMinusSeconds, value, TIME_SECONDS_RANGE),
    };
    issues.finish(
        minus_percent
            .zip(minus_seconds)
            .map(|(minus_percent, minus_seconds)| TimeMargin {
                minus_percent,
                minus_seconds,
            }),
        CurveInput::TimeTolerance,
    )
}

/// What the fastest operating time is derived from (architecture 14.2).
#[derive(Debug, Clone, PartialEq)]
pub enum FastestBasis {
    /// The nominal curve read at `I / I_low` and made faster by the time
    /// tolerance: `max(0, t(I / I_low) x (1 - minusPercent/100) -
    /// minusSeconds)`.
    TimeTolerance {
        /// The two parts of the time tolerance, both applied.
        margin: TimeMargin,
    },
    /// A `custom` curve with `pointsLower`: the time read from
    /// `pointsLower` at `I / I_pickup`, the time of its first point at
    /// every lower multiple, 0 s above its last point. The time tolerance
    /// is not applied.
    LowerPoints {
        /// The points of `pointsLower` (multiples of the pickup setting,
        /// seconds).
        lower: CustomCurve,
    },
    /// An element that operates in 0 s at every current above pickup: the
    /// fastest time is 0 s above the lowest pickup, and no time tolerance
    /// is needed.
    Instantaneous,
}

/// The fastest characteristic of an element within its tolerances
/// (architecture 14.2): the lowest pickup `I_low` and the fastest
/// operating time `t_low(I)`. Currents are in the unit of the pickup it
/// was built with.
#[derive(Debug, Clone, PartialEq)]
pub struct FastestCharacteristic {
    curve: ResolvedCurve,
    lowest: PickupBound,
    basis: FastestBasis,
}

/// How a fastest operating time was obtained.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum FastestDetail {
    /// The current is at or below the lowest pickup: the element cannot
    /// operate, `t_low` is infinite.
    BelowLowestPickup,
    /// From the nominal curve and the time tolerance.
    TimeTolerance {
        /// `I / I_low`: the current as a multiple of the lowest pickup.
        multiple: f64,
        /// The nominal curve read at `multiple`, in seconds.
        nominal_time_s: f64,
        /// How a custom curve was read; `None` for the other families.
        custom: Option<CustomReading>,
        /// The time tolerance applied.
        margin: TimeMargin,
        /// True when the tolerance exceeded the nominal time and the
        /// result was limited to 0 s.
        limited_at_zero: bool,
    },
    /// From `pointsLower`.
    LowerPoints {
        /// `I / I_pickup`: the current as a multiple of the pickup
        /// setting.
        multiple: f64,
        /// How `pointsLower` was read.
        reading: CustomReading,
    },
}

/// Fastest operating time at a current, with what the report needs to
/// print the step (architecture 14.2).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FastestReading {
    /// The current `I`, in the unit of the pickup.
    pub current: f64,
    /// The lowest pickup `I_low`, in the same unit.
    pub lowest_pickup: f64,
    /// `t_low(I)`: no operation (infinite) for `I <= I_low`, otherwise a
    /// finite time in seconds, 0 or greater.
    pub operation: Operation,
    /// How it was obtained.
    pub detail: FastestDetail,
}

impl FastestReading {
    /// The reading of the custom points the time came from, when it came
    /// from custom points: `points` read at `I / I_low`, or `pointsLower`
    /// read at `I / I_pickup`. Used for `custom-curve-too-short`
    /// (architecture 14.1, rule 2).
    pub fn custom_reading(&self) -> Option<CustomReading> {
        match self.detail {
            FastestDetail::BelowLowestPickup => None,
            FastestDetail::TimeTolerance { custom, .. } => custom,
            FastestDetail::LowerPoints { reading, .. } => Some(reading),
        }
    }
}

/// Where the boundary current of a fastest characteristic lies.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum BoundaryPlace {
    /// At the lowest pickup `I_low`: the element operates within the time
    /// at every current above it.
    LowestPickup,
    /// Where the fastest characteristic passes through the time.
    Crossing {
        /// The boundary current divided by `I_low` (time-tolerance
        /// basis) or by `I_pickup` (`pointsLower` basis).
        multiple: f64,
    },
    /// At the last point of a custom curve, above which the element is
    /// taken to operate without delay.
    AboveLastPoint {
        /// The multiple of the last point: of `I_low` on the
        /// time-tolerance basis, of `I_pickup` on the `pointsLower`
        /// basis.
        multiple: f64,
    },
}

/// The current `I_op(tau)` of architecture 14.4: the least upper bound of
/// the currents `I` with `t_low(I) > tau`. The element cannot operate
/// within `tau` below it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum FastestBoundary {
    /// `t_low(I) > tau` at every current: the element cannot operate
    /// within `tau` at all. `I_op` is unbounded; it is never represented
    /// by a number.
    NeverWithin,
    /// `I_op(tau) = current`.
    At {
        /// The boundary current, in the unit of the pickup.
        current: f64,
        /// Where on the fastest characteristic the boundary lies.
        place: BoundaryPlace,
    },
}

impl FastestBoundary {
    /// `I_op` in the unit of the pickup, `None` when it is unbounded.
    pub fn current(&self) -> Option<f64> {
        match self {
            Self::NeverWithin => None,
            Self::At { current, .. } => Some(*current),
        }
    }
}

impl FastestCharacteristic {
    /// Builds the fastest characteristic of an element (architecture
    /// 14.2) from its resolved curve, its pickup `pickup` (any one unit of
    /// current; in the engine primary amperes at the relay location) and
    /// its tolerances as entered.
    ///
    /// The pickup tolerance is always needed. The time tolerance is needed
    /// unless the curve is `custom` with `pointsLower` (the fastest time
    /// is then read from those points) or the element operates in 0 s (a
    /// definite time of 0 s or an instantaneous element without a curve).
    /// Where it is not needed it is not read.
    ///
    /// Errors: every missing or unusable input of [`lowest_pickup`] and
    /// [`time_margin`], reported together.
    pub fn new(
        curve: &ResolvedCurve,
        pickup: f64,
        pickup_tolerance: Option<&PickupTolerance>,
        time_tolerance: Option<&TimeTolerance>,
    ) -> Result<Self, CurveError> {
        let mut issues = Issues::new();
        let lowest = match lowest_pickup(pickup, pickup_tolerance) {
            Ok(lowest) => Some(lowest),
            Err(error) => {
                issues.extend(error);
                None
            }
        };
        let basis = if let Some(lower) = curve.custom_points_lower() {
            Some(FastestBasis::LowerPoints {
                lower: lower.clone(),
            })
        } else if curve.is_instantaneous() {
            // RULE-GAP: architecture 14.4 asks for the time tolerance of a
            // "time-delayed" element and does not define the term. Read
            // here: an element that operates in 0 s (no curve on an
            // instantaneous element, or a definite time entered as 0 s) is
            // not time-delayed; its fastest time is 0 s whatever the
            // tolerance. Every other curve, a definite time above 0 s
            // included, needs the time tolerance.
            Some(FastestBasis::Instantaneous)
        } else {
            match time_margin(time_tolerance) {
                Ok(margin) => Some(FastestBasis::TimeTolerance { margin }),
                Err(error) => {
                    issues.extend(error);
                    None
                }
            }
        };
        issues.finish(
            lowest.zip(basis).map(|(lowest, basis)| Self {
                curve: curve.clone(),
                lowest,
                basis,
            }),
            CurveInput::PickupTolerance,
        )
    }

    /// The nominal curve.
    pub fn curve(&self) -> &ResolvedCurve {
        &self.curve
    }

    /// The pickup setting `I_pickup`, in the unit it was passed in.
    pub fn pickup(&self) -> f64 {
        self.lowest.pickup
    }

    /// The lowest pickup `I_low` with its derivation.
    pub fn lowest_pickup(&self) -> &PickupBound {
        &self.lowest
    }

    /// What the fastest time is derived from.
    pub fn basis(&self) -> &FastestBasis {
        &self.basis
    }

    /// The time tolerance applied to the nominal curve:
    /// [`TimeMargin::NONE`] where none is applied.
    pub(super) fn margin(&self) -> TimeMargin {
        match &self.basis {
            FastestBasis::TimeTolerance { margin } => *margin,
            FastestBasis::LowerPoints { .. } | FastestBasis::Instantaneous => TimeMargin::NONE,
        }
    }

    /// Fastest operating time `t_low(I)` at the current `current`, in the
    /// unit of the pickup (architecture 14.2). No operation (infinite) for
    /// `I <= I_low`; a finite time in seconds for every `I > I_low`.
    ///
    /// Errors: `current` not finite or negative; a multiple or a time that
    /// is not representable with the values entered.
    pub fn time_at(&self, current: f64) -> Result<FastestReading, CurveError> {
        let current = check_argument(CurveInput::Current, current, ValueRange::NON_NEGATIVE)?;
        let lowest_pickup = self.lowest.current;
        if current <= lowest_pickup {
            return Ok(FastestReading {
                current,
                lowest_pickup,
                operation: Operation::DoesNotOperate,
                detail: FastestDetail::BelowLowestPickup,
            });
        }
        let (time_s, detail) = match &self.basis {
            FastestBasis::LowerPoints { lower } => {
                let multiple = check_argument(
                    CurveInput::Multiple,
                    current / self.lowest.pickup,
                    ValueRange::NON_NEGATIVE,
                )?;
                let (time_s, reading) = lower.read(multiple);
                (time_s, FastestDetail::LowerPoints { multiple, reading })
            }
            FastestBasis::TimeTolerance { .. } | FastestBasis::Instantaneous => {
                let margin = self.margin();
                let multiple = check_argument(
                    CurveInput::Multiple,
                    current / lowest_pickup,
                    ValueRange::NON_NEGATIVE,
                )?
                .max(FIRST_MULTIPLE_ABOVE_PICKUP);
                let (nominal_time_s, custom) = self.curve.time_above_pickup(multiple);
                let nominal_time_s = finite_result(self.curve.scale_input(), nominal_time_s)?;
                (
                    margin.fastest(nominal_time_s),
                    FastestDetail::TimeTolerance {
                        multiple,
                        nominal_time_s,
                        custom,
                        margin,
                        limited_at_zero: margin.before_limit_at_zero(nominal_time_s) < 0.0,
                    },
                )
            }
        };
        Ok(FastestReading {
            current,
            lowest_pickup,
            operation: Operation::Operates {
                time_s: finite_result(self.curve.scale_input(), time_s)?,
            },
            detail,
        })
    }

    /// `I_op(tau)` of architecture 14.4 for `tau = time_s` seconds: the
    /// least upper bound of the currents `I` with `t_low(I) > tau`, in the
    /// unit of the pickup. It is never below `I_low`. This is the inverse
    /// of [`FastestCharacteristic::time_at`], found by the bracketing
    /// method of [`ResolvedCurve::multiple_for_time`] applied to the
    /// fastest characteristic itself.
    ///
    /// Errors: `time_s` not finite or negative; a current that is not
    /// representable.
    pub fn current_for_time(&self, time_s: f64) -> Result<FastestBoundary, CurveError> {
        let time_s = check_argument(CurveInput::Time, time_s, ValueRange::NON_NEGATIVE)?;
        let lowest_pickup = self.lowest.current;
        let (boundary, base) = match &self.basis {
            FastestBasis::LowerPoints { lower } => (
                boundary_of_points(lower, &TimeMargin::NONE, time_s),
                self.lowest.pickup,
            ),
            FastestBasis::TimeTolerance { .. } | FastestBasis::Instantaneous => (
                boundary_multiple(&self.curve, &self.margin(), time_s),
                lowest_pickup,
            ),
        };
        let at_lowest_pickup = FastestBoundary::At {
            current: lowest_pickup,
            place: BoundaryPlace::LowestPickup,
        };
        let (multiple, place) = match boundary {
            TimeBoundary::NeverWithin => return Ok(FastestBoundary::NeverWithin),
            TimeBoundary::AtPickup => return Ok(at_lowest_pickup),
            TimeBoundary::Crossing { multiple } => (multiple, BoundaryPlace::Crossing { multiple }),
            TimeBoundary::AboveLastPoint { multiple } => {
                (multiple, BoundaryPlace::AboveLastPoint { multiple })
            }
        };
        let current = finite_result(CurveInput::Pickup, base * multiple)?;
        if current <= lowest_pickup {
            // `pointsLower` passes the time at a current that the element
            // cannot pick up at: the boundary is the lowest pickup.
            Ok(at_lowest_pickup)
        } else {
            Ok(FastestBoundary::At { current, place })
        }
    }
}

#[cfg(test)]
// Reference values are quoted with the digits of the 40-digit calculation
// they come from; the compiler rounds them to the nearest `f64`.
#[allow(clippy::excessive_precision)]
mod tests {
    use super::super::time::resolve_curve;
    use super::super::time::tests::{custom, definite, dial_curve};
    use super::*;
    use crate::catalog::{field_specs, FieldScope};
    use crate::model::{CurveFamily as F, CurvePoint};

    fn percent(minus: f64, plus: f64) -> PickupTolerance {
        PickupTolerance::Percent {
            minus_percent: Some(minus),
            plus_percent: Some(plus),
        }
    }

    fn band(no_trip: f64, must_trip: f64) -> PickupTolerance {
        PickupTolerance::Band {
            no_trip_multiple: Some(no_trip),
            must_trip_multiple: Some(must_trip),
        }
    }

    fn time_tolerance(minus_percent: f64, minus_seconds: f64) -> TimeTolerance {
        TimeTolerance {
            minus_percent: Some(minus_percent),
            minus_seconds: Some(minus_seconds),
        }
    }

    fn close(actual: f64, expected: f64) {
        assert!(
            ((actual - expected) / expected).abs() < 1e-12,
            "actual {actual}, expected {expected}"
        );
    }

    fn fastest_time(characteristic: &FastestCharacteristic, current: f64) -> f64 {
        characteristic
            .time_at(current)
            .unwrap()
            .operation
            .time_s()
            .expect("operates above the lowest pickup")
    }

    #[test]
    fn lowest_and_highest_pickup_percent() {
        // 1000 A, -5 % / +8 %: 950 A and 1080 A.
        let tolerance = percent(5.0, 8.0);
        let low = lowest_pickup(1000.0, Some(&tolerance)).unwrap();
        assert_eq!(low.current, 950.0);
        assert_eq!(low.factor, 0.95);
        assert_eq!(low.rule, PickupBoundRule::Percent { percent: 5.0 });
        assert_eq!(low.pickup, 1000.0);
        let high = highest_pickup(1000.0, Some(&tolerance)).unwrap();
        assert_eq!(high.current, 1080.0);
        // Zero is a valid entry.
        assert_eq!(
            lowest_pickup(1000.0, Some(&percent(0.0, 0.0)))
                .unwrap()
                .current,
            1000.0
        );
    }

    #[test]
    fn lowest_and_highest_pickup_band() {
        // 800 A, no trip below 1.05, certain trip above 1.20: 840 A, 960 A.
        let tolerance = band(1.05, 1.20);
        let low = lowest_pickup(800.0, Some(&tolerance)).unwrap();
        close(low.current, 840.0);
        assert_eq!(low.rule, PickupBoundRule::Band { multiple: 1.05 });
        close(
            highest_pickup(800.0, Some(&tolerance)).unwrap().current,
            960.0,
        );
        // A band below the setting.
        close(
            lowest_pickup(800.0, Some(&band(0.9, 1.1))).unwrap().current,
            720.0,
        );
        // Equal multiples are allowed.
        assert!(lowest_pickup(800.0, Some(&band(1.1, 1.1))).is_ok());
    }

    #[test]
    fn pickup_tolerance_missing_and_invalid_inputs() {
        let path = |error: &CurveError| -> Vec<String> {
            error
                .issues()
                .iter()
                .map(|issue| issue.element_path().unwrap_or_default())
                .collect()
        };
        // Not entered at all.
        let error = lowest_pickup(1000.0, None).unwrap_err();
        assert!(error.is_missing_only());
        assert_eq!(path(&error), vec!["pickupTolerance"]);
        // The part needed is not entered.
        let only_plus = PickupTolerance::Percent {
            minus_percent: None,
            plus_percent: Some(5.0),
        };
        let error = lowest_pickup(1000.0, Some(&only_plus)).unwrap_err();
        assert!(error.is_missing_only());
        assert_eq!(path(&error), vec!["pickupTolerance.minusPercent"]);
        assert!(highest_pickup(1000.0, Some(&only_plus)).is_ok());
        let only_must = PickupTolerance::Band {
            no_trip_multiple: None,
            must_trip_multiple: Some(1.2),
        };
        let error = lowest_pickup(1000.0, Some(&only_must)).unwrap_err();
        assert_eq!(path(&error), vec!["pickupTolerance.noTripMultiple"]);
        let only_no_trip = PickupTolerance::Band {
            no_trip_multiple: Some(1.05),
            must_trip_multiple: None,
        };
        assert!(lowest_pickup(1000.0, Some(&only_no_trip)).is_ok());
        let error = highest_pickup(1000.0, Some(&only_no_trip)).unwrap_err();
        assert_eq!(path(&error), vec!["pickupTolerance.mustTripMultiple"]);
        // Out of range and not finite.
        for bad in [-0.1, 50.0, 100.0, f64::NAN, f64::INFINITY] {
            let error = lowest_pickup(1000.0, Some(&percent(bad, 5.0))).unwrap_err();
            assert!(!error.is_missing_only());
            assert_eq!(path(&error), vec!["pickupTolerance.minusPercent"]);
        }
        for bad in [0.0, -1.0, f64::NAN, f64::INFINITY] {
            let error = lowest_pickup(1000.0, Some(&band(bad, 1.2))).unwrap_err();
            assert!(error.concerns(CurveInput::NoTripMultiple));
        }
        // noTripMultiple greater than mustTripMultiple.
        for bound in [lowest_pickup, highest_pickup] {
            let error = bound(1000.0, Some(&band(1.3, 1.2))).unwrap_err();
            assert_eq!(
                error.issues()[0],
                CurveIssue::new(
                    CurveInput::NoTripMultiple,
                    Defect::AboveMustTrip {
                        no_trip: 1.3,
                        must_trip: 1.2
                    }
                )
            );
        }
        // The pickup itself.
        for bad in [0.0, -10.0, f64::NAN, f64::INFINITY] {
            let error = lowest_pickup(bad, Some(&percent(5.0, 5.0))).unwrap_err();
            assert!(error.concerns(CurveInput::Pickup));
        }
        // Pickup and tolerance problems are reported together.
        let error = lowest_pickup(f64::NAN, None).unwrap_err();
        assert_eq!(error.issues().len(), 2);
    }

    #[test]
    fn time_margin_rules() {
        // Both parts.
        let margin = time_margin(Some(&time_tolerance(10.0, 0.05))).unwrap();
        // 13 s: 13 x 0.9 - 0.05 = 11.65 s.
        close(margin.fastest(13.0), 11.65);
        // A part that is not entered is zero.
        let only_percent = TimeTolerance {
            minus_percent: Some(10.0),
            minus_seconds: None,
        };
        close(
            time_margin(Some(&only_percent)).unwrap().fastest(13.0),
            11.7,
        );
        let only_seconds = TimeTolerance {
            minus_percent: None,
            minus_seconds: Some(0.05),
        };
        close(
            time_margin(Some(&only_seconds)).unwrap().fastest(13.0),
            12.95,
        );
        // Limited at zero: 0.02 x 0.9 - 0.05 < 0.
        assert_eq!(margin.fastest(0.02), 0.0);
        assert_eq!(margin.fastest(0.0), 0.0);
        // Zero is a valid entry and leaves the time as it is.
        let zero = time_margin(Some(&time_tolerance(0.0, 0.0))).unwrap();
        assert_eq!(zero, TimeMargin::NONE);
        assert_eq!(zero.fastest(13.0), 13.0);
        // Missing.
        for tolerance in [None, Some(TimeTolerance::default())] {
            let error = time_margin(tolerance.as_ref()).unwrap_err();
            assert!(error.is_missing_only());
            assert_eq!(
                error.issues()[0].element_path().as_deref(),
                Some("timeTolerance")
            );
        }
        // Invalid.
        for bad in [-1.0, 50.0, f64::NAN] {
            let error = time_margin(Some(&time_tolerance(bad, 0.0))).unwrap_err();
            assert!(error.concerns(CurveInput::TimeMinusPercent));
        }
        for bad in [-0.001, f64::INFINITY, f64::NAN] {
            let error = time_margin(Some(&time_tolerance(5.0, bad))).unwrap_err();
            assert!(error.concerns(CurveInput::TimeMinusSeconds));
        }
    }

    /// Case A, computed outside this code: IEEE extremely inverse, TD 2,
    /// pickup 1000 A, pickup -5 %, time -10 % and -0.05 s, I = 2180 A.
    /// I_low = 950 A; M = 2180/950 = 2.2947368;
    /// t = 2 x (28.2/(M^2 - 1) + 0.1217) = 13.46478237 s;
    /// t_low = 13.46478237 x 0.9 - 0.05 = 12.06830414 s.
    /// The nominal time at 2180 A on the 1000 A setting is 15.27378 s.
    #[test]
    fn worked_case_inverse_curve_with_both_tolerances() {
        let curve = resolve_curve(&dial_curve(F::IeeeExtremelyInverse, 2.0)).unwrap();
        let fastest = FastestCharacteristic::new(
            &curve,
            1000.0,
            Some(&percent(5.0, 5.0)),
            Some(&time_tolerance(10.0, 0.05)),
        )
        .unwrap();
        assert_eq!(fastest.lowest_pickup().current, 950.0);
        assert_eq!(fastest.pickup(), 1000.0);
        let reading = fastest.time_at(2180.0).unwrap();
        close(
            reading.operation.time_s().unwrap(),
            1.20683041362113301644E+1,
        );
        match reading.detail {
            FastestDetail::TimeTolerance {
                multiple,
                nominal_time_s,
                custom,
                margin,
                limited_at_zero,
            } => {
                close(multiple, 2.29473684210526315789);
                close(nominal_time_s, 1.34647823735681446271E+1);
                assert_eq!(custom, None);
                assert_eq!(margin.minus_percent, 10.0);
                assert_eq!(margin.minus_seconds, 0.05);
                assert!(!limited_at_zero);
            }
            other => panic!("unexpected detail {other:?}"),
        }
        // Faster than the nominal curve on the nominal pickup.
        let nominal = curve
            .time_at_current(2180.0, 1000.0)
            .unwrap()
            .operation
            .time_s()
            .unwrap();
        close(nominal, 1.52737805564438759194E+1);
        // Infinite at and below the lowest pickup, finite just above it.
        for current in [0.0, 500.0, 949.999, 950.0] {
            let reading = fastest.time_at(current).unwrap();
            assert_eq!(reading.operation, Operation::DoesNotOperate);
            assert_eq!(reading.detail, FastestDetail::BelowLowestPickup);
        }
        let just_above = f64::from_bits(950.0_f64.to_bits() + 1);
        assert!(fastest_time(&fastest, just_above).is_finite());
        // Between the lowest pickup and the setting the fastest
        // characteristic operates, the nominal one does not.
        assert!(fastest_time(&fastest, 980.0) > 0.0);
        assert_eq!(
            curve.time_at_current(980.0, 1000.0).unwrap().operation,
            Operation::DoesNotOperate
        );
        // I_op(7 s) = I_low x M((7 + 0.05)/0.9 s) = 2758.42038422 A.
        match fastest.current_for_time(7.0).unwrap() {
            FastestBoundary::At {
                current,
                place: BoundaryPlace::Crossing { multiple },
            } => {
                close(current, 2.75842038422360002122E+3);
                close(multiple, 2.75842038422360002122E+3 / 950.0);
                // The boundary separates slower from not slower.
                assert!(fastest_time(&fastest, current * (1.0 - 1e-12)) > 7.0);
                assert!(fastest_time(&fastest, current * (1.0 + 1e-12)) <= 7.0);
            }
            other => panic!("unexpected boundary {other:?}"),
        }
    }

    /// Case B: IEC extremely inverse, TMS 0.05, pickup 400 A, pickup -3 %,
    /// time -5 % and -0.03 s, I = 12 000 A. I_low = 388 A; M = 30.92784;
    /// t = 0.05 x 80/(M^2 - 1) = 0.004186 s; 0.004186 x 0.95 - 0.03 < 0:
    /// the fastest time is 0 s.
    #[test]
    fn worked_case_limited_at_zero() {
        let curve = resolve_curve(&dial_curve(F::IecExtremelyInverse, 0.05)).unwrap();
        let fastest = FastestCharacteristic::new(
            &curve,
            400.0,
            Some(&percent(3.0, 3.0)),
            Some(&time_tolerance(5.0, 0.03)),
        )
        .unwrap();
        close(fastest.lowest_pickup().current, 388.0);
        let reading = fastest.time_at(12_000.0).unwrap();
        assert_eq!(reading.operation, Operation::Operates { time_s: 0.0 });
        match reading.detail {
            FastestDetail::TimeTolerance {
                nominal_time_s,
                limited_at_zero,
                ..
            } => {
                close(nominal_time_s, 4.18615416939776261650E-3);
                assert!(limited_at_zero);
            }
            other => panic!("unexpected detail {other:?}"),
        }
        // I_op(0 s): where t x 0.95 - 0.03 reaches zero, t = 0.03/0.95 s,
        // M = sqrt(1 + 4/(0.03/0.95)) = 11.2990..., times 388 A.
        let expected = 388.0 * (1.0 + 4.0 / (0.03 / 0.95_f64)).sqrt();
        match fastest.current_for_time(0.0).unwrap() {
            FastestBoundary::At { current, .. } => close(current, expected),
            other => panic!("unexpected boundary {other:?}"),
        }
    }

    /// Case C: band 1.05 / 1.20 on 800 A, IEC long-time inverse TMS 1,
    /// zero time tolerance. I_low = 840 A; at 1000 A M = 1.190476 and
    /// t_low = 120/(M - 1) = 630 s.
    #[test]
    fn worked_case_band_and_zero_time_tolerance() {
        let curve = resolve_curve(&dial_curve(F::IecLongTimeInverse, 1.0)).unwrap();
        let fastest = FastestCharacteristic::new(
            &curve,
            800.0,
            Some(&band(1.05, 1.20)),
            Some(&time_tolerance(0.0, 0.0)),
        )
        .unwrap();
        close(fastest.lowest_pickup().current, 840.0);
        close(fastest_time(&fastest, 1000.0), 630.0);
        // The setting itself is below the lowest pickup of this band.
        assert_eq!(
            fastest.time_at(800.0).unwrap().operation,
            Operation::DoesNotOperate
        );
        // No limit time: at 0 s there is no boundary.
        assert_eq!(
            fastest.current_for_time(0.0).unwrap(),
            FastestBoundary::NeverWithin
        );
        assert_eq!(FastestBoundary::NeverWithin.current(), None);
    }

    /// Case D: custom curve with pointsLower (1.2, 50 s), (2, 8 s),
    /// (10, 0.5 s), pickup 1000 A, pickup -10 % (I_low = 900 A). The
    /// fastest time is read at I / I_pickup: 50 s from just above 900 A up
    /// to 1200 A; 8 s at 2000 A; 8 x 2^(ln(0.0625)/ln(5)) = 2.42383882 s at
    /// 4000 A; 0.5 s at 10 000 A; 0 s above.
    #[test]
    fn worked_case_points_lower() {
        let mut curve = custom(&[(1.2, 70.0), (2.0, 11.0), (10.0, 0.7)]);
        curve.points_lower = [(1.2, 50.0), (2.0, 8.0), (10.0, 0.5)]
            .iter()
            .map(|&(multiple, time_s)| CurvePoint { time_s, multiple })
            .collect();
        let resolved = resolve_curve(&curve).unwrap();
        // The time tolerance is not read with pointsLower.
        let fastest =
            FastestCharacteristic::new(&resolved, 1000.0, Some(&percent(10.0, 10.0)), None)
                .unwrap();
        assert!(matches!(fastest.basis(), FastestBasis::LowerPoints { .. }));
        close(fastest.lowest_pickup().current, 900.0);
        assert_eq!(
            fastest.time_at(900.0).unwrap().operation,
            Operation::DoesNotOperate
        );
        for current in [900.001, 950.0, 1000.0, 1100.0, 1199.0] {
            let reading = fastest.time_at(current).unwrap();
            assert_eq!(reading.operation, Operation::Operates { time_s: 50.0 });
            assert!(reading.custom_reading().unwrap().is_outside_points());
        }
        assert_eq!(fastest_time(&fastest, 1200.0), 50.0);
        assert_eq!(fastest_time(&fastest, 2000.0), 8.0);
        close(fastest_time(&fastest, 4000.0), 2.42383882299478895090);
        assert_eq!(fastest_time(&fastest, 10_000.0), 0.5);
        let above = fastest.time_at(10_001.0).unwrap();
        assert_eq!(above.operation, Operation::Operates { time_s: 0.0 });
        assert!(above.custom_reading().unwrap().is_above_last_point());
        match above.detail {
            FastestDetail::LowerPoints { multiple, .. } => close(multiple, 10.001),
            other => panic!("unexpected detail {other:?}"),
        }
        // I_op: at or above 50 s the lowest pickup; 8 s at 2000 A; below
        // 0.5 s the last point.
        assert_eq!(
            fastest.current_for_time(50.0).unwrap(),
            FastestBoundary::At {
                current: 900.0,
                place: BoundaryPlace::LowestPickup
            }
        );
        assert_eq!(
            fastest.current_for_time(8.0).unwrap(),
            FastestBoundary::At {
                current: 2000.0,
                place: BoundaryPlace::Crossing { multiple: 2.0 }
            }
        );
        assert_eq!(
            fastest.current_for_time(0.1).unwrap(),
            FastestBoundary::At {
                current: 10_000.0,
                place: BoundaryPlace::AboveLastPoint { multiple: 10.0 }
            }
        );
    }

    /// With pointsLower that pass a time below the lowest pickup of a band
    /// above the setting, the boundary is the lowest pickup.
    #[test]
    fn points_lower_boundary_is_never_below_the_lowest_pickup() {
        let mut curve = custom(&[(1.02, 900.0), (1.5, 100.0), (8.0, 2.0)]);
        curve.points_lower = [(1.02, 600.0), (1.5, 60.0), (8.0, 1.0)]
            .iter()
            .map(|&(multiple, time_s)| CurvePoint { time_s, multiple })
            .collect();
        let resolved = resolve_curve(&curve).unwrap();
        let fastest =
            FastestCharacteristic::new(&resolved, 1000.0, Some(&band(1.2, 1.3)), None).unwrap();
        close(fastest.lowest_pickup().current, 1200.0);
        // 400 s is passed between 1.02 and 1.5 times 1000 A, below 1200 A.
        assert_eq!(
            fastest.current_for_time(400.0).unwrap(),
            FastestBoundary::At {
                current: 1200.0,
                place: BoundaryPlace::LowestPickup
            }
        );
        // Just above the lowest pickup the time is read at I / I_pickup.
        assert!(fastest_time(&fastest, 1200.5) < 400.0);
    }

    /// Case E: custom points (2, 10 s), (4, 2.5 s), (10, 1 s) without
    /// pointsLower, pickup 100 A, pickup -5 % (I_low = 95 A), time -5 %
    /// and -0.02 s. At 285 A: M = 3, t = 40/9 = 4.4444 s,
    /// t_low = 4.4444 x 0.95 - 0.02 = 4.20222 s. The points are read at
    /// I / I_low.
    #[test]
    fn worked_case_custom_points_with_time_tolerance() {
        let resolved = resolve_curve(&custom(&[(2.0, 10.0), (4.0, 2.5), (10.0, 1.0)])).unwrap();
        assert!(resolved.custom_points().is_some() && resolved.custom_points_lower().is_none());
        let fastest = FastestCharacteristic::new(
            &resolved,
            100.0,
            Some(&percent(5.0, 5.0)),
            Some(&time_tolerance(5.0, 0.02)),
        )
        .unwrap();
        close(fastest_time(&fastest, 285.0), 4.20222222222222222222);
        // Held time of the first point between I_low and the first point:
        // 10 x 0.95 - 0.02 = 9.48 s.
        let held = fastest.time_at(120.0).unwrap();
        close(held.operation.time_s().unwrap(), 9.48);
        assert!(held.custom_reading().unwrap().is_outside_points());
        // Above the last point (10 x 95 A): 0 s, flagged.
        let above = fastest.time_at(951.0).unwrap();
        assert_eq!(above.operation, Operation::Operates { time_s: 0.0 });
        assert!(above.custom_reading().unwrap().is_above_last_point());
        // I_op(4.20222 s) is 285 A; I_op(9.48 s) is the lowest pickup;
        // I_op below the fastest time of the last point (0.93 s) is the
        // last point at 950 A.
        match fastest.current_for_time(4.20222222222222222222).unwrap() {
            FastestBoundary::At { current, .. } => assert!((current - 285.0).abs() < 1e-9),
            other => panic!("unexpected boundary {other:?}"),
        }
        assert_eq!(
            fastest.current_for_time(9.48).unwrap().current(),
            Some(95.0)
        );
        assert_eq!(
            fastest.current_for_time(0.5).unwrap(),
            FastestBoundary::At {
                current: 950.0,
                place: BoundaryPlace::AboveLastPoint { multiple: 10.0 }
            }
        );
    }

    /// Case F, the shape of the check of Exclusion 6: IEEE extremely
    /// inverse TD 1.2, full-load current 1000 A, pickup 1250 A, -5 %:
    /// I_low = 1187.5 A (at least 115 % of 1000 A); at 218 % (2180 A)
    /// M = 1.8357895, t = 14.42378007 s, t_low = t x 0.95 - 0.025 =
    /// 13.67759106 s, which is no faster than 7 s.
    #[test]
    fn worked_case_exclusion_6_shape() {
        let curve = resolve_curve(&dial_curve(F::IeeeExtremelyInverse, 1.2)).unwrap();
        let fastest = FastestCharacteristic::new(
            &curve,
            1250.0,
            Some(&percent(5.0, 5.0)),
            Some(&time_tolerance(5.0, 0.025)),
        )
        .unwrap();
        close(fastest.lowest_pickup().current, 1187.5);
        assert!(fastest.lowest_pickup().current >= 1.15 * 1000.0);
        let reading = fastest.time_at(2180.0).unwrap();
        close(
            reading.operation.time_s().unwrap(),
            1.36775910627815520636E+1,
        );
        assert!(reading.operation.is_no_faster_than(7.0));
        // A current below the lowest pickup is "no faster" than any time.
        assert!(fastest
            .time_at(1100.0)
            .unwrap()
            .operation
            .is_no_faster_than(900.0));
    }

    #[test]
    fn definite_time_and_instantaneous_elements() {
        // 0.5 s definite time, -5 % and -0.02 s: 0.455 s above I_low.
        let curve = resolve_curve(&definite(0.5)).unwrap();
        let fastest = FastestCharacteristic::new(
            &curve,
            2000.0,
            Some(&percent(5.0, 5.0)),
            Some(&time_tolerance(5.0, 0.02)),
        )
        .unwrap();
        close(fastest_time(&fastest, 1900.5), 0.455);
        close(fastest_time(&fastest, 50_000.0), 0.455);
        assert_eq!(
            fastest.current_for_time(0.4).unwrap(),
            FastestBoundary::NeverWithin
        );
        assert_eq!(
            fastest.current_for_time(0.4551).unwrap().current(),
            Some(1900.0)
        );
        // A time-delayed element needs the time tolerance.
        let error =
            FastestCharacteristic::new(&curve, 2000.0, Some(&percent(5.0, 5.0)), None).unwrap_err();
        assert!(error.is_missing_only());
        assert!(error.concerns(CurveInput::TimeTolerance));
        // An instantaneous element does not.
        let instantaneous = ResolvedCurve::instantaneous();
        let fastest =
            FastestCharacteristic::new(&instantaneous, 2000.0, Some(&percent(5.0, 5.0)), None)
                .unwrap();
        assert_eq!(fastest.basis(), &FastestBasis::Instantaneous);
        assert_eq!(fastest_time(&fastest, 1900.5), 0.0);
        assert_eq!(
            fastest.time_at(1900.0).unwrap().operation,
            Operation::DoesNotOperate
        );
        assert_eq!(
            fastest.current_for_time(0.0).unwrap().current(),
            Some(1900.0)
        );
    }

    #[test]
    fn missing_tolerances_are_reported_together() {
        let curve = resolve_curve(&dial_curve(F::SelU3, 2.0)).unwrap();
        let error = FastestCharacteristic::new(&curve, 500.0, None, None).unwrap_err();
        assert!(error.is_missing_only());
        let paths: Vec<String> = error
            .issues()
            .iter()
            .map(|issue| issue.element_path().unwrap_or_default())
            .collect();
        assert_eq!(paths, vec!["pickupTolerance", "timeTolerance"]);
    }

    #[test]
    fn fastest_time_never_rises_with_the_current() {
        let tolerances = (percent(7.0, 7.0), time_tolerance(8.0, 0.04));
        let mut with_lower = custom(&[(1.3, 400.0), (2.0, 60.0), (6.0, 3.0), (15.0, 0.4)]);
        with_lower.points_lower = [(1.3, 300.0), (2.0, 45.0), (6.0, 2.0), (15.0, 0.25)]
            .iter()
            .map(|&(multiple, time_s)| CurvePoint { time_s, multiple })
            .collect();
        let curves = [
            dial_curve(F::IeeeModeratelyInverse, 4.0),
            dial_curve(F::GeIacVeryInverse, 6.0),
            dial_curve(F::IecExtremelyInverse, 0.1),
            definite(0.3),
            custom(&[(1.3, 400.0), (2.0, 60.0), (6.0, 3.0), (15.0, 0.4)]),
            with_lower,
        ];
        for curve in &curves {
            let resolved = resolve_curve(curve).unwrap();
            let fastest = FastestCharacteristic::new(
                &resolved,
                600.0,
                Some(&tolerances.0),
                Some(&tolerances.1),
            )
            .unwrap();
            let lowest = fastest.lowest_pickup().current;
            let mut previous = f64::INFINITY;
            for step in 1..=4000 {
                let current = lowest * 30.0_f64.powf(step as f64 / 4000.0);
                let t = fastest_time(&fastest, current);
                assert!(t.is_finite() && t >= 0.0);
                assert!(t <= previous, "{:?} at {current} A", curve.family);
                previous = t;
            }
        }
    }

    /// The boundary current against the fastest time over a grid of times:
    /// just below the boundary the element is slower than the time, just
    /// above it is not.
    #[test]
    fn boundary_current_agrees_with_the_fastest_time() {
        let pickup_tolerance = percent(4.0, 4.0);
        let time_tol = time_tolerance(6.0, 0.03);
        let curves = [
            dial_curve(F::IeeeVeryInverse, 3.0),
            dial_curve(F::SelU1, 5.0),
            dial_curve(F::GeAnsiExtremelyInverse, 8.0),
            custom(&[(1.5, 300.0), (3.0, 20.0), (12.0, 1.0)]),
        ];
        for curve in &curves {
            let resolved = resolve_curve(curve).unwrap();
            let fastest = FastestCharacteristic::new(
                &resolved,
                750.0,
                Some(&pickup_tolerance),
                Some(&time_tol),
            )
            .unwrap();
            for step in 0..=120 {
                let time_s = 0.05 * 10.0_f64.powf(step as f64 / 30.0);
                match fastest.current_for_time(time_s).unwrap() {
                    FastestBoundary::NeverWithin => {
                        assert!(fastest_time(&fastest, 1e9) > time_s);
                    }
                    FastestBoundary::At { current, place } => {
                        assert!(current >= fastest.lowest_pickup().current);
                        assert!(fastest_time(&fastest, current * (1.0 + 1e-9)) <= time_s);
                        match place {
                            BoundaryPlace::LowestPickup => {}
                            BoundaryPlace::Crossing { .. }
                            | BoundaryPlace::AboveLastPoint { .. } => {
                                assert!(fastest_time(&fastest, current * (1.0 - 1e-9)) > time_s);
                            }
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn invalid_arguments_are_typed_errors() {
        let curve = resolve_curve(&dial_curve(F::IecVeryInverse, 0.2)).unwrap();
        let fastest = FastestCharacteristic::new(
            &curve,
            100.0,
            Some(&percent(5.0, 5.0)),
            Some(&time_tolerance(5.0, 0.0)),
        )
        .unwrap();
        for bad in [-1.0, f64::NAN, f64::INFINITY] {
            assert!(fastest
                .time_at(bad)
                .unwrap_err()
                .concerns(CurveInput::Current));
            assert!(fastest
                .current_for_time(bad)
                .unwrap_err()
                .concerns(CurveInput::Time));
        }
    }

    /// The ranges applied by the kernel are the hard ranges of the
    /// catalogue (architecture 19.3), so that a value the catalogue
    /// refuses is never used and a value it accepts is never refused.
    #[test]
    fn ranges_are_those_of_the_catalogue() {
        let specs = field_specs();
        let range_of = |path: &str| -> ValueRange {
            let spec = specs
                .iter()
                .find(|spec| spec.scope == FieldScope::Element && spec.path == path)
                .unwrap_or_else(|| panic!("no field rule for {path}"));
            ValueRange {
                min: spec.min,
                min_inclusive: spec.min_inclusive,
                max: spec.max,
                max_inclusive: spec.max_inclusive,
            }
        };
        assert_eq!(
            range_of("pickupTolerance.minusPercent"),
            PICKUP_PERCENT_RANGE
        );
        assert_eq!(
            range_of("pickupTolerance.plusPercent"),
            PICKUP_PERCENT_RANGE
        );
        assert_eq!(
            range_of("pickupTolerance.noTripMultiple"),
            PICKUP_MULTIPLE_RANGE
        );
        assert_eq!(
            range_of("pickupTolerance.mustTripMultiple"),
            PICKUP_MULTIPLE_RANGE
        );
        assert_eq!(range_of("timeTolerance.minusPercent"), TIME_PERCENT_RANGE);
        assert_eq!(range_of("timeTolerance.minusSeconds"), TIME_SECONDS_RANGE);
        assert_eq!(range_of("function.curve.timeDial"), ValueRange::POSITIVE);
        assert_eq!(
            range_of("function.curve.definiteTimeS"),
            ValueRange::NON_NEGATIVE
        );
        assert_eq!(
            range_of("function.curve.referenceMultiple"),
            ValueRange::POSITIVE
        );
    }
}
