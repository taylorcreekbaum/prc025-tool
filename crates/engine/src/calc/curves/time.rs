//! Operating time of every curve family: architecture 14.1.

use crate::model::{CurveFamily, OvercurrentKind, TimeCurve};

use super::custom::{CustomCurve, CustomReading};
use super::error::{
    check_argument, finite_result, CurveError, CurveInput, CurveIssue, Defect, Issues, ValueRange,
};
use super::math;

/// The equation of a curve family as written in the table of architecture
/// 14.1, with its constants. `M` is the multiple of pickup, `TD` the time
/// dial; times are in seconds.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum FamilyEquation {
    /// `definiteTime`: `t = definiteTimeS` for `M > 1`.
    DefiniteTime,
    /// `t = TD x (a / (M^p - 1) + b)`: the IEEE, IEC and SEL families.
    InversePower {
        /// Constant `a`, in seconds per unit of time dial.
        a: f64,
        /// Constant `b`, in seconds per unit of time dial.
        b: f64,
        /// Exponent `p`, without unit.
        p: f64,
    },
    /// `t = TD x (A + B/(M - C) + D/(M - C)^2 + E/(M - C)^3)`: the GE IAC
    /// and GE ANSI families.
    Rational {
        /// Constant `A`, in seconds per unit of time dial.
        a: f64,
        /// Constant `B`, in seconds per unit of time dial.
        b: f64,
        /// Constant `C`, in multiples of pickup.
        c: f64,
        /// Constant `D`, in seconds per unit of time dial.
        d: f64,
        /// Constant `E`, in seconds per unit of time dial.
        e: f64,
    },
    /// `i2t`: `t = definiteTimeS x (referenceMultiple / M)^2`.
    I2t,
    /// `parametric`: `t = TD x (a / (M^p - 1) + b)` with entered constants.
    Parametric,
    /// `custom`: points entered by the user.
    Custom,
}

/// The equation and constants of `family`, exactly as in the two tables of
/// architecture 14.1. The IEEE constants are those of IEEE C37.112 and the
/// IEC constants those of IEC 60255-151; the SEL and GE constants are
/// manufacturer data still to be verified against the instruction manuals
/// (architecture 23, point 36).
pub fn family_equation(family: CurveFamily) -> FamilyEquation {
    use CurveFamily as F;
    let power = |a: f64, b: f64, p: f64| FamilyEquation::InversePower { a, b, p };
    let rational =
        |a: f64, b: f64, c: f64, d: f64, e: f64| FamilyEquation::Rational { a, b, c, d, e };
    match family {
        F::DefiniteTime => FamilyEquation::DefiniteTime,
        F::IeeeModeratelyInverse => power(0.0515, 0.114, 0.02),
        F::IeeeVeryInverse => power(19.61, 0.491, 2.0),
        F::IeeeExtremelyInverse => power(28.2, 0.1217, 2.0),
        F::IecStandardInverse => power(0.14, 0.0, 0.02),
        F::IecVeryInverse => power(13.5, 0.0, 1.0),
        F::IecExtremelyInverse => power(80.0, 0.0, 2.0),
        F::IecLongTimeInverse => power(120.0, 0.0, 1.0),
        F::IecShortTimeInverse => power(0.05, 0.0, 0.04),
        F::SelU1 => power(0.0104, 0.0226, 0.02),
        F::SelU2 => power(5.95, 0.180, 2.0),
        F::SelU3 => power(3.88, 0.0963, 2.0),
        F::SelU4 => power(5.67, 0.0352, 2.0),
        F::SelU5 => power(0.00342, 0.00262, 0.02),
        F::GeIacInverse => rational(0.2078, 0.8630, 0.8000, -0.4180, 0.1947),
        F::GeIacVeryInverse => rational(0.0900, 0.7955, 0.1000, -1.2885, 7.9586),
        F::GeIacExtremelyInverse => rational(0.0040, 0.6379, 0.6200, 1.7872, 0.2461),
        F::GeIacShortInverse => rational(0.0428, 0.0609, 0.6200, -0.0010, 0.0221),
        F::GeAnsiModeratelyInverse => rational(0.1735, 0.6791, 0.8000, -0.0800, 0.1271),
        F::GeAnsiNormallyInverse => rational(0.0274, 2.2614, 0.3000, -4.1899, 9.1272),
        F::GeAnsiVeryInverse => rational(0.0615, 0.7989, 0.3400, -0.2840, 4.0505),
        F::GeAnsiExtremelyInverse => rational(0.0399, 0.2294, 0.5000, 3.0094, 0.7222),
        F::I2t => FamilyEquation::I2t,
        F::Parametric => FamilyEquation::Parametric,
        F::Custom => FamilyEquation::Custom,
    }
}

/// A time curve with every value it needs present and usable: the law by
/// which the operating time follows from the multiple of pickup
/// (architecture 14.1). Times in seconds, multiples of pickup without unit.
#[derive(Debug, Clone, PartialEq)]
pub enum CurveLaw {
    /// `t = delay_s` for `M > 1`; 0 is instantaneous.
    DefiniteTime {
        /// The delay `definiteTimeS`, in seconds, zero or greater.
        delay_s: f64,
    },
    /// `t = TD x (a / (M^p - 1) + b)`: the IEEE, IEC and SEL families
    /// with the constants of architecture 14.1, and the `parametric`
    /// family with the constants entered.
    InversePower {
        /// The time dial `TD` as entered, greater than 0, without unit.
        time_dial: f64,
        /// Constant `a`, greater than 0, in seconds per unit of time dial.
        a: f64,
        /// Constant `b`, zero or greater, in seconds per unit of time
        /// dial.
        b: f64,
        /// Exponent `p`, greater than 0, without unit.
        p: f64,
    },
    /// `t = TD x (A + B/(M - C) + D/(M - C)^2 + E/(M - C)^3)` with the
    /// constants of a GE IAC or GE ANSI family.
    Rational {
        /// The time dial `TD` as entered, greater than 0, without unit.
        time_dial: f64,
        /// Constant `A`, in seconds per unit of time dial.
        a: f64,
        /// Constant `B`, in seconds per unit of time dial.
        b: f64,
        /// Constant `C`, in multiples of pickup; below 1 in every family.
        c: f64,
        /// Constant `D`, in seconds per unit of time dial.
        d: f64,
        /// Constant `E`, in seconds per unit of time dial.
        e: f64,
    },
    /// `t = reference_time_s x (reference_multiple / M)^2`.
    I2t {
        /// `definiteTimeS`: the time at the reference multiple, in
        /// seconds, zero or greater.
        reference_time_s: f64,
        /// `referenceMultiple`: the multiple of pickup at which the time
        /// is `reference_time_s`, greater than 0.
        reference_multiple: f64,
    },
    /// Points entered by the user (family `custom`).
    Points {
        /// The nominal curve, from `points`.
        nominal: CustomCurve,
        /// The fastest curve of architecture 14.2, from `pointsLower`;
        /// `None` when that list is empty.
        lower: Option<CustomCurve>,
    },
}

impl CurveLaw {
    /// The law in symbols, as written in architecture 14.1.
    pub fn formula(&self) -> &'static str {
        match self {
            Self::DefiniteTime { .. } => "t = definiteTimeS",
            Self::InversePower { .. } => "t = TD x (a / (M^p - 1) + b)",
            Self::Rational { .. } => "t = TD x (A + B/(M - C) + D/(M - C)^2 + E/(M - C)^3)",
            Self::I2t { .. } => "t = definiteTimeS x (referenceMultiple / M)^2",
            Self::Points { .. } => "straight lines between the entered points on log-log axes",
        }
    }
}

