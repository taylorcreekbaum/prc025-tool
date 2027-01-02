//! Pickup and time tolerances, lowest pickup and fastest operating time:
//! architecture 14.2.

use crate::calc::compare::is_above;
use crate::model::{
    CurveFamily, CurveMultiplesOf, OvercurrentKind, PickupTolerance, TimeCurve, TimeTolerance,
};

use super::custom::{CustomCurve, CustomReading};
use super::error::{
    check_argument, finite_result, positive_result, CurveError, CurveInput, CurveIssue, Defect,
    Issues, ValueRange,
};
use super::inverse::{boundary_multiple, boundary_of_points, TimeBoundary};
use super::time::{resolve_element_curve, Operation, ResolvedCurve, FIRST_MULTIPLE_ABOVE_PICKUP};

/// Range of `pickupTolerance.minusPercent` and `.plusPercent`, percent of
/// the setting (catalogue): 0 or greater and less than 50.
const PICKUP_PERCENT_RANGE: ValueRange = ValueRange::NON_NEGATIVE.below(50.0);
/// Range of `pickupTolerance.noTripMultiple` and `.mustTripMultiple`,
/// multiples of the setting (catalogue): greater than 0, at most 10.
const PICKUP_MULTIPLE_RANGE: ValueRange = ValueRange::POSITIVE.up_to(10.0);
/// Range of `timeTolerance.minusPercent`, percent of the operating time
/// (catalogue): 0 or greater and less than 50.
const TIME_PERCENT_RANGE: ValueRange = ValueRange::NON_NEGATIVE.below(50.0);
/// Range of `timeTolerance.minusSeconds`, seconds (catalogue): 0 to
/// 1 000 000.
const TIME_SECONDS_RANGE: ValueRange = ValueRange::NON_NEGATIVE.up_to(1_000_000.0);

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
/// entered (missing, never read as zero) or outside its range; a band
/// whose `noTripMultiple` is greater than its `mustTripMultiple`
/// (architecture 19.3, item 4), when both are usable numbers.
///
/// Only the value read is examined: the range of the other member of the
/// tolerance (`plusPercent`, `mustTripMultiple`) is the business of the
/// general field validation of architecture 19.3, item 1.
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
            // Architecture 14.2: a value that is not entered is a missing
            // input at its own path and is never read as zero, which
            // would raise the lowest pickup.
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
            ..
        }) => {
            let (input, value) = match side {
                Side::Lowest => (CurveInput::NoTripMultiple, *no_trip_multiple),
                Side::Highest => (CurveInput::MustTripMultiple, *must_trip_multiple),
            };
            let multiple = issues.required(input, value, PICKUP_MULTIPLE_RANGE);
            // Rule between the two fields, raised at the first one
            // (architecture 19.3, item 4). Checked when both are usable
            // numbers; the two are entered values, compared as entered.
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
    positive_result(CurveInput::Pickup, bound.current)?;
    Ok(bound)
}

/// The time tolerance on the fast side (architecture 14.2). Both terms are
/// entered values: a term that is not entered is a missing input, never
/// zero.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TimeMargin {
    /// `timeTolerance.minusPercent`: percent of the operating time, 0 or
    /// greater and less than 50.
    pub minus_percent: f64,
    /// `timeTolerance.minusSeconds`: seconds, from 0 to 1 000 000.
    pub minus_seconds: f64,
}

impl TimeMargin {
    /// No tolerance: the fastest time is the nominal time.
    pub(super) const NONE: Self = Self {
        minus_percent: 0.0,
        minus_seconds: 0.0,
    };

    /// Fastest operating time for a nominal time of `nominal_time_s`
    /// seconds (architecture 14.2):
    /// `max(0, t x (1 - minusPercent/100) - minusSeconds)`. Both terms of
    /// the tolerance are applied together.
    pub(super) fn fastest(&self, nominal_time_s: f64) -> f64 {
        (nominal_time_s * (1.0 - self.minus_percent / 100.0) - self.minus_seconds).max(0.0)
    }
}

/// Reads a time tolerance of the model (architecture 14.2). Both terms
/// are needed. A term that is not entered is a missing input at its own
/// path, `timeTolerance.minusPercent` or `timeTolerance.minusSeconds`, and
/// is never read as zero: read as zero it would raise `t_low`. The path
/// `timeTolerance` is named only when the whole object is absent; an
/// object entered without a value has both of its terms missing, each at
/// its own path. Zero is a valid entry for both.
fn time_margin(tolerance: Option<&TimeTolerance>) -> Result<TimeMargin, CurveError> {
    let Some(tolerance) = tolerance else {
        return Err(CurveError::of(CurveInput::TimeTolerance, Defect::Missing));
    };
    let mut issues = Issues::new();
    let minus_percent = issues.required(
        CurveInput::TimeMinusPercent,
        tolerance.minus_percent,
        TIME_PERCENT_RANGE,
    );
    let minus_seconds = issues.required(
        CurveInput::TimeMinusSeconds,
        tolerance.minus_seconds,
        TIME_SECONDS_RANGE,
    );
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
    /// The nominal curve read at `I / I_b` and made faster by the time
    /// tolerance: `max(0, t(I / I_b) x (1 - minusPercent/100) -
    /// minusSeconds)`. `I_b` is the lowest pickup `I_low`, or the pickup
    /// setting where `I_low` lies above it.
    TimeTolerance {
        /// The two terms of the time tolerance, both applied.
        margin: TimeMargin,
    },
    /// A `custom` curve with `pointsLower`: the time read from
    /// `pointsLower` at `I / I_pickup` (the time of its first point at
    /// every lower multiple, 0 s above its last point) and made faster by
    /// the time tolerance like every other time.
    LowerPoints {
        /// The points of `pointsLower` (multiples of the pickup setting,
        /// seconds).
        lower: CustomCurve,
        /// The two terms of the time tolerance, both applied. A list that
        /// already states the fastest times has both entered as 0.
        margin: TimeMargin,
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
    /// `pickupTolerance.curveMultiplesOf` where it is read (architecture
    /// 14.2), `None` where it is not.
    multiples_of: Option<CurveMultiplesOf>,
}

/// How a fastest operating time was obtained.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum FastestDetail {
    /// The current is at or below the lowest pickup: the element cannot
    /// operate, `t_low` is infinite.
    BelowLowestPickup,
    /// From the nominal curve and the time tolerance.
    TimeTolerance {
        /// `I / I_b`: the current as a multiple of the current the curve
        /// is read from, which is the lowest pickup, or the pickup setting
        /// where the lowest pickup lies above it (architecture 14.2).
        multiple: f64,
        /// The nominal curve read at `multiple`, in seconds.
        nominal_time_s: f64,
        /// How a custom curve was read; `None` for the other families.
        custom: Option<CustomReading>,
        /// The time tolerance applied.
        margin: TimeMargin,
    },
    /// From `pointsLower` and the time tolerance.
    LowerPoints {
        /// `I / I_pickup`: the current as a multiple of the pickup
        /// setting.
        multiple: f64,
        /// The time read from `pointsLower` at `multiple`, in seconds,
        /// before the time tolerance.
        points_time_s: f64,
        /// How `pointsLower` was read.
        reading: CustomReading,
        /// The time tolerance applied.
        margin: TimeMargin,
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
    /// The multiple of pickup that the entered points would have to reach
    /// for this current, when the time came from the points of a `custom`
    /// curve and the current lies above the last of them: the condition of
    /// `custom-curve-too-short`, which names this multiple (architecture
    /// 14.1, rule 2). It is the multiple the list was read at: `I / I_b`
    /// for `points` and `I / I_pickup` for `pointsLower` (architecture
    /// 14.2). `None` otherwise.
    pub fn multiple_above_last_point(&self) -> Option<f64> {
        let (multiple, reading) = match self.detail {
            FastestDetail::BelowLowestPickup => return None,
            FastestDetail::TimeTolerance {
                multiple, custom, ..
            } => (multiple, custom?),
            FastestDetail::LowerPoints {
                multiple, reading, ..
            } => (multiple, reading),
        };
        reading.is_above_last_point().then_some(multiple)
    }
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
        /// The boundary current, in the unit of the pickup; never below
        /// the lowest pickup.
        current: f64,
    },
}

impl FastestBoundary {
    /// `I_op` in the unit of the pickup, `None` when it is unbounded.
    pub fn current(&self) -> Option<f64> {
        match self {
            Self::NeverWithin => None,
            Self::At { current } => Some(*current),
        }
    }
}

/// The entry `pickupTolerance.curveMultiplesOf` where it is read
/// (architecture 14.2): the band lies above the setting (`noTripMultiple`
/// above 1, the entered numbers compared as entered) and the operating
/// time of the curve depends on the current (every family but
/// `definiteTime`; an element without a curve has no such time). Not
/// entered there, it is a missing input at its own path: what a published
/// curve is drawn against depends on the manufacturer, and neither
/// reading is a default. `Ok(None)` where the entry is not read.
fn curve_multiples_of(
    curve: Option<&TimeCurve>,
    pickup_tolerance: Option<&PickupTolerance>,
) -> Result<Option<CurveMultiplesOf>, CurveError> {
    let time_depends_on_current = curve.is_some_and(|curve| curve.family != CurveFamily::DefiniteTime);
    match pickup_tolerance {
        Some(PickupTolerance::Band {
            no_trip_multiple: Some(no_trip),
            curve_multiples_of,
            ..
        }) if *no_trip > 1.0 && time_depends_on_current => match curve_multiples_of {
            Some(entered) => Ok(Some(*entered)),
            None => Err(CurveError::of(
                CurveInput::CurveMultiplesOf,
                Defect::Missing,
            )),
        },
        _ => Ok(None),
    }
}

