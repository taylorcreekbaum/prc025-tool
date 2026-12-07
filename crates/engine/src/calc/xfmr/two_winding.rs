//! Calculated voltage on the low-voltage side of a two-winding GSU: section
//! 8.5 of `docs/architecture.md` (the "b" options 1b, 2b, 7b, 8b, 9b).
//!
//! Circuit: the high-voltage terminal is held at `V_hs` (0.85 per unit,
//! angle 0); the transformer is the series impedance `Z = R + jX`; the
//! complex power `S = P + jQ` leaves the low-voltage terminals toward the
//! transformer. The low-side voltage satisfies
//!
//! ```text
//! V_ls = V_hs + Z x I,    I = conj(S / V_ls)
//! ```
//!
//! Everything is in per unit on one MVA base. Each voltage is in per unit of
//! the voltage base of its own side, so the turns ratio does not appear.

use super::super::complex::Complex;
use super::{finite_complex, positive, ArgumentError};

/// Voltage at the high-voltage terminals of the GSU for the "b" options
/// (section 8.5; PRC-025-2 Table 1): 0.85 per unit of the system nominal
/// voltage. The functions take the voltage as a parameter; this is the value
/// the standard prescribes.
pub const HIGH_SIDE_VOLTAGE_PU: f64 = 0.85;

/// Starting value `V_0` of the standard's iteration (section 8.5): 0.95 per
/// unit of the low-side voltage base.
pub const STANDARD_ITERATION_START_PU: f64 = 0.95;

/// Stopping rule of the standard's iteration (section 8.5): the iteration
/// stops at the first pass with `|V_k+1 - V_k| / V_k` less than this value
/// (one percent, dimensionless, strictly less).
pub const STANDARD_ITERATION_TOLERANCE: f64 = 0.01;

/// Largest number of passes of the standard's iteration (section 8.5).
pub const STANDARD_ITERATION_MAX_PASSES: u32 = 50;

/// Smallest fourth power of the high-side voltage that both methods accept.
/// The value under the square root of the exact method contains `V_hs^4`;
/// below this limit it is close to the smallest numbers of `f64` and is not
/// held with full precision (it can round to zero, which would be read as a
/// solution with a wrong voltage).
const V_HS_FOURTH_MIN: f64 = f64::MIN_POSITIVE / f64::EPSILON;

/// `V_hs^2`, or [`ArgumentError::NotRepresentable`] when `V_hs^4` is too
/// large or too small to be held with full precision (a voltage above about
/// 1e77 or below about 1e-73 per unit).
///
/// With this limit every case that has a solution has
/// `2 Re A + V_hs^2 >= V_hs^2 / 2` (from `sum >= 2 |A| >= -2 Re A`), so the
/// square of that sum is a normal number and the value under the square root
/// keeps its precision.
fn high_side_voltage_squared(v_hs_pu: f64) -> Result<f64, ArgumentError> {
    let square = v_hs_pu * v_hs_pu;
    let fourth = square * square;
    if fourth.is_finite() && fourth >= V_HS_FOURTH_MIN {
        Ok(square)
    } else {
        Err(ArgumentError::NotRepresentable)
    }
}

// ---------------------------------------------------------------------------
// Exact method
// ---------------------------------------------------------------------------

/// Result of the exact method of section 8.5, with the intermediate values
/// the report prints. Powers, impedances and the current are in per unit on
/// the MVA base of the arguments; the high-side voltage is the angle
/// reference.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ExactVoltage {
    /// `S = P + jQ` leaving the low-voltage terminals toward the
    /// transformer, per unit, as given.
    pub s_pu: Complex,
    /// `Z = R + jX` of the transformer, per unit, as given.
    pub z_pu: Complex,
    /// `V_hs`: magnitude of the high-side voltage, per unit of the high-side
    /// voltage base, as given. Its angle is 0.
    pub v_hs_pu: f64,
    /// `A = S x conj(Z)`, per unit: `Re A = PR + QX`, `Im A = QR - PX`.
    pub a: Complex,
    /// `2 Re A + V_hs^2`, per unit squared.
    pub sum: f64,
    /// The value under the square root, `(2 Re A + V_hs^2)^2 - 4 |A|^2`;
    /// zero or greater.
    pub discriminant: f64,
    /// `|V_ls|^2 = [ (2 Re A + V_hs^2) + sqrt(discriminant) ] / 2`, per unit
    /// squared.
    pub v_ls_sq: f64,
    /// `|V_ls|`: magnitude of the low-side voltage, per unit of the low-side
    /// voltage base; the square root of `v_ls_sq`. This is the value that
    /// section 8.5 multiplies by the nominal voltage and the ratios.
    pub v_ls_abs_pu: f64,
    /// `V_ls = (|V_ls|^2 - A) / V_hs`: the low-side voltage as a complex
    /// number, per unit, with the high-side voltage at angle 0.
    pub v_ls_pu: Complex,
    /// Angle of the low-side voltage with respect to the high-side voltage,
    /// degrees; positive when the low side leads (Real Power toward the
    /// Transmission system through a reactance).
    pub angle_deg: f64,
    /// `I = conj(S / V_ls)`: current through the transformer from the low
    /// side to the high side, per unit of the base current, with the
    /// high-side voltage at angle 0.
    pub current_pu: Complex,
}

/// The exact method of section 8.5 could not give a voltage.
#[derive(Debug, Clone, Copy, PartialEq, thiserror::Error)]
pub enum ExactVoltageError {
    /// An argument is not finite or out of range, or a result is not
    /// representable.
    #[error(transparent)]
    Argument(#[from] ArgumentError),
    /// The voltage equation has no solution: the transformer cannot carry
    /// the load at that high-side voltage (section 8.5: diagnostic
    /// `voltage-solution-infeasible`, the option is `NotAvailable`).
    #[error(
        "the voltage equation has no solution: the transformer cannot carry the load at the \
         given high-side voltage (value under the square root: {discriminant})"
    )]
    Infeasible {
        /// `A = S x conj(Z)`, per unit.
        a: Complex,
        /// `2 Re A + V_hs^2`, per unit squared.
        sum: f64,
        /// The value under the square root, `sum^2 - 4 |A|^2`. It is
        /// negative, or `sum` is negative (which implies a negative
        /// discriminant in exact arithmetic).
        discriminant: f64,
    },
}

/// Low-side voltage of a two-winding GSU, exact method (section 8.5, owner
/// decision D5).
///
/// Arguments, all in per unit on one MVA base (section 8.5: the base of the
/// GSU impedance):
/// - `s_pu`: `S = P + jQ` leaving the low-voltage terminals toward the
///   transformer, without the 115 % or 130 % margins. Finite; any sign.
/// - `z_pu`: `Z = R + jX` of the transformer (section 8.4). Finite; any
///   sign, so that the series impedance of a star equivalent can be used.
/// - `v_hs_pu`: magnitude of the voltage at the high-voltage terminals, per
///   unit of the high-side voltage base; finite and greater than zero. The
///   standard prescribes [`HIGH_SIDE_VOLTAGE_PU`].
///
/// Method. With `A = S x conj(Z)`:
///
/// ```text
/// |V_ls|^2 = [ (2 Re A + V_hs^2) + sqrt( (2 Re A + V_hs^2)^2 - 4 |A|^2 ) ] / 2
/// V_ls     = (|V_ls|^2 - A) / V_hs
/// I        = conj(S / V_ls)
/// ```
///
/// This is the solution of `V_ls = V_hs + Z x conj(S / V_ls)` with the
/// larger voltage, the high side at angle 0. A zero under the square root is
/// a solution (the two solutions coincide); a negative value is
/// [`ExactVoltageError::Infeasible`].
///
/// The result carries the complex low-side voltage, its magnitude, the angle
/// between the two voltages, the current and the intermediate values.
pub fn low_side_voltage_exact(
    s_pu: Complex,
    z_pu: Complex,
    v_hs_pu: f64,
) -> Result<ExactVoltage, ExactVoltageError> {
    let s_pu = finite_complex("s_pu.re", "s_pu.im", s_pu)?;
    let z_pu = finite_complex("z_pu.re", "z_pu.im", z_pu)?;
    let v_hs_pu = positive("v_hs_pu", v_hs_pu)?;

    let v_hs_sq = high_side_voltage_squared(v_hs_pu)?;

    let a = s_pu * z_pu.conj();
    let sum = 2.0 * a.re + v_hs_sq;
    let discriminant = sum * sum - 4.0 * a.abs_sq();
    if !(a.is_finite() && sum.is_finite() && discriminant.is_finite()) {
        return Err(ArgumentError::NotRepresentable.into());
    }
    // With V_hs > 0, a negative sum implies a negative discriminant:
    // sum < 0 gives Re A < -V_hs^2 / 2, and the discriminant equals
    // 4 Re A V_hs^2 + V_hs^4 - 4 (Im A)^2 < -V_hs^4. Testing the sum as well
    // keeps a discriminant that rounding has lifted to zero from being read
    // as a solution.
    if discriminant < 0.0 || sum < 0.0 {
        return Err(ExactVoltageError::Infeasible {
            a,
            sum,
            discriminant,
        });
    }

    let v_ls_sq = (sum + discriminant.sqrt()) / 2.0;
    let v_ls_abs_pu = v_ls_sq.sqrt();
    let v_ls_pu = Complex::new((v_ls_sq - a.re) / v_hs_pu, -a.im / v_hs_pu);
    let current_pu = if s_pu == Complex::ZERO {
        Some(Complex::ZERO)
    } else {
        s_pu.checked_div(v_ls_pu).map(Complex::conj)
    };
    let angle_deg = v_ls_pu.arg_deg();

    match current_pu {
        Some(current_pu)
            if v_ls_sq > 0.0
                && v_ls_abs_pu.is_finite()
                && v_ls_pu.is_finite()
                && angle_deg.is_finite() =>
        {
            Ok(ExactVoltage {
                s_pu,
                z_pu,
                v_hs_pu,
                a,
                sum,
                discriminant,
                v_ls_sq,
                v_ls_abs_pu,
                v_ls_pu,
                angle_deg,
                current_pu,
            })
        }
        // Only for magnitudes at the limits of f64 (a quotient overflows).
        _ => Err(ArgumentError::NotRepresentable.into()),
    }
}