/// Whether and when an element operates at a current (architecture 14.1
/// and 14.2).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Operation {
    /// The element does not operate at this current: the multiple is at or
    /// below 1 (nominal curve), or the current is at or below the lowest
    /// pickup (fastest curve). The operating time is infinite; it is never
    /// represented by a number.
    DoesNotOperate,
    /// The element operates after `time_s` seconds.
    Operates {
        /// Operating time in seconds: finite, zero or greater; 0 is
        /// operation without delay.
        time_s: f64,
    },
}

impl Operation {
    /// The operating time in seconds, `None` when the element does not
    /// operate.
    pub fn time_s(&self) -> Option<f64> {
        match self {
            Self::DoesNotOperate => None,
            Self::Operates { time_s } => Some(*time_s),
        }
    }

    /// True when the element operates and its operating time is at least
    /// `time_s` seconds, or when it does not operate at all: the "no
    /// faster than" comparison of Exclusions 6 and 7 (architecture 15,
    /// rule 5, not strict).
    pub fn is_no_faster_than(&self, time_s: f64) -> bool {
        match self {
            Self::DoesNotOperate => true,
            Self::Operates { time_s: own } => *own >= time_s,
        }
    }
}

/// Operating time read from a nominal curve at a multiple of pickup, with
/// what the report needs to print the step (architecture 14.1).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TimeReading {
    /// The multiple of pickup `M = I / I_pickup` the curve was read at.
    pub multiple: f64,
    /// The outcome: no operation for `M <= 1`, otherwise the time in
    /// seconds.
    pub operation: Operation,
    /// For a `custom` curve read above pickup: how the points were read,
    /// with the flag for a read outside the entered points. `None` for the
    /// equation families and for `M <= 1`.
    pub custom: Option<CustomReading>,
}

/// A time curve ready to be evaluated: the family and its law with every
/// input checked (architecture 14.1). Built by [`resolve_curve`] or
/// [`resolve_element_curve`]; cannot hold an unusable value.
#[derive(Debug, Clone, PartialEq)]
pub struct ResolvedCurve {
    family: CurveFamily,
    law: CurveLaw,
}

/// Checks the inputs of `curve` for its family and returns the curve ready
/// to be evaluated (architecture 14.1; ranges of architecture 19.3).
///
/// Needed per family: `definiteTime`: `definiteTimeS` (0 or greater);
/// equation families: `timeDial` (greater than 0); `i2t`: `definiteTimeS`
/// (0 or greater) and `referenceMultiple` (greater than 0); `parametric`:
/// `timeDial` and `equation.a`, `.b`, `.p`; `custom`: `points`, and
/// `pointsLower` when it is not empty. Fields the family does not use are
/// not read.
///
/// The error lists every missing input ([`Defect::Missing`]) and every
/// entered value that is not usable, each with its field.
pub fn resolve_curve(curve: &TimeCurve) -> Result<ResolvedCurve, CurveError> {
    let mut issues = Issues::new();
    let time_dial = |issues: &mut Issues| {
        issues.required(CurveInput::TimeDial, curve.time_dial, ValueRange::POSITIVE)
    };
    let law = match family_equation(curve.family) {
        FamilyEquation::DefiniteTime => issues
            .required(
                CurveInput::DefiniteTimeS,
                curve.definite_time_s,
                ValueRange::NON_NEGATIVE,
            )
            .map(|delay_s| CurveLaw::DefiniteTime { delay_s }),
        FamilyEquation::InversePower { a, b, p } => {
            time_dial(&mut issues).map(|time_dial| CurveLaw::InversePower { time_dial, a, b, p })
        }
        FamilyEquation::Rational { a, b, c, d, e } => {
            time_dial(&mut issues).map(|time_dial| CurveLaw::Rational {
                time_dial,
                a,
                b,
                c,
                d,
                e,
            })
        }
        FamilyEquation::I2t => {
            let reference_time_s = issues.required(
                CurveInput::DefiniteTimeS,
                curve.definite_time_s,
                ValueRange::NON_NEGATIVE,
            );
            let reference_multiple = issues.required(
                CurveInput::ReferenceMultiple,
                curve.reference_multiple,
                ValueRange::POSITIVE,
            );
            reference_time_s.zip(reference_multiple).map(
                |(reference_time_s, reference_multiple)| CurveLaw::I2t {
                    reference_time_s,
                    reference_multiple,
                },
            )
        }
        FamilyEquation::Parametric => {
            let time_dial = time_dial(&mut issues);
            let equation = curve.equation.unwrap_or_default();
            // RULE-GAP: architecture 14.1 gives the parametric equation
            // `TD x (a / (M^p - 1) + b)` and architecture 19.3 has no range
            // for `a`, `b` and `p`. Accepted here: a > 0, b >= 0, p > 0,
            // the only values for which the time is positive and falls as
            // the current rises, which the tolerance rules of 14.2 and the
            // tests built on them assume. A negative `b` (used by some
            // curve fits) is refused, not clamped: the curve must then be
            // entered as `custom` points.
            let a = issues.required(CurveInput::EquationA, equation.a, PARAMETRIC_A);
            let b = issues.required(CurveInput::EquationB, equation.b, PARAMETRIC_B);
            let p = issues.required(CurveInput::EquationP, equation.p, PARAMETRIC_P);
            match (time_dial, a, b, p) {
                (Some(time_dial), Some(a), Some(b), Some(p)) => {
                    Some(CurveLaw::InversePower { time_dial, a, b, p })
                }
                _ => None,
            }
        }
        FamilyEquation::Custom => {
            let nominal = match CustomCurve::new(&curve.points, CurveInput::Points) {
                Ok(nominal) => Some(nominal),
                Err(error) => {
                    issues.extend(error);
                    None
                }
            };
            let lower = if curve.points_lower.is_empty() {
                Some(None)
            } else {
                match CustomCurve::new(&curve.points_lower, CurveInput::PointsLower) {
                    Ok(lower) => Some(Some(lower)),
                    Err(error) => {
                        issues.extend(error);
                        None
                    }
                }
            };
            if let (Some(nominal), Some(Some(lower))) = (&nominal, &lower) {
                // RULE-GAP: architecture 14.2 reads the fastest time from
                // `pointsLower` and 19.3 checks its shape only. Nothing
                // says what happens when `pointsLower` lies above `points`
                // (the two lists exchanged, for example), which would give
                // a "fastest" time slower than the nominal time. Such a
                // curve is refused here as an invalid input: the
                // comparison is made where both lists have points.
                if let Some(defect) = lower.first_slower_than(nominal) {
                    issues.push(CurveIssue::new(CurveInput::PointsLower, defect));
                }
            }
            nominal
                .zip(lower)
                .map(|(nominal, lower)| CurveLaw::Points { nominal, lower })
        }
    };
    if let Some(law) = &law {
        // The time the law approaches at large multiples (`TD x b`) must
        // be a finite number: a `parametric` curve with a very large time
        // dial and constant `b` is refused here, so that every resolved
        // curve has a finite limit time.
        if !limit_time_of(law).is_finite() {
            issues.push(CurveIssue::new(
                CurveInput::TimeDial,
                Defect::NotRepresentable,
            ));
        }
    }
    issues.finish(
        law.map(|law| ResolvedCurve {
            family: curve.family,
            law,
        }),
        CurveInput::Curve,
    )
}

/// Time in seconds that `law` approaches as the multiple grows without
/// bound (see [`ResolvedCurve::limit_time_s`]).
fn limit_time_of(law: &CurveLaw) -> f64 {
    match law {
        CurveLaw::DefiniteTime { delay_s } => *delay_s,
        CurveLaw::InversePower { time_dial, b, .. } => time_dial * b,
        CurveLaw::Rational { time_dial, a, .. } => time_dial * a,
        CurveLaw::I2t { .. } | CurveLaw::Points { .. } => 0.0,
    }
}