impl FastestCharacteristic {
    /// Builds the fastest characteristic of an element (architecture
    /// 14.2) from its inputs as entered: the time curve and the kind of
    /// the element (rule of 14.1 for an element without a curve; pass
    /// `None` as the kind of a voltage-restrained or voltage-controlled
    /// element, which is a time element), its pickup `pickup` in any one
    /// unit of current (in the engine: primary amperes at the relay
    /// location) and its two tolerances.
    ///
    /// This is the one entrance for what Option 5b and the checks of
    /// Exclusions 6 and 7 need of an element (architecture 14.4 and 15):
    /// the error lists every missing and every unusable input together, in
    /// the order of the paths: the curve, the low side of the pickup
    /// tolerance, the two terms of the time tolerance. No value on the
    /// favourable side has a default.
    ///
    /// Both terms of the time tolerance are needed for every time-delayed
    /// element (architecture 14.2, 14.4 and both rows of 15), also for a
    /// `custom` curve with `pointsLower`: they are applied to the time
    /// read from those points. They are not needed, and not read, for an
    /// element that operates in 0 s: an instantaneous element without a
    /// curve, or a definite time entered as 0. Where the curve itself
    /// cannot be used the time tolerance is asked for all the same
    /// (architecture 14.4), so that the user sees the whole list at once.
    pub fn new(
        curve: Option<&TimeCurve>,
        kind: Option<OvercurrentKind>,
        pickup: f64,
        pickup_tolerance: Option<&PickupTolerance>,
        time_tolerance: Option<&TimeTolerance>,
    ) -> Result<Self, CurveError> {
        let mut issues = Issues::new();
        let resolved = issues.take(resolve_element_curve(curve, kind));
        let lowest = issues.take(lowest_pickup(pickup, pickup_tolerance));
        let is_instantaneous = resolved
            .as_ref()
            .is_some_and(ResolvedCurve::is_instantaneous);
        let basis = if is_instantaneous {
            Some(FastestBasis::Instantaneous)
        } else {
            let margin = issues.take(time_margin(time_tolerance));
            let lower = resolved
                .as_ref()
                .and_then(ResolvedCurve::custom_points_lower);
            margin.map(|margin| match lower {
                Some(lower) => FastestBasis::LowerPoints {
                    lower: lower.clone(),
                    margin,
                },
                None => FastestBasis::TimeTolerance { margin },
            })
        };
        let multiples_of = issues.take(curve_multiples_of(curve, pickup_tolerance));
        let characteristic = match (resolved, lowest, basis, multiples_of) {
            (Some(curve), Some(lowest), Some(basis), Some(multiples_of)) => Some(Self {
                curve,
                lowest,
                basis,
                multiples_of,
            }),
            _ => None,
        };
        issues.finish(characteristic, CurveInput::Curve)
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

    /// The time tolerance applied to the time read from the curve:
    /// [`TimeMargin::NONE`] for an instantaneous element, which has none.
    pub(super) fn margin(&self) -> TimeMargin {
        match &self.basis {
            FastestBasis::TimeTolerance { margin } | FastestBasis::LowerPoints { margin, .. } => {
                *margin
            }
            FastestBasis::Instantaneous => TimeMargin::NONE,
        }
    }

    /// The current `I_b` from which the multiples of the curve are counted
    /// when the fastest time is read (architecture 14.2), in the unit of
    /// the pickup. Where the lowest pickup `I_low` does not lie above the
    /// setting it is `I_low` for the nominal curve, which moves down with
    /// the pickup, and the setting for `pointsLower`, which is entered in
    /// multiples of the setting. Where `I_low` lies above the setting (a
    /// band with `noTripMultiple` above 1) the entry
    /// `pickupTolerance.curveMultiplesOf` decides for every curve whose
    /// time depends on the current: the setting, or `I_low`, the lowest
    /// of the currents at which the unit can pick up.
    pub(super) fn curve_base(&self) -> f64 {
        match (self.multiples_of, &self.basis) {
            (Some(CurveMultiplesOf::Setting), _) => self.lowest.pickup,
            (Some(CurveMultiplesOf::PickupCurrent), _) => self.lowest.current,
            (None, FastestBasis::LowerPoints { .. }) => self.lowest.pickup,
            (None, FastestBasis::TimeTolerance { .. } | FastestBasis::Instantaneous) => {
                self.lowest.current.min(self.lowest.pickup)
            }
        }
    }

    /// What the multiples of the curve are counted from where the band
    /// lies above the setting and a time is read from the curve
    /// (`pickupTolerance.curveMultiplesOf`); `None` where the entry is
    /// not read.
    pub fn multiples_of(&self) -> Option<CurveMultiplesOf> {
        self.multiples_of
    }

    /// Fastest operating time `t_low(I)` at the current `current`, in the
    /// unit of the pickup (architecture 14.2). No operation (infinite) for
    /// `I <= I_low`; a finite time in seconds for every `I > I_low`. A
    /// current equal to `I_low` by the rule of architecture 10.2 does not
    /// operate.
    ///
    /// Errors: `current` not finite or negative; a multiple that is not
    /// representable (the quotient of the current and the pickup).
    pub fn time_at(&self, current: f64) -> Result<FastestReading, CurveError> {
        let current = check_argument(CurveInput::Current, current, ValueRange::NON_NEGATIVE)?;
        let lowest_pickup = self.lowest.current;
        if !is_above(current, lowest_pickup) {
            return Ok(FastestReading {
                current,
                lowest_pickup,
                operation: Operation::DoesNotOperate,
                detail: FastestDetail::BelowLowestPickup,
            });
        }
        let margin = self.margin();
        let multiple = check_argument(
            CurveInput::Multiple,
            current / self.curve_base(),
            ValueRange::NON_NEGATIVE,
        )?;
        let (time_s, detail) = match &self.basis {
            FastestBasis::LowerPoints { lower, .. } => {
                let (points_time_s, reading) = lower.read(multiple);
                (
                    margin.fastest(points_time_s),
                    FastestDetail::LowerPoints {
                        multiple,
                        points_time_s,
                        reading,
                        margin,
                    },
                )
            }
            FastestBasis::TimeTolerance { .. } | FastestBasis::Instantaneous => {
                // The current is above `I_low` and `I_b` is not above
                // `I_low`; the quotient is kept above 1 against the
                // rounding of the division.
                let multiple = multiple.max(FIRST_MULTIPLE_ABOVE_PICKUP);
                let (nominal_time_s, custom) = self.curve.time_above_pickup(multiple);
                (
                    margin.fastest(nominal_time_s),
                    FastestDetail::TimeTolerance {
                        multiple,
                        nominal_time_s,
                        custom,
                        margin,
                    },
                )
            }
        };
        Ok(FastestReading {
            current,
            lowest_pickup,
            operation: Operation::Operates { time_s },
            detail,
        })
    }

    /// `I_op(tau)` of architecture 14.4 for `tau = time_s` seconds: the
    /// least upper bound of the currents `I` with `t_low(I) > tau`, in the
    /// unit of the pickup. It is never below `I_low`. The comparison is
    /// that of architecture 10.2: a fastest time equal to `tau` is not
    /// greater, so the element can operate within `tau` there.
    ///
    /// Errors: `time_s` not finite or not greater than 0 (the test times
    /// of 14.4 are greater than 0); a current that is not representable.
    pub fn current_for_time(&self, time_s: f64) -> Result<FastestBoundary, CurveError> {
        let time_s = check_argument(CurveInput::Time, time_s, ValueRange::POSITIVE)?;
        let lowest_pickup = self.lowest.current;
        let base = self.curve_base();
        let boundary = match &self.basis {
            FastestBasis::LowerPoints { lower, margin } => {
                boundary_of_points(lower, margin, time_s)
            }
            FastestBasis::TimeTolerance { .. } | FastestBasis::Instantaneous => {
                boundary_multiple(&self.curve, &self.margin(), time_s)
            }
        };
        let at_lowest_pickup = FastestBoundary::At {
            current: lowest_pickup,
        };
        let multiple = match boundary {
            TimeBoundary::NeverWithin => return Ok(FastestBoundary::NeverWithin),
            TimeBoundary::AtPickup => return Ok(at_lowest_pickup),
            TimeBoundary::At { multiple } => multiple,
        };
        let current = finite_result(CurveInput::Pickup, base * multiple)?;
        if is_above(current, lowest_pickup) {
            Ok(FastestBoundary::At { current })
        } else {
            // The curve passes the time at a current that the element
            // cannot pick up at (`pointsLower`, or a curve read in
            // multiples of the setting below `I_low`): the boundary is the
            // lowest pickup.
            Ok(at_lowest_pickup)
        }
    }
}

#[cfg(test)]
// Reference values are quoted with the digits of the 40-digit calculation
// they come from; the compiler rounds them to the nearest `f64`.
#[allow(clippy::excessive_precision)]
mod tests {
    use super::super::time::tests::{custom, definite, dial_curve, i2t, parametric};
    use super::*;
    use crate::calc::math;
    use crate::catalog::{field_specs, FieldScope};
    use crate::model::{CurveFamily as F, CurvePoint};

    fn percent(minus: f64, plus: f64) -> PickupTolerance {
        PickupTolerance::Percent {
            minus_percent: Some(minus),
            plus_percent: Some(plus),
        }
    }

    /// A band whose published curve is drawn against multiples of the
    /// setting.
    fn band(no_trip: f64, must_trip: f64) -> PickupTolerance {
        band_read(no_trip, must_trip, Some(CurveMultiplesOf::Setting))
    }