// ---------------------------------------------------------------------------
// The standard's iteration
// ---------------------------------------------------------------------------

/// One pass of the standard's iteration (section 8.5), with the intermediate
/// values of the worked example of the standard (Eq. (14) to (17) of the
/// Option 1b example). Voltages in per unit; the products `P X` and `Q X`
/// do not depend on the MVA base.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct IterationPass {
    /// Number of the pass, counted from 1.
    pub pass: u32,
    /// `V_k`: low-side voltage magnitude the pass starts from, per unit
    /// (0.95 for the first pass).
    pub v_start_pu: f64,
    /// `P X / (V_k V_hs)`: sine of the angle, dimensionless.
    pub sine: f64,
    /// `theta_k = asin( P X / (V_k V_hs) )`: angle of the low-side voltage
    /// with respect to the high-side voltage, degrees.
    pub theta_deg: f64,
    /// `cos(theta_k)`, dimensionless.
    pub cos_theta: f64,
    /// `sqrt( V_hs^2 cos^2(theta_k) + 4 Q X )`, per unit.
    pub root: f64,
    /// `V_k+1 = [ V_hs cos(theta_k) + root ] / 2`: low-side voltage
    /// magnitude after the pass, per unit.
    pub v_next_pu: f64,
    /// `|V_k+1 - V_k| / V_k`: the change the stopping rule tests,
    /// dimensionless (0.01 is one percent).
    pub relative_change: f64,
}

/// Result of the standard's iteration (section 8.5): every pass and the
/// voltage of the pass that met the stopping rule.
#[derive(Debug, Clone, PartialEq)]
pub struct StandardIteration {
    /// `P`: real part of the complex power given, per unit.
    pub p_pu: f64,
    /// `Q`: imaginary part of the complex power given, per unit.
    pub q_pu: f64,
    /// `X`: reactance of the transformer, per unit.
    pub x_pu: f64,
    /// `V_hs`: magnitude of the high-side voltage, per unit, as given.
    pub v_hs_pu: f64,
    /// Every pass carried out, in order; at least one, at most
    /// [`STANDARD_ITERATION_MAX_PASSES`]. The last one met the stopping rule.
    pub passes: Vec<IterationPass>,
    /// `|V_ls|`: the result, per unit of the low-side voltage base: `V_k+1`
    /// of the last pass.
    pub v_ls_abs_pu: f64,
    /// Angle `theta_k` of the last pass, degrees: the angle between the
    /// low-side and the high-side voltage used for the result.
    pub theta_deg: f64,
}

/// Why a pass of the standard's iteration has no value (section 8.5 does not
/// name these cases; see the RULE-GAP comment in the iteration).
#[derive(Debug, Clone, Copy, PartialEq, thiserror::Error)]
pub enum IterationFailure {
    /// `|P X / (V_k V_hs)|` is greater than 1: the angle `asin(...)` does
    /// not exist.
    #[error("P X / (V_k V_hs) = {sine} is outside -1 to 1, the angle does not exist")]
    SineOutOfRange {
        /// The quotient `P X / (V_k V_hs)`, dimensionless.
        sine: f64,
    },
    /// `V_hs^2 cos^2(theta_k) + 4 Q X` is negative: the square root does not
    /// exist.
    #[error("the value under the square root, {radicand}, is negative")]
    NegativeRadicand {
        /// The value `V_hs^2 cos^2(theta_k) + 4 Q X`, per unit squared.
        radicand: f64,
    },
    /// `V_k` is zero: the quotient `P X / (V_k V_hs)` does not exist.
    #[error("the voltage of the previous pass is zero")]
    ZeroVoltage,
}

/// The standard's iteration of section 8.5 could not give a voltage.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum StandardIterationError {
    /// An argument is not finite or out of range, or a value of a pass is
    /// not representable.
    #[error(transparent)]
    Argument(#[from] ArgumentError),
    /// The resistance is not zero. Section 8.5: the iteration is used only
    /// when `R = 0`; the caller then uses the exact method and raises
    /// `voltage-iteration-exact-used`.
    #[error(
        "the iteration of the standard applies to a pure reactance only; the resistance is \
         {r_pu} per unit"
    )]
    ResistanceNotZero {
        /// The resistance given, per unit.
        r_pu: f64,
    },
    /// The equations of a pass have no value: the option cannot be
    /// calculated with this method.
    #[error("pass {pass} of the iteration of the standard has no solution: {failure}")]
    Infeasible {
        /// Number of the pass that has no value, counted from 1.
        pass: u32,
        /// Which equation of the pass has no value.
        failure: IterationFailure,
        /// The passes carried out before it, in order.
        completed: Vec<IterationPass>,
    },
    /// The change stayed at or above one percent in every one of the
    /// [`STANDARD_ITERATION_MAX_PASSES`] passes.
    #[error("the iteration of the standard did not reach a change below 1 % within its passes")]
    NotConverged {
        /// Every pass carried out, in order.
        passes: Vec<IterationPass>,
    },
}

/// Low-side voltage of a two-winding GSU by the iteration of the standard
/// with its one-percent stopping rule (section 8.5,
/// `voltageIteration = standardOnePercent`; PRC-025-2, Option 1b example,
/// Eq. (14) to (17)).
///
/// Arguments, all in per unit on one MVA base, as for
/// [`low_side_voltage_exact`]:
/// - `s_pu`: `S = P + jQ` leaving the low-voltage terminals toward the
///   transformer. Finite.
/// - `z_pu`: `Z = R + jX` of the transformer. Finite. The iteration is
///   refused with [`StandardIterationError::ResistanceNotZero`] unless `R`
///   is exactly zero.
/// - `v_hs_pu`: magnitude of the voltage at the high-voltage terminals,
///   finite and greater than zero ([`HIGH_SIDE_VOLTAGE_PU`]).
///
/// Method. Start `V_0 = 0.95`; repeat
///
/// ```text
/// theta_k = asin( P X / (V_k V_hs) )
/// V_k+1   = [ V_hs cos(theta_k) + sqrt( V_hs^2 cos^2(theta_k) + 4 Q X ) ] / 2
/// ```
///
/// and stop at the first `k` with `|V_k+1 - V_k| / V_k < 0.01`; the result
/// is `V_k+1`. At most 50 passes. The change is measured against the
/// previous value and the comparison is strict.
///
/// The result holds every pass. It is a voltage magnitude: the iteration of
/// the standard does not give a complex voltage.
///
/// Accuracy. The stopping rule tests the change of one pass, not the
/// distance to the solution. The passes approach the solution of the exact
/// method from the side of the 0.95 start: the result is below the exact
/// voltage when that voltage is above 0.95 per unit (the Option 1b example:
/// 0.999610 against 0.999615) and above it when the exact voltage is below
/// 0.95 per unit. With `V_hs = 0.85`, `P` up to 1.2 per unit, `Q` from 0 to
/// 2 per unit and `X` up to 0.25 per unit the result is between 0.11 %
/// below and 0.38 % above the exact voltage; outside that region the
/// difference can be larger.
pub fn low_side_voltage_standard_iteration(
    s_pu: Complex,
    z_pu: Complex,
    v_hs_pu: f64,
) -> Result<StandardIteration, StandardIterationError> {
    let s_pu = finite_complex("s_pu.re", "s_pu.im", s_pu)?;
    let z_pu = finite_complex("z_pu.re", "z_pu.im", z_pu)?;
    let v_hs_pu = positive("v_hs_pu", v_hs_pu)?;
    high_side_voltage_squared(v_hs_pu)?;
    if z_pu.re != 0.0 {
        return Err(StandardIterationError::ResistanceNotZero { r_pu: z_pu.re });
    }
    iterate(
        s_pu.re,
        s_pu.im,
        z_pu.im,
        v_hs_pu,
        STANDARD_ITERATION_START_PU,
        STANDARD_ITERATION_TOLERANCE,
        STANDARD_ITERATION_MAX_PASSES,
    )
}