/// Range accepted for `equation.a` of a `parametric` curve (see the
/// RULE-GAP note in [`resolve_curve`]).
pub const PARAMETRIC_A: ValueRange = ValueRange::POSITIVE;
/// Range accepted for `equation.b` of a `parametric` curve.
pub const PARAMETRIC_B: ValueRange = ValueRange::NON_NEGATIVE;
/// Range accepted for `equation.p` of a `parametric` curve.
pub const PARAMETRIC_P: ValueRange = ValueRange::POSITIVE;

/// The time curve of an element, with the rule of architecture 14.1 for an
/// element without a curve: an `instantaneous50` or `tripUnitInstantaneous`
/// element without a curve operates in 0 s; every other element without a
/// curve has a missing input, `function.curve`.
///
/// `kind` is the kind of an overcurrent element; pass `None` for a
/// voltage-restrained or voltage-controlled element, which is a time
/// element.
pub fn resolve_element_curve(
    curve: Option<&TimeCurve>,
    kind: Option<OvercurrentKind>,
) -> Result<ResolvedCurve, CurveError> {
    match (curve, kind) {
        (Some(curve), _) => resolve_curve(curve),
        (None, Some(OvercurrentKind::Instantaneous50 | OvercurrentKind::TripUnitInstantaneous)) => {
            Ok(ResolvedCurve::instantaneous())
        }
        (None, _) => Err(CurveError::of(CurveInput::Curve, Defect::Missing)),
    }
}

/// The smallest multiple above pickup that a number can represent.
pub(super) const FIRST_MULTIPLE_ABOVE_PICKUP: f64 = 1.0 + f64::EPSILON;

impl ResolvedCurve {
    /// The curve of an instantaneous element: operation in 0 s at every
    /// multiple above pickup (architecture 14.1, row `definiteTime`).
    pub fn instantaneous() -> Self {
        Self {
            family: CurveFamily::DefiniteTime,
            law: CurveLaw::DefiniteTime { delay_s: 0.0 },
        }
    }

    /// The family the curve was entered as.
    pub fn family(&self) -> CurveFamily {
        self.family
    }

    /// The law of the curve with its constants, for the report.
    pub fn law(&self) -> &CurveLaw {
        &self.law
    }

    /// True when the element operates in 0 s at every multiple above
    /// pickup: a definite time of 0 s.
    pub fn is_instantaneous(&self) -> bool {
        matches!(self.law, CurveLaw::DefiniteTime { delay_s } if delay_s == 0.0)
    }

    /// The nominal points of a `custom` curve; `None` for other families.
    pub fn custom_points(&self) -> Option<&CustomCurve> {
        match &self.law {
            CurveLaw::Points { nominal, .. } => Some(nominal),
            _ => None,
        }
    }

    /// The fastest points (`pointsLower`) of a `custom` curve when they
    /// are entered; `None` otherwise.
    pub fn custom_points_lower(&self) -> Option<&CustomCurve> {
        match &self.law {
            CurveLaw::Points { lower, .. } => lower.as_ref(),
            _ => None,
        }
    }

    /// Operating time in seconds that the law approaches as the multiple
    /// of pickup grows without bound: `TD x b` and `TD x A` for the
    /// equation families, the delay of a definite-time curve, 0 s for
    /// `i2t` and for a `custom` curve (0 s above its last point). An
    /// equation family is slower than this at every multiple. Always a
    /// finite number, zero or greater: [`resolve_curve`] refuses a curve
    /// for which the product is not representable.
    pub fn limit_time_s(&self) -> f64 {
        limit_time_of(&self.law)
    }

    /// Operating time at the multiple of pickup `multiple = I / I_pickup`
    /// (architecture 14.1): no operation for `M <= 1`, otherwise the time
    /// of the family's equation or of the custom points, in seconds.
    ///
    /// Errors: `multiple` not finite or negative; a time that is not a
    /// finite number with the values entered (overflow).
    pub fn time_at(&self, multiple: f64) -> Result<TimeReading, CurveError> {
        let multiple = check_argument(CurveInput::Multiple, multiple, ValueRange::NON_NEGATIVE)?;
        if multiple <= 1.0 {
            return Ok(TimeReading {
                multiple,
                operation: Operation::DoesNotOperate,
                custom: None,
            });
        }
        let (time_s, custom) = self.time_above_pickup(multiple);
        let time_s = finite_result(self.scale_input(), time_s)?;
        Ok(TimeReading {
            multiple,
            operation: Operation::Operates { time_s },
            custom,
        })
    }

    /// Operating time at the current `current` for the pickup `pickup`,
    /// both in the same unit of current (in the engine: primary amperes at
    /// the relay location). The element does not operate for
    /// `current <= pickup`; above it the curve is read at
    /// `M = current / pickup` (architecture 14.1). The comparison is made
    /// on the currents, so that a current above the pickup by less than
    /// the rounding of the division still operates.
    ///
    /// Errors: `pickup` not finite or not greater than 0; `current` not
    /// finite or negative; a multiple or a time that is not finite.
    pub fn time_at_current(&self, current: f64, pickup: f64) -> Result<TimeReading, CurveError> {
        let pickup = check_argument(CurveInput::Pickup, pickup, ValueRange::POSITIVE)?;
        let current = check_argument(CurveInput::Current, current, ValueRange::NON_NEGATIVE)?;
        let multiple = check_argument(
            CurveInput::Multiple,
            current / pickup,
            ValueRange::NON_NEGATIVE,
        )?;
        if current <= pickup {
            return Ok(TimeReading {
                multiple,
                operation: Operation::DoesNotOperate,
                custom: None,
            });
        }
        self.time_at(multiple.max(FIRST_MULTIPLE_ABOVE_PICKUP))
    }

    /// Time of the law at a finite multiple above 1, in seconds, and the
    /// reading of a custom curve. The time is zero or greater; it is
    /// `+infinity` when the equation overflows with the values entered and
    /// is never NaN.
    pub(super) fn time_above_pickup(&self, multiple: f64) -> (f64, Option<CustomReading>) {
        match &self.law {
            CurveLaw::DefiniteTime { delay_s } => (*delay_s, None),
            CurveLaw::InversePower { time_dial, a, b, p } => {
                (time_dial * (a / power_minus_one(multiple, *p) + b), None)
            }
            CurveLaw::Rational {
                time_dial,
                a,
                b,
                c,
                d,
                e,
            } => {
                let x = multiple - c;
                (
                    time_dial * (a + b / x + d / (x * x) + e / (x * x * x)),
                    None,
                )
            }
            CurveLaw::I2t {
                reference_time_s,
                reference_multiple,
            } => {
                if *reference_time_s == 0.0 {
                    (0.0, None)
                } else {
                    let ratio = reference_multiple / multiple;
                    (reference_time_s * (ratio * ratio), None)
                }
            }
            CurveLaw::Points { nominal, .. } => {
                let (time_s, reading) = nominal.read(multiple);
                (time_s, Some(reading))
            }
        }
    }

    /// The input that scales the time of the law, named when the time is
    /// not representable.
    pub(super) fn scale_input(&self) -> CurveInput {
        match &self.law {
            CurveLaw::DefiniteTime { .. } | CurveLaw::I2t { .. } => CurveInput::DefiniteTimeS,
            CurveLaw::InversePower { .. } | CurveLaw::Rational { .. } => CurveInput::TimeDial,
            CurveLaw::Points { .. } => CurveInput::Points,
        }
    }
}

/// Operating time of `curve` at the multiple of pickup `multiple`
/// (architecture 14.1): [`resolve_curve`] followed by
/// [`ResolvedCurve::time_at`]. Seconds; `M = I / I_pickup` without unit.
pub fn operating_time(curve: &TimeCurve, multiple: f64) -> Result<TimeReading, CurveError> {
    resolve_curve(curve)?.time_at(multiple)
}

