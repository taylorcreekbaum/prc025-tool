//! Calculated voltage on the low-voltage side of a two-winding GSU: section
//! 8.5 of `docs/architecture.md` (the "b" options 1b, 2b, 7b, 8b, 9b).
//!
//! Circuit: the high-voltage terminal is held at `V_hs` = 0.85 per unit,
//! angle 0; the transformer is the series impedance `Z = R + jX`; the
//! complex power `S = P + jQ` leaves the low-voltage terminals toward the
//! transformer. The low-side voltage satisfies
//!
//! ```text
//! V_ls = V_hs + Z x I,    I = conj(S / V_ls)
//! ```
//!
//! Everything is in per unit on one MVA base. Each voltage is in per unit of
//! the voltage base of its own side, so the turns ratio does not appear.
//!
//! The closed form is the only method (section 8.5). The iteration of the
//! standard's worked example is not part of the tool; a hand value is
//! entered by an override (section 16.4).

use super::super::complex::Complex;
use super::{finite_complex, ArgumentError};

/// Voltage held at the grid-side terminals of the GSU for the "b" options:
/// `V_hs` of section 8.5 and `V_g` of section 8.6, 0.85 per unit of the
/// system nominal voltage (PRC-025-2 Table 1), at angle 0.
pub const HIGH_SIDE_VOLTAGE_PU: f64 = 0.85;

/// Part of `(2 Re A + V_hs^2)^2` that the value under the square root of
/// section 8.5 must exceed for a voltage to be given: one part in a
/// million. At or below it the load is at the largest the transformer can
/// carry, beyond it, or so close below it that the voltage would not keep
/// the digits of section 10.2, and no voltage is given. Dimensionless.
///
/// The value under the root is a difference, right to about two parts in
/// `10^15` of that square whatever its own size. Its root, and with it
/// the voltage, therefore keeps fewer digits the smaller the value is: an
/// error of about `2.2e-16 / sqrt(part)` of the voltage. At one part in
/// `10^12` that is 3 parts in `10^10`, more than the one part in `10^12`
/// below which section 10.2 calls two numbers equal, so that the rounding
/// could decide an option whose limit is formed from this voltage. At one
/// part in a million it is 3 parts in `10^13` (measured against exact
/// arithmetic over 60 000 loads just above the band: 3.3 parts in
/// `10^13` at most).
pub const SOLUTION_ABOVE_PART: f64 = 1.0e-6;

/// Result of the closed form of section 8.5, with its intermediate values
/// for the derivation (section 17.4). Per unit on the MVA base of the
/// arguments; the high-side voltage is the angle reference.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ExactVoltage {
    /// `A = S x conj(Z)`, per unit: `Re A = PR + QX`, `Im A = QR - PX`.
    pub a: Complex,
    /// `2 Re A + V_hs^2`, per unit squared.
    pub sum: f64,
    /// The value under the square root, `(2 Re A + V_hs^2)^2 - 4 |A|^2`,
    /// per unit to the fourth power; greater than zero, and greater than
    /// one part in a million of `sum^2` ([`SOLUTION_ABOVE_PART`]).
    pub discriminant: f64,
    /// `|V_ls|^2 = [ (2 Re A + V_hs^2) + sqrt(discriminant) ] / 2`, per unit
    /// squared; greater than zero.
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
}

/// The closed form of section 8.5 could not give a voltage.
#[derive(Debug, Clone, Copy, PartialEq, thiserror::Error)]
pub enum ExactVoltageError {
    /// An argument is not finite, or a value of the calculation is too large
    /// for `f64`.
    #[error(transparent)]
    Argument(#[from] ArgumentError),
    /// The voltage equation gives no voltage: the load is at or beyond the
    /// largest the transformer can carry at 0.85 per unit on the high side,
    /// or within about one part in a million of it (section 8.5:
    /// diagnostic `voltage-solution-infeasible`, the option is
    /// `notAvailable`).
    #[error(
        "the voltage equation gives no voltage: the load is at or beyond the largest the \
         transformer can carry at a high-side voltage of 0.85 per unit, or within about one \
         part in a million of it (value under the square root: {discriminant})"
    )]
    Infeasible {
        /// `A = S x conj(Z)`, per unit.
        a: Complex,
        /// `2 Re A + V_hs^2`, per unit squared.
        sum: f64,
        /// The value under the square root, `sum^2 - 4 |A|^2`: negative,
        /// zero, or positive and not greater than one part in a million
        /// of `sum^2` ([`SOLUTION_ABOVE_PART`]).
        discriminant: f64,
    },
}