/// The iteration of section 8.5 with its start value, tolerance and largest
/// number of passes as parameters. All arguments are finite, `v_hs_pu` and
/// `start_pu` are greater than zero.
fn iterate(
    p_pu: f64,
    q_pu: f64,
    x_pu: f64,
    v_hs_pu: f64,
    start_pu: f64,
    tolerance: f64,
    max_passes: u32,
) -> Result<StandardIteration, StandardIterationError> {
    let mut passes: Vec<IterationPass> = Vec::new();
    let mut v_k = start_pu;
    for pass in 1..=max_passes {
        // RULE-GAP: section 8.5 does not say what happens when a pass of the
        // standard's iteration has no value: the argument of asin outside
        // -1 to 1, or a negative value under the square root (possible for
        // loads far above the rating of the transformer or for Reactive
        // Power drawn from the system). The pass is reported as infeasible;
        // no voltage is returned, so no setting can pass on it.
        let failure = |failure: IterationFailure, completed: Vec<IterationPass>| {
            Err(StandardIterationError::Infeasible {
                pass,
                failure,
                completed,
            })
        };
        let denominator = v_k * v_hs_pu;
        if denominator == 0.0 {
            return failure(IterationFailure::ZeroVoltage, passes);
        }
        let sine = p_pu * x_pu / denominator;
        if !sine.is_finite() {
            return Err(ArgumentError::NotRepresentable.into());
        }
        if sine.abs() > 1.0 {
            return failure(IterationFailure::SineOutOfRange { sine }, passes);
        }
        let theta = sine.asin();
        let cos_theta = theta.cos();
        let radicand = v_hs_pu * v_hs_pu * cos_theta * cos_theta + 4.0 * q_pu * x_pu;
        if !radicand.is_finite() {
            return Err(ArgumentError::NotRepresentable.into());
        }
        if radicand < 0.0 {
            return failure(IterationFailure::NegativeRadicand { radicand }, passes);
        }
        let root = radicand.sqrt();
        let v_next = (v_hs_pu * cos_theta + root) / 2.0;
        let relative_change = (v_next - v_k).abs() / v_k;
        let theta_deg = theta.to_degrees();
        if !(v_next.is_finite() && relative_change.is_finite() && theta_deg.is_finite()) {
            return Err(ArgumentError::NotRepresentable.into());
        }
        passes.push(IterationPass {
            pass,
            v_start_pu: v_k,
            sine,
            theta_deg,
            cos_theta,
            root,
            v_next_pu: v_next,
            relative_change,
        });
        if relative_change < tolerance {
            return Ok(StandardIteration {
                p_pu,
                q_pu,
                x_pu,
                v_hs_pu,
                passes,
                v_ls_abs_pu: v_next,
                theta_deg,
            });
        }
        v_k = v_next;
    }
    // RULE-GAP: section 8.5 limits the iteration to 50 passes and does not
    // say what the result is when the change is still one percent or more
    // after the last pass. No voltage is returned. (No such case was found
    // in a search with V_hs = 0.85 over P from 0 to 8 per unit, Q from -4 to
    // 8 per unit and X from 0.05 to 0.5 per unit: the iteration stopped
    // within 11 passes or a pass had no value.)
    Err(StandardIterationError::NotConverged { passes })
}

// Reference values are written with all the digits of the independent
// high-precision computation they come from.
#[cfg(test)]
#[allow(clippy::excessive_precision)]
mod tests {
    use super::*;
    use crate::calc::xfmr::{change_base, per_unit_power, transformer_impedance};
    use crate::model::{ImpedanceData, ImpedanceEntry, ResistanceAssumption};
    use serde_json::Value;

    const S1: &str = include_str!("../../../../../spec/examples/S1.json");

    /// The Option 1b example of the standard on the base of the GSU impedance
    /// (section 8.5): generator 903 MVA at 0.85 power factor, 700 MW
    /// reported, GSU 12.14 % on 903 MVA taken as a pure reactance.
    fn example_1b() -> (Complex, Complex) {
        let base = 903.0;
        let p_mw = 700.0;
        let q_mvar = 1.5 * (903.0 * 0.85);
        let s = per_unit_power(p_mw, q_mvar, base).unwrap();
        let z = transformer_impedance(&ImpedanceData {
            base_mva: Some(base),
            entry: ImpedanceEntry::ZOnly {
                z_percent: Some(12.14),
                resistance: Some(ResistanceAssumption::PureReactance),
            },
        })
        .unwrap()
        .z_pu();
        (s, z)
    }

    /// Residual of the voltage equation, `V_ls - V_hs - Z conj(S / V_ls)`.
    fn residual(v_ls: Complex, s: Complex, z: Complex, v_hs: f64) -> f64 {
        (v_ls - Complex::from_real(v_hs) - z * (s / v_ls).conj()).abs()
    }

    /// Impedance of magnitude `z` with the given X/R (`None`: pure reactance).
    fn impedance(z: f64, x_over_r: Option<f64>) -> Complex {
        match x_over_r {
            None => Complex::new(0.0, z),
            Some(x_over_r) => {
                let r = z / (1.0 + x_over_r * x_over_r).sqrt();
                Complex::new(r, r * x_over_r)
            }
        }
    }

    // -- exact method: the example of the standard ------------------------------

    #[test]
    fn exact_method_on_the_option_1b_example() {
        let (s, z) = example_1b();
        assert_eq!(z, Complex::new(0.0, 12.14 / 100.0));
        let v = low_side_voltage_exact(s, z, HIGH_SIDE_VOLTAGE_PU).unwrap();

        // Expected values computed independently with 50-digit decimals from
        // the rectangular form of the equation (scratch script
        // expected_2w.py): y = Im(Z conj S) / V_hs,
        // x = [V_hs + sqrt(V_hs^2 - 4 (y^2 - Re(Z conj S)))] / 2.
        assert!(
            (v.v_ls_abs_pu - 0.999_614_875_184_980_191).abs() < 1e-15,
            "{}",
            v.v_ls_abs_pu
        );
        assert!(
            (v.v_ls_pu.re - 0.993_464_586_695_392_385).abs() < 1e-15,
            "{}",
            v.v_ls_pu.re
        );
        assert!(
            (v.v_ls_pu.im - 0.110_715_914_272_685_819).abs() < 1e-15,
            "{}",
            v.v_ls_pu.im
        );
        assert!(
            (v.angle_deg - 6.359_045_649_310_699).abs() < 1e-12,
            "{}",
            v.angle_deg
        );
        assert!(
            (v.current_pu.re - 0.911_992_704_058_367_5).abs() < 1e-14,
            "{:?}",
            v.current_pu
        );
        assert!(
            (v.current_pu.im + 1.181_751_125_991_700_0).abs() < 1e-14,
            "{:?}",
            v.current_pu
        );
        // Section 8.5: "the exact method gives 0.999615 per unit".
        assert_eq!(format!("{:.6}", v.v_ls_abs_pu), "0.999615");

        // Intermediate values: A = S conj(Z) = QX - j PX for a pure reactance.
        assert!((v.a.re - 1.275 * 0.1214).abs() < 1e-16);
        assert!((v.a.im + (700.0 / 903.0) * 0.1214).abs() < 1e-16);
        assert!((v.sum - (2.0 * 1.275 * 0.1214 + 0.7225)).abs() < 1e-15);
        assert!(v.discriminant > 0.0);
        assert!((v.v_ls_sq - v.v_ls_abs_pu * v.v_ls_abs_pu).abs() < 1e-15);
        assert_eq!((v.s_pu, v.z_pu, v.v_hs_pu), (s, z, 0.85));

        // The complex voltage has the magnitude of the closed form and
        // satisfies the equation; the current delivers S at the low side.
        assert!((v.v_ls_pu.abs() - v.v_ls_abs_pu).abs() < 1e-15);
        assert!(residual(v.v_ls_pu, s, z, 0.85) < 1e-15);
        let delivered = v.v_ls_pu * v.current_pu.conj();
        assert!((delivered - s).abs() < 1e-15);
        // Power balance: P arrives unchanged at the high side (R = 0), and
        // the reactance absorbs |I|^2 X.
        let received = Complex::from_real(0.85) * v.current_pu.conj();
        assert!((received.re - s.re).abs() < 1e-15);
        let absorbed = v.current_pu.abs_sq() * 0.1214;
        assert!((s.im - received.im - absorbed).abs() < 1e-14);
    }