/// `M^p - 1` for `M > 1` and `p > 0`. The exponents 2 and 1 of the
/// published families are evaluated with exact products,
/// `(M - 1) x (M + 1)` and `M - 1`; any other exponent as
/// `exp(p x ln M) - 1` in the form that keeps its accuracy near pickup,
/// where `M^p` is close to 1.
fn power_minus_one(multiple: f64, p: f64) -> f64 {
    if p == 2.0 {
        (multiple - 1.0) * (multiple + 1.0)
    } else if p == 1.0 {
        multiple - 1.0
    } else {
        math::exp_m1(p * math::ln(multiple))
    }
}

#[cfg(test)]
// Reference values are quoted with the digits of the 40-digit calculation
// they come from; the compiler rounds them to the nearest `f64`.
#[allow(clippy::excessive_precision)]
pub(super) mod tests {
    use super::*;
    use crate::model::{CurveEquation, CurvePoint};
    use CurveFamily as F;

    /// Every family of the model, in the order of the table of
    /// architecture 14.1.
    pub(crate) const ALL_FAMILIES: [CurveFamily; 25] = [
        F::DefiniteTime,
        F::IeeeModeratelyInverse,
        F::IeeeVeryInverse,
        F::IeeeExtremelyInverse,
        F::IecStandardInverse,
        F::IecVeryInverse,
        F::IecExtremelyInverse,
        F::IecLongTimeInverse,
        F::IecShortTimeInverse,
        F::SelU1,
        F::SelU2,
        F::SelU3,
        F::SelU4,
        F::SelU5,
        F::GeIacInverse,
        F::GeIacVeryInverse,
        F::GeIacExtremelyInverse,
        F::GeIacShortInverse,
        F::GeAnsiModeratelyInverse,
        F::GeAnsiNormallyInverse,
        F::GeAnsiVeryInverse,
        F::GeAnsiExtremelyInverse,
        F::I2t,
        F::Parametric,
        F::Custom,
    ];

    pub(crate) fn dial_curve(family: CurveFamily, time_dial: f64) -> TimeCurve {
        TimeCurve {
            family,
            time_dial: Some(time_dial),
            ..TimeCurve::default()
        }
    }

    pub(crate) fn definite(delay_s: f64) -> TimeCurve {
        TimeCurve {
            family: F::DefiniteTime,
            definite_time_s: Some(delay_s),
            ..TimeCurve::default()
        }
    }

    pub(crate) fn i2t(reference_time_s: f64, reference_multiple: f64) -> TimeCurve {
        TimeCurve {
            family: F::I2t,
            definite_time_s: Some(reference_time_s),
            reference_multiple: Some(reference_multiple),
            ..TimeCurve::default()
        }
    }

    pub(crate) fn parametric(time_dial: f64, a: f64, b: f64, p: f64) -> TimeCurve {
        TimeCurve {
            family: F::Parametric,
            time_dial: Some(time_dial),
            equation: Some(CurveEquation {
                a: Some(a),
                b: Some(b),
                p: Some(p),
            }),
            ..TimeCurve::default()
        }
    }

    pub(crate) fn custom(points: &[(f64, f64)]) -> TimeCurve {
        TimeCurve {
            family: F::Custom,
            points: points
                .iter()
                .map(|&(multiple, time_s)| CurvePoint { time_s, multiple })
                .collect(),
            ..TimeCurve::default()
        }
    }

    fn time(curve: &TimeCurve, multiple: f64) -> f64 {
        operating_time(curve, multiple)
            .expect("usable curve")
            .operation
            .time_s()
            .expect("operates above pickup")
    }

    fn assert_close(actual: f64, expected: f64, context: &str) {
        let scale = expected.abs().max(f64::MIN_POSITIVE);
        assert!(
            ((actual - expected) / scale).abs() < 1e-12,
            "{context}: actual {actual:e}, expected {expected:e}"
        );
    }

