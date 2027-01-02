//! Operating time of every curve family: architecture 14.1.

use crate::calc::compare::is_above;
use crate::calc::math;
use crate::model::{CurveFamily, OvercurrentKind, TimeCurve};

use super::custom::{CustomCurve, CustomReading};
use super::error::{
    check_argument, CurveError, CurveInput, CurveIssue, Defect, Issues, ValueRange,
};

/// The equation of a curve family as written in the table of architecture
/// 14.1, with its constants. `M` is the multiple of pickup, `TD` the time
/// dial; times are in seconds.
#[derive(Debug, Clone, Copy, PartialEq)]
enum FamilyEquation {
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
fn family_equation(family: CurveFamily) -> FamilyEquation {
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
        /// The delay `definiteTimeS`, in seconds, from 0 to 1 000 000.
        delay_s: f64,
    },
    /// `t = TD x (a / (M^p - 1) + b)`: the IEEE, IEC and SEL families
    /// with the constants of architecture 14.1, and the `parametric`
    /// family with the constants entered.
    InversePower {
        /// The time dial `TD` as entered, greater than 0 and at most
        /// 10 000, without unit.
        time_dial: f64,
        /// Constant `a`, greater than 0 and at most 100 000, in seconds
        /// per unit of time dial.
        a: f64,
        /// Constant `b`, from 0 to 100 000, in seconds per unit of time
        /// dial.
        b: f64,
        /// Exponent `p`, from 0.001 to 100, without unit.
        p: f64,
    },
    /// `t = TD x (A + B/(M - C) + D/(M - C)^2 + E/(M - C)^3)` with the
    /// constants of a GE IAC or GE ANSI family.
    Rational {
        /// The time dial `TD` as entered, greater than 0 and at most
        /// 10 000, without unit.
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
        /// seconds, greater than 0 and at most 1 000 000.
        reference_time_s: f64,
        /// `referenceMultiple`: the multiple of pickup at which the time
        /// is `reference_time_s`, greater than 0 and at most 1000.
        reference_multiple: f64,
    },
    /// Points entered by the user (family `custom`).
    Points {
        /// The nominal curve, from `points`.
        nominal: CustomCurve,
        /// The fastest points of architecture 14.2, from `pointsLower`;
        /// `None` when that list is empty. Nowhere slower than `nominal`
        /// over the multiples that both lists cover (architecture 19.3,
        /// item 4).
        lower: Option<CustomCurve>,
    },
}

/// Whether and when an element operates at a current (architecture 14.1
/// and 14.2).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Operation {
    /// The element does not operate at this current: the multiple is at or
    /// below 1 (nominal curve), or the current is at or below the lowest
    /// pickup (fastest curve), equality being that of architecture 10.2.
    /// The operating time is infinite; it is never represented by a number.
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

/// A time curve ready to be evaluated: its law with every input checked
/// (architecture 14.1). Built by [`resolve_element_curve`];
/// cannot hold an unusable value.
#[derive(Debug, Clone, PartialEq)]
pub struct ResolvedCurve {
    law: CurveLaw,
    /// [`is_extremely_inverse`] of the curve as entered: the law does not
    /// keep the family.
    extremely_inverse: bool,
}

/// True when the curve is of an extremely inverse family, the families
/// Exclusion 6 applies to (architecture 15): `ieeeExtremelyInverse`,
/// `iecExtremelyInverse`, `selU4`, `geIacExtremelyInverse`,
/// `geAnsiExtremelyInverse`, or `parametric` with `p = 2`.
pub fn is_extremely_inverse(curve: &TimeCurve) -> bool {
    match curve.family {
        CurveFamily::IeeeExtremelyInverse
        | CurveFamily::IecExtremelyInverse
        | CurveFamily::SelU4
        | CurveFamily::GeIacExtremelyInverse
        | CurveFamily::GeAnsiExtremelyInverse => true,
        CurveFamily::Parametric => curve
            .equation
            .as_ref()
            .is_some_and(|equation| equation.p == Some(2.0)),
        _ => false,
    }
}