    #[test]
    fn exact_method_does_not_depend_on_the_mva_base() {
        // The standard works the example on a 767.6 MVA base (Eq. (11) to
        // (13)); section 8.5 uses the base of the GSU impedance. The voltage
        // is the same; the per-unit current is not.
        let (s_903, z_903) = example_1b();
        let on_903 = low_side_voltage_exact(s_903, z_903, 0.85).unwrap();
        let s_767 = per_unit_power(700.0, 1.5 * (903.0 * 0.85), 767.6).unwrap();
        let z_767 = change_base(z_903, 903.0, 767.6).unwrap();
        let on_767 = low_side_voltage_exact(s_767, z_767, 0.85).unwrap();
        assert!((on_767.v_ls_abs_pu - on_903.v_ls_abs_pu).abs() < 1e-15);
        assert!((on_767.v_ls_pu - on_903.v_ls_pu).abs() < 1e-15);
        assert!((on_767.angle_deg - on_903.angle_deg).abs() < 1e-12);
        // Current in per unit scales with the inverse of the base.
        let ratio = on_767.current_pu.abs() / on_903.current_pu.abs();
        assert!((ratio - 903.0 / 767.6).abs() < 1e-14);
    }

    #[test]
    fn resistance_raises_the_low_side_voltage_slightly() {
        // Option 1b example with |Z| = 12.14 % held and the X/R ratio
        // lowered (entry zAndXOverR of section 8.4). Expected magnitudes
        // computed independently with 50-digit decimals (expected_2w.py).
        let (s, z_pure) = example_1b();
        let pure = low_side_voltage_exact(s, z_pure, 0.85).unwrap().v_ls_abs_pu;
        // (X/R, |V_ls|, |V_ls| - |V_ls| at R = 0)
        let expected = [
            (100.0, 1.000_579_733_260_789_528, 0.000_964_858_076),
            (48.4, 1.001_589_309_493_316_488, 0.001_974_434_308),
            (40.0, 1.001_994_489_616_801_471, 0.002_379_614_432),
            (30.0, 1.002_763_370_872_062_896, 0.003_148_495_687),
            (20.0, 1.004_263_971_626_264_795, 0.004_649_096_441),
            (10.0, 1.008_461_964_522_098_421, 0.008_847_089_337),
            (5.0, 1.015_454_166_722_956_999, 0.015_839_291_538),
        ];
        let mut previous = pure;
        for (x_over_r, magnitude, rise) in expected {
            let z = transformer_impedance(&ImpedanceData {
                base_mva: Some(903.0),
                entry: ImpedanceEntry::ZAndXOverR {
                    z_percent: Some(12.14),
                    x_over_r: Some(x_over_r),
                },
            })
            .unwrap()
            .z_pu();
            let v = low_side_voltage_exact(s, z, 0.85).unwrap();
            assert!(
                (v.v_ls_abs_pu - magnitude).abs() < 1e-14,
                "X/R {x_over_r}: {}",
                v.v_ls_abs_pu
            );
            assert!(
                (v.v_ls_abs_pu - pure - rise).abs() < 1e-12,
                "X/R {x_over_r}"
            );
            // The voltage rises as X/R falls.
            assert!(v.v_ls_abs_pu > previous, "X/R {x_over_r}");
            previous = v.v_ls_abs_pu;
            assert!(residual(v.v_ls_pu, s, z, 0.85) < 1e-15);
        }
        // Size of the effect: about 0.1 % at X/R = 100, 0.2 % at the typical
        // ratio of the largest transformers (48.4), 0.9 % at X/R = 10. A
        // pure reactance gives the lowest voltage of all.
        let typical = low_side_voltage_exact(s, impedance(0.1214, Some(48.4)), 0.85).unwrap();
        let rise = typical.v_ls_abs_pu / pure - 1.0;
        assert!(rise > 0.0019 && rise < 0.0021, "{rise}");
    }

    // -- exact method: against a direct numerical solution ----------------------

    /// Newton's method on the two real unknowns of
    /// `F(V) = V - V_hs - Z conj(S / V)`, with a Jacobian by central
    /// differences, from the fixed start `1.5 + j0`. No formula of the kernel
    /// is used.
    fn newton(s: Complex, z: Complex, v_hs: f64) -> Option<Complex> {
        let f = |v: Complex| v - Complex::from_real(v_hs) - z * (s / v).conj();
        let mut v = Complex::new(1.5, 0.0);
        for _ in 0..200 {
            let value = f(v);
            let h = 1e-7;
            let dx = (f(v + Complex::new(h, 0.0)) - f(v - Complex::new(h, 0.0))).scale(0.5 / h);
            let dy = (f(v + Complex::new(0.0, h)) - f(v - Complex::new(0.0, h))).scale(0.5 / h);
            let det = dx.re * dy.im - dy.re * dx.im;
            if det == 0.0 || !det.is_finite() {
                return None;
            }
            let step = Complex::new(
                (-value.re * dy.im + value.im * dy.re) / det,
                (-dx.re * value.im + dx.im * value.re) / det,
            );
            v = v + step;
            if !v.is_finite() {
                return None;
            }
            if step.abs() < 1e-14 {
                return Some(v);
            }
        }
        None
    }

    /// Direct numerical solution in rectangular coordinates, without the
    /// quadratic formula. Multiplying the equation by `conj(V)` gives
    /// `|V|^2 - V_hs conj(V) = Z conj(S)`; its imaginary part fixes
    /// `y = Im(Z conj S) / V_hs`, and its real part is
    /// `g(x) = x^2 - V_hs x + y^2 - Re(Z conj S) = 0`, a parabola with its
    /// minimum at `x = V_hs / 2`. There is a solution when the minimum is
    /// not positive; the larger root is found by bisection above the minimum.
    /// Returns `None` when there is no solution.
    fn bisection(s: Complex, z: Complex, v_hs: f64) -> Option<Complex> {
        let b = z * s.conj();
        let y = b.im / v_hs;
        let g = |x: f64| x * x - v_hs * x + y * y - b.re;
        let mut low = v_hs / 2.0;
        if g(low) > 0.0 {
            return None;
        }
        let mut high = v_hs.max(1.0);
        while g(high) <= 0.0 {
            high *= 2.0;
        }
        for _ in 0..200 {
            let middle = 0.5 * (low + high);
            if g(middle) <= 0.0 {
                low = middle;
            } else {
                high = middle;
            }
        }
        Some(Complex::new(0.5 * (low + high), y))
    }

    #[test]
    fn exact_method_agrees_with_direct_numerical_solutions_on_a_grid() {
        let powers_p = [0.0, 0.2, 0.5, 0.775, 1.0, 1.5, 2.5, 4.0];
        let powers_q = [-1.0, -0.4, 0.0, 0.3, 0.8, 1.275, 2.0];
        let magnitudes = [0.02, 0.06, 0.1214, 0.2, 0.35, 0.5];
        let ratios = [None, Some(50.0), Some(10.0), Some(3.0)];
        let voltages = [0.7, 0.85, 1.0, 1.05];

        let (mut feasible, mut infeasible, mut by_newton) = (0, 0, 0);
        for &p in &powers_p {
            for &q in &powers_q {
                for &magnitude in &magnitudes {
                    for &ratio in &ratios {
                        for &v_hs in &voltages {
                            let s = Complex::new(p, q);
                            let z = impedance(magnitude, ratio);
                            let case = format!("S={s:?} Z={z:?} V_hs={v_hs}");
                            let direct = bisection(s, z, v_hs);
                            match low_side_voltage_exact(s, z, v_hs) {
                                Ok(v) => {
                                    feasible += 1;
                                    // The solution satisfies the equation.
                                    assert!(residual(v.v_ls_pu, s, z, v_hs) < 1e-13, "{case}");
                                    assert!(
                                        (v.v_ls_pu.abs() - v.v_ls_abs_pu).abs() < 1e-14,
                                        "{case}"
                                    );
                                    // It is the solution with the larger voltage: the
                                    // product of the two |V|^2 is |A|^2.
                                    assert!(
                                        v.v_ls_sq * v.v_ls_sq >= v.a.abs_sq() * (1.0 - 1e-12),
                                        "{case}"
                                    );
                                    // Bisection finds the same voltage. At a double
                                    // root the position of the root is sensitive to
                                    // rounding as its square root.
                                    let direct = direct
                                        .unwrap_or_else(|| panic!("no direct solution: {case}"));
                                    let tolerance =
                                        if v.discriminant > 1e-9 { 1e-12 } else { 1e-6 };
                                    assert!(
                                        (v.v_ls_pu - direct).abs() < tolerance,
                                        "{case}: {:?} {direct:?}",
                                        v.v_ls_pu
                                    );
                                    // Newton from a fixed start finds it too.
                                    if v.discriminant > 1e-6 {
                                        let found = newton(s, z, v_hs)
                                            .unwrap_or_else(|| panic!("Newton failed: {case}"));
                                        assert!(
                                            (v.v_ls_pu - found).abs() < 1e-9,
                                            "{case}: {:?} {found:?}",
                                            v.v_ls_pu
                                        );
                                        by_newton += 1;
                                    }
                                    // The current is conj(S / V) and the angle is that of V.
                                    assert!(
                                        (v.current_pu - (s / v.v_ls_pu).conj()).abs() < 1e-14,
                                        "{case}"
                                    );
                                    assert!(
                                        (v.angle_deg - v.v_ls_pu.arg_deg()).abs() < 1e-12,
                                        "{case}"
                                    );
                                }
                                Err(ExactVoltageError::Infeasible {
                                    discriminant, sum, ..
                                }) => {
                                    infeasible += 1;
                                    assert!(discriminant < 0.0 || sum < 0.0, "{case}");
                                    // Tolerate a disagreement only where the parabola
                                    // touches zero within rounding.
                                    if let Some(direct) = direct {
                                        let b = z * s.conj();
                                        let depth =
                                            (v_hs / 2.0).powi(2) - (b.im / v_hs).powi(2) + b.re;
                                        assert!(
                                            depth.abs() < 1e-12,
                                            "{case}: direct solution {direct:?}"
                                        );
                                    }
                                }
                                Err(other) => panic!("{case}: {other:?}"),
                            }
                        }
                    }
                }
            }
        }
        // Counts found independently (scratch script explore_2w.py).
        assert_eq!((feasible, infeasible), (4265, 1111));
        assert!(by_newton > 4200, "{by_newton}");
    }