    /// Reference values of the equation families: family, time dial,
    /// multiple of pickup, time in seconds. Computed outside this code
    /// with 40-digit decimal arithmetic directly from the equations and
    /// constants of architecture 14.1, before the Rust was written.
    #[rustfmt::skip]
    const EQUATION_CASES: &[(CurveFamily, f64, f64, f64)] = &[
        (F::IeeeModeratelyInverse, 1.0, 2.0, 3.80324922523151560148E+0),
        (F::IeeeModeratelyInverse, 0.5, 1.5, 3.21950810900147351385E+0),
        (F::IeeeModeratelyInverse, 3.0, 5.0, 5.06497679257899804533E+0),
        (F::IeeeModeratelyInverse, 7.25, 10.0, 8.74898043790250957507E+0),
        (F::IeeeModeratelyInverse, 1.0, 1.01, 2.58873615682431175996E+2),
        (F::IeeeModeratelyInverse, 2.0, 20.0, 1.89612647018891192894E+0),
        (F::IeeeModeratelyInverse, 1.0, 100.0, 6.47799366683513968952E-1),
        (F::IeeeVeryInverse, 1.0, 2.0, 7.02766666666666666667E+0),
        (F::IeeeVeryInverse, 0.5, 1.5, 8.08950000000000000000E+0),
        (F::IeeeVeryInverse, 3.0, 5.0, 3.92425000000000000000E+0),
        (F::IeeeVeryInverse, 7.25, 10.0, 4.99583585858585858586E+0),
        (F::IeeeVeryInverse, 1.0, 1.01, 9.76112890547263681592E+2),
        (F::IeeeVeryInverse, 2.0, 20.0, 1.08029573934837092732E+0),
        (F::IeeeVeryInverse, 1.0, 100.0, 4.92961196119611961196E-1),
        (F::IeeeExtremelyInverse, 1.0, 2.0, 9.52170000000000000000E+0),
        (F::IeeeExtremelyInverse, 0.5, 1.5, 1.13408500000000000000E+1),
        (F::IeeeExtremelyInverse, 3.0, 5.0, 3.89010000000000000000E+0),
        (F::IeeeExtremelyInverse, 7.25, 10.0, 2.94747651515151515152E+0),
        (F::IeeeExtremelyInverse, 1.0, 1.01, 1.40310677462686567164E+3),
        (F::IeeeExtremelyInverse, 2.0, 20.0, 3.84753383458646616541E-1),
        (F::IeeeExtremelyInverse, 1.0, 100.0, 1.24520282028202820282E-1),
        (F::IecStandardInverse, 1.0, 2.0, 1.00290270200468385283E+1),
        (F::IecStandardInverse, 0.5, 1.5, 8.59710942252827751338E+0),
        (F::IecStandardInverse, 3.0, 5.0, 1.28391602128361111912E+1),
        (F::IecStandardInverse, 7.25, 10.0, 2.15368400253660454468E+1),
        (F::IecStandardInverse, 1.0, 1.01, 7.03424197971657565814E+2),
        (F::IecStandardInverse, 2.0, 20.0, 4.53471273449412951556E+0),
        (F::IecStandardInverse, 1.0, 100.0, 1.45110507447945544958E+0),
        (F::IecVeryInverse, 1.0, 2.0, 1.35000000000000000000E+1),
        (F::IecVeryInverse, 0.5, 1.5, 1.35000000000000000000E+1),
        (F::IecVeryInverse, 3.0, 5.0, 1.01250000000000000000E+1),
        (F::IecVeryInverse, 7.25, 10.0, 1.08750000000000000000E+1),
        (F::IecVeryInverse, 1.0, 1.01, 1.35000000000000000000E+3),
        (F::IecVeryInverse, 2.0, 20.0, 1.42105263157894736842E+0),
        (F::IecVeryInverse, 1.0, 100.0, 1.36363636363636363636E-1),
        (F::IecExtremelyInverse, 1.0, 2.0, 2.66666666666666666667E+1),
        (F::IecExtremelyInverse, 0.5, 1.5, 3.20000000000000000000E+1),
        (F::IecExtremelyInverse, 3.0, 5.0, 1.00000000000000000000E+1),
        (F::IecExtremelyInverse, 7.25, 10.0, 5.85858585858585858586E+0),
        (F::IecExtremelyInverse, 1.0, 1.01, 3.98009950248756218905E+3),
        (F::IecExtremelyInverse, 2.0, 20.0, 4.01002506265664160401E-1),
        (F::IecExtremelyInverse, 1.0, 100.0, 8.00080008000800080008E-3),
        (F::IecLongTimeInverse, 1.0, 2.0, 1.20000000000000000000E+2),
        (F::IecLongTimeInverse, 0.5, 1.5, 1.20000000000000000000E+2),
        (F::IecLongTimeInverse, 3.0, 5.0, 9.00000000000000000000E+1),
        (F::IecLongTimeInverse, 7.25, 10.0, 9.66666666666666666667E+1),
        (F::IecLongTimeInverse, 1.0, 1.01, 1.20000000000000000000E+4),
        (F::IecLongTimeInverse, 2.0, 20.0, 1.26315789473684210526E+1),
        (F::IecLongTimeInverse, 1.0, 100.0, 1.21212121212121212121E+0),
        (F::IecShortTimeInverse, 1.0, 2.0, 1.77848432416121510891E+0),
        (F::IecShortTimeInverse, 0.5, 1.5, 1.52897345259614806517E+0),
        (F::IecShortTimeInverse, 3.0, 5.0, 2.25581066797475829797E+0),
        (F::IecShortTimeInverse, 7.25, 10.0, 3.75732563927716143195E+0),
        (F::IecShortTimeInverse, 1.0, 1.01, 1.25598965167301632151E+2),
        (F::IecShortTimeInverse, 2.0, 20.0, 7.85518840267323858970E-1),
        (F::IecShortTimeInverse, 1.0, 100.0, 2.47201145839484672931E-1),
        (F::SelU1, 1.0, 2.0, 7.67613435774908004958E-1),
        (F::SelU1, 0.5, 1.5, 6.49942414244957758137E-1),
        (F::SelU1, 3.0, 5.0, 1.02156618723925397420E+0),
        (F::SelU1, 7.25, 10.0, 1.76372954474147766176E+0),
        (F::SelU1, 1.0, 1.01, 5.22769689921802763176E+1),
        (F::SelU1, 2.0, 20.0, 3.82064374562421049727E-1),
        (F::SelU1, 1.0, 100.0, 1.30396376961330976254E-1),
        (F::SelU2, 1.0, 2.0, 2.16333333333333333333E+0),
        (F::SelU2, 0.5, 1.5, 2.47000000000000000000E+0),
        (F::SelU2, 3.0, 5.0, 1.28375000000000000000E+0),
        (F::SelU2, 7.25, 10.0, 1.74073232323232323232E+0),
        (F::SelU2, 1.0, 1.01, 2.96199900497512437811E+2),
        (F::SelU2, 2.0, 20.0, 3.89824561403508771930E-1),
        (F::SelU2, 1.0, 100.0, 1.80595059505950595060E-1),
        (F::SelU3, 1.0, 2.0, 1.38963333333333333333E+0),
        (F::SelU3, 0.5, 1.5, 1.60015000000000000000E+0),
        (F::SelU3, 3.0, 5.0, 7.73900000000000000000E-1),
        (F::SelU3, 7.25, 10.0, 9.82316414141414141414E-1),
        (F::SelU3, 1.0, 1.01, 1.93131125870646766169E+2),
        (F::SelU3, 2.0, 20.0, 2.12048621553884711779E-1),
        (F::SelU3, 1.0, 100.0, 9.66880388038803880388E-2),
        (F::SelU4, 1.0, 2.0, 1.92520000000000000000E+0),
        (F::SelU4, 0.5, 1.5, 2.28560000000000000000E+0),
        (F::SelU4, 3.0, 5.0, 8.14350000000000000000E-1),
        (F::SelU4, 7.25, 10.0, 6.70427272727272727273E-1),
        (F::SelU4, 1.0, 1.01, 2.82124752238805970149E+2),
        (F::SelU4, 2.0, 20.0, 9.88210526315789473684E-2),
        (F::SelU4, 1.0, 100.0, 3.57670567056705670567E-2),
        (F::SelU5, 1.0, 2.0, 2.47614802918287055477E-1),
        (F::SelU5, 0.5, 1.5, 2.11325101607476493541E-1),
        (F::SelU5, 3.0, 5.0, 3.21502342342139287671E-1),
        (F::SelU5, 7.25, 10.0, 5.45109234905370538772E-1),
        (F::SelU5, 1.0, 1.01, 1.71862682647362062506E+1),
        (F::SelU5, 2.0, 20.0, 1.16016553942642306737E-1),
        (F::SelU5, 1.0, 100.0, 3.80684239622838402683E-2),
        (F::GeIacInverse, 1.0, 2.0, 7.49362500000000000000E-1),
        (F::GeIacInverse, 0.5, 1.5, 5.77617201166180758017E-1),
        (F::GeIacInverse, 3.0, 5.0, 1.17662400388726919339E+0),
        (F::GeIacInverse, 7.25, 10.0, 2.15263969831305991617E+0),
        (F::GeIacInverse, 1.0, 1.01, 1.58625133138969873664E+1),
        (F::GeIacInverse, 2.0, 20.0, 5.03283054606119791667E-1),
        (F::GeIacInverse, 1.0, 100.0, 2.16457319310696550552E-1),
        (F::GeIacVeryInverse, 1.0, 2.0, 1.31207391748068231521E+0),
        (F::GeIacVeryInverse, 0.5, 1.5, 1.45059037900874635569E+0),
        (F::GeIacVeryInverse, 3.0, 5.0, 7.98986349225237783577E-1),
        (F::GeIacVeryInverse, 7.25, 10.0, 1.19921620423189140667E+0),
        (F::GeIacVeryInverse, 1.0, 1.01, 9.96938568495868338882E+0),
        (F::GeIacVeryInverse, 2.0, 20.0, 2.55462133018061190526E-1),
        (F::GeIacVeryInverse, 1.0, 100.0, 9.78418373995282234853E-2),
        (F::GeIacExtremelyInverse, 1.0, 2.0, 1.49834747602044388434E+0),
        (F::GeIacExtremelyInverse, 0.5, 1.5, 1.69893381386175807663E+0),
        (F::GeIacExtremelyInverse, 3.0, 5.0, 7.37181274568692085150E-1),
        (F::GeIacExtremelyInverse, 7.25, 10.0, 6.71475318179829688552E-1),
        (F::GeIacExtremelyInverse, 1.0, 1.01, 1.75385604275190074007E+1),
        (F::GeIacExtremelyInverse, 2.0, 20.0, 8.34152763448680654156E-2),
        (F::GeIacExtremelyInverse, 1.0, 100.0, 1.06000041830481025375E-2),
        (F::GeIacShortInverse, 1.0, 2.0, 9.48145414585292944790E-2),
        (F::GeIacShortInverse, 0.5, 1.5, 7.15715110818933132983E-2),
        (F::GeIacShortInverse, 3.0, 5.0, 1.70744977497412995090E-1),
        (F::GeIacShortInverse, 7.25, 10.0, 3.57482637564195451628E-1),
        (F::GeIacShortInverse, 1.0, 1.01, 5.64941135218058294981E-1),
        (F::GeIacShortInverse, 2.0, 20.0, 9.18855770946673662828E-2),
        (F::GeIacShortInverse, 1.0, 100.0, 4.34127206205894779756E-2),
        (F::GeAnsiModeratelyInverse, 1.0, 2.0, 7.57414351851851851852E-1),
        (F::GeAnsiModeratelyInverse, 0.5, 1.5, 6.75465743440233236152E-1),
        (F::GeAnsiModeratelyInverse, 3.0, 5.0, 9.97112568837058632977E-1),
        (F::GeAnsiModeratelyInverse, 7.25, 10.0, 1.78736614279403304019E+0),
        (F::GeAnsiModeratelyInverse, 1.0, 1.01, 1.53174704135622502969E+1),
        (F::GeAnsiModeratelyInverse, 2.0, 20.0, 4.17341470223885995370E-1),
        (F::GeAnsiModeratelyInverse, 1.0, 100.0, 1.80337766776347879813E-1),
        (F::GeAnsiNormallyInverse, 1.0, 2.0, 1.76560801953999592917E+0),
        (F::GeAnsiNormallyInverse, 0.5, 1.5, 2.14209583333333333333E+0),
        (F::GeAnsiNormallyInverse, 3.0, 5.0, 1.22035809599029116862E+0),
        (F::GeAnsiNormallyInverse, 7.25, 10.0, 1.63852731202741836342E+0),
        (F::GeAnsiNormallyInverse, 1.0, 1.01, 2.04021376861845542607E+1),
        (F::GeAnsiNormallyInverse, 2.0, 20.0, 2.65178982425056305297E-1),
        (F::GeAnsiNormallyInverse, 1.0, 100.0, 4.96697406804083020655E-2),
        (F::GeAnsiVeryInverse, 1.0, 2.0, 1.32519365690370714969E+0),
        (F::GeAnsiVeryInverse, 0.5, 1.5, 1.56706626962975111731E+0),
        (F::GeAnsiVeryInverse, 3.0, 5.0, 7.79659241547600478982E-1),
        (F::GeAnsiVeryInverse, 7.25, 10.0, 1.05597591594643443656E+0),
        (F::GeAnsiVeryInverse, 1.0, 1.01, 1.40886449945638260025E+1),
        (F::GeAnsiVeryInverse, 2.0, 20.0, 2.03868153662816947446E-1),
        (F::GeAnsiVeryInverse, 1.0, 100.0, 6.94917532561577555355E-2),
        (F::GeAnsiExtremelyInverse, 1.0, 2.0, 1.74432962962962962963E+0),
        (F::GeAnsiExtremelyInverse, 0.5, 1.5, 2.00045000000000000000E+0),
        (F::GeAnsiExtremelyInverse, 3.0, 5.0, 7.42246502057613168724E-1),
        (F::GeAnsiExtremelyInverse, 7.25, 10.0, 7.12202729989794430675E-1),
        (F::GeAnsiExtremelyInverse, 1.0, 1.01, 1.75042307626780046890E+1),
        (F::GeAnsiExtremelyInverse, 2.0, 20.0, 1.19351536607157908933E-1),
        (F::GeAnsiExtremelyInverse, 1.0, 100.0, 4.25102329023466363407E-2),
    ];