    fn band_read(
        no_trip: f64,
        must_trip: f64,
        curve_multiples_of: Option<CurveMultiplesOf>,
    ) -> PickupTolerance {
        PickupTolerance::Band {
            no_trip_multiple: Some(no_trip),
            must_trip_multiple: Some(must_trip),
            curve_multiples_of,
        }
    }

    fn time_tolerance(minus_percent: f64, minus_seconds: f64) -> TimeTolerance {
        TimeTolerance {
            minus_percent: Some(minus_percent),
            minus_seconds: Some(minus_seconds),
        }
    }

    /// The fastest characteristic of a time element (kind not stated).
    fn fastest_of(
        curve: &TimeCurve,
        pickup: f64,
        pickup_tolerance: &PickupTolerance,
        time_tolerance: Option<&TimeTolerance>,
    ) -> FastestCharacteristic {
        FastestCharacteristic::new(
            Some(curve),
            None,
            pickup,
            Some(pickup_tolerance),
            time_tolerance,
        )
        .expect("usable inputs")
    }

    /// A time tolerance entered as zero in both terms.
    const NO_TOLERANCE: TimeTolerance = TimeTolerance {
        minus_percent: Some(0.0),
        minus_seconds: Some(0.0),
    };

    fn with_lower(points: &[(f64, f64)], lower: &[(f64, f64)]) -> TimeCurve {
        let mut curve = custom(points);
        curve.points_lower = lower
            .iter()
            .map(|&(multiple, time_s)| CurvePoint { time_s, multiple })
            .collect();
        curve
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

    fn paths(error: &CurveError) -> Vec<String> {
        error
            .issues()
            .iter()
            .map(|issue| issue.path().unwrap_or_default())
            .collect()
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
        // Not entered at all.
        let error = lowest_pickup(1000.0, None).unwrap_err();
        assert!(error.is_missing_only());
        assert_eq!(paths(&error), vec!["pickupTolerance"]);
        // The value needed is not entered (fixture
        // `v20-tolerance-not-entered`, rf-51-no-minus and
        // rf-51-band-no-low).
        let only_plus = PickupTolerance::Percent {
            minus_percent: None,
            plus_percent: Some(5.0),
        };
        let error = lowest_pickup(5000.0, Some(&only_plus)).unwrap_err();
        assert!(error.is_missing_only());
        assert_eq!(paths(&error), vec!["pickupTolerance.minusPercent"]);
        assert!(highest_pickup(5000.0, Some(&only_plus)).is_ok());
        let only_must = PickupTolerance::Band {
            no_trip_multiple: None,
            must_trip_multiple: Some(1.2),
            curve_multiples_of: None,
        };
        let error = lowest_pickup(5000.0, Some(&only_must)).unwrap_err();
        assert!(error.is_missing_only());
        assert_eq!(paths(&error), vec!["pickupTolerance.noTripMultiple"]);
        let only_no_trip = PickupTolerance::Band {
            no_trip_multiple: Some(1.05),
            must_trip_multiple: None,
            curve_multiples_of: None,
        };
        assert!(lowest_pickup(1000.0, Some(&only_no_trip)).is_ok());
        let error = highest_pickup(1000.0, Some(&only_no_trip)).unwrap_err();
        assert_eq!(paths(&error), vec!["pickupTolerance.mustTripMultiple"]);
        // Out of range and not finite.
        for bad in [-0.1, 50.0, 100.0, f64::NAN, f64::INFINITY] {
            let error = lowest_pickup(1000.0, Some(&percent(bad, 5.0))).unwrap_err();
            assert!(!error.is_missing_only());
            assert_eq!(paths(&error), vec!["pickupTolerance.minusPercent"]);
        }
        for bad in [0.0, -1.0, f64::NAN, f64::INFINITY] {
            let error = lowest_pickup(1000.0, Some(&band(bad, 1.2))).unwrap_err();
            assert!(error
                .issues()
                .iter()
                .any(|issue| issue.input == CurveInput::NoTripMultiple));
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
            assert!(error
                .issues()
                .iter()
                .any(|issue| issue.input == CurveInput::Pickup));
        }
        // Pickup and tolerance problems are reported together.
        let error = lowest_pickup(f64::NAN, None).unwrap_err();
        assert_eq!(error.issues().len(), 2);
    }

    /// CURVES-C02. Architecture 19.3, item 1: a value outside its hard
    /// range makes the options that need it `invalidInputs`. A function
    /// refuses the values it reads and does not examine the others, whose
    /// `value-out-of-range` comes from the validation of the fields.
    #[test]
    fn only_the_values_read_are_examined() {
        // A lowest side of 250 % beside a usable highest side.
        let tolerance = percent(250.0, 5.0);
        close(
            highest_pickup(100.0, Some(&tolerance)).unwrap().current,
            105.0,
        );
        let error = lowest_pickup(100.0, Some(&tolerance)).unwrap_err();
        assert!(!error.is_missing_only());
        assert_eq!(paths(&error), vec!["pickupTolerance.minusPercent"]);
        // The other way round.
        let tolerance = percent(5.0, 250.0);
        close(
            lowest_pickup(100.0, Some(&tolerance)).unwrap().current,
            95.0,
        );
        let error = highest_pickup(100.0, Some(&tolerance)).unwrap_err();
        assert!(!error.is_missing_only());
        assert_eq!(paths(&error), vec!["pickupTolerance.plusPercent"]);
        // An instantaneous element reads no time tolerance; a time-delayed
        // element reads both terms and refuses each.
        let unusable = time_tolerance(150.0, -4.0);
        let fastest = FastestCharacteristic::new(
            None,
            Some(OvercurrentKind::Instantaneous50),
            100.0,
            Some(&percent(5.0, 5.0)),
            Some(&unusable),
        )
        .unwrap();
        assert_eq!(fastest.basis(), &FastestBasis::Instantaneous);
        let error = FastestCharacteristic::new(
            Some(&definite(0.5)),
            None,
            100.0,
            Some(&percent(5.0, 5.0)),
            Some(&unusable),
        )
        .unwrap_err();
        assert!(!error.is_missing_only());
        assert_eq!(
            paths(&error),
            vec!["timeTolerance.minusPercent", "timeTolerance.minusSeconds"]
        );
    }

    #[test]
    fn both_terms_of_the_time_tolerance_are_applied() {
        let margin = time_margin(Some(&time_tolerance(10.0, 0.05))).unwrap();
        // 13 s: 13 x 0.9 - 0.05 = 11.65 s.
        close(margin.fastest(13.0), 11.65);
        // Limited at zero: 0.02 x 0.9 - 0.05 < 0.
        assert_eq!(margin.fastest(0.02), 0.0);
        assert_eq!(margin.fastest(0.0), 0.0);
        // Zero is a valid entry and leaves the time as it is.
        let zero = time_margin(Some(&time_tolerance(0.0, 0.0))).unwrap();
        assert_eq!(zero, TimeMargin::NONE);
        assert_eq!(zero.fastest(13.0), 13.0);
        // Invalid.
        for bad in [-1.0, 50.0, f64::NAN] {
            let error = time_margin(Some(&time_tolerance(bad, 0.0))).unwrap_err();
            assert_eq!(paths(&error), vec!["timeTolerance.minusPercent"]);
            assert!(!error.is_missing_only());
        }
        for bad in [-0.001, f64::INFINITY, f64::NAN] {
            let error = time_margin(Some(&time_tolerance(5.0, bad))).unwrap_err();
            assert_eq!(paths(&error), vec!["timeTolerance.minusSeconds"]);
        }
    }

    /// CURVES-C06. `max(0, ...)` of architecture 14.2 where the tolerance
    /// takes the whole time and where it takes more. Definite time 0.5 s,
    /// pickup 100 A at -5 %, read at 200 A: with 0.4 s the fastest time
    /// is 0.1 s; with 0.5 s it is 0 s; with 0.6 s it is 0 s, not -0.1 s.
    /// The reading carries the nominal time and the tolerance applied and
    /// nothing else: the two cases of 0 s are one result.
    #[test]
    fn the_fastest_time_is_never_below_zero() {
        let reading = |minus_seconds: f64| {
            fastest_of(
                &definite(0.5),
                100.0,
                &percent(5.0, 5.0),
                Some(&time_tolerance(0.0, minus_seconds)),
            )
            .time_at(200.0)
            .unwrap()
        };
        close(reading(0.4).operation.time_s().unwrap(), 0.1);
        for minus_seconds in [0.5, 0.6, 1e6] {
            let reading = reading(minus_seconds);
            assert_eq!(reading.operation, Operation::Operates { time_s: 0.0 });
            assert_eq!(
                reading.detail,
                FastestDetail::TimeTolerance {
                    multiple: 200.0 / 95.0,
                    nominal_time_s: 0.5,
                    custom: None,
                    margin: TimeMargin {
                        minus_percent: 0.0,
                        minus_seconds,
                    },
                }
            );
        }
    }

    /// CURVES-11. Architecture 14.2: a term of the time tolerance that is
    /// not entered is a missing input at its own path and is never read as
    /// zero. Fixture `v20-tolerance-not-entered`, element
    /// rf-51-time-one-term: IEEE very inverse, time dial 3, pickup 5000 A,
    /// pickup tolerance 5 % / 5 %, time tolerance with `minusPercent` 5
    /// alone; expected there: Option 5b `missingInputs` at
    /// `timeTolerance.minusSeconds`.
    #[test]
    fn a_term_of_the_time_tolerance_that_is_not_entered_is_a_missing_input() {
        let curve = dial_curve(F::IeeeVeryInverse, 3.0);
        let only_percent = TimeTolerance {
            minus_percent: Some(5.0),
            minus_seconds: None,
        };
        let error = FastestCharacteristic::new(
            Some(&curve),
            Some(OvercurrentKind::Time51),
            5000.0,
            Some(&percent(5.0, 5.0)),
            Some(&only_percent),
        )
        .unwrap_err();
        assert!(error.is_missing_only());
        assert_eq!(paths(&error), vec!["timeTolerance.minusSeconds"]);
        // The other term alone.
        let only_seconds = TimeTolerance {
            minus_percent: None,
            minus_seconds: Some(0.05),
        };
        let error = time_margin(Some(&only_seconds)).unwrap_err();
        assert!(error.is_missing_only());
        assert_eq!(paths(&error), vec!["timeTolerance.minusPercent"]);
        // An object without a value: both terms, each at its own path.
        let error = time_margin(Some(&TimeTolerance::default())).unwrap_err();
        assert!(error.is_missing_only());
        assert_eq!(
            paths(&error),
            vec!["timeTolerance.minusPercent", "timeTolerance.minusSeconds"]
        );
        // The object itself absent: its own path.
        let error = time_margin(None).unwrap_err();
        assert!(error.is_missing_only());
        assert_eq!(paths(&error), vec!["timeTolerance"]);
        // A missing term beside an unusable one: both are reported.
        let error = time_margin(Some(&TimeTolerance {
            minus_percent: Some(f64::NAN),
            minus_seconds: None,
        }))
        .unwrap_err();
        assert_eq!(
            paths(&error),
            vec!["timeTolerance.minusPercent", "timeTolerance.minusSeconds"]
        );
        assert!(!error.is_missing_only());
        // An entered zero is a value (rf-51-zero of the fixture).
        assert!(FastestCharacteristic::new(
            Some(&curve),
            Some(OvercurrentKind::Time51),
            5000.0,
            Some(&percent(0.0, 0.0)),
            Some(&time_tolerance(0.0, 0.0)),
        )
        .is_ok());
    }

    /// CURVES-08. Every missing and unusable input of the fastest
    /// characteristic is reported in one list, in the order of the paths.
    #[test]
    fn inputs_of_every_stage_are_reported_together() {
        let no_dial = TimeCurve {
            family: F::IeeeVeryInverse,
            ..TimeCurve::default()
        };
        let no_minus = PickupTolerance::Percent {
            minus_percent: None,
            plus_percent: Some(5.0),
        };
        let error = FastestCharacteristic::new(
            Some(&no_dial),
            Some(OvercurrentKind::Time51),
            500.0,
            Some(&no_minus),
            Some(&TimeTolerance::default()),
        )
        .unwrap_err();
        assert!(error.is_missing_only());
        assert_eq!(
            paths(&error),
            vec![
                "function.curve.timeDial",
                "pickupTolerance.minusPercent",
                "timeTolerance.minusPercent",
                "timeTolerance.minusSeconds",
            ]
        );
        // A time element without a curve and without tolerances.
        let error =
            FastestCharacteristic::new(None, Some(OvercurrentKind::Time51), 500.0, None, None)
                .unwrap_err();
        assert!(error.is_missing_only());
        assert_eq!(
            paths(&error),
            vec!["function.curve", "pickupTolerance", "timeTolerance"]
        );
        // A curve with `pointsLower` is time-delayed like any other: the
        // time tolerance is asked for (architecture 14.4), whether the
        // curve can be used or not.
        let unusable = with_lower(&[(0.5, 10.0)], &[(1.2, 5.0)]);
        let error =
            FastestCharacteristic::new(Some(&unusable), None, 500.0, None, None).unwrap_err();
        assert_eq!(
            paths(&error),
            vec![
                "function.curve.points[0].multiple",
                "pickupTolerance",
                "timeTolerance"
            ]
        );
        let usable = with_lower(&[(1.5, 10.0)], &[(1.2, 5.0)]);
        let one_term = TimeTolerance {
            minus_percent: Some(0.0),
            minus_seconds: None,
        };
        let error = FastestCharacteristic::new(
            Some(&usable),
            None,
            500.0,
            Some(&percent(5.0, 5.0)),
            Some(&one_term),
        )
        .unwrap_err();
        assert!(error.is_missing_only());
        assert_eq!(paths(&error), vec!["timeTolerance.minusSeconds"]);
        // A definite time that is not entered: not known to be 0 s.
        let no_delay = TimeCurve {
            family: F::DefiniteTime,
            ..TimeCurve::default()
        };
        let error = FastestCharacteristic::new(
            Some(&no_delay),
            Some(OvercurrentKind::Instantaneous50),
            500.0,
            Some(&percent(5.0, 5.0)),
            None,
        )
        .unwrap_err();
        assert_eq!(
            paths(&error),
            vec!["function.curve.definiteTimeS", "timeTolerance"]
        );
    }

    /// Case A, computed outside this code: IEEE extremely inverse, TD 2,
    /// pickup 1000 A, pickup -5 %, time -10 % and -0.05 s, I = 2180 A.
    /// I_low = 950 A; M = 2180/950 = 2.2947368;
    /// t = 2 x (28.2/(M^2 - 1) + 0.1217) = 13.46478237 s;
    /// t_low = 13.46478237 x 0.9 - 0.05 = 12.06830414 s.
    #[test]
    fn worked_case_inverse_curve_with_both_tolerances() {
        let fastest = fastest_of(
            &dial_curve(F::IeeeExtremelyInverse, 2.0),
            1000.0,
            &percent(5.0, 5.0),
            Some(&time_tolerance(10.0, 0.05)),
        );
        assert_eq!(fastest.lowest_pickup().current, 950.0);
        assert_eq!(fastest.pickup(), 1000.0);
        let reading = fastest.time_at(2180.0).unwrap();
        close(
            reading.operation.time_s().unwrap(),
            1.20683041362113301644E+1,
        );
        assert_eq!(reading.multiple_above_last_point(), None);
        match reading.detail {
            FastestDetail::TimeTolerance {
                multiple,
                nominal_time_s,
                custom,
                margin,
            } => {
                close(multiple, 2.29473684210526315789);
                close(nominal_time_s, 1.34647823735681446271E+1);
                assert_eq!(custom, None);
                assert_eq!(margin.minus_percent, 10.0);
                assert_eq!(margin.minus_seconds, 0.05);
            }
            other => panic!("unexpected detail {other:?}"),
        }
        // Faster than the nominal curve on the nominal pickup: 15.27378 s
        // at M = 2.18.
        let nominal = fastest
            .curve()
            .time_at(2.18)
            .unwrap()
            .operation
            .time_s()
            .unwrap();
        close(nominal, 1.52737805564438759194E+1);
        // Infinite at and below the lowest pickup, finite above it.
        for current in [0.0, 500.0, 949.999, 950.0] {
            let reading = fastest.time_at(current).unwrap();
            assert_eq!(reading.operation, Operation::DoesNotOperate);
            assert_eq!(reading.detail, FastestDetail::BelowLowestPickup);
        }
        assert!(fastest_time(&fastest, 950.000_01).is_finite());
        // Between the lowest pickup and the setting the fastest
        // characteristic operates, the nominal one does not.
        assert!(fastest_time(&fastest, 980.0) > 0.0);
        assert_eq!(
            fastest.curve().time_at(0.98).unwrap().operation,
            Operation::DoesNotOperate
        );
        // I_op(7 s) = I_low x M((7 + 0.05)/0.9 s) = 2758.42038422 A.
        let current = fastest.current_for_time(7.0).unwrap().current().unwrap();
        assert!(((current - 2.75842038422360002122E+3) / current).abs() < 1e-11);
        // The boundary separates slower from not slower.
        assert!(fastest_time(&fastest, current * (1.0 - 1e-9)) > 7.0);
        assert!(fastest_time(&fastest, current * (1.0 + 1e-9)) <= 7.0);
    }

    /// Case B: IEC extremely inverse, TMS 0.05, pickup 400 A, pickup -3 %,
    /// time -5 % and -0.03 s, I = 12 000 A. I_low = 388 A; M = 30.92784;
    /// t = 0.05 x 80/(M^2 - 1) = 0.004186 s; 0.004186 x 0.95 - 0.03 < 0:
    /// the fastest time is 0 s.
    #[test]
    fn worked_case_limited_at_zero() {
        let fastest = fastest_of(
            &dial_curve(F::IecExtremelyInverse, 0.05),
            400.0,
            &percent(3.0, 3.0),
            Some(&time_tolerance(5.0, 0.03)),
        );
        close(fastest.lowest_pickup().current, 388.0);
        let reading = fastest.time_at(12_000.0).unwrap();
        assert_eq!(reading.operation, Operation::Operates { time_s: 0.0 });
        match reading.detail {
            FastestDetail::TimeTolerance { nominal_time_s, .. } => {
                close(nominal_time_s, 4.18615416939776261650E-3);
            }
            other => panic!("unexpected detail {other:?}"),
        }
        // For a very short time: where t x 0.95 - 0.03 reaches zero,
        // t = 0.03/0.95 s, M = sqrt(1 + 4/(0.03/0.95)) = 11.2990..., times
        // 388 A.
        let expected = 388.0 * (1.0 + 4.0 / (0.03 / 0.95_f64)).sqrt();
        let current = fastest.current_for_time(1e-12).unwrap().current().unwrap();
        assert!(((current - expected) / expected).abs() < 1e-9);
    }

    /// Case C: band 1.05 / 1.20 on 800 A, IEC long-time inverse TMS 1,
    /// zero time tolerance. I_low = 840 A lies above the setting, so the
    /// curve is read in multiples of the setting (architecture 14.2): at
    /// 1000 A M = 1.25 and t_low = 120/(M - 1) = 480 s. Read at I / I_low
    /// (M = 1.190476) the time would be 630 s: the curve moved to higher
    /// currents, every time longer.
    #[test]
    fn worked_case_band_and_zero_time_tolerance() {
        let fastest = fastest_of(
            &dial_curve(F::IecLongTimeInverse, 1.0),
            800.0,
            &band(1.05, 1.20),
            Some(&time_tolerance(0.0, 0.0)),
        );
        close(fastest.lowest_pickup().current, 840.0);
        assert_eq!(fastest.curve_base(), 800.0);
        close(fastest_time(&fastest, 1000.0), 480.0);
        assert!(matches!(
            fastest.time_at(1000.0).unwrap().detail,
            FastestDetail::TimeTolerance { multiple, .. } if multiple == 1.25
        ));
        // The setting itself is below the lowest pickup of this band, and
        // so is every current up to 840 A.
        for current in [800.0, 839.0, 840.0] {
            assert_eq!(
                fastest.time_at(current).unwrap().operation,
                Operation::DoesNotOperate
            );
        }
        // I_op: 480 s is passed at 1.25 x 800 A = 1000 A; 2000 s at
        // M = 1 + 120/2000 = 1.06, 848 A; 3000 s at M = 1.04, 832 A, a
        // current the element cannot pick up at, so that the bound is the
        // lowest pickup.
        close(
            fastest.current_for_time(480.0).unwrap().current().unwrap(),
            1000.0,
        );
        close(
            fastest.current_for_time(2000.0).unwrap().current().unwrap(),
            848.0,
        );
        assert_eq!(
            fastest.current_for_time(3000.0).unwrap(),
            FastestBoundary::At { current: 840.0 }
        );
        assert_eq!(FastestBoundary::NeverWithin.current(), None);
    }

    /// A trip unit: `i2t` 5 s at 6 times the setting of 1000 A, band
    /// 1.05 / 1.20, zero time tolerance (architecture 14.2; a calculation
    /// of my own, scripts/numbers_lower_points.py of the stage
    /// decide-curves). At 6000 A the time is 5 s, the time the curve
    /// states at 6 times the setting; read at I / I_low it would be
    /// 5 x 1.05^2 = 5.5125 s. I_op(2 s) = 1000 A x 6 x sqrt(5/2) =
    /// 9486.83 A, not 9961.17 A.
    #[test]
    fn a_band_above_the_setting_is_read_in_multiples_of_the_setting() {
        let fastest = fastest_of(
            &i2t(5.0, 6.0),
            1000.0,
            &band(1.05, 1.20),
            Some(&NO_TOLERANCE),
        );
        close(fastest.lowest_pickup().current, 1050.0);
        close(fastest_time(&fastest, 6000.0), 5.0);
        close(
            fastest.current_for_time(2.0).unwrap().current().unwrap(),
            9486.832980505137995996680633298155601160,
        );
        // A band below the setting moves the curve down with the pickup,
        // as a tolerance in percent does: 0.9 x 1000 A = 900 A, and 5 s at
        // 6 x 900 A = 5400 A.
        let fastest = fastest_of(
            &i2t(5.0, 6.0),
            1000.0,
            &band(0.9, 1.20),
            Some(&NO_TOLERANCE),
        );
        assert_eq!(fastest.curve_base(), fastest.lowest_pickup().current);
        close(fastest_time(&fastest, 5400.0), 5.0);
        // A band at the setting: the two readings are one.
        let fastest = fastest_of(
            &i2t(5.0, 6.0),
            1000.0,
            &band(1.0, 1.20),
            Some(&NO_TOLERANCE),
        );
        close(fastest_time(&fastest, 6000.0), 5.0);
    }

    /// Owner's answer of 2026-12-28 (architecture 14.2): what the curve
    /// of a trip unit is drawn against depends on the manufacturer, so it
    /// is an input. The same curve and band as above, drawn against the
    /// current at which the unit picks up: 5 s at 6 x 1050 A = 6300 A, and
    /// at 6000 A 5 x (6300 / 6000)^2 = 5.5125 s; I_op(2 s) = 1050 A x 6 x
    /// sqrt(5 / 2) = 9961.17 A. Not entered, it is a missing input at its
    /// own path and no characteristic is built; neither reading is taken.
    #[test]
    fn a_band_above_the_setting_asks_what_the_curve_is_drawn_against() {
        let pickup_current = band_read(1.05, 1.20, Some(CurveMultiplesOf::PickupCurrent));
        let fastest = fastest_of(&i2t(5.0, 6.0), 1000.0, &pickup_current, Some(&NO_TOLERANCE));
        assert_eq!(fastest.multiples_of(), Some(CurveMultiplesOf::PickupCurrent));
        close(fastest.lowest_pickup().current, 1050.0);
        close(fastest_time(&fastest, 6300.0), 5.0);
        close(fastest_time(&fastest, 6000.0), 5.5125);
        close(
            fastest.current_for_time(2.0).unwrap().current().unwrap(),
            9961.174629530394895796514664963063381218,
        );
        // The reading on the setting is never the slower one: at every
        // current its time is the shorter.
        let setting = fastest_of(
            &i2t(5.0, 6.0),
            1000.0,
            &band(1.05, 1.20),
            Some(&NO_TOLERANCE),
        );
        for current in [1100.0, 2000.0, 6000.0, 20_000.0] {
            assert!(fastest_time(&setting, current) < fastest_time(&fastest, current));
        }

        // Not entered: a missing input, and nothing else.
        let not_entered = band_read(1.05, 1.20, None);
        let error = FastestCharacteristic::new(
            Some(&i2t(5.0, 6.0)),
            None,
            1000.0,
            Some(&not_entered),
            Some(&NO_TOLERANCE),
        )
        .unwrap_err();
        assert!(error.is_missing_only());
        assert_eq!(
            error.issues(),
            [CurveIssue::new(
                CurveInput::CurveMultiplesOf,
                Defect::Missing
            )]
        );
        assert_eq!(
            error.issues()[0].path().as_deref(),
            Some("pickupTolerance.curveMultiplesOf")
        );

        // Where the band does not lie above the setting the entry is not
        // asked for and not read: with it and without it the
        // characteristic is the same.
        for no_trip in [1.0, 0.9] {
            let without = band_read(no_trip, 1.20, None);
            let with = band_read(no_trip, 1.20, Some(CurveMultiplesOf::PickupCurrent));
            let one = fastest_of(&i2t(5.0, 6.0), 1000.0, &without, Some(&NO_TOLERANCE));
            let other = fastest_of(&i2t(5.0, 6.0), 1000.0, &with, Some(&NO_TOLERANCE));
            assert_eq!(one.multiples_of(), None);
            assert_eq!(other.multiples_of(), None);
            assert_eq!(one.curve_base(), other.curve_base());
            close(fastest_time(&one, 5000.0), fastest_time(&other, 5000.0));
        }

        // A time that does not depend on the current needs no entry: a
        // definite time, and an instantaneous element without a curve.
        let definite = TimeCurve {
            family: F::DefiniteTime,
            definite_time_s: Some(0.3),
            ..i2t(5.0, 6.0)
        };
        let fastest = fastest_of(&definite, 1000.0, &not_entered, Some(&NO_TOLERANCE));
        assert_eq!(fastest.multiples_of(), None);
        close(fastest_time(&fastest, 1100.0), 0.3);
        assert!(FastestCharacteristic::new(
            None,
            Some(OvercurrentKind::TripUnitInstantaneous),
            1000.0,
            Some(&not_entered),
            None,
        )
        .is_ok());
    }

    /// A lower list that covers other multiples than the nominal list is
    /// the fastest characteristic over its own multiples. Points
    /// (1.1, 40 s), (1.5, 3.5 s), (2, 3 s), (10, 0.9 s) on a pickup of
    /// 1000 A at -10 %, beside the points (1.05, 60 s), (1.5, 4 s). A
    /// lower list that is slower than the points is refused (architecture
    /// 19.3, item 4), and the element has no fastest characteristic.
    #[test]
    fn points_lower_cover_their_own_multiples_and_are_never_slower() {
        let curve = with_lower(
            &[(1.05, 60.0), (1.5, 4.0)],
            &[(1.1, 40.0), (1.5, 3.5), (2.0, 3.0), (10.0, 0.9)],
        );
        let fastest = fastest_of(&curve, 1000.0, &percent(10.0, 10.0), Some(&NO_TOLERANCE));
        assert_eq!(fastest_time(&fastest, 1000.0), 40.0);
        // Above the last nominal point (1.5) the lower list still reads.
        assert_eq!(fastest_time(&fastest, 2000.0), 3.0);
        assert_eq!(fastest_time(&fastest, 10_000.0), 0.9);
        assert_eq!(
            fastest.time_at(2000.0).unwrap().multiple_above_last_point(),
            None
        );
        // A lower list slower than the nominal one: 120 s against 100 s
        // at 1.5 times pickup.
        let curve = with_lower(
            &[(1.5, 100.0), (3.0, 20.0), (10.0, 2.0)],
            &[(1.5, 120.0), (3.0, 24.0)],
        );
        let error = FastestCharacteristic::new(
            Some(&curve),
            None,
            1000.0,
            Some(&percent(10.0, 10.0)),
            Some(&NO_TOLERANCE),
        )
        .unwrap_err();
        assert!(!error.is_missing_only());
        assert_eq!(
            error.issues(),
            [CurveIssue::new(
                CurveInput::PointsLower,
                Defect::SlowerThanPoints { multiple: 1.5 }
            )]
        );
        assert_eq!(paths(&error), vec!["function.curve.pointsLower"]);
    }

    /// Case D: custom curve with pointsLower (1.2, 50 s), (2, 8 s),
    /// (10, 0.5 s), pickup 1000 A, pickup -10 % (I_low = 900 A). The
    /// fastest time is read at I / I_pickup: 50 s from just above 900 A up
    /// to 1200 A; 8 s at 2000 A; 8 x 2^(ln(0.0625)/ln(5)) = 2.42383882 s at
    /// 4000 A; 0.5 s at 10 000 A; 0 s above.
    #[test]
    fn worked_case_points_lower() {
        let curve = with_lower(
            &[(1.2, 70.0), (2.0, 11.0), (10.0, 0.7)],
            &[(1.2, 50.0), (2.0, 8.0), (10.0, 0.5)],
        );
        // Both terms of the time tolerance entered as 0: the list states
        // the fastest times of the relay.
        let fastest = fastest_of(&curve, 1000.0, &percent(10.0, 10.0), Some(&NO_TOLERANCE));
        assert!(matches!(fastest.basis(), FastestBasis::LowerPoints { .. }));
        close(fastest.lowest_pickup().current, 900.0);
        assert_eq!(
            fastest.time_at(900.0).unwrap().operation,
            Operation::DoesNotOperate
        );
        for current in [900.001, 950.0, 1000.0, 1100.0, 1199.0] {
            let reading = fastest.time_at(current).unwrap();
            assert_eq!(reading.operation, Operation::Operates { time_s: 50.0 });
            assert_eq!(reading.multiple_above_last_point(), None);
        }
        assert_eq!(fastest_time(&fastest, 1200.0), 50.0);
        assert_eq!(fastest_time(&fastest, 2000.0), 8.0);
        close(fastest_time(&fastest, 4000.0), 2.42383882299478895090);
        assert_eq!(fastest_time(&fastest, 10_000.0), 0.5);
        let above = fastest.time_at(10_001.0).unwrap();
        assert_eq!(above.operation, Operation::Operates { time_s: 0.0 });
        // The multiple the points would have to reach: 10 001 A / 1000 A.
        close(above.multiple_above_last_point().unwrap(), 10.001);
        // I_op: at or above 50 s the lowest pickup; 8 s at 2000 A; below
        // 0.5 s the last point.
        assert_eq!(
            fastest.current_for_time(50.0).unwrap(),
            FastestBoundary::At { current: 900.0 }
        );
        close(
            fastest.current_for_time(8.0).unwrap().current().unwrap(),
            2000.0,
        );
        assert_eq!(
            fastest.current_for_time(0.1).unwrap(),
            FastestBoundary::At { current: 10_000.0 }
        );
    }

    /// Architecture 14.2: the time tolerance is applied to the time read
    /// from `pointsLower` as to every other time; it is required beside
    /// the list and never dropped. Lower points (2, 8 s), (4, 2 s), the
    /// line t = 32 / M^2, pickup 1000 A at -10 %, time tolerance 5 % and
    /// 0.05 s (calculations of my own, scripts/numbers_lower_points.py of
    /// the stage decide-curves): at 3000 A the list gives 32/9 =
    /// 3.5556 s and t_low = 3.5556 x 0.95 - 0.05 = 3.32778 s; 2 s is
    /// passed at M = sqrt(30.4 / 2.05) = 3.850879, 3850.88 A, not at the
    /// 4000 A of the list alone.
    #[test]
    fn the_time_tolerance_is_applied_to_points_lower() {
        let curve = with_lower(&[(2.0, 10.0), (4.0, 2.5)], &[(2.0, 8.0), (4.0, 2.0)]);
        let entered = time_tolerance(5.0, 0.05);
        let fastest = fastest_of(&curve, 1000.0, &percent(10.0, 10.0), Some(&entered));
        let margin = TimeMargin {
            minus_percent: 5.0,
            minus_seconds: 0.05,
        };
        assert!(matches!(
            fastest.basis(),
            FastestBasis::LowerPoints { margin: applied, .. } if *applied == margin
        ));
        close(
            fastest_time(&fastest, 3000.0),
            3.327777777777777777777777777777777777778,
        );
        match fastest.time_at(3000.0).unwrap().detail {
            FastestDetail::LowerPoints {
                multiple,
                points_time_s,
                margin: applied,
                ..
            } => {
                assert_eq!(multiple, 3.0);
                close(points_time_s, 32.0 / 9.0);
                assert_eq!(applied, margin);
            }
            other => panic!("read from pointsLower expected, found {other:?}"),
        }
        // Below the first point its time is held: 8 x 0.95 - 0.05 s.
        close(fastest_time(&fastest, 1500.0), 7.55);
        close(
            fastest.current_for_time(2.0).unwrap().current().unwrap(),
            3850.878898729863567983797948955494421505,
        );
        // With both terms entered as 0 the list is read as it stands.
        let plain = fastest_of(&curve, 1000.0, &percent(10.0, 10.0), Some(&NO_TOLERANCE));
        close(fastest_time(&plain, 3000.0), 32.0 / 9.0);
        close(
            plain.current_for_time(2.0).unwrap().current().unwrap(),
            4000.0,
        );
        // Not entered, the tolerance is a missing input beside the list
        // as beside any time curve.
        let error = FastestCharacteristic::new(
            Some(&curve),
            None,
            1000.0,
            Some(&percent(10.0, 10.0)),
            None,
        )
        .unwrap_err();
        assert!(error.is_missing_only());
        assert_eq!(paths(&error), vec!["timeTolerance"]);
    }

    /// With pointsLower that pass a time below the lowest pickup of a band
    /// above the setting, the boundary is the lowest pickup.
    #[test]
    fn points_lower_boundary_is_never_below_the_lowest_pickup() {
        let curve = with_lower(
            &[(1.02, 900.0), (1.5, 100.0), (8.0, 2.0)],
            &[(1.02, 600.0), (1.5, 60.0), (8.0, 1.0)],
        );
        let fastest = fastest_of(&curve, 1000.0, &band(1.2, 1.3), Some(&NO_TOLERANCE));
        close(fastest.lowest_pickup().current, 1200.0);
        // 400 s is passed between 1.02 and 1.5 times 1000 A, below 1200 A.
        assert_eq!(
            fastest.current_for_time(400.0).unwrap(),
            FastestBoundary::At { current: 1200.0 }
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
        let fastest = fastest_of(
            &custom(&[(2.0, 10.0), (4.0, 2.5), (10.0, 1.0)]),
            100.0,
            &percent(5.0, 5.0),
            Some(&time_tolerance(5.0, 0.02)),
        );
        assert!(matches!(
            fastest.basis(),
            FastestBasis::TimeTolerance { .. }
        ));
        close(fastest_time(&fastest, 285.0), 4.20222222222222222222);
        // Held time of the first point between I_low and the first point:
        // 10 x 0.95 - 0.02 = 9.48 s.
        let held = fastest.time_at(120.0).unwrap();
        close(held.operation.time_s().unwrap(), 9.48);
        assert_eq!(held.multiple_above_last_point(), None);
        // Above the last point (10 x 95 A): 0 s, and the multiple that
        // was needed, 951 A / 95 A.
        let above = fastest.time_at(951.0).unwrap();
        assert_eq!(above.operation, Operation::Operates { time_s: 0.0 });
        close(above.multiple_above_last_point().unwrap(), 951.0 / 95.0);
        // I_op(4.20222 s) is 285 A; I_op(9.48 s) is the lowest pickup;
        // I_op below the fastest time of the last point (0.93 s) is the
        // last point at 950 A.
        let current = fastest
            .current_for_time(4.20222222222222222222)
            .unwrap()
            .current()
            .unwrap();
        assert!((current - 285.0).abs() < 1e-8);
        assert_eq!(
            fastest.current_for_time(9.48).unwrap().current(),
            Some(95.0)
        );
        assert_eq!(
            fastest.current_for_time(0.5).unwrap(),
            FastestBoundary::At { current: 950.0 }
        );
    }

    /// Fixtures `v01-custom-curve-above-last-point` and
    /// `v01-custom-curve-below-first-point`.
    #[test]
    fn custom_curve_outside_its_points_fixture_values() {
        // Points (1.05, 60 s), (1.5, 4 s), pickup 1200 A, -5 %: I_low =
        // 1140 A. The time of the last point is not held: above
        // 1.5 x 1140 A = 1710 A the element operates without delay, so
        // I_op(2 s) = 1710 A (fixture notes).
        let fastest = fastest_of(
            &custom(&[(1.05, 60.0), (1.5, 4.0)]),
            1200.0,
            &percent(5.0, 5.0),
            Some(&time_tolerance(0.0, 0.0)),
        );
        close(fastest.lowest_pickup().current, 1140.0);
        close(
            fastest.current_for_time(2.0).unwrap().current().unwrap(),
            1710.0,
        );
        // Points (2, 100 s), (10, 1 s), pickup 900 A, -5 %: I_low = 855 A.
        // The time of the first point is held from 855 A on, so the
        // element can operate within 900 s at any current above 855 A:
        // I_op(900 s) = 855 A.
        let fastest = fastest_of(
            &custom(&[(2.0, 100.0), (10.0, 1.0)]),
            900.0,
            &percent(5.0, 5.0),
            Some(&time_tolerance(0.0, 0.0)),
        );
        assert_eq!(
            fastest.current_for_time(900.0).unwrap(),
            FastestBoundary::At { current: 855.0 }
        );
        assert!(fastest.curve().starts_above_pickup());
    }

    /// Fixture `v16-option-5b-on-the-gsu`: IEEE very inverse, time dial 3,
    /// pickup 4000 A, tolerances entered as 0. The element cannot operate
    /// within tau below `4000 x sqrt(1 + 19.61 / (tau / 3 - 0.491))`:
    /// 11 242 A at 10 s and 4128.9 A at 900 s (fixture notes; the digits
    /// below from that formula, Python).
    #[test]
    fn operating_bound_of_the_option_5b_fixture() {
        let fastest = fastest_of(
            &dial_curve(F::IeeeVeryInverse, 3.0),
            4000.0,
            &percent(0.0, 0.0),
            Some(&time_tolerance(0.0, 0.0)),
        );
        let at = |time_s: f64| fastest.current_for_time(time_s).unwrap().current().unwrap();
        assert!((at(10.0) - 11_242.249_718_201_358).abs() < 1e-6);
        assert!((at(900.0) - 4_128.871_662_804_534).abs() < 1e-6);
    }

    /// CURVES-02. Ties of typed decimal values are decided by the rule of
    /// architecture 10.2, never by the last binary place. The exact
    /// results are those of the formulas of 14.2 and 14.4 on the numbers
    /// as typed.
    #[test]
    fn a_fastest_time_equal_to_the_test_time_is_not_greater() {
        // Definite time 0.4 s, time tolerance 0 % and 0.1 s, pickup 1400 A
        // at 5 %: t_low = 0.3 s exactly (0.30000000000000004 in binary).
        // At tau = 0.3 s `t_low > tau` is false: I_op = I_low = 1330 A.
        let tied = |delay_s: f64, percent_s: (f64, f64), time_s: f64| {
            fastest_of(
                &definite(delay_s),
                1400.0,
                &percent(5.0, 5.0),
                Some(&time_tolerance(percent_s.0, percent_s.1)),
            )
            .current_for_time(time_s)
            .unwrap()
        };
        assert_ne!(0.4 - 0.1, 0.3);
        assert_eq!(
            tied(0.4, (0.0, 0.1), 0.3),
            FastestBoundary::At { current: 1330.0 }
        );
        // 0.33 s - 0.03 s at 0.3 s, and 5.5 s x 0.92 - 0.06 s at 5 s.
        assert_eq!(
            tied(0.33, (0.0, 0.03), 0.3),
            FastestBoundary::At { current: 1330.0 }
        );
        assert_eq!(
            tied(5.5, (8.0, 0.06), 5.0),
            FastestBoundary::At { current: 1330.0 }
        );
        // A fastest time that is longer by a real amount is greater.
        assert_eq!(tied(0.4, (0.0, 0.1), 0.299), FastestBoundary::NeverWithin);
        // A point of a custom curve whose fastest time equals the test
        // time: 10 s x 0.9 - 0.2 s = 8.8 s at the point (3, 10 s). The
        // boundary is at that point, 3 x 950 A, and not at the next one.
        let fastest = fastest_of(
            &custom(&[(1.5, 100.0), (3.0, 10.0), (8.0, 1.0)]),
            1000.0,
            &percent(5.0, 5.0),
            Some(&time_tolerance(10.0, 0.2)),
        );
        let current = fastest.current_for_time(8.8).unwrap().current().unwrap();
        assert!(current <= 2850.0 && current > 2850.0 * (1.0 - 1e-11));
    }

    /// CURVES-02, the current: pickup 960 A at 3 % gives I_low = 931.2 A
    /// exactly and 931.1999999999999 in binary. A current of 931.2 A is
    /// equal to the lowest pickup and does not operate.
    #[test]
    fn a_current_equal_to_the_lowest_pickup_does_not_operate() {
        let fastest = fastest_of(
            &dial_curve(F::IecVeryInverse, 1.0),
            960.0,
            &percent(3.0, 3.0),
            Some(&time_tolerance(0.0, 0.0)),
        );
        assert!(fastest.lowest_pickup().current < 931.2);
        assert_eq!(
            fastest.time_at(931.2).unwrap().operation,
            Operation::DoesNotOperate
        );
        // One part in 10^9 above it the element operates.
        assert!(fastest_time(&fastest, 931.2 * (1.0 + 1e-9)) > 0.0);
    }

    /// CURVES-01. Points (2, 1 s), (10, 0.01 s), pickup 100 A, pickup
    /// tolerance 0 %, time tolerance 0 % and 0.05 s. The fastest time is
    /// 0 s from 569.797404340143715 A on (where the nominal curve passes
    /// 0.05 s; Python decimal, 40 digits), so the bound for every very
    /// short time is that current, not the last point at 1000 A. A time
    /// of 0 is no test time of architecture 14.4 and is refused.
    #[test]
    fn a_time_of_zero_is_refused_and_a_short_time_is_bounded_inside_the_segment() {
        let fastest = fastest_of(
            &custom(&[(2.0, 1.0), (10.0, 0.01)]),
            100.0,
            &percent(0.0, 0.0),
            Some(&time_tolerance(0.0, 0.05)),
        );
        let error = fastest.current_for_time(0.0).unwrap_err();
        assert_eq!(error.issues().len(), 1);
        assert_eq!(error.issues()[0].input, CurveInput::Time);
        assert!(matches!(
            error.issues()[0].defect,
            Defect::OutOfRange { value, .. } if value == 0.0
        ));
        for time_s in [5e-324, 1e-12] {
            let current = fastest.current_for_time(time_s).unwrap().current().unwrap();
            assert!(((current - 569.797404340143715) / current).abs() < 1e-9);
        }
        assert_eq!(fastest_time(&fastest, 570.0), 0.0);
    }

    #[test]
    fn definite_time_and_instantaneous_elements() {
        // 0.5 s definite time, -5 % and -0.02 s: 0.455 s above I_low
        // (calculation-basis 4.6).
        let curve = definite(0.5);
        let fastest = fastest_of(
            &curve,
            2000.0,
            &percent(5.0, 5.0),
            Some(&time_tolerance(5.0, 0.02)),
        );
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
        let error = FastestCharacteristic::new(
            Some(&curve),
            Some(OvercurrentKind::Instantaneous50),
            2000.0,
            Some(&percent(5.0, 5.0)),
            None,
        )
        .unwrap_err();
        assert!(error.is_missing_only());
        assert_eq!(paths(&error), vec!["timeTolerance"]);
        // So does a definite time of 0.001 s: only an entered 0 is
        // instantaneous (architecture 14.1).
        let error = FastestCharacteristic::new(
            Some(&definite(0.001)),
            Some(OvercurrentKind::Instantaneous50),
            2000.0,
            Some(&percent(5.0, 5.0)),
            None,
        )
        .unwrap_err();
        assert_eq!(paths(&error), vec!["timeTolerance"]);
        // An i2t curve with a time of 0 s is no instantaneous element: the
        // time is refused at its field (architecture 14.1 and 19.3, item
        // 4), and the time tolerance is asked for all the same.
        let error = FastestCharacteristic::new(
            Some(&i2t(0.0, 6.0)),
            None,
            2000.0,
            Some(&percent(5.0, 5.0)),
            None,
        )
        .unwrap_err();
        assert!(!error.is_missing_only());
        assert_eq!(
            paths(&error),
            vec!["function.curve.definiteTimeS", "timeTolerance"]
        );
        // An instantaneous element does not: no curve on an instantaneous
        // kind, or a definite time entered as 0.
        for (curve, kind) in [
            (None, Some(OvercurrentKind::Instantaneous50)),
            (None, Some(OvercurrentKind::TripUnitInstantaneous)),
            (Some(definite(0.0)), Some(OvercurrentKind::Instantaneous50)),
            (Some(definite(0.0)), None),
        ] {
            let fastest = FastestCharacteristic::new(
                curve.as_ref(),
                kind,
                2000.0,
                Some(&percent(5.0, 5.0)),
                None,
            )
            .unwrap();
            assert_eq!(fastest.basis(), &FastestBasis::Instantaneous);
            assert_eq!(fastest_time(&fastest, 1900.5), 0.0);
            assert_eq!(
                fastest.time_at(1900.0).unwrap().operation,
                Operation::DoesNotOperate
            );
            assert_eq!(
                fastest.current_for_time(1e-9).unwrap().current(),
                Some(1900.0)
            );
        }
    }

    /// CURVES-06. A negative zero in the project gives the same result as
    /// a zero, bit for bit.
    #[test]
    fn negative_zero_is_read_as_zero() {
        let positive = |value: f64| value.to_bits() == 0.0_f64.to_bits();
        let margin = time_margin(Some(&time_tolerance(-0.0, -0.0))).unwrap();
        assert!(positive(margin.minus_percent) && positive(margin.minus_seconds));
        let bound = lowest_pickup(100.0, Some(&percent(-0.0, 0.0))).unwrap();
        assert_eq!(bound.rule, PickupBoundRule::Percent { percent: 0.0 });
        assert!(matches!(
            bound.rule,
            PickupBoundRule::Percent { percent } if positive(percent)
        ));
        let fastest = fastest_of(&definite(-0.0), 100.0, &percent(-0.0, 0.0), None);
        assert_eq!(fastest.basis(), &FastestBasis::Instantaneous);
        assert!(positive(fastest_time(&fastest, 200.0)));
        assert!(positive(fastest.time_at(-0.0).unwrap().current));
    }

    #[test]
    fn fastest_time_never_rises_with_the_current() {
        let tolerances = (percent(7.0, 7.0), time_tolerance(8.0, 0.04));
        let curves = [
            dial_curve(F::IeeeModeratelyInverse, 4.0),
            dial_curve(F::GeIacVeryInverse, 6.0),
            dial_curve(F::IecExtremelyInverse, 0.1),
            definite(0.3),
            custom(&[(1.3, 400.0), (2.0, 60.0), (6.0, 3.0), (15.0, 0.4)]),
            with_lower(
                &[(1.3, 400.0), (2.0, 60.0), (6.0, 3.0), (15.0, 0.4)],
                &[(1.3, 300.0), (2.0, 45.0), (6.0, 2.0), (15.0, 0.25)],
            ),
        ];
        for curve in &curves {
            let fastest = fastest_of(curve, 600.0, &tolerances.0, Some(&tolerances.1));
            let lowest = fastest.lowest_pickup().current;
            let mut previous = f64::INFINITY;
            for step in 1..=4000 {
                let current = lowest * math::exp(math::ln(30.0) * (f64::from(step) / 4000.0));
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
            let fastest = fastest_of(curve, 750.0, &pickup_tolerance, Some(&time_tol));
            let lowest = fastest.lowest_pickup().current;
            for step in 0..=120 {
                let time_s = 0.05 * math::exp(math::ln(10.0) * (f64::from(step) / 30.0));
                match fastest.current_for_time(time_s).unwrap() {
                    FastestBoundary::NeverWithin => {
                        assert!(fastest_time(&fastest, 1e9) > time_s);
                    }
                    FastestBoundary::At { current } => {
                        assert!(current >= lowest);
                        // "Greater" is that of architecture 10.2: where
                        // a curve is nearly flat (SEL U1 close to the
                        // time it approaches) the time just above the
                        // bound equals `time_s` by that rule.
                        let above = fastest_time(&fastest, current * (1.0 + 1e-9));
                        assert!(!is_above(above, time_s), "{:?}", curve.family);
                        if current > lowest {
                            let below = fastest_time(&fastest, current * (1.0 - 1e-9));
                            assert!(is_above(below, time_s), "{:?}", curve.family);
                        }
                    }
                }
            }
        }
    }

    /// CURVES-07. A pickup so small that the tolerance cannot change it
    /// (5e-324 at -5 % stays 5e-324, which would be a lowest pickup equal
    /// to the setting) is refused; so is a bound that is not finite.
    #[test]
    fn a_pickup_bound_that_is_not_representable_is_refused() {
        for (pickup, tolerance) in [
            (5e-324, percent(5.0, 5.0)),
            (1e-310, percent(5.0, 5.0)),
            (f64::MAX, percent(5.0, 5.0)),
            (f64::MAX, band(0.9, 1.2)),
        ] {
            for bound in [lowest_pickup, highest_pickup] {
                match bound(pickup, Some(&tolerance)) {
                    Ok(bound) => assert!(bound.current.is_normal(), "{bound:?}"),
                    Err(error) => assert_eq!(
                        error.issues(),
                        [CurveIssue::new(
                            CurveInput::Pickup,
                            Defect::NotRepresentable
                        )]
                    ),
                }
            }
        }
        assert!(lowest_pickup(5e-324, Some(&percent(5.0, 5.0))).is_err());
        assert!(highest_pickup(f64::MAX, Some(&percent(5.0, 5.0))).is_err());
        assert!(lowest_pickup(f64::MAX, Some(&percent(5.0, 5.0))).is_ok());
    }

    #[test]
    fn invalid_arguments_are_typed_errors() {
        let fastest = fastest_of(
            &dial_curve(F::IecVeryInverse, 0.2),
            100.0,
            &percent(5.0, 5.0),
            Some(&time_tolerance(5.0, 0.0)),
        );
        for bad in [-1.0, f64::NAN, f64::INFINITY] {
            assert!(fastest
                .time_at(bad)
                .unwrap_err()
                .issues()
                .iter()
                .any(|issue| issue.input == CurveInput::Current));
            assert!(fastest
                .current_for_time(bad)
                .unwrap_err()
                .issues()
                .iter()
                .any(|issue| issue.input == CurveInput::Time));
        }
        // A boundary current that is not representable: the pickup is an
        // argument in primary amperes, formed from the setting and the CT
        // ratio, and has no range of its own. 0.001 s is passed at
        // M = sqrt(1 + 80 / 0.001) = 283, and 283 x 1e307 A overflows.
        let far = fastest_of(
            &dial_curve(F::IecExtremelyInverse, 1.0),
            1e307,
            &percent(0.0, 0.0),
            Some(&time_tolerance(0.0, 0.0)),
        );
        assert_eq!(
            far.current_for_time(1e-3).unwrap_err().issues(),
            [CurveIssue::new(
                CurveInput::Pickup,
                Defect::NotRepresentable
            )]
        );
    }

    /// CURVES-C03. A segment that is almost vertical: points
    /// (1.1, 100 s), (1.100000001, 1 s), (5, 0.5 s) on a pickup of 100 A
    /// without tolerance, read at 110.00000005 A, the middle of the
    /// segment. One unit in the last place of that current moves the
    /// time by 6.5 parts in 10^7: in exact arithmetic on the neighbouring
    /// numbers (50 digits) it is 10.000008788729414 s one unit below and
    /// 9.999995700043762 s one unit above. Double precision cannot place
    /// the time closer than that (architecture 9.4). The reading lies
    /// between those two times and does not rise with the current.
    #[test]
    fn a_nearly_vertical_segment_is_read_within_one_unit_of_the_current() {
        let fastest = fastest_of(
            &custom(&[(1.1, 100.0), (1.100_000_001, 1.0), (5.0, 0.5)]),
            100.0,
            &percent(0.0, 0.0),
            Some(&NO_TOLERANCE),
        );
        let current = 110.000_000_05_f64;
        let below = f64::from_bits(current.to_bits() - 1);
        let above = f64::from_bits(current.to_bits() + 1);
        let time_s = fastest_time(&fastest, current);
        assert!((9.999_995_700_043_762..=10.000_008_788_729_414).contains(&time_s));
        assert!(fastest_time(&fastest, below) >= time_s);
        assert!(fastest_time(&fastest, above) <= time_s);
        assert!(matches!(
            fastest.time_at(current).unwrap().detail,
            FastestDetail::TimeTolerance {
                custom: Some(CustomReading::Between { lower_index: 0, .. }),
                ..
            }
        ));
    }

    /// Architecture 19.3, item 9. The curves on which the search of
    /// `I_op` used to meet an operating time that the equation could not
    /// represent are refused by the ranges of their fields, each value by
    /// name: an `i2t` curve with 1.1 s at a reference multiple of
    /// 1.797e308 behind a band of 100 times the setting and a time
    /// tolerance of 1.797e308 s; a time dial of 1e300; an exponent of
    /// 1e-320. No element with such a curve has a fastest characteristic,
    /// so no bound rests on a time that is not known.
    #[test]
    fn the_curves_that_overflowed_are_refused_by_their_ranges() {
        let refused = |curve: &TimeCurve,
                       pickup_tolerance: &PickupTolerance,
                       time_tolerance: &TimeTolerance|
         -> Vec<String> {
            let error = FastestCharacteristic::new(
                Some(curve),
                None,
                1963.0,
                Some(pickup_tolerance),
                Some(time_tolerance),
            )
            .unwrap_err();
            assert!(error
                .issues()
                .iter()
                .all(|issue| matches!(issue.defect, Defect::OutOfRange { .. })));
            paths(&error)
        };
        assert_eq!(
            refused(
                &i2t(1.1, f64::MAX),
                &band(100.0, 64_530.0),
                &time_tolerance(0.2113, f64::MAX)
            ),
            vec![
                "function.curve.referenceMultiple",
                "pickupTolerance.noTripMultiple",
                "timeTolerance.minusSeconds"
            ]
        );
        assert_eq!(
            refused(
                &dial_curve(F::IecLongTimeInverse, 1e300),
                &percent(5.0, 5.0),
                &NO_TOLERANCE
            ),
            vec!["function.curve.timeDial"]
        );
        assert_eq!(
            refused(
                &parametric(1.0, 1.0, 0.0, 1e-320),
                &percent(5.0, 5.0),
                &NO_TOLERANCE
            ),
            vec!["function.curve.equation.p"]
        );
        // At the far corner of the ranges every bound is a number. `i2t`
        // with 1 000 000 s at 1000 times a pickup of 1000 A, no tolerance:
        // 1 s is passed at M = 1000 x sqrt(10^6 / 1) = 10^6, so
        // I_op(1 s) = 10^9 A, and the time at pickup, 10^12 s, is finite.
        let far = fastest_of(
            &i2t(1_000_000.0, 1000.0),
            1000.0,
            &percent(0.0, 0.0),
            Some(&NO_TOLERANCE),
        );
        close(far.current_for_time(1.0).unwrap().current().unwrap(), 1e9);
        close(fastest_time(&far, 1000.0 * (1.0 + 1e-9)), 1e12 / (1.0 + 2e-9));
        // The largest seconds term of the range leaves 0 s of every time.
        let all = fastest_of(
            &i2t(1_000_000.0, 1000.0),
            1000.0,
            &percent(0.0, 0.0),
            Some(&time_tolerance(0.0, 1_000_000.0)),
        );
        assert_eq!(fastest_time(&all, 1_000_000.0), 0.0);
        // t_low = 10^6 x (1000 / M)^2 - 10^6 s is above 1 s below
        // M = 1000 / sqrt(1.000001): I_op(1 s) = 999 999.5 A.
        close(
            all.current_for_time(1.0).unwrap().current().unwrap(),
            1e6 / 1.000_001_f64.sqrt(),
        );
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
    }
}
