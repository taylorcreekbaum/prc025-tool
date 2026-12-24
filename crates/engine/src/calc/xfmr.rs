//! Transformer impedance and calculated voltage: sections 8.4 to 8.6 of `docs/architecture.md`.
//!
//! Content
//! - [`transformer_impedance`]: `R` and `X` in per unit from the entered
//!   [`ImpedanceData`](crate::model::ImpedanceData), for every
//!   entry mode of section 8.4, with the typical X/R of IEEE C37.010
//!   ([`typical_x_over_r`]).
//! - [`low_side_voltage_exact`]: the closed form of section 8.5 for a
//!   two-winding GSU. It is the only method of that section.
//! - [`three_winding_impedance`], [`star_equivalent`] and
//!   [`three_winding_voltages`]: section 8.6 for a three-winding GSU.
//! - [`change_base`] and [`per_unit_power`]: the per-unit system of sections
//!   8.5 and 8.6.
//!
//! Not in this module, because the rules do not call for it
//! - A flow is not divided between transformers (section 8.5, "Several
//!   transformers in `G`"): with several GSU transformers the "b" options
//!   are not available or the element is not supported, and the layer that
//!   knows the diagram decides which.
//! - Ratios are not compared here. Section 11.3, item 1, holds the one
//!   comparison of ratios; it is made in `calc::ratio` for the whole
//!   engine, and the layer that forms the in-service ratios (sections 8.2
//!   and 8.3) calls it there.
//! - No setting is compared with a limit here (section 10.2): the kernel
//!   has nothing to ask of `calc::compare`, where that comparison is made
//!   for the whole engine.
//!
//! Conventions of every function of this module
//! - Per unit. Powers and impedances are on one three-phase MVA base, named
//!   in the documentation of the function. A voltage is in per unit of the
//!   voltage base of its own terminal, so that the ideal turns ratio does not
//!   appear in the equations (section 8.5: the high-side base is the system
//!   nominal voltage, the low-side base is that voltage times the in-service
//!   ratio).
//! - Balanced three-phase, positive sequence, fundamental frequency. The
//!   transformer is a series impedance: magnetising branch, phase shift of
//!   the vector group and saturation are not modelled. The impedance is the
//!   nameplate value at the nominal ratio, not corrected for the tap
//!   (section 8.3, rule 6).
//! - Direction of flow. `S = P + jQ` is the complex power that leaves the
//!   terminals of a generator-side winding toward the transformer; `P > 0`
//!   and `Q > 0` are Real and Reactive Power flowing toward the Transmission
//!   system. The current `I = conj(S / V)` flows the same way, so that the
//!   voltage of the generator-side terminal is the voltage of the grid-side
//!   terminal plus `Z x I`.
//! - The grid-side voltage is 0.85 per unit ([`HIGH_SIDE_VOLTAGE_PU`]) and
//!   the angle reference: angle 0.
//! - Angles are in degrees in results; no function takes an angle.
//! - Every function is total: it never panics, and it returns a typed error
//!   for an input that is not finite or out of range. No result holds a NaN
//!   or an infinite value.
//! - No intermediate value is rounded (section 9.4).
//!
//! The same result on every platform (sections 2 and 9.4: the same project
//! gives the same evaluation, byte for byte). Every value is computed with
//! `+`, `-`, `x`, `/` and `sqrt`, which IEEE 754 rounds identically
//! everywhere, and with two functions of `calc::math`, which the whole
//! engine shares: the logarithm for the position on the typical X/R curve
//! (section 8.4, interpolation in `log10(MVA)`) and the arctangent for the
//! angle of a voltage. No function of the platform mathematics library is
//! called.

mod impedance;
mod three_winding;
mod two_winding;

pub use impedance::{
    transformer_impedance, typical_x_over_r, FieldProblem, FieldRange, ImpedanceError,
    ImpedanceField, InvalidImpedanceField, TransformerImpedance, TypicalXOverR, TYPICAL_XR_CURVE,
    TYPICAL_XR_MULTIPLIER_OFAF, TYPICAL_XR_MULTIPLIER_ONAF_BELOW_BOUNDARY,
    TYPICAL_XR_MULTIPLIER_ONAF_FROM_BOUNDARY, TYPICAL_XR_MULTIPLIER_ONAN,
    TYPICAL_XR_ONAF_BOUNDARY_MVA,
};
pub use three_winding::{
    star_equivalent, three_winding_impedance, three_winding_voltages, PairErrors, PairImpedance,
    StarBranch, StarEquivalent, StarVoltageError, StarVoltages, ThreeWindingImpedance, WindingPair,
    STAR_MAX_PASSES, STAR_START_PU, STAR_TOLERANCE_PU,
};
pub use two_winding::{
    low_side_voltage_exact, ExactVoltage, ExactVoltageError, HIGH_SIDE_VOLTAGE_PU,
    SOLUTION_ABOVE_PART,
};