    #[test]
    fn equation_families_match_the_reference_values() {
        for &(family, time_dial, multiple, expected) in EQUATION_CASES {
            let actual = time(&dial_curve(family, time_dial), multiple);
            assert_close(
                actual,
                expected,
                &format!("{family:?}, TD {time_dial}, M {multiple}"),
            );
        }
        // Every dial family has at least four reference points.
        for family in ALL_FAMILIES {
            let dial_family = matches!(
                family_equation(family),
                FamilyEquation::InversePower { .. } | FamilyEquation::Rational { .. }
            );
            let count = EQUATION_CASES.iter().filter(|c| c.0 == family).count();
            assert!(!dial_family || count >= 4, "{family:?}: {count} cases");
        }
    }

    /// The example of the task statement: IEEE very inverse, TD 1, M 2:
    /// 19.61 / 3 + 0.491 = 7.0277 s.
    #[test]
    fn ieee_very_inverse_hand_example() {
        let t = time(&dial_curve(F::IeeeVeryInverse, 1.0), 2.0);
        assert_close(t, 19.61 / 3.0 + 0.491, "IEEE VI");
        assert!((t - 7.0277).abs() < 5e-5);
    }

    #[test]
    fn definite_time_points() {
        // Four points by hand: the entered time at every multiple above 1.
        for (delay, multiple) in [(0.5, 1.000001), (0.5, 2.0), (0.0, 3.0), (12.0, 40.0)] {
            assert_eq!(time(&definite(delay), multiple), delay);
        }
        // An entered 0 is instantaneous.
        assert!(resolve_curve(&definite(0.0)).unwrap().is_instantaneous());
        assert!(!resolve_curve(&definite(0.1)).unwrap().is_instantaneous());
    }

    #[test]
    fn i2t_points() {
        // definiteTimeS x (referenceMultiple / M)^2, by hand:
        // 10 x (6/2)^2 = 90; 10 x (6/6)^2 = 10; 0.4 x (8/12)^2 = 0.1777...;
        // 25 x (1.5/1.2)^2 = 39.0625; 3 x (10/40)^2 = 0.1875.
        let cases = [
            (10.0, 6.0, 2.0, 9.00000000000000000000E+1),
            (10.0, 6.0, 6.0, 1.00000000000000000000E+1),
            (0.4, 8.0, 12.0, 1.77777777777777777778E-1),
            (25.0, 1.5, 1.2, 3.90625000000000000000E+1),
            (3.0, 10.0, 40.0, 1.87500000000000000000E-1),
        ];
        for (reference_time, reference_multiple, multiple, expected) in cases {
            assert_close(
                time(&i2t(reference_time, reference_multiple), multiple),
                expected,
                "i2t",
            );
        }
        // A reference time of 0 s is operation without delay.
        assert_eq!(time(&i2t(0.0, 6.0), 3.0), 0.0);
    }

    #[test]
    fn parametric_points() {
        // TD x (a / (M^p - 1) + b); reference values from the same
        // 40-digit calculation as the equation families.
        let cases = [
            (2.0, 5.64, 0.02434, 2.0, 3.0, 1.45868000000000000000E+0),
            (0.3, 0.0103, 0.0228, 0.02, 4.5, 1.08023523636391377197E-1),
            (1.5, 44.6705, 0.0, 2.0938, 2.5, 1.15309739548164667717E+1),
            (4.0, 2.5, 0.1, 1.0, 8.0, 1.82857142857142857143E+0),
            (1.0, 19.61, 0.491, 2.0, 2.0, 7.02766666666666666667E+0),
            (1.0, 1.3, 0.05, 0.5, 1.7, 4.32856089336098380827E+0),
        ];
        for (td, a, b, p, multiple, expected) in cases {
            assert_close(
                time(&parametric(td, a, b, p), multiple),
                expected,
                "parametric",
            );
        }
    }

    #[test]
    fn parametric_with_family_constants_equals_the_family_exactly() {
        for family in ALL_FAMILIES {
            let FamilyEquation::InversePower { a, b, p } = family_equation(family) else {
                continue;
            };
            if a <= 0.0 {
                continue;
            }
            for multiple in [1.0001, 1.3, 2.0, 7.7, 35.0] {
                assert_eq!(
                    time(&parametric(2.5, a, b, p), multiple),
                    time(&dial_curve(family, 2.5), multiple),
                    "{family:?} at {multiple}"
                );
            }
        }
    }

    #[test]
    fn custom_points_through_the_public_function() {
        // Line through (2, 10 s) and (4, 2.5 s) on log-log axes: t = 40/M^2.
        let curve = custom(&[(2.0, 10.0), (4.0, 2.5), (10.0, 1.0)]);
        let reading = operating_time(&curve, 1.5).unwrap();
        assert_eq!(reading.operation, Operation::Operates { time_s: 10.0 });
        assert!(reading.custom.is_some_and(|c| c.is_outside_points()));
        assert_close(time(&curve, 3.0), 40.0 / 9.0, "custom at 3");
        assert_close(time(&curve, 5.0), 2.0, "custom at 5");
        assert_eq!(time(&curve, 10.0), 1.0);
        let above = operating_time(&curve, 12.0).unwrap();
        assert_eq!(above.operation, Operation::Operates { time_s: 0.0 });
        assert!(above.custom.is_some_and(|c| c.is_above_last_point()));
        let within = operating_time(&curve, 3.0).unwrap();
        assert!(within.custom.is_some_and(|c| !c.is_outside_points()));
    }