/// Low-side voltage of a two-winding GSU by the closed form of section 8.5
/// (owner decision D5), the only method of that section.
///
/// Arguments, in per unit on one MVA base (section 8.5: the base of the GSU
/// impedance):
/// - `s_pu`: `S = P + jQ` leaving the low-voltage terminals toward the
///   transformer, without the 115 % or 130 % margins. Finite; any sign.
/// - `z_pu`: `Z = R + jX` of the transformer (section 8.4). Finite.
///
/// Method. With `V_hs = 0.85` ([`HIGH_SIDE_VOLTAGE_PU`]) and
/// `A = S x conj(Z)`:
///
/// ```text
/// |V_ls|^2 = [ (2 Re A + V_hs^2) + sqrt( (2 Re A + V_hs^2)^2 - 4 |A|^2 ) ] / 2
/// V_ls     = (|V_ls|^2 - A) / V_hs
/// ```
///
/// This is the solution of `V_ls = V_hs + Z x conj(S / V_ls)` with the
/// larger voltage, the high side at angle 0. `VoltageBasis.method` is
/// `exactClosedForm` and `VoltageBasis.iterations` is 0.
///
/// The limiting load (section 8.5). The equation has a solution while the
/// value under the square root is greater than zero. At zero the two
/// solutions coincide: the load is the largest the transformer can carry,
/// and beyond it the value is negative. A voltage is given only when the
/// value under the square root is greater than one part in a million of
/// `(2 Re A + V_hs^2)^2` ([`SOLUTION_ABOVE_PART`]); a value at or below
/// that, zero and every negative value included, is
/// [`ExactVoltageError::Infeasible`]. In double precision (section 9.4)
/// the computed value differs from its true value by less than two parts
/// in `10^15` of that square (measured over four million loads at the
/// limit, against exact fractions), so that rounding never decides: no
/// load at or beyond the limit is given a voltage, and a voltage that is
/// given is right to better than one part in `10^12` (3.3 parts in
/// `10^13` at most just above the band, against exact arithmetic). A
/// voltage is withheld only from loads next to the limit: within 5 parts
/// in 10 million of it for Real Power alone through a reactance, and
/// within a larger part where most of the load is Reactive Power toward
/// the system, which supports the voltage.
///
/// The two differences of the formula are computed in their written-out
/// form, in which the squares of `Re A` have cancelled:
///
/// ```text
/// (2 Re A + V_hs^2)^2 - 4 |A|^2 = V_hs^4 + 4 (Re A x V_hs^2 - (Im A)^2)
/// |V_ls|^2 - Re A               = (V_hs^2 + sqrt(...)) / 2
/// ```
///
/// The values are the same. Formed as the difference of two large squares,
/// the value under the square root rounds to zero once `|A|` is far above
/// `V_hs^2`, and a load beyond the limit would be read as a solution.
///
/// Errors: an argument that is not finite; a value of the calculation too
/// large for `f64` (`A` not finite, or `A` above about 1e154 per unit); no
/// solution.
pub fn low_side_voltage_exact(
    s_pu: Complex,
    z_pu: Complex,
) -> Result<ExactVoltage, ExactVoltageError> {
    let s_pu = finite_complex("s_pu.re", "s_pu.im", s_pu)?;
    let z_pu = finite_complex("z_pu.re", "z_pu.im", z_pu)?;
    let v_hs = HIGH_SIDE_VOLTAGE_PU;

    let a = s_pu * z_pu.conj();
    let v_hs_sq = v_hs * v_hs;
    let sum = 2.0 * a.re + v_hs_sq;
    let discriminant = v_hs_sq * v_hs_sq + 4.0 * (a.re * v_hs_sq - a.im * a.im);
    // The least value that counts as a solution: one part in a million of
    // the first square of the formula.
    let least = SOLUTION_ABOVE_PART * (sum * sum);
    if !(a.is_finite() && sum.is_finite() && discriminant.is_finite() && least.is_finite()) {
        return Err(ArgumentError::NotRepresentable.into());
    }
    if discriminant <= least {
        return Err(ExactVoltageError::Infeasible {
            a,
            sum,
            discriminant,
        });
    }

    // From here every value is finite and |V_ls|^2 is greater than zero: a
    // value under the root that is greater than zero needs
    // Re A > -V_hs^2 / 4, so `sum` is greater than V_hs^2 / 2, and the root
    // is below 1.4e154.
    let root = discriminant.sqrt();
    let v_ls_sq = (sum + root) / 2.0;
    // Subtracting from zero keeps an imaginary part of zero without a sign:
    // it would be printed as -0.
    let v_ls_pu = Complex::new((v_hs_sq + root) / (2.0 * v_hs), (0.0 - a.im) / v_hs);
    Ok(ExactVoltage {
        a,
        sum,
        discriminant,
        v_ls_sq,
        v_ls_abs_pu: v_ls_sq.sqrt(),
        v_ls_pu,
        angle_deg: v_ls_pu.arg_deg(),
    })
}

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

    fn quotient(a: Complex, b: Complex) -> Complex {
        a.checked_div(b).expect("the quotient is finite")
    }

    /// Residual of the voltage equation, `V_ls - 0.85 - Z conj(S / V_ls)`.
    fn residual(v_ls: Complex, s: Complex, z: Complex) -> f64 {
        (v_ls - Complex::from_real(0.85) - z * quotient(s, v_ls).conj()).abs()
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

    // -- the example of the standard and the worked numbers of the rules --------

    #[test]
    fn closed_form_on_the_option_1b_example() {
        let (s, z) = example_1b();
        assert_eq!(z, Complex::new(0.0, 12.14 / 100.0));
        let v = low_side_voltage_exact(s, z).unwrap();

        // Expected values from the rectangular form of the equation,
        // evaluated outside this code with 60-digit decimals:
        // y = Im(Z conj S) / V_hs,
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
        assert_eq!(v.angle_deg, v.v_ls_pu.arg_deg());
        // Section 8.5: "the closed form gives 0.999615 per unit".
        assert_eq!(format!("{:.6}", v.v_ls_abs_pu), "0.999615");

        // Intermediate values as docs/calculation-basis.md prints them
        // (section 3.5.4): A = 0.154785 - j0.094109, b = 1.032070,
        // disc = 0.933909.
        assert_eq!(format!("{:.6} {:.6}", v.a.re, v.a.im), "0.154785 -0.094109");
        assert_eq!(format!("{:.6}", v.sum), "1.032070");
        assert_eq!(format!("{:.6}", v.discriminant), "0.933909");
        // A = S conj(Z) = QX - j PX for a pure reactance.
        assert!((v.a.re - 1.275 * 0.1214).abs() < 1e-16);
        assert!((v.a.im + (700.0 / 903.0) * 0.1214).abs() < 1e-16);
        assert!((v.sum - (2.0 * 1.275 * 0.1214 + 0.7225)).abs() < 1e-15);
        assert!((v.v_ls_sq - v.v_ls_abs_pu * v.v_ls_abs_pu).abs() < 1e-15);

        // The complex voltage has the magnitude of the closed form and
        // satisfies the equation.
        assert!((v.v_ls_pu.abs() - v.v_ls_abs_pu).abs() < 1e-15);
        assert!(residual(v.v_ls_pu, s, z) < 1e-15);
        // Power balance with I = conj(S / V_ls): P arrives unchanged at the
        // high side (R = 0), and the reactance absorbs |I|^2 X.
        let current = quotient(s, v.v_ls_pu).conj();
        let received = Complex::from_real(0.85) * current.conj();
        assert!((received.re - s.re).abs() < 1e-15);
        let absorbed = current.abs() * current.abs() * 0.1214;
        assert!((s.im - received.im - absorbed).abs() < 1e-14);
    }

    #[test]
    fn closed_form_does_not_depend_on_the_mva_base() {
        // The standard works the example on a 767.6 MVA base (Eq. (11) to
        // (13)); section 8.5 uses the base of the GSU impedance. The voltage
        // is the same.
        let (s_903, z_903) = example_1b();
        let on_903 = low_side_voltage_exact(s_903, z_903).unwrap();
        let s_767 = per_unit_power(700.0, 1.5 * (903.0 * 0.85), 767.6).unwrap();
        let z_767 = change_base(z_903, 903.0, 767.6).unwrap();
        let on_767 = low_side_voltage_exact(s_767, z_767).unwrap();
        assert!((on_767.v_ls_abs_pu - on_903.v_ls_abs_pu).abs() < 1e-15);
        assert!((on_767.v_ls_pu - on_903.v_ls_pu).abs() < 1e-15);
        assert!((on_767.angle_deg - on_903.angle_deg).abs() < 1e-12);
    }

    #[test]
    fn check_of_section_8_5_for_two_identical_transformers() {
        // The kernel divides no flow and forms no equivalent of several
        // transformers; the caller passes the flow and the impedance that
        // section 8.5 names. The section states what the closed form gives
        // in the two cases it compares,
        // "with 903 MVA, 700 MW and Q = 1.5 x 767.55 Mvar": two identical
        // GSUs of 12.14 % on 903 MVA are 12.14 % on 1806 MVA and give
        // 0.9316 per unit (20.406 kV at the standard's ratio); the whole
        // flow through the impedance of one gives 0.9996 per unit
        // (21.896 kV), 7.3 % too high.
        let z = Complex::new(0.0, 0.1214);
        let q_mvar = 1.5 * 767.55;
        let both =
            low_side_voltage_exact(per_unit_power(700.0, q_mvar, 1806.0).unwrap(), z).unwrap();
        let one = low_side_voltage_exact(per_unit_power(700.0, q_mvar, 903.0).unwrap(), z).unwrap();
        assert_eq!(format!("{:.4}", both.v_ls_abs_pu), "0.9316");
        assert_eq!(format!("{:.4}", one.v_ls_abs_pu), "0.9996");
        // V_nom x N_gsu of the standard's example: 345 kV x 22 / 346.5.
        let low_side_base_kv = 345.0 * (22.0 / 346.5);
        assert_eq!(
            format!("{:.3}", both.v_ls_abs_pu * low_side_base_kv),
            "20.406"
        );
        assert_eq!(
            format!("{:.3}", one.v_ls_abs_pu * low_side_base_kv),
            "21.896"
        );
        let too_high_percent = (one.v_ls_abs_pu / both.v_ls_abs_pu - 1.0) * 100.0;
        assert_eq!(format!("{too_high_percent:.1}"), "7.3");
        // The same two voltages from the rectangular form of the equation,
        // evaluated outside this code with 60-digit decimals.
        assert!((both.v_ls_abs_pu - 0.931_574_956_074_91).abs() < 1e-14);
        assert!((one.v_ls_abs_pu - 0.999_614_875_184_98).abs() < 1e-14);
    }

    #[test]
    fn closed_form_against_the_two_passes_of_the_standard() {
        // The closed form is the only method (section 8.5). The section
        // quotes the value the standard's own iteration reaches
        // after two passes, 0.999610, beside the 0.999615 of the closed
        // form. spec/examples/S1.json holds that value recomputed at full
        // precision as the result of Eq. (17); it is data here, not a
        // second method.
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
        // The per-unit values of the example on the standard's 767.6 MVA
        // base, Eq. (11) to (13), are those of the helpers of this kernel.
        let s = per_unit_power(700.0, 1.5 * (903.0 * 0.85), 767.6).unwrap();
        let z = change_base(Complex::new(0.0, 0.1214), 903.0, 767.6).unwrap();
        assert!((s.re - recomputed("Eq. (11)", "P_pu")).abs() < 1e-11);
        assert!((s.im - recomputed("Eq. (12)", "Q_pu")).abs() < 1e-11);
        assert!((z.im - recomputed("Eq. (13)", "X_pu")).abs() < 1e-11);

        let two_passes = recomputed("Eq. (17)", "|V_low-side|");
        let closed_form = low_side_voltage_exact(s, z).unwrap().v_ls_abs_pu;
        assert_eq!(format!("{two_passes:.6}"), "0.999610");
        assert_eq!(format!("{closed_form:.6}"), "0.999615");
        // docs/calculation-basis.md, section 12: 4.4 parts per million.
        let parts_per_million = (closed_form - two_passes) / closed_form * 1e6;
        assert_eq!(format!("{parts_per_million:.1}"), "4.4");
        // Eq. (18) of the standard with the closed form: 21.896 kV.
        assert_eq!(
            format!("{:.3}", closed_form * 345.0 * (22.0 / 346.5)),
            "21.896"
        );
        // The printed value of the standard, 0.9998, is 0.019 % high.
        assert!((0.9998 / closed_form - 1.0 - 0.000_19).abs() < 1e-5);
    }

    #[test]
    fn worked_numbers_of_the_calculation_basis() {
        // docs/calculation-basis.md, worked number of Rules 7: two units
        // CTG1 and CTG2, each 60 MVA at 0.85 with 50 MW reported, share one
        // GSU of 10 % on 150 MVA (pure reactance); 13.8 kV is 1.0 per unit
        // on the low side.
        //   CTG1 alone:  flow 50 + j76.5 MVA   V_low = 0.90552  V = 12.496 kV
        //   CTG1 + CTG2: flow 100 + j153 MVA   V_low = 0.95404  V = 13.166 kV
        let z = Complex::new(0.0, 0.10);
        for (p_mw, q_mvar, per_unit, kv) in [
            (50.0, 76.5, "0.90552", "12.496"),
            (100.0, 153.0, "0.95404", "13.166"),
        ] {
            let s = per_unit_power(p_mw, q_mvar, 150.0).unwrap();
            let v = low_side_voltage_exact(s, z).unwrap().v_ls_abs_pu;
            assert_eq!(format!("{v:.5}"), per_unit, "{p_mw} MW");
            assert_eq!(format!("{:.3}", v * 13.8), kv, "{p_mw} MW");
        }
    }

    #[test]
    fn resistance_raises_the_low_side_voltage_slightly() {
        // Option 1b example with |Z| = 12.14 % held and the X/R ratio
        // lowered (entry zAndXOverR of section 8.4). Expected magnitudes
        // from the rectangular form of the equation, evaluated outside this
        // code with 60-digit decimals.
        let (s, z_pure) = example_1b();
        let pure = low_side_voltage_exact(s, z_pure).unwrap().v_ls_abs_pu;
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
            let v = low_side_voltage_exact(s, z).unwrap();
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
            assert!(residual(v.v_ls_pu, s, z) < 1e-15);
        }
        // docs/calculation-basis.md: with X/R = 40 the calculated voltage is
        // 1.00199 per unit, against 0.99961 with pure reactance, 0.24 %
        // higher. A pure reactance gives the lowest voltage of all.
        let with_resistance = low_side_voltage_exact(s, impedance(0.1214, Some(40.0)))
            .unwrap()
            .v_ls_abs_pu;
        assert_eq!(format!("{with_resistance:.5}"), "1.00199");
        assert_eq!(format!("{pure:.5}"), "0.99961");
        let higher_percent = (with_resistance / pure - 1.0) * 100.0;
        assert_eq!(format!("{higher_percent:.2}"), "0.24");
    }

    #[test]
    fn band_of_the_typical_ratio_on_the_option_1b_example() {
        // Section 8.4, table of the band of IEEE C37.010-2016 Figure 30:
        // the calculated voltage on the load of the Option 1b example
        // through 12.14 %, for the X/R that the low, the medium and the
        // high curve give at 5, 20, 100 and 400 MVA, in percent above the
        // voltage with a pure reactance. The expected values were found
        // outside this code: the voltage equation solved by Newton's method
        // on its two real equations with 50-digit decimals (not by the
        // closed form). (X/R, |V_ls| per unit, percent as section 8.4
        // prints it.)
        let (s, z_pure) = example_1b();
        let pure = low_side_voltage_exact(s, z_pure).unwrap().v_ls_abs_pu;
        let expected = [
            (5.3, 1.014_757_193_953, "1.51"),
            (11.0, 1.007_733_055_365, "0.81"),
            (17.0, 1.005_038_129_124, "0.54"),
            (8.6, 1.009_728_613_631, "1.01"),
            (18.0, 1.004_753_051_814, "0.51"),
            (25.3, 1.003_326_719_372, "0.37"),
            (20.7, 1.004_114_012_500, "0.45"),
            (32.3, 1.002_545_624_071, "0.29"),
            (43.9, 1.001_787_500_553, "0.22"),
            (35.3, 1.002_303_081_181, "0.27"),
            (46.7, 1.001_659_782_743, "0.20"),
            (57.0, 1.001_296_163_081, "0.17"),
        ];
        let voltage = |x_over_r: f64| {
            low_side_voltage_exact(s, impedance(0.1214, Some(x_over_r)))
                .unwrap()
                .v_ls_abs_pu
        };
        for (x_over_r, magnitude, percent) in expected {
            let v = voltage(x_over_r);
            assert!((v - magnitude).abs() < 1e-12, "X/R {x_over_r}: {v}");
            assert_eq!(
                format!("{:.2}", (v / pure - 1.0) * 100.0),
                percent,
                "X/R {x_over_r}"
            );
        }
        // One cooling stage too many for a 12/16/20 MVA transformer: the
        // 20 MVA entered as ONAF is read at 25 MVA, X/R 19.8 in place of
        // 18.0. The calculated voltage is 0.04 % lower (1.004308664410
        // against 1.004753051814).
        let lower = (1.0 - voltage(19.8) / voltage(18.0)) * 100.0;
        assert_eq!(format!("{lower:.2}"), "0.04");
    }

    #[test]
    fn closed_form_has_the_same_bits_on_every_platform() {
        // Section 2 of the rules: the same result on every platform, byte
        // for byte. The closed form uses +, -, x, / and the square root
        // only, which IEEE 754 fixes to the last bit, so its results are
        // fixed by the order of the operations. The bit patterns of the
        // voltages below were found outside this code, by carrying out the
        // operations written at `low_side_voltage_exact` one by one in
        // IEEE doubles. Each voltage is within two units in the last place
        // of the rectangular form of the equation evaluated with 70-digit
        // decimals.
        //
        // The angle is that of `Complex::arg_deg`, which takes its
        // arctangent from `calc::math` (section 9.4). Until it did, it
        // summed a series of its own: three of the eight angles below (the
        // pure reactance, X/R 48.4 and X/R 5) differ from that series by
        // one unit in the last place, and each of the three is now the
        // correctly rounded angle of the voltage beside it (a calculation
        // with 60-digit decimals; they were 0.9, 1.1 and 0.8 units away).
        // The other five are unchanged; seven of the eight are correctly
        // rounded and X/R 10 is half a unit away.
        //
        // The Option 1b example, as a pure reactance and with |Z| = 12.14 %
        // at a given X/R: (X/R, bits of |V_ls|, of Re V_ls, of Im V_ls, of
        // the angle).
        let (s, z_pure) = example_1b();
        let example: [(Option<f64>, u64, u64, u64, u64); 8] = [
            (
                None,
                0x3feffcd855b077b3,
                0x3fefca763eb2e861,
                0x3fbc57e0cef2ab3b,
                0x40196fa9a9a63dff,
            ),
            (
                Some(100.0),
                0x3ff0025fe4f653f2,
                0x3fefd4111ad02832,
                0x3fbbe02e28403895,
                0x4018fd9c2322ef14,
            ),
            (
                Some(48.4),
                0x3ff006828304c094,
                0x3fefde20247e3062,
                0x3fbb5fcf6497cb12,
                0x401883b926260ddd,
            ),
            (
                Some(40.0),
                0x3ff0082b5fbad26d,
                0x3fefe22a3cec29ed,
                0x3fbb2b5a30f7bef7,
                0x4018520a175c9c00,
            ),
            (
                Some(30.0),
                0x3ff00b519ab85b0d,
                0x3fefe9d59253df54,
                0x3fbac6448c78666b,
                0x4017f27fc0e5a531,
            ),
            (
                Some(20.0),
                0x3ff01177192af95c,
                0x3feff8d12398b5b1,
                0x3fb9fadd4eff9505,
                0x4017330532b1124a,
            ),
            (
                Some(10.0),
                0x3ff022a9034e1e01,
                0x3ff0116afb577b51,
                0x3fb7906177249fd4,
                0x4014f29dda94ffcf,
            ),
            (
                Some(5.0),
                0x3ff03f4cde4a97ae,
                0x3ff03494fb7e078b,
                0x3fb2a680d457806a,
                0x401074ecfb52ea4f,
            ),
        ];
        for (x_over_r, magnitude, re, im, angle) in example {
            let z = match x_over_r {
                None => z_pure,
                Some(x_over_r) => transformer_impedance(&ImpedanceData {
                    base_mva: Some(903.0),
                    entry: ImpedanceEntry::ZAndXOverR {
                        z_percent: Some(12.14),
                        x_over_r: Some(x_over_r),
                    },
                })
                .unwrap()
                .z_pu(),
            };
            let v = low_side_voltage_exact(s, z).unwrap();
            assert_eq!(
                (
                    v.v_ls_abs_pu.to_bits(),
                    v.v_ls_pu.re.to_bits(),
                    v.v_ls_pu.im.to_bits(),
                    v.angle_deg.to_bits()
                ),
                (magnitude, re, im, angle),
                "X/R {x_over_r:?}: {v:?}"
            );
        }

        // Loads through a pure reactance, all in per unit: (P, Q, X, bits of
        // the value under the square root, of |V_ls|^2, of |V_ls|, of
        // Re V_ls, of Im V_ls, |V_ls| from the rectangular form). In these
        // the last place of the value under the root depends on the order
        // in which its three terms are added.
        let loads: [(f64, f64, f64, [u64; 5], f64); 3] = [
            (
                0.2,
                -1.0,
                0.06,
                [
                    0x3fd64620ab713271,
                    0x3fe3143ce538431a,
                    0x3fe8b57a76ae053b,
                    0x3fe8b46bc86654f8,
                    0x3f8ce9b683501cea,
                ],
                0.772_153_121_754_093_72,
            ),
            (
                0.2,
                0.3,
                0.2,
                [
                    0x3fe60c56d5cfaacc,
                    0x3feac2d278fbdc9c,
                    0x3fed43751d2eeb61,
                    0x3fed39882df51ba2,
                    0x3fa818181818181a,
                ],
                0.914_484_555_243_103_13,
            ),
            (
                0.2,
                0.8,
                0.1214,
                [
                    0x3fe99c431ff9eb48,
                    0x3fecfb48ebcf3e36,
                    0x3fee741322af1d7d,
                    0x3fee708fe792671f,
                    0x3f9d4010f6569821,
                ],
                0.951_669_280_760_071_74,
            ),
        ];
        for (p, q, x, bits, magnitude) in loads {
            let v = low_side_voltage_exact(Complex::new(p, q), Complex::new(0.0, x)).unwrap();
            assert_eq!(
                [
                    v.discriminant.to_bits(),
                    v.v_ls_sq.to_bits(),
                    v.v_ls_abs_pu.to_bits(),
                    v.v_ls_pu.re.to_bits(),
                    v.v_ls_pu.im.to_bits()
                ],
                bits,
                "{p} {q} {x}: {v:?}"
            );
            assert!(
                (v.v_ls_abs_pu - magnitude).abs() <= 2.0 * f64::EPSILON * magnitude,
                "{p} {q} {x}: {}",
                v.v_ls_abs_pu
            );
        }
    }

    // -- against a direct numerical solution ------------------------------------

    /// Newton's method on the two real unknowns of
    /// `F(V) = V - 0.85 - Z conj(S / V)`, with a Jacobian by central
    /// differences, from the fixed start `1.5 + j0`. No formula of the kernel
    /// is used.
    fn newton(s: Complex, z: Complex) -> Option<Complex> {
        let f = |v: Complex| Some(v - Complex::from_real(0.85) - z * s.checked_div(v)?.conj());
        let mut v = Complex::new(1.5, 0.0);
        for _ in 0..200 {
            let value = f(v)?;
            let h = 1e-7;
            let dx = (f(v + Complex::new(h, 0.0))? - f(v - Complex::new(h, 0.0))?).scale(0.5 / h);
            let dy = (f(v + Complex::new(0.0, h))? - f(v - Complex::new(0.0, h))?).scale(0.5 / h);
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
    fn bisection(s: Complex, z: Complex) -> Option<Complex> {
        let v_hs = 0.85;
        let b = z * s.conj();
        let y = b.im / v_hs;
        let g = |x: f64| x * x - v_hs * x + y * y - b.re;
        let mut low = v_hs / 2.0;
        if g(low) > 0.0 {
            return None;
        }
        let mut high: f64 = 1.0;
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
    fn closed_form_agrees_with_direct_numerical_solutions_on_a_grid() {
        let powers_p = [0.0, 0.2, 0.5, 0.775, 1.0, 1.5, 2.5, 4.0];
        let powers_q = [-1.0, -0.4, 0.0, 0.3, 0.8, 1.275, 2.0];
        let magnitudes = [0.02, 0.06, 0.1214, 0.2, 0.35, 0.5];
        let ratios = [None, Some(50.0), Some(10.0), Some(3.0)];

        let (mut feasible, mut infeasible, mut by_newton) = (0, 0, 0);
        for &p in &powers_p {
            for &q in &powers_q {
                for &magnitude in &magnitudes {
                    for &ratio in &ratios {
                        let s = Complex::new(p, q);
                        let z = impedance(magnitude, ratio);
                        let case = format!("S={s:?} Z={z:?}");
                        let direct = bisection(s, z);
                        match low_side_voltage_exact(s, z) {
                            Ok(v) => {
                                feasible += 1;
                                // The solution satisfies the equation.
                                assert!(residual(v.v_ls_pu, s, z) < 1e-13, "{case}");
                                assert!((v.v_ls_pu.abs() - v.v_ls_abs_pu).abs() < 1e-14, "{case}");
                                // |V_ls| is the square root of |V_ls|^2 as the
                                // result holds it, to the last bit. The magnitude
                                // of the phasor differs from it in the last place
                                // in 416 of the 1042 cases of this grid.
                                assert_eq!(v.v_ls_abs_pu, v.v_ls_sq.sqrt(), "{case}");
                                // It is the solution with the larger voltage: the
                                // product of the two |V|^2 is |A|^2.
                                assert!(v.v_ls_sq >= v.a.abs() * (1.0 - 1e-12), "{case}");
                                // Bisection finds the same voltage.
                                let direct =
                                    direct.unwrap_or_else(|| panic!("no direct solution: {case}"));
                                assert!(
                                    (v.v_ls_pu - direct).abs() < 1e-12,
                                    "{case}: {:?} {direct:?}",
                                    v.v_ls_pu
                                );
                                // Newton from a fixed start finds it too.
                                let found =
                                    newton(s, z).unwrap_or_else(|| panic!("Newton failed: {case}"));
                                assert!(
                                    (v.v_ls_pu - found).abs() < 1e-9,
                                    "{case}: {:?} {found:?}",
                                    v.v_ls_pu
                                );
                                by_newton += 1;
                                assert_eq!(v.angle_deg, v.v_ls_pu.arg_deg(), "{case}");
                            }
                            Err(ExactVoltageError::Infeasible { discriminant, .. }) => {
                                infeasible += 1;
                                assert!(discriminant < 0.0, "{case}");
                                assert_eq!(direct, None, "{case}");
                            }
                            Err(other) => panic!("{case}: {other:?}"),
                        }
                    }
                }
            }
        }
        // The counts were found outside this code with exact fractions, from
        // the value under the square root as section 8.5 writes it. That
        // value is nowhere on the grid closer to zero than 1.1e-3, so
        // rounding decides none of the cases.
        assert_eq!((feasible, infeasible), (1042, 302));
        assert_eq!(by_newton, 1042);
    }

    #[test]
    fn closed_form_near_and_beyond_infeasibility() {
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
                // Find the scale at which the direct solver stops finding a solution.
                let exists = |scale: f64| bisection(direction.scale(scale), z).is_some();
                let mut high = 1.0;
                while exists(high) && high < 1e6 {
                    high *= 2.0;
                }
                assert!(!exists(high), "no limit: {direction:?} {z:?}");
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
                let case = format!("direction {direction:?} Z {z:?} limit {limit}");

                // One part in 10^9 below the limit the equation has a
                // solution, and the direct solver finds it. The value
                // under the root is within one part in a million of the
                // square: no voltage is given (section 8.5).
                let s = direction.scale(limit * (1.0 - 1e-9));
                assert!(bisection(s, z).is_some(), "{case}");
                match low_side_voltage_exact(s, z) {
                    Err(ExactVoltageError::Infeasible {
                        sum, discriminant, ..
                    }) => {
                        assert!(
                            discriminant > 0.0 && discriminant <= 1e-6 * sum * sum,
                            "{case}"
                        );
                    }
                    other => panic!("{case}: {other:?}"),
                }
                // One part in 10^5 below the limit: a solution, close to
                // the double root.
                let s = direction.scale(limit * (1.0 - 1e-5));
                let v = low_side_voltage_exact(s, z).unwrap_or_else(|e| panic!("{case}: {e:?}"));
                assert!(residual(v.v_ls_pu, s, z) < 1e-12, "{case}");
                assert!(
                    v.discriminant > 1e-6 * v.sum * v.sum && v.discriminant < 1e-4 * v.sum * v.sum,
                    "{case}: {}",
                    v.discriminant
                );
                let direct = bisection(s, z).unwrap();
                assert!((v.v_ls_pu - direct).abs() < 1e-6, "{case}");
                // At the limit the two solutions coincide: |V_ls|^2 = |A|.
                assert!((v.v_ls_sq / v.a.abs() - 1.0).abs() < 1e-2, "{case}");

                // Well below: a solution.
                assert!(
                    low_side_voltage_exact(direction.scale(limit * 0.5), z).is_ok(),
                    "{case}"
                );

                // Just above and far above the limit: infeasible.
                for factor in [1.0 + 1e-9, 1.01, 2.0, 100.0] {
                    let s = direction.scale(limit * factor);
                    match low_side_voltage_exact(s, z) {
                        Err(ExactVoltageError::Infeasible {
                            a,
                            sum,
                            discriminant,
                        }) => {
                            assert!(discriminant < 0.0, "{case} x {factor}");
                            assert_eq!(a, s * z.conj());
                            assert!(
                                (sum - (2.0 * a.re + 0.7225)).abs() < 1e-12 * sum.abs().max(1.0)
                            );
                        }
                        other => panic!("{case} x {factor}: {other:?}"),
                    }
                }
            }
        }
        assert_eq!(limits_found, 24);

        // Reactive Power alone toward the system through a pure reactance
        // supports the voltage and has no limit:
        // V_ls = [V_hs + sqrt(V_hs^2 + 4 Q X)] / 2 at angle 0, to the last
        // digits, up to a million per unit.
        for q in [1.0, 1e3, 1e6] {
            let v =
                low_side_voltage_exact(Complex::new(0.0, q), Complex::new(0.0, 0.1214)).unwrap();
            let expected = (0.85 + (0.7225 + 4.0 * q * 0.1214).sqrt()) / 2.0;
            assert!((v.v_ls_abs_pu / expected - 1.0).abs() < 1e-15, "Q = {q}");
            assert!((v.v_ls_pu.re / expected - 1.0).abs() < 1e-15, "Q = {q}");
            assert_eq!((v.v_ls_pu.im, v.angle_deg), (0.0, 0.0), "Q = {q}");
        }
        // The part of one in a million has a price where no plant is:
        // with A = Q X the value under the root is V_hs^4 + 4 A V_hs^2
        // against (2 A + V_hs^2)^2, a part of about V_hs^2 / A, which
        // falls to 10^-6 at A = 7.2e5, Q = 6e6 per unit. From there on no
        // voltage is given, although the equation has a solution.
        for q in [1e7, 1e9, 1e13, 1e20, 1e100] {
            match low_side_voltage_exact(Complex::new(0.0, q), Complex::new(0.0, 0.1214)) {
                Err(ExactVoltageError::Infeasible {
                    sum, discriminant, ..
                }) => {
                    assert!(discriminant > 0.0, "Q = {q}");
                    assert!(discriminant <= 1e-6 * sum * sum, "Q = {q}");
                }
                other => panic!("Q = {q}: {other:?}"),
            }
        }
    }

    #[test]
    fn zero_under_the_square_root_is_no_solution() {
        // Real Power only through a pure reactance: the limit is
        // P X = V_hs^2 / 2, where the angle between the voltages is 45
        // degrees and |V_ls| = V_hs / sqrt(2) = 0.601040764008565 per unit.
        // With X = 1 and P half the square of 0.85 as f64 holds it, the
        // value under the square root is exactly zero: the largest load the
        // transformer can carry, at which no voltage is given (section 8.5).
        let limit = (0.85 * 0.85) / 2.0;
        let error =
            low_side_voltage_exact(Complex::new(limit, 0.0), Complex::new(0.0, 1.0)).unwrap_err();
        assert_eq!(
            error,
            ExactVoltageError::Infeasible {
                a: Complex::new(0.0, -limit),
                sum: 0.85 * 0.85,
                discriminant: 0.0,
            }
        );
        assert!(error
            .to_string()
            .starts_with("the voltage equation gives no voltage: the load is at or beyond"));

        // The next larger Real Power that f64 can hold: no solution, with
        // the values of the formula.
        let above = f64::from_bits(limit.to_bits() + 1);
        let error =
            low_side_voltage_exact(Complex::new(above, 0.0), Complex::new(0.0, 1.0)).unwrap_err();
        match error {
            ExactVoltageError::Infeasible {
                a,
                sum,
                discriminant,
            } => {
                assert_eq!(a, Complex::new(0.0, -above));
                assert_eq!(sum, 0.85 * 0.85);
                assert!(discriminant < 0.0 && discriminant > -1e-15);
            }
            other => panic!("{other:?}"),
        }
        // Reactive Power drawn from the system through the reactance:
        // V_hs^2 + 4 Q X < 0 has no solution.
        assert!(matches!(
            low_side_voltage_exact(Complex::new(0.0, -2.0), Complex::new(0.0, 0.2)),
            Err(ExactVoltageError::Infeasible { .. })
        ));

        // Below the limit. For this load the value under the root is
        // V_hs^4 - 4 P^2 against the square V_hs^4: the part
        // 1 - (P / limit)^2, which is 2 d for P = limit x (1 - d) (own
        // calculation). It passes one part in a million at d = 5e-7.
        //
        // One part in 10^7 below the limit: the part is 2e-7, no voltage.
        // The same for every smaller distance from the limit.
        for below in [1e-7, 1e-9, 1e-12, 1e-13] {
            match low_side_voltage_exact(
                Complex::new(limit * (1.0 - below), 0.0),
                Complex::new(0.0, 1.0),
            ) {
                Err(ExactVoltageError::Infeasible {
                    sum, discriminant, ..
                }) => {
                    assert!(discriminant > 0.0);
                    assert!((discriminant / (sum * sum) / (2.0 * below) - 1.0).abs() < 1e-2);
                }
                other => panic!("{below}: {other:?}"),
            }
        }
        // One part in a million below the limit: the part is 2e-6, and
        // the voltage is given. It is the limit voltage within a
        // thousandth: |V_ls|^2 = (V_hs^2 / 2)(1 + sqrt(2e-6)).
        let s = Complex::new(limit * (1.0 - 1e-6), 0.0);
        let v = low_side_voltage_exact(s, Complex::new(0.0, 1.0)).unwrap();
        assert!((v.discriminant / (v.sum * v.sum) / 2e-6 - 1.0).abs() < 1e-3);
        assert!((v.v_ls_sq / limit - (1.0 + 2e-6_f64.sqrt())).abs() < 1e-6);
        assert!((v.v_ls_abs_pu - 0.601_040_764_008_565_4).abs() < 1e-3);
        assert!(v.angle_deg < 45.0 && v.angle_deg > 44.9);
        assert!(residual(v.v_ls_pu, s, Complex::new(0.0, 1.0)) < 1e-12);
    }

    #[test]
    fn at_the_limiting_load_no_voltage_is_given() {
        // Sections 8.5 and 9.4 together: the value under the square root
        // is computed in double precision, and within about one part in
        // 10^15 of the largest load the transformer can carry its sign is
        // decided by rounding. A voltage is given only when the value is
        // greater than one part in a million of (2 Re A + V_hs^2)^2, so
        // that rounding decides nothing. The exact values named here were found
        // outside this code with exact fractions, the arguments taken as
        // the f64 numbers they are and V_hs as 17/20.
        //
        // A load just beyond the limit: the exact value under the root is
        // -4.2e-18, the computed one is 0. Read by its sign alone it would
        // be given the voltage at which the two solutions coincide.
        let s = Complex::new(0.164_308_444_828_597_44, -0.399_822_118_184_413_4);
        let z = Complex::new(0.0, 0.434_148_068_553_490_25);
        match low_side_voltage_exact(s, z) {
            Err(ExactVoltageError::Infeasible { discriminant, .. }) => {
                assert_eq!(discriminant, 0.0);
            }
            other => panic!("{other:?}"),
        }

        // A load just within the limit: the exact value under the root is
        // +5.7e-17, the computed one is -1.1e-16, one unit in the last place
        // of the terms it is formed from. No voltage.
        let s = Complex::new(1.456_188_166_456_470_4, -0.152_208_992_270_168_96);
        let z = Complex::new(0.0, 0.223_500_093_581_342_54);
        match low_side_voltage_exact(s, z) {
            Err(ExactVoltageError::Infeasible { discriminant, .. }) => {
                assert_eq!(discriminant, -f64::EPSILON / 2.0);
            }
            other => panic!("{other:?}"),
        }
        // With the next smaller Real Power that f64 can hold the computed
        // value is positive, +1.1e-16 (exact: +1.9e-16): 4.4 parts in 10^16
        // of the square, far within one part in a million. No voltage.
        let next = Complex::new(f64::from_bits(s.re.to_bits() - 1), s.im);
        match low_side_voltage_exact(next, z) {
            Err(ExactVoltageError::Infeasible { discriminant, .. }) => {
                assert_eq!(discriminant, f64::EPSILON / 2.0);
            }
            other => panic!("{other:?}"),
        }
        // The same load one part in 10^9 smaller is still within one part
        // in a million of the limit by the value under the root: no
        // voltage. One part in 10^4 smaller it has a voltage, and it
        // satisfies the equation.
        assert!(matches!(
            low_side_voltage_exact(s.scale(1.0 - 1e-9), z),
            Err(ExactVoltageError::Infeasible { .. })
        ));
        let lower = s.scale(1.0 - 1e-4);
        let v = low_side_voltage_exact(lower, z).unwrap();
        assert!(v.discriminant > 1e-6 * v.sum * v.sum);
        assert!(residual(v.v_ls_pu, lower, z) < 1e-12);
    }

    #[test]
    fn a_voltage_given_is_never_beyond_the_limit() {
        // Loads scaled to the limit and from a few parts in 10^16 to a part
        // in 10^8 to either side of it, for many directions of S and
        // impedances. With A = S x conj(Z) for the unscaled load, the
        // value under the root for the load t S is
        // D(t) = V_hs^4 + 4 t Re A V_hs^2 - 4 t^2 (Im A)^2, which is zero at
        // t0 = V_hs^2 (Re A + |A|) / (2 (Im A)^2). At t = t0 (1 - d) it is
        // D = d (V_hs^4 + 4 t0^2 (Im A)^2) to first order, against the
        // square (2 t0 Re A + V_hs^2)^2 = 4 t0^2 |A|^2 (own derivation).
        // The part that section 8.5 compares with one in a million is
        // therefore d x (V_hs^4 + 4 t0^2 (Im A)^2) / (4 t0^2 |A|^2).
        //
        // No load at or beyond the limit is given a voltage, a load whose
        // part is 2e-6 or more always is, and one whose part is 5e-7 or
        // less never is. (Outside this code the same was checked with exact
        // fractions over four million loads: no voltage was given where
        // the exact value under the root is zero or negative.)
        let directions = [
            Complex::new(1.0, 0.0),
            Complex::new(1.0, 0.3),
            Complex::new(1.0, -0.3),
            Complex::new(0.2, -1.0),
            Complex::new(0.0, -1.0),
            Complex::new(1.0, 1.5),
            Complex::new(-1.0, 0.2),
            Complex::new(0.775, 1.275),
        ];
        let impedances = [
            impedance(0.1214, None),
            impedance(0.1214, Some(48.4)),
            impedance(0.3, Some(10.0)),
            impedance(0.05, Some(4.0)),
            impedance(0.5, Some(3.0)),
            Complex::new(-0.0003, 0.015),
        ];
        let v_sq = 0.7225;
        let (mut given, mut refused) = (0, 0);
        for &direction in &directions {
            for &z in &impedances {
                let a = direction * z.conj();
                let limit = if a.im == 0.0 {
                    // Reactive Power drawn through a pure reactance:
                    // D(t) = V_hs^4 + 4 t Re A V_hs^2 with Re A < 0.
                    v_sq / (-4.0 * a.re)
                } else {
                    v_sq * (a.re + a.abs()) / (2.0 * a.im * a.im)
                };
                assert!(limit.is_finite() && limit > 0.0, "{direction:?} {z:?}");
                let at_limit = 4.0 * limit * limit * a.im * a.im;
                let per_step =
                    (v_sq * v_sq + at_limit) / (4.0 * limit * limit * (a.re * a.re + a.im * a.im));
                for step in [
                    0.0, 1e-16, 1e-15, 1e-14, 1e-13, 1e-12, 1e-11, 1e-10, 1e-9, 1e-8, 1e-7, 3e-7,
                    1e-6, 3e-6, 1e-5, 1e-4,
                ] {
                    for side in [-1.0, 1.0] {
                        // The part of the square expected for this load;
                        // negative beyond the limit.
                        let part = -side * step * per_step;
                        let s = direction.scale(limit * (1.0 + side * step));
                        let case = format!("{direction:?} {z:?} x (1 + {}): {part}", side * step);
                        match low_side_voltage_exact(s, z) {
                            Ok(v) => {
                                given += 1;
                                assert!(part > 5e-7, "{case}");
                                assert!(v.discriminant > 1e-6 * v.sum * v.sum, "{case}");
                                // A voltage that is given satisfies the
                                // equation to the digits of section 10.2.
                                assert!(residual(v.v_ls_pu, s, z) < 1e-12, "{case}");
                            }
                            Err(ExactVoltageError::Infeasible { .. }) => {
                                refused += 1;
                                assert!(part < 2e-6, "{case}");
                            }
                            Err(other) => panic!("{case}: {other:?}"),
                        }
                    }
                }
            }
        }
        assert!(given >= 100 && refused >= 500, "{given} {refused}");
    }

    #[test]
    fn a_voltage_given_keeps_the_digits_of_the_comparison() {
        // Sections 8.5 and 9.4: next to the limiting load the value under
        // the square root is a difference that has lost most of its
        // digits, and the voltage with it. With a band of one part in
        // 10^12 this load (value under the root 1.146e-12 of the square)
        // was given 0.42605263525705345 per unit, where exact arithmetic
        // on the same numbers gives 0.42605263537055144: 2.7 parts in
        // 10^10, more than the one part in 10^12 of section 10.2. With one
        // part in a million it is given no voltage.
        let s = Complex::new(-0.299_833_123_925_458_9, 0.040_928_913_446_343_45);
        let z = Complex::new(0.577_096_391_270_611_4, -0.163_618_621_697_652_84);
        match low_side_voltage_exact(s, z) {
            Err(ExactVoltageError::Infeasible {
                sum, discriminant, ..
            }) => {
                let part = discriminant / (sum * sum);
                assert!(part > 1.1e-12 && part < 1.2e-12, "{part}");
            }
            other => panic!("{other:?}"),
        }
        // The load of 60 000 just above the new band whose voltage is
        // furthest from exact arithmetic (script band_accuracy.py of the
        // stage that set the band: fractions and 60-digit roots on the
        // same doubles): the part is 1.218e-6 and the voltage is right
        // to 3.3 parts in 10^13.
        let s = Complex::new(-0.718_390_539_451_186_2, -0.259_485_815_517_651_76);
        let z = Complex::new(0.236_689_353_315_091_75, 0.033_315_211_885_235_896);
        let v = low_side_voltage_exact(s, z).unwrap();
        let part = v.discriminant / (v.sum * v.sum);
        assert!(part > 1.2e-6 && part < 1.3e-6, "{part}");
        let exact = 0.427_517_597_108_032_773_5;
        assert!(
            (v.v_ls_abs_pu / exact - 1.0).abs() < 1e-12,
            "{}",
            v.v_ls_abs_pu
        );
        assert_eq!(SOLUTION_ABOVE_PART, 1.0e-6);
    }

    #[test]
    fn the_methods_document_states_the_least_value_of_the_kernel() {
        // docs/calculation-basis.md states the least value twice: in
        // words in section 3.5.5 and as a number in the pseudocode of
        // `v_low`. Both are the constant of the kernel. The pseudocode
        // read one part in 10^12 after the kernel and the rules had moved
        // to one part in a million.
        let methods = include_str!("../../../../../docs/calculation-basis.md");
        let part = format!("{SOLUTION_ABOVE_PART:e}");
        assert_eq!(part, "1e-6");
        let lines: Vec<&str> = (methods.lines())
            .filter(|line| line.trim_start().starts_with("if disc <="))
            .collect();
        assert_eq!(lines.len(), 1, "{lines:?}");
        assert!(
            lines[0].contains(&format!("if disc <= {part} * b^2: option not available")),
            "{}",
            lines[0]
        );
        let flat = methods.split_whitespace().collect::<Vec<_>>().join(" ");
        assert!(flat.contains(
            "With one part in a million no flow at or beyond the limit is given a voltage"
        ));
        // The rules say the same (section 8.5).
        let rules = include_str!("../../../../../docs/architecture.md");
        let flat = rules.split_whitespace().collect::<Vec<_>>().join(" ");
        assert!(flat.contains(
            "With one part in a million no load at or beyond the limit is given a voltage"
        ));
    }

    #[test]
    fn a_value_under_the_root_equal_to_the_least_value_gives_no_voltage() {
        // Section 8.5: a voltage is given only when the value under the
        // square root is greater than one part in a million of the first
        // square; a value equal to it gives none. A load for which the
        // two computed numbers are equal bit for bit, found by search
        // (script band_equality.py): Z = 1 + j0 per unit, so that
        // A = S x conj(Z) = S exactly.
        let z = Complex::new(1.0, 0.0);
        let s = Complex::new(-0.161_249_999_983_246_6, 0.118_314_823_720_885_88);
        match low_side_voltage_exact(s, z) {
            Err(ExactVoltageError::Infeasible {
                a,
                sum,
                discriminant,
            }) => {
                assert_eq!(a, s);
                assert_eq!(sum, 0.400_000_000_033_506_7);
                assert_eq!(discriminant, 1.600_000_000_268_053_7e-7);
                assert_eq!(discriminant, SOLUTION_ABOVE_PART * (sum * sum));
            }
            other => panic!("{other:?}"),
        }
        // With the next Reactive Power for which the value under the root
        // is one step of its arithmetic (1.1e-16) larger, the voltage is
        // given.
        let s = Complex::new(s.re, 0.118_314_823_720_885_86);
        let v = low_side_voltage_exact(s, z).unwrap();
        assert_eq!(v.discriminant, 1.600_000_001_378_276_7e-7);
        assert!(v.discriminant > SOLUTION_ABOVE_PART * (v.sum * v.sum));
        assert!(residual(v.v_ls_pu, s, z) < 1e-12);
    }

    #[test]
    fn a_load_far_beyond_the_limit_is_no_solution_at_any_magnitude() {
        // S = -1e16, Z = 1: A = -1e16 and
        // 2 Re A + V_hs^2 = -2e16 (0.7225 is lost in rounding). As the
        // difference of two squares the value under the square root would be
        // 4e32 - 4e32 = 0; its true value is
        // V_hs^4 - 4e16 V_hs^2 = -2.89e16.
        let result = low_side_voltage_exact(Complex::new(-1e16, 0.0), Complex::new(1.0, 0.0));
        match result {
            Err(ExactVoltageError::Infeasible {
                a,
                sum,
                discriminant,
            }) => {
                assert_eq!(a, Complex::new(-1e16, 0.0));
                assert_eq!(sum, -2e16);
                assert!(
                    (discriminant / -2.89e16 - 1.0).abs() < 1e-15,
                    "{discriminant}"
                );
            }
            other => panic!("{other:?}"),
        }
        // The direct solver finds no solution either.
        assert_eq!(
            bisection(Complex::new(-1e16, 0.0), Complex::new(1.0, 0.0)),
            None
        );

        // The same loss on the other side: S = 1e11 + j1e20 through j0.1214
        // gives A = 1.214e19 - j1.214e10. The true value under the square
        // root is V_hs^4 + 4 (1.214e19 x 0.7225 - 1.214e10^2) = -5.544e20
        // (evaluated outside this code with 60-digit decimals): no
        // solution. The difference of the two squares is exactly zero.
        let result = low_side_voltage_exact(Complex::new(1e11, 1e20), Complex::new(0.0, 0.1214));
        match result {
            Err(ExactVoltageError::Infeasible { discriminant, .. }) => {
                assert!(
                    (discriminant / -5.544_338e20 - 1.0).abs() < 1e-6,
                    "{discriminant}"
                );
            }
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn closed_form_special_cases() {
        // No load: the low-side voltage is the high-side voltage.
        let v = low_side_voltage_exact(Complex::ZERO, Complex::new(0.003, 0.12)).unwrap();
        assert_eq!(v.v_ls_pu, Complex::new(0.85, 0.0));
        assert!((v.v_ls_abs_pu - 0.85).abs() < 1e-16);
        assert_eq!(v.angle_deg, 0.0);

        // No impedance: the same voltage.
        let v = low_side_voltage_exact(Complex::new(0.8, 1.2), Complex::ZERO).unwrap();
        assert_eq!(v.v_ls_pu, Complex::new(0.85, 0.0));

        // Reactive Power only through a pure reactance: the angle is zero
        // and V = [V_hs + sqrt(V_hs^2 + 4 Q X)] / 2.
        let v = low_side_voltage_exact(Complex::new(0.0, 1.5), Complex::new(0.0, 0.1)).unwrap();
        let expected = (0.85 + (0.85f64 * 0.85 + 4.0 * 1.5 * 0.1).sqrt()) / 2.0;
        assert!((v.v_ls_abs_pu - expected).abs() < 1e-15);
        assert_eq!(v.v_ls_pu.im, 0.0);
        assert_eq!(v.angle_deg, 0.0);

        // Real Power in the other direction (into the low side): the low
        // side lags the high side.
        let s = Complex::new(-0.5, 0.0);
        let z = Complex::new(0.0, 0.1);
        let v = low_side_voltage_exact(s, z).unwrap();
        assert!(v.angle_deg < 0.0);
        assert!(residual(v.v_ls_pu, s, z) < 1e-15);
        // A star leg with a negative part (section 8.6) is a valid impedance.
        let z = Complex::new(-0.0003, 0.12);
        let v = low_side_voltage_exact(Complex::new(0.6, 0.9), z).unwrap();
        assert!(residual(v.v_ls_pu, Complex::new(0.6, 0.9), z) < 1e-15);
    }

    #[test]
    fn closed_form_rejects_unusable_arguments() {
        let s = Complex::new(0.8, 1.2);
        let z = Complex::new(0.0, 0.12);
        let not_finite = |argument| {
            Err(ExactVoltageError::Argument(ArgumentError::NotFinite {
                argument,
            }))
        };
        for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            assert_eq!(
                low_side_voltage_exact(Complex::new(bad, 1.2), z),
                not_finite("s_pu.re")
            );
            assert_eq!(
                low_side_voltage_exact(Complex::new(0.8, bad), z),
                not_finite("s_pu.im")
            );
            assert_eq!(
                low_side_voltage_exact(s, Complex::new(bad, 0.12)),
                not_finite("z_pu.re")
            );
            assert_eq!(
                low_side_voltage_exact(s, Complex::new(0.0, bad)),
                not_finite("z_pu.im")
            );
        }
        // Finite arguments whose products are too large for f64.
        let huge = Complex::new(1e200, 1e200);
        assert_eq!(
            low_side_voltage_exact(huge, huge),
            Err(ExactVoltageError::Argument(ArgumentError::NotRepresentable))
        );
        // A = -j1e160: the square of Im A.
        assert_eq!(
            low_side_voltage_exact(Complex::new(1e160, 0.0), Complex::new(0.0, 1.0)),
            Err(ExactVoltageError::Argument(ArgumentError::NotRepresentable))
        );
        // A = 1e160: the square of 2 Re A + V_hs^2.
        assert_eq!(
            low_side_voltage_exact(Complex::new(0.0, 1e160), Complex::new(0.0, 1.0)),
            Err(ExactVoltageError::Argument(ArgumentError::NotRepresentable))
        );
        // The current is not part of the result, so a current too large
        // for f64 cannot refuse a voltage. S = -j1.7e308,
        // Z = j1e-309: A = -0.17, sum 0.3825, under the root 0.03070625,
        // |V_ls| = sqrt((0.3825 + sqrt(0.03070625)) / 2) = 0.5281.
        let v =
            low_side_voltage_exact(Complex::new(0.0, -1.7e308), Complex::new(0.0, 1e-309)).unwrap();
        assert_eq!(format!("{:.4}", v.v_ls_abs_pu), "0.5281");
    }

    #[test]
    fn closed_form_never_returns_a_non_finite_value() {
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
        let (mut solved, mut infeasible, mut too_large) = (0, 0, 0);
        for &p in &numbers {
            for &q in &numbers {
                for &r in &[0.0, 1e-9, 0.003, 1e200, -0.001] {
                    for &x in &[0.0, 5e-324, 0.1214, 0.5, 1e300, -0.2] {
                        match low_side_voltage_exact(Complex::new(p, q), Complex::new(r, x)) {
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
                                ] {
                                    assert!(value.is_finite(), "{p} {q} {r} {x}: {v:?}");
                                }
                                assert!(v.v_ls_sq > 0.0 && v.v_ls_abs_pu > 0.0);
                                assert!(v.discriminant > 1e-6 * v.sum * v.sum && v.sum > 0.36);
                                // No zero carries a sign.
                                for zero in [v.v_ls_pu.im, v.angle_deg] {
                                    assert!(zero != 0.0 || zero.is_sign_positive(), "{v:?}");
                                }
                            }
                            Err(ExactVoltageError::Infeasible {
                                a,
                                sum,
                                discriminant,
                            }) => {
                                infeasible += 1;
                                assert!(a.is_finite() && sum.is_finite());
                                assert!(discriminant.is_finite());
                                assert!(discriminant <= 1e-6 * sum * sum);
                            }
                            Err(ExactVoltageError::Argument(ArgumentError::NotRepresentable)) => {
                                too_large += 1;
                            }
                            Err(other) => panic!("{p} {q} {r} {x}: {other:?}"),
                        }
                    }
                }
            }
        }
        assert!(
            solved > 500 && infeasible > 500 && too_large > 500,
            "{solved} {infeasible} {too_large}"
        );
    }
}