use super::complex::Complex;

/// An argument of a kernel function of sections 8.4 to 8.6 that cannot be
/// used. The functions return it instead of a non-finite result.
#[derive(Debug, Clone, Copy, PartialEq, thiserror::Error)]
pub enum ArgumentError {
    /// The argument is NaN or infinite.
    #[error("the argument `{argument}` is not a finite number")]
    NotFinite {
        /// Name of the parameter in the signature of the function that
        /// returned the error; for a complex parameter the name is followed
        /// by `.re` or `.im`.
        argument: &'static str,
    },
    /// The argument is finite but not greater than zero.
    #[error("the argument `{argument}` must be greater than zero, it is {value}")]
    NotPositive {
        /// Name of the parameter in the signature of the function that
        /// returned the error.
        argument: &'static str,
        /// The value received, in the unit of the argument (MVA for a base).
        value: f64,
    },
    /// Every argument is finite and in range, but a result or an
    /// intermediate value is not a finite `f64` (overflow), or a quantity
    /// that is divided by is zero after rounding (underflow).
    #[error("the result cannot be represented as a finite number")]
    NotRepresentable,
}

/// `value` when it is finite, otherwise the typed error naming `argument`.
fn finite(argument: &'static str, value: f64) -> Result<f64, ArgumentError> {
    if value.is_finite() {
        Ok(value)
    } else {
        Err(ArgumentError::NotFinite { argument })
    }
}

/// `value` when it is finite and greater than zero, otherwise the typed error
/// naming `argument`.
fn positive(argument: &'static str, value: f64) -> Result<f64, ArgumentError> {
    let value = finite(argument, value)?;
    if value > 0.0 {
        Ok(value)
    } else {
        Err(ArgumentError::NotPositive { argument, value })
    }
}

/// `value` when both parts are finite, otherwise the typed error naming the
/// part: `re_name` or `im_name`.
fn finite_complex(
    re_name: &'static str,
    im_name: &'static str,
    value: Complex,
) -> Result<Complex, ArgumentError> {
    finite(re_name, value.re)?;
    finite(im_name, value.im)?;
    Ok(value)
}

/// `value` when both parts are finite, otherwise
/// [`ArgumentError::NotRepresentable`]: a check on results.
fn representable(value: Complex) -> Result<Complex, ArgumentError> {
    if value.is_finite() {
        Ok(value)
    } else {
        Err(ArgumentError::NotRepresentable)
    }
}

/// Change of the MVA base of a per-unit impedance (section 8.6, step 1:
/// `Z_ij = (R_ij + jX_ij) x S_c / baseMva_ij`):
/// `Z_to = Z_from x to_base_mva / from_base_mva`.
///
/// `z_pu` is in per unit on `from_base_mva`; the result is in per unit on
/// `to_base_mva`. Both bases are three-phase MVA, finite and greater than
/// zero; the voltage base is unchanged. The factor `to / from` is formed
/// first, so that equal bases return `z_pu` unchanged, bit for bit. (A
/// per-unit power changes base with the inverse factor.)
pub fn change_base(
    z_pu: Complex,
    from_base_mva: f64,
    to_base_mva: f64,
) -> Result<Complex, ArgumentError> {
    let z_pu = finite_complex("z_pu.re", "z_pu.im", z_pu)?;
    let from_base_mva = positive("from_base_mva", from_base_mva)?;
    let to_base_mva = positive("to_base_mva", to_base_mva)?;
    let factor = to_base_mva / from_base_mva;
    if !factor.is_finite() || factor == 0.0 {
        return Err(ArgumentError::NotRepresentable);
    }
    representable(scale_to_base(z_pu, from_base_mva, to_base_mva))
}

/// The formula of [`change_base`], without a check: the factor `to / from`
/// is formed first.
fn scale_to_base(z_pu: Complex, from_base_mva: f64, to_base_mva: f64) -> Complex {
    z_pu.scale(to_base_mva / from_base_mva)
}