    #[test]
    fn at_or_below_pickup_no_family_operates() {
        let curves = [
            definite(0.0),
            dial_curve(F::IeeeVeryInverse, 1.0),
            dial_curve(F::GeIacInverse, 1.0),
            i2t(10.0, 6.0),
            parametric(1.0, 1.0, 0.0, 1.0),
            custom(&[(1.5, 10.0), (3.0, 1.0)]),
        ];
        for curve in &curves {
            for multiple in [0.0, 0.5, 0.999999, 1.0] {
                let reading = operating_time(curve, multiple).unwrap();
                assert_eq!(reading.operation, Operation::DoesNotOperate);
                assert_eq!(reading.custom, None);
            }
            let just_above = operating_time(curve, FIRST_MULTIPLE_ABOVE_PICKUP).unwrap();
            assert!(just_above.operation.time_s().is_some());
        }
    }

    /// Monotonic decrease of the time with the multiple for every inverse
    /// family over 1.01 to 100 (20 001 points equally spaced in log M), and
    /// a positive time throughout.
    #[test]
    fn inverse_families_fall_as_the_multiple_rises() {
        for family in ALL_FAMILIES {
            let curve = match family_equation(family) {
                FamilyEquation::InversePower { .. } | FamilyEquation::Rational { .. } => {
                    dial_curve(family, 1.0)
                }
                FamilyEquation::I2t => i2t(10.0, 6.0),
                FamilyEquation::Parametric => parametric(1.0, 0.0515, 0.114, 0.02),
                FamilyEquation::DefiniteTime | FamilyEquation::Custom => continue,
            };
            let resolved = resolve_curve(&curve).unwrap();
            let steps = 20_000;
            let mut previous = f64::INFINITY;
            for step in 0..=steps {
                let multiple = 1.01 * (100.0_f64 / 1.01).powf(step as f64 / steps as f64);
                let t = resolved
                    .time_at(multiple)
                    .unwrap()
                    .operation
                    .time_s()
                    .unwrap();
                assert!(t > 0.0 && t.is_finite());
                assert!(
                    t < previous,
                    "{family:?}: time does not fall at M = {multiple}: {previous} -> {t}"
                );
                previous = t;
            }
            // Slower than the limit time at every multiple.
            assert!(previous > resolved.limit_time_s());
        }
    }

    /// The condition under which a GE equation falls with the multiple and
    /// stays above `TD x A` for every `M > C`: the quadratics
    /// `B x^2 + 2 D x + 3 E` (numerator of `-dt/dx`, `x = M - C`) and
    /// `B x^2 + D x + E` (numerator of `t/TD - A`) have no positive root.
    #[test]
    fn ge_constants_give_falling_positive_curves() {
        for family in ALL_FAMILIES {
            let FamilyEquation::Rational { a, b, c, d, e } = family_equation(family) else {
                continue;
            };
            assert!(a > 0.0 && b > 0.0 && e > 0.0 && c < 1.0, "{family:?}");
            for (q1, q0) in [(2.0 * d, 3.0 * e), (d, e)] {
                let discriminant = q1 * q1 - 4.0 * b * q0;
                // Either no real root, or both roots negative (q1 > 0).
                assert!(discriminant < 0.0 || q1 > 0.0, "{family:?}");
            }
        }
    }

    #[test]
    fn missing_inputs_name_their_fields() {
        let missing = |curve: &TimeCurve| -> Vec<String> {
            let error = resolve_curve(curve).unwrap_err();
            assert!(error.is_missing_only(), "{error}");
            error
                .issues()
                .iter()
                .map(|issue| issue.element_path().unwrap_or_default())
                .collect()
        };
        for family in ALL_FAMILIES {
            let curve = TimeCurve {
                family,
                ..TimeCurve::default()
            };
            let expected: Vec<&str> = match family_equation(family) {
                FamilyEquation::DefiniteTime => vec!["function.curve.definiteTimeS"],
                FamilyEquation::InversePower { .. } | FamilyEquation::Rational { .. } => {
                    vec!["function.curve.timeDial"]
                }
                FamilyEquation::I2t => vec![
                    "function.curve.definiteTimeS",
                    "function.curve.referenceMultiple",
                ],
                FamilyEquation::Parametric => vec![
                    "function.curve.timeDial",
                    "function.curve.equation.a",
                    "function.curve.equation.b",
                    "function.curve.equation.p",
                ],
                FamilyEquation::Custom => vec!["function.curve.points"],
            };
            assert_eq!(missing(&curve), expected, "{family:?}");
        }
        // One constant of the parametric equation missing.
        let mut curve = parametric(1.0, 1.0, 0.0, 2.0);
        curve.equation = Some(CurveEquation {
            a: Some(1.0),
            b: None,
            p: Some(2.0),
        });
        assert_eq!(missing(&curve), vec!["function.curve.equation.b"]);
        // The public one-call function reports the same.
        let error = operating_time(&dial_curve(F::SelU3, 1.0), f64::NAN).unwrap_err();
        assert_eq!(error.issues()[0].input, CurveInput::Multiple);
        assert!(!error.is_missing_only());
    }

    #[test]
    fn unusable_values_are_invalid_inputs() {
        let invalid = |curve: &TimeCurve, input: CurveInput| {
            let error = resolve_curve(curve).unwrap_err();
            assert!(!error.is_missing_only(), "{error}");
            assert!(error.concerns(input), "{error}");
        };
        for bad in [0.0, -1.0, f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            invalid(&dial_curve(F::IeeeVeryInverse, bad), CurveInput::TimeDial);
            invalid(&dial_curve(F::GeAnsiVeryInverse, bad), CurveInput::TimeDial);
            invalid(&i2t(1.0, bad), CurveInput::ReferenceMultiple);
            invalid(&parametric(1.0, bad, 0.0, 2.0), CurveInput::EquationA);
            invalid(&parametric(1.0, 1.0, 0.0, bad), CurveInput::EquationP);
        }
        for bad in [-0.001, f64::NAN, f64::INFINITY] {
            invalid(&definite(bad), CurveInput::DefiniteTimeS);
            invalid(&i2t(bad, 6.0), CurveInput::DefiniteTimeS);
            invalid(&parametric(1.0, 1.0, bad, 2.0), CurveInput::EquationB);
        }
        // Zero is a valid definite time and a valid `b`.
        assert!(resolve_curve(&definite(0.0)).is_ok());
        assert!(resolve_curve(&parametric(1.0, 1.0, 0.0, 2.0)).is_ok());
        // Custom: invalid nominal and lower points are both reported.
        let mut curve = custom(&[(2.0, 1.0), (1.5, 2.0)]);
        curve.points_lower = vec![CurvePoint {
            time_s: -1.0,
            multiple: 2.0,
        }];
        let error = resolve_curve(&curve).unwrap_err();
        assert!(error.concerns(CurveInput::Points));
        assert!(error.concerns(CurveInput::PointsLower));
    }

    #[test]
    fn lower_points_above_nominal_points_are_refused() {
        let mut curve = custom(&[(1.5, 100.0), (3.0, 20.0), (10.0, 2.0)]);
        curve.points_lower = vec![
            CurvePoint {
                time_s: 120.0,
                multiple: 1.5,
            },
            CurvePoint {
                time_s: 24.0,
                multiple: 3.0,
            },
        ];
        let error = resolve_curve(&curve).unwrap_err();
        assert!(matches!(
            error.issues()[0],
            CurveIssue {
                input: CurveInput::PointsLower,
                defect: Defect::SlowerThanNominal { .. },
                ..
            }
        ));
        // Below the nominal points: accepted, and available to the
        // tolerance rules.
        curve.points_lower = vec![
            CurvePoint {
                time_s: 80.0,
                multiple: 1.5,
            },
            CurvePoint {
                time_s: 16.0,
                multiple: 3.0,
            },
        ];
        let resolved = resolve_curve(&curve).unwrap();
        assert_eq!(
            resolved.custom_points_lower().map(|c| c.points().len()),
            Some(2)
        );
        assert_eq!(resolved.custom_points().map(|c| c.points().len()), Some(3));
    }