/// Checks the inputs of `curve` for its family and returns the curve ready
/// to be evaluated (architecture 14.1; ranges of architecture 19.3, items
/// 4 and 9).
///
/// Needed per family: `definiteTime`: `definiteTimeS`; equation families:
/// `timeDial`; `i2t`: `definiteTimeS`, greater than 0 (a rule between
/// fields: an `i2t` curve of 0 s is no curve), and `referenceMultiple`;
/// `parametric`: `timeDial` and `equation.a`, `.b`, `.p`; `custom`:
/// `points`, and `pointsLower` when it is not empty, which must nowhere be
/// slower than `points` over the multiples both lists cover. Fields the
/// family does not use are not read.
///
/// The error lists every missing input ([`Defect::Missing`]) and every
/// entered value that is not usable, each with its field. A value of a
/// field that the family does not read is not examined here: its range is
/// the business of the general field validation of architecture 19.3,
/// item 1.
///
/// Every range has an upper bound, and the exponent a lower one
/// (architecture 19.3, item 9). With them the time of a resolved curve is
/// a finite number at every multiple above pickup, from the first number
/// above 1 to the largest number: no function of this kernel holds a path
/// for a curve whose time cannot be represented.
pub(super) fn resolve_curve(curve: &TimeCurve) -> Result<ResolvedCurve, CurveError> {
    let mut issues = Issues::new();
    let time_dial = |issues: &mut Issues| {
        issues.required(CurveInput::TimeDial, curve.time_dial, TIME_DIAL_RANGE)
    };
    let law = match family_equation(curve.family) {
        FamilyEquation::DefiniteTime => issues
            .required(
                CurveInput::DefiniteTimeS,
                curve.definite_time_s,
                DEFINITE_TIME_RANGE,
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
            // Architecture 14.1 and 19.3, item 4: the time of an `i2t`
            // curve is greater than 0. An entered 0 is refused; it is not
            // read as an instantaneous element.
            let reference_time_s = issues.required(
                CurveInput::DefiniteTimeS,
                curve.definite_time_s,
                I2T_TIME_RANGE,
            );
            let reference_multiple = issues.required(
                CurveInput::ReferenceMultiple,
                curve.reference_multiple,
                REFERENCE_MULTIPLE_RANGE,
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
            // The ranges of the catalogue (architecture 19.3, item 9):
            // a > 0, b >= 0, p >= 0.001, each with its upper bound. With
            // them the time is positive and falls as the current rises,
            // which the tolerance rules of 14.2 and the search of `I_op`
            // rest on.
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
            // Architecture 19.3, item 4: the fastest points are nowhere
            // slower than the points of the curve. A list that is slower
            // would favour every test that reads it, and is refused.
            if let (Some(nominal), Some(Some(lower))) = (&nominal, &lower) {
                if let Some(multiple) = first_multiple_slower(nominal, lower) {
                    issues.push(CurveIssue::new(
                        CurveInput::PointsLower,
                        Defect::SlowerThanPoints { multiple },
                    ));
                }
            }
            nominal
                .zip(lower)
                .map(|(nominal, lower)| CurveLaw::Points { nominal, lower })
        }
    };
    let resolved = law.map(|law| ResolvedCurve {
        law,
        extremely_inverse: is_extremely_inverse(curve),
    });
    issues.finish(resolved, CurveInput::Curve)
}

/// The first multiple of pickup at which the fastest points `lower` are
/// slower than the points `nominal` of the same curve, `None` when they
/// are nowhere slower (architecture 19.3, item 4).
///
/// The two lists are compared over the multiples that both cover, from the
/// first to the last point of each: at the multiple of every point of
/// either list that lies inside the other list, the time read from `lower`
/// must not be greater than the time read from `nominal`. Between two such
/// multiples both lists are straight lines on log-log axes, so the points
/// decide. Outside the common multiples nothing is compared: there one of
/// the two is read by a convention of architecture 14.1 (the time of the
/// first point held, 0 s above the last point), which says nothing about
/// the relay. Times equal by the rule of architecture 10.2 are not slower.
fn first_multiple_slower(nominal: &CustomCurve, lower: &CustomCurve) -> Option<f64> {
    let covers = |list: &CustomCurve, multiple: f64| {
        list.first().multiple <= multiple && multiple <= list.last().multiple
    };
    let mut multiples: Vec<f64> = nominal
        .points()
        .iter()
        .map(|point| point.multiple)
        .filter(|multiple| covers(lower, *multiple))
        .chain(
            lower
                .points()
                .iter()
                .map(|point| point.multiple)
                .filter(|multiple| covers(nominal, *multiple)),
        )
        .collect();
    multiples.sort_by(f64::total_cmp);
    multiples
        .into_iter()
        .find(|multiple| is_above(lower.read(*multiple).0, nominal.read(*multiple).0))
}

/// Range of `timeDial` (catalogue): 0 to 10 000. A time dial of 0 is a
/// setting of relays whose dial is a multiplier (architecture 14.1): the
/// time is 0 s at every multiple above pickup.
const TIME_DIAL_RANGE: ValueRange = ValueRange::NON_NEGATIVE.up_to(10_000.0);
/// Range of `definiteTimeS`, seconds (catalogue): 0 to 1 000 000.
const DEFINITE_TIME_RANGE: ValueRange = ValueRange::NON_NEGATIVE.up_to(1_000_000.0);
/// Range of `definiteTimeS` of an `i2t` curve, seconds: the range of the
/// catalogue without the 0 (architecture 19.3, item 4).
const I2T_TIME_RANGE: ValueRange = ValueRange::POSITIVE.up_to(1_000_000.0);
/// Range of `referenceMultiple` of an `i2t` curve (catalogue): greater
/// than 0, at most 1000.
const REFERENCE_MULTIPLE_RANGE: ValueRange = ValueRange::POSITIVE.up_to(1000.0);
/// Range of `equation.a` of a `parametric` curve (catalogue): greater than
/// 0, at most 100 000.
const PARAMETRIC_A: ValueRange = ValueRange::POSITIVE.up_to(100_000.0);
/// Range of `equation.b` of a `parametric` curve (catalogue): 0 to
/// 100 000.
const PARAMETRIC_B: ValueRange = ValueRange::NON_NEGATIVE.up_to(100_000.0);
/// Range of `equation.p` of a `parametric` curve (catalogue): 0.001 to
/// 100.
const PARAMETRIC_P: ValueRange = ValueRange::at_least(0.001).up_to(100.0);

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
    fn instantaneous() -> Self {
        Self {
            law: CurveLaw::DefiniteTime { delay_s: 0.0 },
            extremely_inverse: false,
        }
    }

    /// The law of the curve with its constants, for the report.
    pub fn law(&self) -> &CurveLaw {
        &self.law
    }

    /// True when the element operates in 0 s at every multiple above
    /// pickup: a definite time of 0 s, or a time dial of 0, which
    /// multiplies the whole time of its family (architecture 14.1).
    pub fn is_instantaneous(&self) -> bool {
        match self.law {
            CurveLaw::DefiniteTime { delay_s } => delay_s == 0.0,
            CurveLaw::InversePower { time_dial, .. } | CurveLaw::Rational { time_dial, .. } => {
                time_dial == 0.0
            }
            _ => false,
        }
    }

    /// True when the nominal points or the fastest points of a `custom`
    /// curve start above 1.1 times pickup: the condition of
    /// `custom-curve-starts-above-pickup` (architecture 14.1, rule 1).
    /// False for every other family.
    pub fn starts_above_pickup(&self) -> bool {
        match &self.law {
            CurveLaw::Points { nominal, lower } => {
                nominal.starts_above_pickup()
                    || lower.as_ref().is_some_and(CustomCurve::starts_above_pickup)
            }
            _ => false,
        }
    }

    /// True when the curve was entered with an extremely inverse family
    /// ([`is_extremely_inverse`]): the families of Exclusion 6
    /// (architecture 15).
    pub(super) fn is_extremely_inverse(&self) -> bool {
        self.extremely_inverse
    }

    /// The fastest points (`pointsLower`) of a `custom` curve when they
    /// are entered; `None` otherwise.
    pub(super) fn custom_points_lower(&self) -> Option<&CustomCurve> {
        match &self.law {
            CurveLaw::Points { lower, .. } => lower.as_ref(),
            _ => None,
        }
    }

    /// Operating time at the multiple of pickup `multiple = I / I_pickup`
    /// (architecture 14.1): no operation for `M <= 1`, otherwise the time
    /// of the family's equation or of the custom points, in seconds. A
    /// multiple equal to 1 by the rule of architecture 10.2 does not
    /// operate.
    ///
    /// Errors: `multiple` not finite or negative.
    pub fn time_at(&self, multiple: f64) -> Result<TimeReading, CurveError> {
        let multiple = check_argument(CurveInput::Multiple, multiple, ValueRange::NON_NEGATIVE)?;
        if !is_above(multiple, 1.0) {
            return Ok(TimeReading {
                multiple,
                operation: Operation::DoesNotOperate,
                custom: None,
            });
        }
        let (time_s, custom) = self.time_above_pickup(multiple);
        Ok(TimeReading {
            multiple,
            operation: Operation::Operates { time_s },
            custom,
        })
    }

    /// Time of the law at a finite multiple above 1, in seconds, and the
    /// reading of a custom curve. The time is a finite number, zero or
    /// greater: the ranges of the inputs see to it (architecture 19.3,
    /// item 9; test `every_time_inside_the_ranges_is_a_finite_number`).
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
                let ratio = reference_multiple / multiple;
                (reference_time_s * (ratio * ratio), None)
            }
            CurveLaw::Points { nominal, .. } => {
                let (time_s, reading) = nominal.read(multiple);
                (time_s, Some(reading))
            }
        }
    }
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
    use crate::catalog::{field_specs, FieldScope};
    use crate::model::{CurveEquation, CurvePoint};
    use CurveFamily as F;

    /// Time in seconds that `law` approaches as the multiple grows without
    /// bound: `TD x b` and `TD x A` for the equation families, the delay
    /// of a definite-time curve, 0 s for `i2t` and for a `custom` curve.
    fn limit_time_of(law: &CurveLaw) -> f64 {
        match law {
            CurveLaw::DefiniteTime { delay_s } => *delay_s,
            CurveLaw::InversePower { time_dial, b, .. } => time_dial * b,
            CurveLaw::Rational { time_dial, a, .. } => time_dial * a,
            CurveLaw::I2t { .. } | CurveLaw::Points { .. } => 0.0,
        }
    }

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

    fn reading(curve: &TimeCurve, multiple: f64) -> TimeReading {
        resolve_curve(curve)
            .expect("usable curve")
            .time_at(multiple)
            .expect("usable multiple")
    }

    fn time(curve: &TimeCurve, multiple: f64) -> f64 {
        reading(curve, multiple)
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
    fn custom_points_are_read_by_the_rules_of_section_14_1() {
        // Line through (2, 10 s) and (4, 2.5 s) on log-log axes: t = 40/M^2.
        let curve = custom(&[(2.0, 10.0), (4.0, 2.5), (10.0, 1.0)]);
        let held = reading(&curve, 1.5);
        assert_eq!(held.operation, Operation::Operates { time_s: 10.0 });
        assert!(matches!(
            held.custom,
            Some(CustomReading::BelowFirstPoint { .. })
        ));
        assert_close(time(&curve, 3.0), 40.0 / 9.0, "custom at 3");
        assert_close(time(&curve, 5.0), 2.0, "custom at 5");
        assert_eq!(time(&curve, 10.0), 1.0);
        let above = reading(&curve, 12.0);
        assert_eq!(above.operation, Operation::Operates { time_s: 0.0 });
        assert!(above.custom.is_some_and(|c| c.is_above_last_point()));
        let within = reading(&curve, 3.0);
        assert!(matches!(within.custom, Some(CustomReading::Between { .. })));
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
            // The last two are 1 by the rule of architecture 10.2: a
            // quotient of two currents that are equal can come out a
            // binary place above 1.
            for multiple in [
                0.0,
                0.5,
                0.999999,
                1.0,
                FIRST_MULTIPLE_ABOVE_PICKUP,
                1.0 + 5e-13,
            ] {
                let below = reading(curve, multiple);
                assert_eq!(below.operation, Operation::DoesNotOperate);
                assert_eq!(below.custom, None);
            }
            let just_above = reading(curve, 1.0 + 1e-9);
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
                let multiple =
                    1.01 * math::exp(math::ln(100.0 / 1.01) * (step as f64 / steps as f64));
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
            // Slower than the time the law approaches, at every multiple.
            assert!(previous > limit_time_of(resolved.law()));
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
                .map(|issue| issue.path().unwrap_or_default())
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
    }

    #[test]
    fn unusable_values_are_invalid_inputs() {
        let invalid = |curve: &TimeCurve, input: CurveInput| {
            let error = resolve_curve(curve).unwrap_err();
            assert!(!error.is_missing_only(), "{error}");
            assert!(
                error.issues().iter().any(|issue| issue.input == input),
                "{error}"
            );
        };
        for bad in [0.0, -1.0, f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            invalid(&i2t(1.0, bad), CurveInput::ReferenceMultiple);
            invalid(&parametric(1.0, bad, 0.0, 2.0), CurveInput::EquationA);
            invalid(&parametric(1.0, 1.0, 0.0, bad), CurveInput::EquationP);
        }
        // A time dial of 0 is a setting (architecture 19.3, item 9); one
        // below 0 or above 10 000, or no number, is not.
        for bad in [
            -5e-324,
            -1.0,
            10_000.000_000_001,
            f64::NAN,
            f64::INFINITY,
            f64::NEG_INFINITY,
        ] {
            invalid(&dial_curve(F::IeeeVeryInverse, bad), CurveInput::TimeDial);
            invalid(&dial_curve(F::GeAnsiVeryInverse, bad), CurveInput::TimeDial);
            invalid(&parametric(bad, 1.0, 0.0, 2.0), CurveInput::TimeDial);
        }
        for bad in [-0.001, f64::NAN, f64::INFINITY] {
            invalid(&definite(bad), CurveInput::DefiniteTimeS);
            invalid(&i2t(bad, 6.0), CurveInput::DefiniteTimeS);
            invalid(&parametric(1.0, 1.0, bad, 2.0), CurveInput::EquationB);
        }
        // Zero is a valid definite time and a valid `b`.
        assert!(resolve_curve(&definite(0.0)).is_ok());
        assert!(resolve_curve(&parametric(1.0, 1.0, 0.0, 2.0)).is_ok());
        // Architecture 14.1 and 19.3, item 4: the time of an `i2t` curve
        // is greater than 0. An entered 0 is refused by name; it is not
        // read as an element that operates without delay.
        for zero in [0.0, -0.0] {
            let error = resolve_curve(&i2t(zero, 6.0)).unwrap_err();
            assert!(!error.is_missing_only());
            assert_eq!(
                error.issues(),
                [CurveIssue::new(
                    CurveInput::DefiniteTimeS,
                    Defect::OutOfRange {
                        value: zero,
                        allowed: I2T_TIME_RANGE
                    }
                )]
            );
        }
        assert!(resolve_curve(&i2t(0.001, 6.0)).is_ok());
        // Custom: invalid nominal and lower points are both reported.
        let mut curve = custom(&[(2.0, 1.0), (1.5, 2.0)]);
        curve.points_lower = vec![CurvePoint {
            time_s: -1.0,
            multiple: 2.0,
        }];
        let error = resolve_curve(&curve).unwrap_err();
        assert!(error
            .issues()
            .iter()
            .any(|issue| issue.input == CurveInput::Points));
        assert!(error
            .issues()
            .iter()
            .any(|issue| issue.input == CurveInput::PointsLower));
    }

    /// Architecture 19.3, item 4: `pointsLower` is nowhere slower than
    /// `points` over the multiples that both lists cover. The expected
    /// times are calculations of my own on the log-log lines (40-digit
    /// decimal, scripts/numbers_lower_points.py of the stage
    /// decide-curves).
    #[test]
    fn lower_points_slower_than_the_points_are_refused() {
        let with_lower = |points: &[(f64, f64)], lower: &[(f64, f64)]| -> TimeCurve {
            let mut curve = custom(points);
            curve.points_lower = lower
                .iter()
                .map(|&(multiple, time_s)| CurvePoint { time_s, multiple })
                .collect();
            curve
        };
        let refused_at = |curve: &TimeCurve| -> f64 {
            let error = resolve_curve(curve).unwrap_err();
            assert!(!error.is_missing_only(), "{error}");
            let [issue] = error.issues() else {
                panic!("one issue expected: {error}");
            };
            assert_eq!(issue.path().as_deref(), Some("function.curve.pointsLower"));
            match issue.defect {
                Defect::SlowerThanPoints { multiple } => multiple,
                other => panic!("unexpected defect {other:?}"),
            }
        };
        let nominal = [(1.5, 100.0), (3.0, 20.0), (10.0, 2.0)];
        // A lower list 20 % faster at every point: accepted.
        let faster = [(1.5, 80.0), (3.0, 16.0), (10.0, 1.6)];
        let resolved = resolve_curve(&with_lower(&nominal, &faster)).unwrap();
        assert_eq!(
            resolved.custom_points_lower().map(|c| c.points().len()),
            Some(3)
        );
        // The same list as the points: equal is not slower.
        assert!(resolve_curve(&with_lower(&nominal, &nominal)).is_ok());
        // The two lists exchanged, the mistake the rule is there for:
        // refused at the first common multiple, 1.5 (100 s against 80 s).
        assert_eq!(refused_at(&with_lower(&faster, &nominal)), 1.5);
        // Slower between the points of the curve. Points (2, 10 s),
        // (4, 2.5 s) are the line t = 40 / M^2: 4.444 s at M = 3, where
        // the lower list states 5 s.
        let line = [(2.0, 10.0), (4.0, 2.5), (10.0, 1.0)];
        assert_eq!(
            refused_at(&with_lower(&line, &[(2.0, 9.0), (3.0, 5.0), (10.0, 0.9)])),
            3.0
        );
        assert!(resolve_curve(&with_lower(
            &line,
            &[(2.0, 9.0), (3.0, 4.4), (4.0, 2.4), (10.0, 0.9)]
        ))
        .is_ok());
        // Lists that cover different multiples are compared where they
        // overlap, here from 1.1 to 1.5. At 1.1 the points (1.05, 60 s),
        // (1.5, 4 s) give 42.146 s, and a lower list that states 50 s
        // there is slower.
        let short = [(1.05, 60.0), (1.5, 4.0)];
        assert_eq!(
            refused_at(&with_lower(&short, &[(1.1, 50.0), (2.0, 9.0), (10.0, 0.9)])),
            1.1
        );
        assert!(
            resolve_curve(&with_lower(&short, &[(1.1, 42.0), (1.5, 3.9), (10.0, 0.9)])).is_ok()
        );
        // Lists without a common multiple: nothing can be compared, and
        // each list is read as entered.
        assert!(resolve_curve(&with_lower(&short, &[(2.0, 9.0), (10.0, 0.9)])).is_ok());
        // Without `pointsLower` there is none.
        assert!(resolve_curve(&custom(&nominal))
            .unwrap()
            .custom_points_lower()
            .is_none());
    }

    #[test]
    fn lower_points_equal_to_the_points_by_the_rule_of_equality_are_not_slower() {
        // Architecture 10.2, table of the other comparisons: the time of
        // `pointsLower` with the time of `points` is compared by the rule
        // of equality, and at equality the list is not slower. A time
        // one unit in the last place above the time of the points is
        // equal to it; read with a plain "greater than" it would be
        // refused.
        let with_lower = |points: &[(f64, f64)], lower: &[(f64, f64)]| -> TimeCurve {
            let mut curve = custom(points);
            curve.points_lower = lower
                .iter()
                .map(|&(multiple, time_s)| CurvePoint { time_s, multiple })
                .collect();
            curve
        };
        let next = |value: f64| f64::from_bits(value.to_bits() + 1);
        // At a point of both lists.
        let points = [(2.0, 8.0), (4.0, 2.0)];
        assert!(next(8.0) > 8.0);
        let resolved = resolve_curve(&with_lower(&points, &[(2.0, next(8.0)), (4.0, 2.0)]))
            .expect("equal is not slower");
        assert_eq!(
            resolved.custom_points_lower().map(|c| c.points().len()),
            Some(2)
        );
        // Between two points of `points`: the line t = 40 / M^2 through
        // (2, 10 s) and (4, 2.5 s) is read at M = 3, and the lower list
        // states one unit in the last place more than that reading.
        let line = [(2.0, 10.0), (4.0, 2.5)];
        let read = match reading(&custom(&line), 3.0).operation {
            Operation::Operates { time_s } => time_s,
            other => panic!("{other:?}"),
        };
        assert!((read - 40.0 / 9.0).abs() < 1e-14, "{read}");
        assert!(resolve_curve(&with_lower(
            &line,
            &[(2.0, 9.0), (3.0, next(read)), (4.0, 2.4)]
        ))
        .is_ok());
        // One part in 10^9 more is slower, and is refused at that multiple.
        let error = resolve_curve(&with_lower(
            &line,
            &[(2.0, 9.0), (3.0, read * (1.0 + 1e-9)), (4.0, 2.4)],
        ))
        .unwrap_err();
        let [issue] = error.issues() else {
            panic!("one issue expected: {error}");
        };
        assert_eq!(issue.defect, Defect::SlowerThanPoints { multiple: 3.0 });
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
            let limit = limit_time_of(resolved.law());
            assert!(t.is_finite() && t >= limit, "{family:?}");
            if reaches_limit {
                assert!((t - limit).abs() <= 1e-12 * (1.0 + t), "{family:?}");
            }
        }
    }

    /// The curves that used to overflow are refused by the range of the
    /// field at fault (architecture 19.3, item 9), each by name: no curve
    /// whose time cannot be represented is resolved.
    #[test]
    fn values_beyond_the_ranges_are_refused_by_name() {
        let refused = |curve: &TimeCurve, input: CurveInput, value: f64| {
            let error = resolve_curve(curve).unwrap_err();
            assert!(!error.is_missing_only(), "{error}");
            let [issue] = error.issues() else {
                panic!("one issue expected: {error}");
            };
            assert_eq!(issue.input, input);
            assert!(
                matches!(issue.defect, Defect::OutOfRange { value: found, .. } if found == value),
                "{error}"
            );
        };
        // A time dial so large that the time was not representable.
        refused(
            &dial_curve(F::IecLongTimeInverse, 1e300),
            CurveInput::TimeDial,
            1e300,
        );
        // An exponent so small that M^p - 1 was zero in floating point.
        refused(
            &parametric(1.0, 1.0, 0.0, 1e-320),
            CurveInput::EquationP,
            1e-320,
        );
        // A reference multiple whose square overflowed.
        refused(&i2t(1.0, 1e200), CurveInput::ReferenceMultiple, 1e200);
        // A constant `b` whose product with the time dial overflowed.
        refused(
            &parametric(1.5, 1.0, f64::MAX, 2.0),
            CurveInput::EquationB,
            f64::MAX,
        );
        // The bounds themselves are inside the ranges; the next number
        // beyond each is not.
        let above = |value: f64| f64::from_bits(value.to_bits() + 1);
        let below = |value: f64| f64::from_bits(value.to_bits() - 1);
        assert!(resolve_curve(&dial_curve(F::IeeeVeryInverse, 10_000.0)).is_ok());
        refused(
            &dial_curve(F::IeeeVeryInverse, above(10_000.0)),
            CurveInput::TimeDial,
            above(10_000.0),
        );
        assert!(resolve_curve(&definite(1_000_000.0)).is_ok());
        refused(
            &definite(above(1_000_000.0)),
            CurveInput::DefiniteTimeS,
            above(1_000_000.0),
        );
        assert!(resolve_curve(&i2t(1_000_000.0, 1000.0)).is_ok());
        refused(
            &i2t(10.0, above(1000.0)),
            CurveInput::ReferenceMultiple,
            above(1000.0),
        );
        assert!(resolve_curve(&parametric(1.0, 100_000.0, 100_000.0, 100.0)).is_ok());
        assert!(resolve_curve(&parametric(1.0, 1.0, 0.0, 0.001)).is_ok());
        refused(
            &parametric(1.0, above(100_000.0), 0.0, 2.0),
            CurveInput::EquationA,
            above(100_000.0),
        );
        refused(
            &parametric(1.0, 1.0, above(100_000.0), 2.0),
            CurveInput::EquationB,
            above(100_000.0),
        );
        refused(
            &parametric(1.0, 1.0, 0.0, above(100.0)),
            CurveInput::EquationP,
            above(100.0),
        );
        refused(
            &parametric(1.0, 1.0, 0.0, below(0.001)),
            CurveInput::EquationP,
            below(0.001),
        );
    }

    /// Architecture 19.3, item 9: with the ranges of the catalogue the
    /// time of every curve is a finite number, zero or greater, at every
    /// multiple above pickup, so that no function of the kernel holds a
    /// path for a time that cannot be represented. Tried at the corners of
    /// the ranges, where the time is largest and smallest, from the first
    /// number above 1 to the largest number.
    ///
    /// The largest time is that of the equation at the first number above
    /// 1, `M = 1 + 2.2e-16`, with the largest time dial and constants and
    /// the smallest exponent: `M^p - 1 = 0.001 x 2.2e-16`, so that the
    /// time is `10^4 x 10^5 / 2.2e-19 = 4.5e27 s` (a calculation of my
    /// own), far below the largest number, 1.8e308.
    #[test]
    fn every_time_inside_the_ranges_is_a_finite_number() {
        let multiples = [
            FIRST_MULTIPLE_ABOVE_PICKUP,
            1.0 + 1e-12,
            1.03,
            2.0,
            1000.0,
            1e102,
            1e103,
            1e300,
            f64::MAX,
        ];
        let tiny = f64::MIN_POSITIVE;
        let mut curves = Vec::new();
        for time_dial in [tiny, 10_000.0] {
            for family in ALL_FAMILIES {
                match family_equation(family) {
                    FamilyEquation::InversePower { .. } | FamilyEquation::Rational { .. } => {
                        curves.push(dial_curve(family, time_dial));
                    }
                    _ => {}
                }
            }
            for a in [tiny, 100_000.0] {
                for b in [0.0, 100_000.0] {
                    for p in [0.001, 0.02, 1.0, 2.0, 3.0, 100.0] {
                        curves.push(parametric(time_dial, a, b, p));
                    }
                }
            }
        }
        for reference_time_s in [tiny, 1_000_000.0] {
            for reference_multiple in [tiny, 1000.0] {
                curves.push(i2t(reference_time_s, reference_multiple));
            }
        }
        curves.push(definite(1_000_000.0));
        curves.push(custom(&[(1.0 + f64::EPSILON, 1_000_000.0), (1000.0, tiny)]));
        let mut largest: f64 = 0.0;
        for curve in &curves {
            let resolved = resolve_curve(curve).expect("inside the ranges");
            for multiple in multiples {
                let (time_s, _) = resolved.time_above_pickup(multiple);
                assert!(
                    time_s.is_finite() && time_s >= 0.0,
                    "{curve:?} at {multiple:e}: {time_s:e}"
                );
                largest = largest.max(time_s);
                // The time read through the public function is the same,
                // from the first multiple that is above 1 by the rule of
                // architecture 10.2.
                if is_above(multiple, 1.0) {
                    assert_eq!(
                        resolved.time_at(multiple).unwrap().operation,
                        Operation::Operates { time_s }
                    );
                }
            }
        }
        assert!(largest > 4.4e27 && largest < 4.6e27, "{largest:e}");
    }

    /// `M^p - 1` is given up to the largest number. A `parametric` curve
    /// with p = 3 read at M = 1e102: M^3 - 1 = 1e306 is representable,
    /// although its product with 3 ln M, an intermediate value of the
    /// calculation, is not. With the largest time dial and constant `a`
    /// of the ranges, 10 000 and 100 000 s, and b = 0 the time is
    /// 1e9 / 1e306 = 1e-297 s, not 0 s. The tolerance is that of a power
    /// with an exponent of 704: one part in 10^12.
    #[test]
    fn the_power_is_given_up_to_the_largest_number() {
        let curve = parametric(10_000.0, 100_000.0, 0.0, 3.0);
        let time_s = time(&curve, 1e102);
        assert!(
            ((time_s - 1e-297) / 1e-297).abs() < 1e-12,
            "actual {time_s:e}"
        );
        // Above the largest number the power is infinite and the time is
        // the one the curve approaches, here 0 s.
        assert_eq!(time(&curve, 1e103), 0.0);
    }

    /// The kernel reads each value against the range of its field in the
    /// catalogue (architecture 19.3, item 9), so that a value the
    /// catalogue refuses is never used and a value it accepts is never
    /// refused. For an `i2t` curve the time is greater than 0 by the rule
    /// between fields of item 4.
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
        assert_eq!(range_of("function.curve.timeDial"), TIME_DIAL_RANGE);
        assert_eq!(
            range_of("function.curve.definiteTimeS"),
            DEFINITE_TIME_RANGE
        );
        assert_eq!(
            I2T_TIME_RANGE,
            ValueRange {
                min_inclusive: false,
                ..DEFINITE_TIME_RANGE
            }
        );
        assert_eq!(
            range_of("function.curve.referenceMultiple"),
            REFERENCE_MULTIPLE_RANGE
        );
        assert_eq!(range_of("function.curve.equation.a"), PARAMETRIC_A);
        assert_eq!(range_of("function.curve.equation.b"), PARAMETRIC_B);
        assert_eq!(range_of("function.curve.equation.p"), PARAMETRIC_P);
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
            assert_eq!(error.issues()[0].path().as_deref(), Some("function.curve"));
        }
        // An entered curve is used whatever the kind; a definite-time
        // curve without its time is a missing input even on a 50 element.
        let entered = TimeCurve::default();
        let error = resolve_element_curve(Some(&entered), Some(OvercurrentKind::Instantaneous50))
            .unwrap_err();
        assert_eq!(
            error.issues()[0].path().as_deref(),
            Some("function.curve.definiteTimeS")
        );
    }

    /// CURVES-06. A delay entered as -0.0 is 0, bit for bit.
    #[test]
    fn negative_zero_is_read_as_zero() {
        let resolved = resolve_curve(&definite(-0.0)).unwrap();
        assert!(resolved.is_instantaneous());
        let time_s = resolved.time_at(2.0).unwrap().operation.time_s().unwrap();
        assert_eq!(time_s.to_bits(), 0.0_f64.to_bits());
        let reading = resolved.time_at(-0.0).unwrap();
        assert_eq!(reading.multiple.to_bits(), 0.0_f64.to_bits());
    }

    /// Architecture 14.1 and 19.3, item 9: a time dial of 0 is a setting
    /// of relays whose dial multiplies the time (0.00 to 600.00 on one
    /// family of relays). The time of every family with a dial is then
    /// 0 s at every multiple above pickup, the element operates without
    /// delay, and at pickup and below it does not operate. The field rule
    /// refused the setting before, and the element was `Incomplete`.
    #[test]
    fn a_time_dial_of_zero_operates_without_delay() {
        let families = [
            F::IeeeModeratelyInverse,
            F::IeeeVeryInverse,
            F::IeeeExtremelyInverse,
            F::IecStandardInverse,
            F::IecLongTimeInverse,
            F::SelU1,
            F::SelU5,
            F::GeIacInverse,
            F::GeIacVeryInverse,
            F::GeAnsiNormallyInverse,
            F::GeAnsiVeryInverse,
        ];
        let mut curves: Vec<TimeCurve> = Vec::new();
        for zero in [0.0, -0.0] {
            curves.extend(families.iter().map(|family| dial_curve(*family, zero)));
            curves.push(parametric(zero, 100_000.0, 100_000.0, 0.001));
            curves.push(parametric(zero, 28.2, 0.1217, 2.0));
        }
        for curve in &curves {
            let resolved = resolve_curve(curve).unwrap_or_else(|e| panic!("{curve:?}: {e}"));
            assert!(resolved.is_instantaneous(), "{curve:?}");
            // From the first multiple that is above pickup by the rule of
            // architecture 10.2 to the largest number.
            for multiple in [1.000_000_000_01, 1.000_001, 1.5, 20.0, 1.0e300] {
                let time_s = resolved.time_at(multiple).unwrap().operation.time_s();
                assert_eq!(
                    time_s.map(f64::to_bits),
                    Some(0.0_f64.to_bits()),
                    "{curve:?} at {multiple}"
                );
            }
            // The equation itself gives 0 s at the first number above 1,
            // where the time of the family without its dial is largest.
            let (time_s, _) = resolved.time_above_pickup(FIRST_MULTIPLE_ABOVE_PICKUP);
            assert_eq!(time_s.to_bits(), 0.0_f64.to_bits(), "{curve:?}");
            for multiple in [1.0, 0.5, 0.0] {
                assert_eq!(
                    resolved.time_at(multiple).unwrap().operation,
                    Operation::DoesNotOperate,
                    "{curve:?} at {multiple}"
                );
            }
        }
        // The smallest dial above 0 is a delay.
        for curve in [
            dial_curve(F::IecLongTimeInverse, 5e-324),
            dial_curve(F::IeeeVeryInverse, 0.01),
            dial_curve(F::GeAnsiVeryInverse, 0.01),
        ] {
            assert!(!resolve_curve(&curve).unwrap().is_instantaneous());
        }
        // The range of the field is that of the catalogue, 0 included.
        assert_eq!(TIME_DIAL_RANGE, ValueRange::NON_NEGATIVE.up_to(10_000.0));
    }

    /// A definite time of 0.001 s is a delay: only an entered 0 is
    /// instantaneous (architecture 14.1).
    #[test]
    fn only_a_delay_of_zero_is_instantaneous() {
        for delay_s in [5e-324, 0.001, 0.01, 0.1] {
            assert!(!resolve_curve(&definite(delay_s))
                .unwrap()
                .is_instantaneous());
        }
        assert!(resolve_curve(&definite(0.0)).unwrap().is_instantaneous());
        // An i2t curve is a time curve whatever its time; a time of 0 is
        // refused (`unusable_values_are_invalid_inputs`).
        assert!(!resolve_curve(&i2t(5e-324, 6.0)).unwrap().is_instantaneous());
    }

    #[test]
    fn a_custom_curve_that_starts_above_pickup() {
        // Architecture 14.1, rule 1: `points` or `pointsLower` start above
        // 1.1 times pickup.
        let starts = |curve: &TimeCurve| resolve_curve(curve).unwrap().starts_above_pickup();
        assert!(!starts(&custom(&[(1.05, 60.0), (1.5, 4.0)])));
        assert!(!starts(&custom(&[(1.1, 60.0), (1.5, 4.0)])));
        assert!(starts(&custom(&[(2.0, 100.0), (10.0, 1.0)])));
        // The points give 21.8 s at 1.2 times pickup; a fastest point of
        // 20 s there is not slower.
        let mut curve = custom(&[(1.05, 60.0), (1.5, 4.0)]);
        curve.points_lower = vec![CurvePoint {
            time_s: 20.0,
            multiple: 1.2,
        }];
        assert!(starts(&curve));
        assert!(!starts(&dial_curve(F::IeeeVeryInverse, 1.0)));
        assert!(!starts(&definite(0.5)));
    }
}