    #[test]
    fn exact_method_near_and_beyond_infeasibility() {
        // For each direction of S and each impedance, the load is scaled up
        // to the limit found by bisection on the direct solver; the kernel
        // must agree just below and just above it.
        let directions = [
            Complex::new(1.0, 0.0),
            Complex::new(1.0, 0.3),
            Complex::new(1.0, -0.3),
            Complex::new(0.2, -1.0),
            Complex::new(0.0, -1.0),
            Complex::new(1.0, 1.5),
        ];
        let impedances = [
            impedance(0.1214, None),
            impedance(0.1214, Some(48.4)),
            impedance(0.3, Some(10.0)),
            impedance(0.05, Some(4.0)),
        ];
        let mut limits_found = 0;
        for &direction in &directions {
            for &z in &impedances {
                for &v_hs in &[0.85, 1.0] {
                    // Find the scale at which the direct solver stops finding a solution.
                    let exists = |scale: f64| bisection(direction.scale(scale), z, v_hs).is_some();
                    let mut high = 1.0;
                    while exists(high) && high < 1e6 {
                        high *= 2.0;
                    }
                    if exists(high) {
                        // No limit in this direction (Reactive Power toward the
                        // system supports the voltage): every load has a solution.
                        let v = low_side_voltage_exact(direction.scale(high), z, v_hs).unwrap();
                        assert!(residual(v.v_ls_pu, direction.scale(high), z, v_hs) < 1e-9 * high);
                        continue;
                    }
                    let mut low = 0.0;
                    for _ in 0..200 {
                        let middle = 0.5 * (low + high);
                        if exists(middle) {
                            low = middle;
                        } else {
                            high = middle;
                        }
                    }
                    limits_found += 1;
                    let limit = low;
                    let case = format!("direction {direction:?} Z {z:?} V_hs {v_hs} limit {limit}");

                    // Just below the limit: a solution, close to the double root.
                    let s = direction.scale(limit * (1.0 - 1e-9));
                    let v = low_side_voltage_exact(s, z, v_hs)
                        .unwrap_or_else(|e| panic!("{case}: {e:?}"));
                    assert!(residual(v.v_ls_pu, s, z, v_hs) < 1e-12, "{case}");
                    assert!(
                        v.discriminant >= 0.0 && v.discriminant < 1e-6,
                        "{case}: {}",
                        v.discriminant
                    );
                    let direct = bisection(s, z, v_hs).unwrap();
                    assert!((v.v_ls_pu - direct).abs() < 1e-6, "{case}");
                    // At the limit the two solutions coincide: |V_ls|^2 = |A|.
                    assert!((v.v_ls_sq / v.a.abs() - 1.0).abs() < 1e-3, "{case}");

                    // Well below: a solution.
                    assert!(
                        low_side_voltage_exact(direction.scale(limit * 0.5), z, v_hs).is_ok(),
                        "{case}"
                    );

                    // Just above and far above the limit: infeasible.
                    for factor in [1.0 + 1e-9, 1.01, 2.0, 100.0] {
                        let s = direction.scale(limit * factor);
                        match low_side_voltage_exact(s, z, v_hs) {
                            Err(ExactVoltageError::Infeasible {
                                a,
                                sum,
                                discriminant,
                            }) => {
                                assert!(discriminant < 0.0 || sum < 0.0, "{case} x {factor}");
                                assert_eq!(a, s * z.conj());
                                assert!(
                                    (sum - (2.0 * a.re + v_hs * v_hs)).abs()
                                        < 1e-12 * sum.abs().max(1.0)
                                );
                            }
                            other => panic!("{case} x {factor}: {other:?}"),
                        }
                    }
                }
            }
        }
        assert!(limits_found >= 30, "{limits_found}");
    }

    #[test]
    fn exact_method_at_the_limit_of_a_pure_reactance() {
        // Real Power only through a pure reactance: the limit is
        // P X = V_hs^2 / 2, where the angle between the voltages is 45
        // degrees and |V_ls| = V_hs / sqrt(2). With V_hs = 1, X = 0.5, P = 1
        // every number is exact.
        let v =
            low_side_voltage_exact(Complex::new(1.0, 0.0), Complex::new(0.0, 0.5), 1.0).unwrap();
        assert_eq!(v.discriminant, 0.0);
        assert_eq!(v.v_ls_sq, 0.5);
        assert_eq!(v.v_ls_pu, Complex::new(0.5, 0.5));
        assert!((v.angle_deg - 45.0).abs() < 1e-13);
        assert!((v.v_ls_abs_pu - 0.5f64.sqrt()).abs() < 1e-16);
        // One part in a million more: infeasible, with the values of the formula.
        let error =
            low_side_voltage_exact(Complex::new(1.000_001, 0.0), Complex::new(0.0, 0.5), 1.0)
                .unwrap_err();
        match error {
            ExactVoltageError::Infeasible {
                a,
                sum,
                discriminant,
            } => {
                assert_eq!(a, Complex::new(0.0, -0.500_000_5));
                assert_eq!(sum, 1.0);
                assert!(discriminant < 0.0 && discriminant > -1e-5);
            }
            other => panic!("{other:?}"),
        }
        assert!(error
            .to_string()
            .starts_with("the voltage equation has no solution"));
        // Reactive Power drawn from the system through the reactance:
        // V_hs^2 + 4 Q X < 0 has no solution.
        assert!(matches!(
            low_side_voltage_exact(Complex::new(0.0, -2.0), Complex::new(0.0, 0.2), 0.85),
            Err(ExactVoltageError::Infeasible { .. })
        ));
    }

    #[test]
    fn exact_method_special_cases() {
        // No load: the low-side voltage is the high-side voltage.
        let v = low_side_voltage_exact(Complex::ZERO, Complex::new(0.003, 0.12), 0.85).unwrap();
        assert_eq!(v.v_ls_pu, Complex::new(0.85, 0.0));
        assert!((v.v_ls_abs_pu - 0.85).abs() < 1e-16);
        assert_eq!(v.angle_deg, 0.0);
        assert_eq!(v.current_pu, Complex::ZERO);

        // No impedance: the same voltage; the current is conj(S) / V_hs.
        let s = Complex::new(0.8, 1.2);
        let v = low_side_voltage_exact(s, Complex::ZERO, 0.85).unwrap();
        assert_eq!(v.v_ls_pu, Complex::new(0.85, 0.0));
        assert_eq!(v.current_pu, Complex::new(0.8 / 0.85, -1.2 / 0.85));

        // Reactive Power only through a pure reactance: the angle is zero
        // and V = [V_hs + sqrt(V_hs^2 + 4 Q X)] / 2.
        let v =
            low_side_voltage_exact(Complex::new(0.0, 1.5), Complex::new(0.0, 0.1), 0.85).unwrap();
        let expected = (0.85 + (0.85f64 * 0.85 + 4.0 * 1.5 * 0.1).sqrt()) / 2.0;
        assert!((v.v_ls_abs_pu - expected).abs() < 1e-15);
        assert_eq!(v.v_ls_pu.im, 0.0);
        assert_eq!(v.angle_deg, 0.0);

        // Real Power in the other direction (into the low side): the low
        // side lags the high side.
        let v =
            low_side_voltage_exact(Complex::new(-0.5, 0.0), Complex::new(0.0, 0.1), 1.0).unwrap();
        assert!(v.angle_deg < 0.0);
        assert!(
            residual(
                v.v_ls_pu,
                Complex::new(-0.5, 0.0),
                Complex::new(0.0, 0.1),
                1.0
            ) < 1e-15
        );
    }