    #[test]
    fn invalid_multiples_are_typed_errors() {
        let resolved = resolve_curve(&dial_curve(F::IecStandardInverse, 0.3)).unwrap();
        for bad in [-0.5, f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            let error = resolved.time_at(bad).unwrap_err();
            assert_eq!(error.issues()[0].input, CurveInput::Multiple);
        }
        // The largest finite multiple is evaluated without a non-finite
        // result and is not faster than the limit time. With the exponents
        // 1 and 2 and with the GE equations the limit time is reached
        // there; with the exponents 0.02 and 0.04 it is not (M^0.02 is
        // only 1.5e6 at the largest number).
        for family in ALL_FAMILIES {
            let (curve, reaches_limit) = match family_equation(family) {
                FamilyEquation::InversePower { p, .. } => (dial_curve(family, 3.0), p >= 1.0),
                FamilyEquation::Rational { .. } => (dial_curve(family, 3.0), true),
                _ => continue,
            };
            let resolved = resolve_curve(&curve).unwrap();
            let t = resolved
                .time_at(f64::MAX)
                .unwrap()
                .operation
                .time_s()
                .unwrap();
            let limit = resolved.limit_time_s();
            assert!(t.is_finite() && t >= limit, "{family:?}");
            if reaches_limit {
                assert!((t - limit).abs() <= 1e-12 * (1.0 + t), "{family:?}");
            }
        }
    }

    #[test]
    fn overflow_is_a_typed_error_not_infinity() {
        // A time dial so large that the product is not representable.
        let resolved = resolve_curve(&dial_curve(F::IecLongTimeInverse, 1e300)).unwrap();
        let error = resolved.time_at(1.0000001).unwrap_err();
        assert_eq!(
            error.issues()[0],
            CurveIssue {
                input: CurveInput::TimeDial,
                index: None,
                coordinate: None,
                defect: Defect::NotRepresentable
            }
        );
        // An exponent so small that M^p - 1 is zero in floating point.
        let resolved = resolve_curve(&parametric(1.0, 1.0, 0.0, 1e-320)).unwrap();
        assert!(resolved.time_at(1.5).is_err());
        // i2t with a reference multiple so large that the square overflows.
        let resolved = resolve_curve(&i2t(1.0, 1e200)).unwrap();
        assert!(resolved.time_at(2.0).is_err());
        let resolved = resolve_curve(&i2t(0.0, 1e200)).unwrap();
        assert_eq!(resolved.time_at(2.0).unwrap().operation.time_s(), Some(0.0));
        // A parametric curve whose limit time TD x b is not representable
        // is refused when it is resolved.
        let error = resolve_curve(&parametric(1.5, 1.0, f64::MAX, 2.0)).unwrap_err();
        assert_eq!(
            error.issues(),
            [CurveIssue {
                input: CurveInput::TimeDial,
                index: None,
                coordinate: None,
                defect: Defect::NotRepresentable
            }]
        );
        assert!(!error.is_missing_only());
        // The same constants with a time dial that keeps the product
        // finite are accepted: 0.5 x MAX is representable.
        let resolved = resolve_curve(&parametric(0.5, 1.0, f64::MAX, 2.0)).unwrap();
        assert_eq!(resolved.limit_time_s(), 0.5 * f64::MAX);
    }

    #[test]
    fn element_without_a_curve() {
        for kind in [
            OvercurrentKind::Instantaneous50,
            OvercurrentKind::TripUnitInstantaneous,
        ] {
            let resolved = resolve_element_curve(None, Some(kind)).unwrap();
            assert!(resolved.is_instantaneous());
            assert_eq!(
                resolved.time_at(1.2).unwrap().operation,
                Operation::Operates { time_s: 0.0 }
            );
            assert_eq!(
                resolved.time_at(1.0).unwrap().operation,
                Operation::DoesNotOperate
            );
        }
        for kind in [
            Some(OvercurrentKind::Time51),
            Some(OvercurrentKind::TripUnitLongTime),
            Some(OvercurrentKind::TripUnitShortTime),
            None,
        ] {
            let error = resolve_element_curve(None, kind).unwrap_err();
            assert!(error.is_missing_only());
            assert_eq!(
                error.issues()[0].element_path().as_deref(),
                Some("function.curve")
            );
        }
        // An entered curve is used whatever the kind; a definite-time
        // curve without its time is a missing input even on a 50 element.
        let entered = TimeCurve::default();
        let error = resolve_element_curve(Some(&entered), Some(OvercurrentKind::Instantaneous50))
            .unwrap_err();
        assert_eq!(
            error.issues()[0].element_path().as_deref(),
            Some("function.curve.definiteTimeS")
        );
    }

    #[test]
    fn time_at_current_compares_the_currents() {
        let resolved = resolve_curve(&dial_curve(F::IeeeVeryInverse, 1.0)).unwrap();
        // 2000 A on a 1000 A pickup: M = 2.
        let reading = resolved.time_at_current(2000.0, 1000.0).unwrap();
        assert_eq!(reading.multiple, 2.0);
        assert_close(
            reading.operation.time_s().unwrap(),
            19.61 / 3.0 + 0.491,
            "at current",
        );
        assert_eq!(
            resolved.time_at_current(1000.0, 1000.0).unwrap().operation,
            Operation::DoesNotOperate
        );
        assert_eq!(
            resolved.time_at_current(0.0, 1000.0).unwrap().operation,
            Operation::DoesNotOperate
        );
        // The smallest current above the pickup operates, with a finite
        // time.
        for pickup in [1.0_f64, 1.9999, 3.0, 4999.999, 1e-3] {
            let current = f64::from_bits(pickup.to_bits() + 1);
            let reading = resolved.time_at_current(current, pickup).unwrap();
            assert!(reading.multiple > 1.0);
            assert!(reading.operation.time_s().is_some_and(f64::is_finite));
        }
        for (current, pickup) in [
            (f64::NAN, 1.0),
            (-1.0, 1.0),
            (1.0, 0.0),
            (1.0, -1.0),
            (1.0, f64::NAN),
            (f64::MAX, 1e-300),
        ] {
            assert!(resolved.time_at_current(current, pickup).is_err());
        }
    }

    #[test]
    fn operation_comparison_is_not_strict() {
        assert!(Operation::DoesNotOperate.is_no_faster_than(900.0));
        assert!(Operation::Operates { time_s: 7.0 }.is_no_faster_than(7.0));
        assert!(!Operation::Operates { time_s: 6.999 }.is_no_faster_than(7.0));
        assert_eq!(Operation::DoesNotOperate.time_s(), None);
    }

    #[test]
    fn formulas_are_those_of_section_14_1() {
        let formula = |curve: &TimeCurve| resolve_curve(curve).unwrap().law().formula();
        assert_eq!(
            formula(&dial_curve(F::IeeeVeryInverse, 1.0)),
            "t = TD x (a / (M^p - 1) + b)"
        );
        assert_eq!(
            formula(&dial_curve(F::GeIacInverse, 1.0)),
            "t = TD x (A + B/(M - C) + D/(M - C)^2 + E/(M - C)^3)"
        );
        assert_eq!(
            formula(&i2t(1.0, 6.0)),
            "t = definiteTimeS x (referenceMultiple / M)^2"
        );
        assert_eq!(formula(&definite(1.0)), "t = definiteTimeS");
        assert!(formula(&custom(&[(2.0, 1.0)])).contains("log-log"));
    }
}