/// Complex power in per unit from megawatts and megavars (the per-unit
/// system of section 8.5, used again by section 8.6, step 3):
/// `S = (P + jQ) / base_mva`.
///
/// `p_mw` is three-phase Real Power in MW, `q_mvar` three-phase Reactive
/// Power in Mvar, both finite and of either sign; `base_mva` is the
/// three-phase MVA base, finite and greater than zero. The result is in per
/// unit on `base_mva`.
pub fn per_unit_power(p_mw: f64, q_mvar: f64, base_mva: f64) -> Result<Complex, ArgumentError> {
    let p_mw = finite("p_mw", p_mw)?;
    let q_mvar = finite("q_mvar", q_mvar)?;
    let base_mva = positive("base_mva", base_mva)?;
    representable(Complex::new(p_mw / base_mva, q_mvar / base_mva))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn change_of_base_follows_the_rule() {
        // Option 1b example, Eq. (13) of the standard: 12.14 % on 903 MVA is
        // 0.1214 x 767.6 / 903 = 0.103196722... on 767.6 MVA.
        let z = change_base(Complex::new(0.0, 0.1214), 903.0, 767.6).unwrap();
        assert_eq!(z.re, 0.0);
        assert!((z.im - 0.103_196_722_037_652_27).abs() < 1e-16, "{}", z.im);
        // 6.5 % on 150 MVA is 13 % on 300 MVA; resistance and reactance alike.
        let z = change_base(Complex::new(0.002, 0.065), 150.0, 300.0).unwrap();
        assert_eq!(z, Complex::new(0.004, 0.13));
        // a negative part (a star leg) is converted as it is
        let z = change_base(Complex::new(-0.0003, 0.015), 300.0, 100.0).unwrap();
        assert!((z.re + 0.0001).abs() < 1e-18 && (z.im - 0.005).abs() < 1e-17);
    }

    #[test]
    fn change_of_base_round_trips() {
        let bases = [0.5, 2.5, 16.0, 45.0, 100.0, 150.0, 767.6, 903.0, 1234.5];
        let impedances = [
            Complex::new(0.0, 0.1214),
            Complex::new(0.002_507_729_265_910_795_8, 0.121_374_096_470_082_52),
            Complex::new(-0.000_308_714_552_551_043_4, 0.015_015_804_636_725_541),
            Complex::ZERO,
        ];
        for &z in &impedances {
            for &from in &bases {
                // the same base returns the operand bit for bit
                assert_eq!(change_base(z, from, from).unwrap(), z);
                for &to in &bases {
                    let there = change_base(z, from, to).unwrap();
                    let back = change_base(there, to, from).unwrap();
                    assert!((back.re - z.re).abs() <= 4.0 * f64::EPSILON * z.re.abs());
                    assert!((back.im - z.im).abs() <= 4.0 * f64::EPSILON * z.im.abs());
                    // two steps equal one step: from -> to -> 100 against from -> 100
                    let two_steps = change_base(there, to, 100.0).unwrap();
                    let one_step = change_base(z, from, 100.0).unwrap();
                    assert!(
                        (two_steps.re - one_step.re).abs()
                            <= 4.0 * f64::EPSILON * one_step.re.abs()
                    );
                    assert!(
                        (two_steps.im - one_step.im).abs()
                            <= 4.0 * f64::EPSILON * one_step.im.abs()
                    );
                    // the ohmic value is unchanged: Z_pu / base is invariant
                    assert!(
                        (there.im / to - z.im / from).abs()
                            <= 4.0 * f64::EPSILON * (z.im / from).abs()
                    );
                }
            }
        }
    }

    #[test]
    fn change_of_base_rejects_unusable_arguments() {
        let z = Complex::new(0.0, 0.1);
        assert_eq!(
            change_base(Complex::new(f64::NAN, 0.1), 100.0, 200.0),
            Err(ArgumentError::NotFinite {
                argument: "z_pu.re"
            })
        );
        assert_eq!(
            change_base(Complex::new(0.0, f64::INFINITY), 100.0, 200.0),
            Err(ArgumentError::NotFinite {
                argument: "z_pu.im"
            })
        );
        assert_eq!(
            change_base(z, 0.0, 200.0),
            Err(ArgumentError::NotPositive {
                argument: "from_base_mva",
                value: 0.0
            })
        );
        assert_eq!(
            change_base(z, -100.0, 200.0),
            Err(ArgumentError::NotPositive {
                argument: "from_base_mva",
                value: -100.0
            })
        );
        assert_eq!(
            change_base(z, 100.0, 0.0),
            Err(ArgumentError::NotPositive {
                argument: "to_base_mva",
                value: 0.0
            })
        );
        assert_eq!(
            change_base(z, f64::NAN, 200.0),
            Err(ArgumentError::NotFinite {
                argument: "from_base_mva"
            })
        );
        assert_eq!(
            change_base(z, 100.0, f64::INFINITY),
            Err(ArgumentError::NotFinite {
                argument: "to_base_mva"
            })
        );
        // finite and positive, but the factor or the result is not representable
        assert_eq!(
            change_base(z, 1e-300, 1e300),
            Err(ArgumentError::NotRepresentable)
        );
        assert_eq!(
            change_base(z, 1e300, 1e-300),
            Err(ArgumentError::NotRepresentable)
        );
        assert_eq!(
            change_base(Complex::new(0.0, 1e300), 1.0, 1e300),
            Err(ArgumentError::NotRepresentable)
        );
    }

    #[test]
    fn per_unit_power_follows_the_rule() {
        // Option 1b example on the GSU base: P = 700 / 903, Q = 1.5 x 903 x 0.85 / 903 = 1.275.
        let s = per_unit_power(700.0, 1.5 * 903.0 * 0.85, 903.0).unwrap();
        assert!((s.re - 0.775_193_798_449_612_4).abs() < 1e-16, "{}", s.re);
        assert!((s.im - 1.275).abs() < 4.0 * f64::EPSILON, "{}", s.im);
        // On the standard's 767.6 MVA base, Eq. (11) and (12): 0.911933..., 1.499902...
        let s = per_unit_power(700.0, 1151.325, 767.6).unwrap();
        assert!((s.re - 0.911_933_298_593).abs() < 1e-12);
        assert!((s.im - 1.499_902_292_86).abs() < 1e-11);
        // zero and negative flows are accepted
        assert_eq!(per_unit_power(0.0, 0.0, 100.0).unwrap(), Complex::ZERO);
        assert_eq!(
            per_unit_power(-50.0, -25.0, 100.0).unwrap(),
            Complex::new(-0.5, -0.25)
        );
        // per unit and back
        let s = per_unit_power(123.4, 56.7, 89.0).unwrap();
        assert!((s.re * 89.0 - 123.4).abs() < 1e-13 && (s.im * 89.0 - 56.7).abs() < 1e-13);
    }

    #[test]
    fn per_unit_power_rejects_unusable_arguments() {
        assert_eq!(
            per_unit_power(f64::NAN, 1.0, 100.0),
            Err(ArgumentError::NotFinite { argument: "p_mw" })
        );
        assert_eq!(
            per_unit_power(1.0, f64::NEG_INFINITY, 100.0),
            Err(ArgumentError::NotFinite { argument: "q_mvar" })
        );
        assert_eq!(
            per_unit_power(1.0, 1.0, 0.0),
            Err(ArgumentError::NotPositive {
                argument: "base_mva",
                value: 0.0
            })
        );
        assert_eq!(
            per_unit_power(1.0, 1.0, -5.0),
            Err(ArgumentError::NotPositive {
                argument: "base_mva",
                value: -5.0
            })
        );
        assert_eq!(
            per_unit_power(1.0, 1.0, f64::NAN),
            Err(ArgumentError::NotFinite {
                argument: "base_mva"
            })
        );
        assert_eq!(
            per_unit_power(1e300, 1.0, 1e-300),
            Err(ArgumentError::NotRepresentable)
        );
    }

    #[test]
    fn argument_errors_read_as_plain_sentences() {
        assert_eq!(
            ArgumentError::NotFinite {
                argument: "s_pu.re"
            }
            .to_string(),
            "the argument `s_pu.re` is not a finite number"
        );
        assert_eq!(
            ArgumentError::NotPositive {
                argument: "base_mva",
                value: -5.0
            }
            .to_string(),
            "the argument `base_mva` must be greater than zero, it is -5"
        );
        assert_eq!(
            ArgumentError::NotRepresentable.to_string(),
            "the result cannot be represented as a finite number"
        );
    }
}