    #[test]
    fn exact_method_rejects_unusable_arguments() {
        let s = Complex::new(0.8, 1.2);
        let z = Complex::new(0.0, 0.12);
        let not_finite = |argument| {
            Err(ExactVoltageError::Argument(ArgumentError::NotFinite {
                argument,
            }))
        };
        for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            assert_eq!(
                low_side_voltage_exact(Complex::new(bad, 1.2), z, 0.85),
                not_finite("s_pu.re")
            );
            assert_eq!(
                low_side_voltage_exact(Complex::new(0.8, bad), z, 0.85),
                not_finite("s_pu.im")
            );
            assert_eq!(
                low_side_voltage_exact(s, Complex::new(bad, 0.12), 0.85),
                not_finite("z_pu.re")
            );
            assert_eq!(
                low_side_voltage_exact(s, Complex::new(0.0, bad), 0.85),
                not_finite("z_pu.im")
            );
            assert_eq!(low_side_voltage_exact(s, z, bad), not_finite("v_hs_pu"));
        }
        for bad in [0.0, -0.0, -0.85] {
            assert_eq!(
                low_side_voltage_exact(s, z, bad),
                Err(ExactVoltageError::Argument(ArgumentError::NotPositive {
                    argument: "v_hs_pu",
                    value: bad
                }))
            );
        }
        // Finite arguments whose products are not representable.
        let huge = Complex::new(1e200, 1e200);
        assert_eq!(
            low_side_voltage_exact(huge, huge, 0.85),
            Err(ExactVoltageError::Argument(ArgumentError::NotRepresentable))
        );
        assert_eq!(
            low_side_voltage_exact(s, z, 1e200),
            Err(ExactVoltageError::Argument(ArgumentError::NotRepresentable))
        );
        // V_hs so small that its fourth power is zero or has lost precision.
        for tiny in [1e-73, 1e-100, 1e-170, f64::MIN_POSITIVE, 5e-324] {
            for flow in [Complex::ZERO, s] {
                assert_eq!(
                    low_side_voltage_exact(flow, z, tiny),
                    Err(ExactVoltageError::Argument(ArgumentError::NotRepresentable)),
                    "{tiny}"
                );
            }
        }
        // Small voltages that are accepted give the right result: without a
        // load the low side is at the high-side voltage, and a load scaled
        // with V_hs^2 gives the voltage scaled with V_hs.
        let reference = low_side_voltage_exact(s, z, 1.0).unwrap();
        for small in [1e-72, 1e-50, 1e-20] {
            let v = low_side_voltage_exact(Complex::ZERO, z, small).unwrap();
            assert_eq!(v.v_ls_abs_pu, small);
            assert!((v.v_ls_pu.re / small - 1.0).abs() < 4.0 * f64::EPSILON);
            assert_eq!(v.v_ls_pu.im, 0.0);
            let scaled = low_side_voltage_exact(s.scale(small * small), z, small).unwrap();
            assert!(
                (scaled.v_ls_abs_pu / small / reference.v_ls_abs_pu - 1.0).abs() < 1e-14,
                "{small}"
            );
        }
    }

    #[test]
    fn exact_method_never_returns_a_non_finite_value() {
        let numbers = [
            0.0,
            -0.0,
            5e-324,
            1e-200,
            1e-9,
            0.1214,
            0.85,
            1.0,
            1.275,
            7.5,
            1e9,
            1e160,
            1e300,
            f64::MAX,
            -1e-9,
            -0.4,
            -3.0,
            -1e300,
        ];
        let mut solved = 0;
        for &p in &numbers {
            for &q in &numbers {
                for &r in &[0.0, 1e-9, 0.003, 1e200, -0.001] {
                    for &x in &[0.0, 5e-324, 0.1214, 0.5, 1e300, -0.2] {
                        for &v_hs in &[5e-324, 1e-200, 0.85, 1.0, 1e160, f64::MAX] {
                            match low_side_voltage_exact(
                                Complex::new(p, q),
                                Complex::new(r, x),
                                v_hs,
                            ) {
                                Ok(v) => {
                                    solved += 1;
                                    for value in [
                                        v.a.re,
                                        v.a.im,
                                        v.sum,
                                        v.discriminant,
                                        v.v_ls_sq,
                                        v.v_ls_abs_pu,
                                        v.v_ls_pu.re,
                                        v.v_ls_pu.im,
                                        v.angle_deg,
                                        v.current_pu.re,
                                        v.current_pu.im,
                                    ] {
                                        assert!(value.is_finite(), "{p} {q} {r} {x} {v_hs}: {v:?}");
                                    }
                                    assert!(v.v_ls_abs_pu > 0.0 && v.discriminant >= 0.0);
                                }
                                Err(ExactVoltageError::Infeasible {
                                    a,
                                    sum,
                                    discriminant,
                                }) => {
                                    assert!(
                                        a.is_finite()
                                            && sum.is_finite()
                                            && discriminant.is_finite()
                                    );
                                }
                                Err(ExactVoltageError::Argument(
                                    ArgumentError::NotRepresentable,
                                )) => {}
                                Err(other) => panic!("{p} {q} {r} {x} {v_hs}: {other:?}"),
                            }
                        }
                    }
                }
            }
        }
        assert!(solved > 500, "{solved}");
    }

    // -- the standard's iteration ---------------------------------------------

    #[test]
    fn standard_iteration_on_the_option_1b_example() {
        let (s, z) = example_1b();
        let result = low_side_voltage_standard_iteration(s, z, HIGH_SIDE_VOLTAGE_PU).unwrap();
        assert_eq!(
            (result.p_pu, result.q_pu, result.x_pu, result.v_hs_pu),
            (s.re, s.im, z.im, 0.85)
        );
        assert!((result.x_pu - 0.1214).abs() < 1e-16);

        // Expected values computed independently (expected_2w.py), full
        // precision, nothing rounded between steps:
        // (V_k, sine, theta deg, cos, root, V_k+1, change)
        let expected = [
            (
                0.95,
                0.116_543_067_655_458_8,
                6.692_634_835_614_16,
                0.993_185_638_932_347_5,
                1.154_048_005_031_897_1,
                0.999_127_899_062_196_1,
                0.051_713_577_960_206_5,
            ),
            (
                0.999_127_899_062_196_1,
                0.110_812_554_004_954_0,
                6.362_157_854_256_60,
                0.993_841_324_294_225_1,
                1.154_455_766_807_293_0,
                0.999_610_446_228_692_1,
                0.000_482_968_363_658_9,
            ),
        ];
        // Section 8.5: "the iteration stops after two passes at 0.999610".
        assert_eq!(result.passes.len(), 2);
        for (pass, (v_start, sine, theta_deg, cos_theta, root, v_next, change)) in
            result.passes.iter().zip(expected)
        {
            assert!((pass.v_start_pu - v_start).abs() < 1e-15, "{pass:?}");
            assert!((pass.sine - sine).abs() < 1e-15, "{pass:?}");
            assert!((pass.theta_deg - theta_deg).abs() < 1e-12, "{pass:?}");
            assert!((pass.cos_theta - cos_theta).abs() < 1e-15, "{pass:?}");
            assert!((pass.root - root).abs() < 1e-15, "{pass:?}");
            assert!((pass.v_next_pu - v_next).abs() < 1e-15, "{pass:?}");
            assert!((pass.relative_change - change).abs() < 1e-15, "{pass:?}");
        }
        assert_eq!(result.passes[0].pass, 1);
        assert_eq!(result.passes[1].pass, 2);
        assert_eq!(result.passes[0].v_start_pu, STANDARD_ITERATION_START_PU);
        assert_eq!(result.passes[1].v_start_pu, result.passes[0].v_next_pu);
        // First pass 5.17 %: not converged. Second pass 0.048 %: converged.
        assert!(result.passes[0].relative_change >= STANDARD_ITERATION_TOLERANCE);
        assert!(result.passes[1].relative_change < STANDARD_ITERATION_TOLERANCE);
        // The result is V_k+1 of the stopping pass.
        assert_eq!(result.v_ls_abs_pu, result.passes[1].v_next_pu);
        assert_eq!(result.theta_deg, result.passes[1].theta_deg);
        assert!((result.v_ls_abs_pu - 0.999_610_446_228_692_1).abs() < 1e-15);
        assert_eq!(format!("{:.6}", result.v_ls_abs_pu), "0.999610");

        // The standard prints 0.9998 because it rounds intermediate values;
        // the two-pass value is 0.0004 % below the exact solution.
        let exact = low_side_voltage_exact(s, z, 0.85).unwrap().v_ls_abs_pu;
        assert!(result.v_ls_abs_pu < exact);
        assert!((exact - result.v_ls_abs_pu - 4.428_956e-6).abs() < 1e-11);
    }

    #[test]
    fn standard_iteration_reproduces_the_recomputed_steps_of_the_spec() {
        // spec/examples/S1.json holds every printed step of the example with
        // its value recomputed at full precision on the standard's own
        // 767.6 MVA base.
        let spec: Value = serde_json::from_str(S1).expect("S1.json is valid JSON");
        let example = spec["examples"]
            .as_array()
            .expect("examples")
            .iter()
            .find(|example| example["id"] == "opt-1b-7b")
            .expect("the Option 1b example");
        let steps = example["steps"].as_array().expect("steps");
        let recomputed = |eq: &str, symbol: &str| -> f64 {
            steps
                .iter()
                .find(|step| step["eq"] == eq && step["symbol"] == symbol)
                .unwrap_or_else(|| panic!("step {eq} {symbol}"))["recomputed_value"]
                .as_f64()
                .expect("recomputed_value")
        };
        let p_pu = recomputed("Eq. (11)", "P_pu");
        let q_pu = recomputed("Eq. (12)", "Q_pu");
        let x_pu = recomputed("Eq. (13)", "X_pu");

        // The same per-unit values from the helpers of this module.
        let s = per_unit_power(700.0, 1.5 * (903.0 * 0.85), 767.6).unwrap();
        let z = change_base(Complex::new(0.0, 0.1214), 903.0, 767.6).unwrap();
        assert!((s.re - p_pu).abs() < 1e-11 && (s.im - q_pu).abs() < 1e-11);
        assert!((z.im - x_pu).abs() < 1e-11);

        let result = low_side_voltage_standard_iteration(s, z, 0.85).unwrap();
        assert_eq!(result.passes.len(), 2);
        let first = &result.passes[0];
        let second = &result.passes[1];
        let close =
            |value: f64, expected: f64| (value - expected).abs() < 1e-11 * expected.abs().max(1.0);
        assert!(close(
            first.theta_deg,
            recomputed("Eq. (14)", "theta_low-side")
        ));
        assert!(close(
            first.cos_theta,
            recomputed("Eq. (15)", "cos(theta_low-side)")
        ));
        assert!(close(
            first.cos_theta * first.cos_theta,
            recomputed("Eq. (15)", "cos^2(theta_low-side)")
        ));
        assert!(close(
            4.0 * s.im * z.im,
            recomputed("Eq. (15)", "4*Q_pu*X_pu")
        ));
        assert!(close(
            first.root,
            recomputed(
                "Eq. (15)",
                "sqrt(|V_high-side|^2*cos^2(theta_low-side)+4*Q_pu*X_pu)"
            )
        ));
        assert!(close(
            first.v_next_pu,
            recomputed("Eq. (15)", "|V_low-side|")
        ));
        assert!(close(
            second.theta_deg,
            recomputed("Eq. (16)", "theta_low-side")
        ));
        assert!(close(
            second.cos_theta,
            recomputed("Eq. (17)", "cos(theta_low-side)")
        ));
        assert!(close(
            second.root,
            recomputed(
                "Eq. (17)",
                "sqrt(|V_high-side|^2*cos^2(theta_low-side)+4*Q_pu*X_pu)"
            )
        ));
        assert!(close(
            second.v_next_pu,
            recomputed("Eq. (17)", "|V_low-side|")
        ));
        assert!(close(result.v_ls_abs_pu, 0.999_610_446_229));
        // Eq. (18): V_bus = |V_ls| x 345 kV x 22 / 346.5.
        let v_bus_kv = result.v_ls_abs_pu * 345.0 * (22.0 / 346.5);
        assert!(close(v_bus_kv, recomputed("Eq. (18)", "V_bus")));
        // The printed value of the standard, 0.9998, is 0.019 % high.
        assert!((0.9998 / result.v_ls_abs_pu - 1.0 - 0.000_19).abs() < 1e-5);

        // The base does not matter: the same passes on the 903 MVA base.
        let (s_903, z_903) = example_1b();
        let on_903 = low_side_voltage_standard_iteration(s_903, z_903, 0.85).unwrap();
        assert_eq!(on_903.passes.len(), 2);
        assert!((on_903.v_ls_abs_pu - result.v_ls_abs_pu).abs() < 1e-15);
    }

    #[test]
    fn standard_iteration_is_refused_when_the_resistance_is_not_zero() {
        let s = Complex::new(0.775, 1.275);
        for r in [0.0025, 1e-12, 5e-324, -0.001] {
            assert_eq!(
                low_side_voltage_standard_iteration(s, Complex::new(r, 0.1214), 0.85),
                Err(StandardIterationError::ResistanceNotZero { r_pu: r })
            );
        }
        // Zero of either sign is a pure reactance.
        assert!(low_side_voltage_standard_iteration(s, Complex::new(0.0, 0.1214), 0.85).is_ok());
        assert!(low_side_voltage_standard_iteration(s, Complex::new(-0.0, 0.1214), 0.85).is_ok());
        let message = StandardIterationError::ResistanceNotZero { r_pu: 0.0025 }.to_string();
        assert_eq!(
            message,
            "the iteration of the standard applies to a pure reactance only; the resistance is 0.0025 per unit"
        );
    }

    /// With `P = 0` the first pass gives `V_1 = [V_hs + sqrt(V_hs^2 + 4 Q X)] / 2`
    /// whatever the start. `Q X` for a wanted `V_1`:
    fn qx_for(v_1: f64, v_hs: f64) -> f64 {
        ((2.0 * v_1 - v_hs).powi(2) - v_hs * v_hs) / 4.0
    }

    #[test]
    fn standard_iteration_stopping_rule() {
        let x = 0.1;
        let run = |v_1: f64| {
            let q = qx_for(v_1, 0.85) / x;
            low_side_voltage_standard_iteration(Complex::new(0.0, q), Complex::new(0.0, x), 0.85)
                .unwrap()
        };
        // Change of the first pass just below one percent: one pass.
        let result = run(0.95 * 1.0099);
        assert_eq!(result.passes.len(), 1);
        assert!((result.passes[0].relative_change - 0.0099).abs() < 1e-12);
        assert!((result.v_ls_abs_pu - 0.95 * 1.0099).abs() < 1e-14);
        // Just above one percent: a second pass (which changes nothing here).
        let result = run(0.95 * 1.0101);
        assert_eq!(result.passes.len(), 2);
        assert!((result.passes[0].relative_change - 0.0101).abs() < 1e-12);
        assert!(result.passes[1].relative_change < 1e-14);
        // The change is measured against the previous value V_k, not against
        // the new one: from 0.95 down to 0.9405 is 0.99990 % of 0.95 (stop)
        // but 1.0101 % of 0.9405.
        let result = run(0.9405);
        assert_eq!(result.passes.len(), 1);
        let change = result.passes[0].relative_change;
        assert!(
            change < 0.01 && (0.95 - result.v_ls_abs_pu) / result.v_ls_abs_pu > 0.01,
            "{change}"
        );

        // No load: V_1 = V_hs = 0.85, a change of 10.5 %; the second pass
        // confirms it.
        let result =
            low_side_voltage_standard_iteration(Complex::ZERO, Complex::new(0.0, 0.1214), 0.85)
                .unwrap();
        assert_eq!(result.passes.len(), 2);
        assert_eq!(result.v_ls_abs_pu, 0.85);
        assert_eq!(result.theta_deg, 0.0);
        assert!((result.passes[0].relative_change - 0.1 / 0.95).abs() < 1e-15);
        assert_eq!(result.passes[1].relative_change, 0.0);
    }

    #[test]
    fn standard_iteration_carried_to_convergence_is_the_exact_method() {
        // Both solve the same equations for R = 0. The iteration is repeated
        // here with a tolerance of 1e-15 instead of one percent.
        for &(p, q, x) in &[
            (700.0 / 903.0, 1.275, 0.1214),
            (0.3, 0.45, 0.1),
            (1.0, 1.5, 0.2),
            (0.9, 0.0, 0.15),
            (0.5, -0.2, 0.08),
            (1.2, 2.0, 0.35),
        ] {
            let converged = iterate(p, q, x, 0.85, 0.95, 1e-15, 200).unwrap();
            let exact =
                low_side_voltage_exact(Complex::new(p, q), Complex::new(0.0, x), 0.85).unwrap();
            assert!(
                (converged.v_ls_abs_pu - exact.v_ls_abs_pu).abs() < 1e-14,
                "{p} {q} {x}: {} {}",
                converged.v_ls_abs_pu,
                exact.v_ls_abs_pu
            );
            assert!((converged.theta_deg - exact.angle_deg).abs() < 1e-11);
            // With the one-percent rule the difference is small for these
            // loads (between -2.3e-4 and +1.4e-4 per unit, expected by
            // explore_iter_error.py); it is not bounded in general, because
            // the rule tests the change of a pass and not the distance to
            // the solution.
            let standard =
                low_side_voltage_standard_iteration(Complex::new(p, q), Complex::new(0.0, x), 0.85)
                    .unwrap();
            assert!(
                (standard.v_ls_abs_pu - exact.v_ls_abs_pu).abs() < 3e-4,
                "{p} {q} {x}"
            );
        }
        // Option 1b example: 8 passes to 1e-15, at 0.9996148751849802.
        let converged = iterate(700.0 / 903.0, 1.275, 0.1214, 0.85, 0.95, 1e-15, 200).unwrap();
        assert_eq!(converged.passes.len(), 8);
        assert!((converged.v_ls_abs_pu - 0.999_614_875_184_980_2).abs() < 1e-15);
    }

    #[test]
    fn standard_iteration_without_a_solution() {
        // P X / (0.95 x 0.85) > 1 in the first pass.
        let error = low_side_voltage_standard_iteration(
            Complex::new(1.0, 0.0),
            Complex::new(0.0, 0.9),
            0.85,
        )
        .unwrap_err();
        match &error {
            StandardIterationError::Infeasible {
                pass,
                failure,
                completed,
            } => {
                assert_eq!(*pass, 1);
                assert!(completed.is_empty());
                match failure {
                    IterationFailure::SineOutOfRange { sine } => {
                        assert!((sine - 0.9 / (0.95 * 0.85)).abs() < 1e-15);
                    }
                    other => panic!("{other:?}"),
                }
            }
            other => panic!("{other:?}"),
        }
        assert!(error
            .to_string()
            .starts_with("pass 1 of the iteration of the standard has no solution"));

        // The same with Real Power in the other direction.
        assert!(matches!(
            low_side_voltage_standard_iteration(
                Complex::new(-1.0, 0.0),
                Complex::new(0.0, 0.9),
                0.85
            ),
            Err(StandardIterationError::Infeasible {
                pass: 1,
                failure: IterationFailure::SineOutOfRange { .. },
                ..
            })
        ));

        // Reactive Power drawn from the system: V_hs^2 + 4 Q X < 0.
        match low_side_voltage_standard_iteration(
            Complex::new(0.0, -2.0),
            Complex::new(0.0, 0.2),
            0.85,
        ) {
            Err(StandardIterationError::Infeasible {
                pass: 1,
                failure: IterationFailure::NegativeRadicand { radicand },
                completed,
            }) => {
                assert!((radicand - (0.7225 - 1.6)).abs() < 1e-15);
                assert!(completed.is_empty());
            }
            other => panic!("{other:?}"),
        }

        // A load whose voltage collapses over several passes: the passes
        // carried out are returned with the error. (2.6 per unit of Real
        // Power through 12.14 %; the exact method has no solution either.)
        let s = Complex::new(2.6, -0.39);
        let z = Complex::new(0.0, 0.1214);
        match low_side_voltage_standard_iteration(s, z, 0.85) {
            Err(StandardIterationError::Infeasible {
                pass,
                failure,
                completed,
            }) => {
                assert!(pass > 1, "{pass}");
                assert_eq!(completed.len() as u32, pass - 1);
                assert!(matches!(failure, IterationFailure::SineOutOfRange { .. }));
                // The voltage fell from pass to pass.
                for pair in completed.windows(2) {
                    assert!(pair[1].v_next_pu < pair[0].v_next_pu);
                }
            }
            other => panic!("{other:?}"),
        }
        assert!(matches!(
            low_side_voltage_exact(s, z, 0.85),
            Err(ExactVoltageError::Infeasible { .. })
        ));
    }

    #[test]
    fn standard_iteration_stops_at_its_largest_number_of_passes() {
        // The limit of 50 passes is not reached by any load found; the rule
        // is exercised here with a limit of one pass on the Option 1b
        // example, whose first pass changes the voltage by 5.17 %.
        match iterate(700.0 / 903.0, 1.275, 0.1214, 0.85, 0.95, 0.01, 1) {
            Err(StandardIterationError::NotConverged { passes }) => {
                assert_eq!(passes.len(), 1);
                assert!(passes[0].relative_change >= 0.01);
            }
            other => panic!("{other:?}"),
        }
        // A voltage of zero in a later pass (only reachable with a zero start).
        assert!(matches!(
            iterate(0.5, 0.5, 0.1, 0.85, 0.0, 0.01, 50),
            Err(StandardIterationError::Infeasible {
                pass: 1,
                failure: IterationFailure::ZeroVoltage,
                ..
            })
        ));
        // Search of the neighbourhood of the limit of convergence: within
        // the 50 passes the iteration always stops or fails.
        let mut most_passes = 0;
        for i in 0..=300 {
            for j in -40..=120 {
                let s = Complex::new(i as f64 * 0.01, j as f64 * 0.025);
                match low_side_voltage_standard_iteration(s, Complex::new(0.0, 0.1214), 0.85) {
                    Ok(result) => most_passes = most_passes.max(result.passes.len()),
                    Err(StandardIterationError::Infeasible { .. }) => {}
                    Err(other) => panic!("{s:?}: {other:?}"),
                }
            }
        }
        assert!((3..=20).contains(&most_passes), "{most_passes}");
    }

    #[test]
    fn standard_iteration_rejects_unusable_arguments() {
        let s = Complex::new(0.8, 1.2);
        let z = Complex::new(0.0, 0.12);
        let not_finite = |argument| {
            Err(StandardIterationError::Argument(ArgumentError::NotFinite {
                argument,
            }))
        };
        for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            assert_eq!(
                low_side_voltage_standard_iteration(Complex::new(bad, 1.2), z, 0.85),
                not_finite("s_pu.re")
            );
            assert_eq!(
                low_side_voltage_standard_iteration(Complex::new(0.8, bad), z, 0.85),
                not_finite("s_pu.im")
            );
            assert_eq!(
                low_side_voltage_standard_iteration(s, Complex::new(bad, 0.12), 0.85),
                not_finite("z_pu.re")
            );
            assert_eq!(
                low_side_voltage_standard_iteration(s, Complex::new(0.0, bad), 0.85),
                not_finite("z_pu.im")
            );
            assert_eq!(
                low_side_voltage_standard_iteration(s, z, bad),
                not_finite("v_hs_pu")
            );
        }
        for bad in [0.0, -0.85] {
            assert_eq!(
                low_side_voltage_standard_iteration(s, z, bad),
                Err(StandardIterationError::Argument(
                    ArgumentError::NotPositive {
                        argument: "v_hs_pu",
                        value: bad
                    }
                ))
            );
        }
        // Finite arguments whose products are not representable.
        assert_eq!(
            low_side_voltage_standard_iteration(
                Complex::new(1e200, 0.0),
                Complex::new(0.0, 1e200),
                0.85
            ),
            Err(StandardIterationError::Argument(
                ArgumentError::NotRepresentable
            ))
        );
        assert_eq!(
            low_side_voltage_standard_iteration(
                Complex::new(0.0, 1e200),
                Complex::new(0.0, 1e200),
                0.85
            ),
            Err(StandardIterationError::Argument(
                ArgumentError::NotRepresentable
            ))
        );
        // V_hs whose square is not representable, as for the exact method.
        for unusable in [1e200, 1e78, 1e-73, 1e-170, f64::MIN_POSITIVE, 5e-324] {
            assert_eq!(
                low_side_voltage_standard_iteration(s, z, unusable),
                Err(StandardIterationError::Argument(
                    ArgumentError::NotRepresentable
                )),
                "{unusable}"
            );
        }
    }

    #[test]
    fn standard_iteration_never_returns_a_non_finite_value() {
        let numbers = [
            0.0,
            5e-324,
            1e-200,
            1e-9,
            0.1214,
            0.775,
            1.275,
            7.5,
            1e9,
            1e160,
            f64::MAX,
            -1e-9,
            -0.4,
            -1e300,
        ];
        for &p in &numbers {
            for &q in &numbers {
                for &x in &[0.0, 5e-324, 0.1214, 0.5, 1e300, -0.2] {
                    for &v_hs in &[5e-324, 1e-200, 0.85, 1.0, 1e160, f64::MAX] {
                        match low_side_voltage_standard_iteration(
                            Complex::new(p, q),
                            Complex::new(0.0, x),
                            v_hs,
                        ) {
                            Ok(result) => {
                                assert!(
                                    result.v_ls_abs_pu.is_finite() && result.theta_deg.is_finite()
                                );
                                assert!(!result.passes.is_empty() && result.passes.len() <= 50);
                                for pass in &result.passes {
                                    for value in [
                                        pass.v_start_pu,
                                        pass.sine,
                                        pass.theta_deg,
                                        pass.cos_theta,
                                        pass.root,
                                        pass.v_next_pu,
                                        pass.relative_change,
                                    ] {
                                        assert!(value.is_finite(), "{p} {q} {x} {v_hs}: {pass:?}");
                                    }
                                }
                            }
                            Err(StandardIterationError::Infeasible {
                                failure, completed, ..
                            }) => {
                                match failure {
                                    IterationFailure::SineOutOfRange { sine } => {
                                        assert!(sine.is_finite())
                                    }
                                    IterationFailure::NegativeRadicand { radicand } => {
                                        assert!(radicand.is_finite())
                                    }
                                    IterationFailure::ZeroVoltage => {}
                                }
                                assert!(completed.len() < 50);
                            }
                            Err(StandardIterationError::NotConverged { passes }) => {
                                assert_eq!(passes.len(), 50)
                            }
                            Err(StandardIterationError::Argument(
                                ArgumentError::NotRepresentable,
                            )) => {}
                            Err(other) => panic!("{p} {q} {x} {v_hs}: {other:?}"),
                        }
                    }
                }
            }
        }
    }
}
