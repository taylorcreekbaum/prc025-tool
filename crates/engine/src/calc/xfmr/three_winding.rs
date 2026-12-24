//! Calculated voltage at the generator-side windings of a three-winding GSU:
//! section 8.6 of `docs/architecture.md` (owner decision D4).
//!
//! The transformer is represented by its star equivalent: three series
//! impedances `Z_1`, `Z_2`, `Z_3` from the terminals of the windings to a
//! common star point. The winding on the path to the grid, `g`, is held at
//! `V_g` = 0.85 per unit, angle 0. The other two windings, `a` and `b`, each
//! carry a complex power toward the transformer:
//!
//! ```text
//! I_k = conj(S_k / V_k)            k = a, b
//! V_0 = V_g + Z_g (I_a + I_b)      star point
//! V_k = V_0 + Z_k I_k
//! ```
//!
//! Everything is in per unit on one MVA base (the base of `z12`). Each
//! voltage is in per unit of the voltage base of its own winding, so the
//! turns ratios do not appear.

use crate::model::{ImpedanceData, WindingPort};

use super::super::complex::Complex;
use super::impedance::{transformer_impedance, ImpedanceError, TransformerImpedance};
use super::two_winding::HIGH_SIDE_VOLTAGE_PU;
use super::{finite_complex, representable, scale_to_base, ArgumentError};

/// Starting value of both winding voltages in the iteration of section 8.6,
/// step 4: 0.95 per unit at angle 0.
pub const STAR_START_PU: f64 = 0.95;

/// Convergence tolerance of the iteration of section 8.6, step 4: for both
/// windings the magnitude of the complex difference between the new and the
/// previous voltage is less than this value, in per unit (strictly less).
pub const STAR_TOLERANCE_PU: f64 = 1e-9;

/// Largest number of passes of the iteration of section 8.6, step 4.
pub const STAR_MAX_PASSES: u32 = 200;

// ---------------------------------------------------------------------------
// Pair impedances and star equivalent
// ---------------------------------------------------------------------------

/// A pair of windings of a three-winding transformer, whose impedance is
/// measured with the third winding open (section 8.6, step 1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindingPair {
    /// Windings 1 and 2: `z12`.
    W1W2,
    /// Windings 1 and 3: `z13`.
    W1W3,
    /// Windings 2 and 3: `z23`.
    W2W3,
}

impl WindingPair {
    /// The three pairs in the order `z12`, `z13`, `z23` (section 8.6).
    pub const ALL: [WindingPair; 3] = [WindingPair::W1W2, WindingPair::W1W3, WindingPair::W2W3];

    /// Key of the pair impedance in the saved `transformer3W` component
    /// (section 19.1): `z12`, `z13` or `z23`. The field path of an input of
    /// the pair is `component.<key>.<ImpedanceField::path()>`.
    pub const fn key(self) -> &'static str {
        match self {
            WindingPair::W1W2 => "z12",
            WindingPair::W1W3 => "z13",
            WindingPair::W2W3 => "z23",
        }
    }

    /// Name of the pair as the result contract prints it
    /// (`ImpedanceUsed.pair`, section 17): `w1-w2`, `w1-w3` or `w2-w3`.
    pub const fn label(self) -> &'static str {
        match self {
            WindingPair::W1W2 => "w1-w2",
            WindingPair::W1W3 => "w1-w3",
            WindingPair::W2W3 => "w2-w3",
        }
    }
}

/// Star equivalent of a three-winding transformer (section 8.6, step 2):
/// one complex series impedance per winding, from its terminal to the star
/// point, in per unit on the common MVA base.
///
/// A leg may have a negative resistance or reactance; that is a property of
/// the equivalent, not an error.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StarEquivalent {
    /// `Z_1 = (Z_12 + Z_13 - Z_23) / 2`: leg of winding 1, per unit.
    pub z1_pu: Complex,
    /// `Z_2 = (Z_12 + Z_23 - Z_13) / 2`: leg of winding 2, per unit.
    pub z2_pu: Complex,
    /// `Z_3 = (Z_13 + Z_23 - Z_12) / 2`: leg of winding 3, per unit.
    pub z3_pu: Complex,
}

impl StarEquivalent {
    /// The leg of the winding on port `port` (section 8.6, step 2), per unit
    /// on the common base: `w1`, `w2` or `w3`. `None` for the ports `hv` and
    /// `lv`, which a three-winding transformer does not have.
    pub fn leg(&self, port: WindingPort) -> Option<Complex> {
        match port {
            WindingPort::W1 => Some(self.z1_pu),
            WindingPort::W2 => Some(self.z2_pu),
            WindingPort::W3 => Some(self.z3_pu),
            WindingPort::Hv | WindingPort::Lv => None,
        }
    }
}

/// Complex star equivalent from the three pair impedances (section 8.6,
/// step 2):
///
/// ```text
/// Z_1 = (Z_12 + Z_13 - Z_23) / 2
/// Z_2 = (Z_12 + Z_23 - Z_13) / 2
/// Z_3 = (Z_13 + Z_23 - Z_12) / 2
/// ```
///
/// The three arguments are in per unit on one common MVA base and finite;
/// the result is on the same base. `Z_i + Z_j` returns the pair impedance
/// `Z_ij`.
pub fn star_equivalent(
    z12_pu: Complex,
    z13_pu: Complex,
    z23_pu: Complex,
) -> Result<StarEquivalent, ArgumentError> {
    let z12 = finite_complex("z12_pu.re", "z12_pu.im", z12_pu)?;
    let z13 = finite_complex("z13_pu.re", "z13_pu.im", z13_pu)?;
    let z23 = finite_complex("z23_pu.re", "z23_pu.im", z23_pu)?;
    let star = star_legs(z12, z13, z23);
    representable(star.z1_pu)?;
    representable(star.z2_pu)?;
    representable(star.z3_pu)?;
    Ok(star)
}

/// The three formulas of [`star_equivalent`], without a check.
fn star_legs(z12: Complex, z13: Complex, z23: Complex) -> StarEquivalent {
    StarEquivalent {
        z1_pu: (z12 + z13 - z23).scale(0.5),
        z2_pu: (z12 + z23 - z13).scale(0.5),
        z3_pu: (z13 + z23 - z12).scale(0.5),
    }
}

/// The impedance of one winding pair: as determined from its entry, and
/// converted to the common MVA base (section 8.6, step 1).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PairImpedance {
    /// The pair.
    pub pair: WindingPair,
    /// `R` and `X` of the pair in per unit on the MVA base of its own entry,
    /// with the rule of section 8.4 that produced them.
    pub entered: TransformerImpedance,
    /// `Z_ij = (R_ij + jX_ij) x S_c / baseMva_ij`: the pair impedance in per
    /// unit on the common base `S_c`.
    pub z_common_pu: Complex,
}

/// The impedances of a three-winding transformer as used by section 8.6:
/// the three pair impedances on the common base and the star equivalent.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ThreeWindingImpedance {
    /// Common power base `S_c = z12.baseMva`, three-phase MVA. The star
    /// equivalent and the powers of [`three_winding_voltages`] are in per
    /// unit on it.
    pub common_base_mva: f64,
    /// Pair of windings 1 and 2.
    pub z12: PairImpedance,
    /// Pair of windings 1 and 3.
    pub z13: PairImpedance,
    /// Pair of windings 2 and 3.
    pub z23: PairImpedance,
    /// Star equivalent in per unit on `common_base_mva`.
    pub star: StarEquivalent,
}

impl ThreeWindingImpedance {
    /// The impedance of the given pair (section 8.6, step 1).
    pub fn pair(&self, pair: WindingPair) -> &PairImpedance {
        match pair {
            WindingPair::W1W2 => &self.z12,
            WindingPair::W1W3 => &self.z13,
            WindingPair::W2W3 => &self.z23,
        }
    }
}

/// The star equivalent of section 8.6 cannot be formed: what is not entered
/// or cannot be used in the impedance entries of a three-winding
/// transformer (sections 8.4 and 8.6), pair by pair. At least one of the
/// three is `Some`.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
#[error("the impedance of at least one winding pair cannot be determined")]
pub struct PairErrors {
    /// Error of the pair of windings 1 and 2 (`z12`); `None` when that pair
    /// is complete.
    pub z12: Option<ImpedanceError>,
    /// Error of the pair of windings 1 and 3 (`z13`); `None` when that pair
    /// is complete.
    pub z13: Option<ImpedanceError>,
    /// Error of the pair of windings 2 and 3 (`z23`); `None` when that pair
    /// is complete.
    pub z23: Option<ImpedanceError>,
}

impl PairErrors {
    /// The error of the given pair (sections 8.4 and 8.6), `None` when that
    /// pair is complete.
    pub fn of(&self, pair: WindingPair) -> Option<&ImpedanceError> {
        match pair {
            WindingPair::W1W2 => self.z12.as_ref(),
            WindingPair::W1W3 => self.z13.as_ref(),
            WindingPair::W2W3 => self.z23.as_ref(),
        }
    }
}

/// Pair impedances on a common base and star equivalent of a three-winding
/// transformer from its three entries (section 8.6, steps 1 and 2).
///
/// 1. Each pair impedance is determined by section 8.4
///    ([`transformer_impedance`]) on the MVA base of its own entry.
/// 2. Common power base `S_c = z12.baseMva`. Each pair is converted:
///    `Z_ij = (R_ij + jX_ij) x S_c / baseMva_ij`.
/// 3. Star equivalent ([`star_equivalent`]).
///
/// `z12`, `z13`, `z23` are the entries of the pairs of windings 1-2, 1-3 and
/// 2-3, each measured with the third winding open. The error names, pair by
/// pair, every input that is not entered or cannot be used; there is no
/// other error. With three usable entries every value of the result is
/// finite: `R` and `X` of a pair are at most 0.5 per unit, and the bases lie
/// between 0.001 and 100 000 MVA (the hard ranges of section 19.3, item 8),
/// so that the factor of a conversion is at most `10^8` and a leg of the
/// star at most `10^8` per unit in each part.
pub fn three_winding_impedance(
    z12: &ImpedanceData,
    z13: &ImpedanceData,
    z23: &ImpedanceData,
) -> Result<ThreeWindingImpedance, Box<PairErrors>> {
    let (z12, z13, z23) = match (
        transformer_impedance(z12),
        transformer_impedance(z13),
        transformer_impedance(z23),
    ) {
        (Ok(z12), Ok(z13), Ok(z23)) => (z12, z13, z23),
        (z12, z13, z23) => {
            return Err(Box::new(PairErrors {
                z12: z12.err(),
                z13: z13.err(),
                z23: z23.err(),
            }))
        }
    };
    let common_base_mva = z12.base_mva;
    let on_common_base = |pair: WindingPair, entered: TransformerImpedance| PairImpedance {
        pair,
        entered,
        z_common_pu: scale_to_base(entered.z_pu(), entered.base_mva, common_base_mva),
    };
    let z12 = on_common_base(WindingPair::W1W2, z12);
    let z13 = on_common_base(WindingPair::W1W3, z13);
    let z23 = on_common_base(WindingPair::W2W3, z23);
    let star = star_legs(z12.z_common_pu, z13.z_common_pu, z23.z_common_pu);
    Ok(ThreeWindingImpedance {
        common_base_mva,
        z12,
        z13,
        z23,
        star,
    })
}

// ---------------------------------------------------------------------------
// Voltages
// ---------------------------------------------------------------------------

/// One generator-side winding in the iteration of section 8.6: its leg of
/// the star equivalent and the complex power it carries.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StarBranch {
    /// `Z_k`: leg of the winding in the star equivalent, per unit on the
    /// common MVA base.
    pub z_pu: Complex,
    /// `S_k = P + jQ` that leaves the terminals of the winding toward the
    /// transformer, per unit on the common MVA base, without the 115 % or
    /// 130 % margins (section 8.5). Zero when no counted unit feeds the
    /// winding.
    pub s_pu: Complex,
}

/// Result of the iteration of section 8.6, step 4. Voltages are in per unit
/// of the voltage base of their own winding; the grid-side voltage, 0.85 per
/// unit, is the angle reference.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StarVoltages {
    /// `V_a`: voltage at the terminal of winding `a`.
    pub v_a_pu: Complex,
    /// `V_b`: voltage at the terminal of winding `b`.
    pub v_b_pu: Complex,
    /// `V_0`: voltage of the star point of the last pass.
    pub v_star_pu: Complex,
    /// Number of passes made, 1 to [`STAR_MAX_PASSES`]
    /// (`VoltageBasis.iterations`).
    pub passes: u32,
}

/// The iteration of section 8.6 could not give the voltages.
#[derive(Debug, Clone, Copy, PartialEq, thiserror::Error)]
pub enum StarVoltageError {
    /// An argument is not finite.
    #[error(transparent)]
    Argument(#[from] ArgumentError),
    /// No convergence (section 8.6, step 4: diagnostic
    /// `voltage-solution-not-converged`, the option is `notAvailable`). The
    /// equations have no solution for the load, or the iteration approaches
    /// one too slowly.
    #[error("the three-winding voltage iteration did not converge in {passes} passes")]
    NotConverged {
        /// Number of passes made: [`STAR_MAX_PASSES`], or fewer when the
        /// iteration could not go on because a winding voltage became zero
        /// or a value was too large for `f64`.
        passes: u32,
    },
}

/// `I_k = conj(S_k / V_k)`; zero for a winding that carries no power. `None`
/// when the voltage is zero or the quotient is not finite.
fn branch_current(s_pu: Complex, v_pu: Complex) -> Option<Complex> {
    if s_pu == Complex::ZERO {
        return Some(Complex::ZERO);
    }
    s_pu.checked_div(v_pu).map(Complex::conj)
}

/// Voltages at the two generator-side windings of a three-winding GSU and at
/// the star point (section 8.6, steps 3 and 4).
///
/// Arguments, in per unit on the common MVA base `S_c = z12.baseMva`:
/// - `z_g_pu`: leg of the star equivalent of the winding `g` on the path to
///   the grid. Finite. The terminal of that winding is held at
///   `V_g = 0.85` per unit of the system nominal voltage at its node, angle
///   0 ([`HIGH_SIDE_VOLTAGE_PU`]).
/// - `a`, `b`: the other two windings, each with its leg and the complex
///   power it carries toward the transformer. Finite; either power, or
///   both, may be zero.
///
/// Iteration. Start `V_a = V_b = 0.95` at angle 0. Repeat
///
/// ```text
/// I_k = conj(S_k / V_k)            k = a, b
/// V_0 = V_g + Z_g (I_a + I_b)
/// V_k = V_0 + Z_k I_k
/// ```
///
/// Both currents of a pass are computed from the voltages of the pass
/// before. The iteration has converged after the first pass in which, for
/// both windings, `|V_k(new) - V_k(old)|` is less than `1e-9` per unit: the
/// magnitude of the difference of the two phasors, not the difference of
/// their magnitudes. No convergence in 200 passes is
/// [`StarVoltageError::NotConverged`]; so is a pass that cannot be carried
/// out (a winding voltage of zero, a value too large for `f64`): the
/// iteration ends at that pass, and no voltage is given.
///
/// The limiting load (section 8.6, step 4). Beyond the largest load the
/// transformer can carry the equations have no solution, and the iteration
/// does not converge. Toward that load it converges more and more slowly,
/// and next to it 200 passes are not enough: as in section 8.5, no voltage
/// is given at the limit or beyond it, and none is needed to tell the two
/// apart.
///
/// With one winding unloaded the result is the two-winding voltage of
/// [`low_side_voltage_exact`](super::low_side_voltage_exact) through
/// `Z_g + Z_k`, and the unloaded winding is at the star-point voltage.
pub fn three_winding_voltages(
    z_g_pu: Complex,
    a: StarBranch,
    b: StarBranch,
) -> Result<StarVoltages, StarVoltageError> {
    let z_g = finite_complex("z_g_pu.re", "z_g_pu.im", z_g_pu)?;
    let z_a = finite_complex("a.z_pu.re", "a.z_pu.im", a.z_pu)?;
    let s_a = finite_complex("a.s_pu.re", "a.s_pu.im", a.s_pu)?;
    let z_b = finite_complex("b.z_pu.re", "b.z_pu.im", b.z_pu)?;
    let s_b = finite_complex("b.s_pu.re", "b.s_pu.im", b.s_pu)?;

    let v_g = Complex::from_real(HIGH_SIDE_VOLTAGE_PU);
    let mut v_a = Complex::from_real(STAR_START_PU);
    let mut v_b = Complex::from_real(STAR_START_PU);
    for pass in 1..=STAR_MAX_PASSES {
        let stopped = StarVoltageError::NotConverged { passes: pass };
        let (Some(i_a), Some(i_b)) = (branch_current(s_a, v_a), branch_current(s_b, v_b)) else {
            return Err(stopped);
        };
        let v_star = v_g + z_g * (i_a + i_b);
        let new_a = v_star + z_a * i_a;
        let new_b = v_star + z_b * i_b;
        // Section 8.6, step 4: the change is the magnitude of the complex
        // difference, so that a voltage that still turns in angle has not
        // converged.
        let change_a = (new_a - v_a).abs();
        let change_b = (new_b - v_b).abs();
        if !(v_star.is_finite()
            && new_a.is_finite()
            && new_b.is_finite()
            && change_a.is_finite()
            && change_b.is_finite())
        {
            return Err(stopped);
        }
        v_a = new_a;
        v_b = new_b;
        if change_a < STAR_TOLERANCE_PU && change_b < STAR_TOLERANCE_PU {
            return Ok(StarVoltages {
                v_a_pu: v_a,
                v_b_pu: v_b,
                v_star_pu: v_star,
                passes: pass,
            });
        }
    }
    Err(StarVoltageError::NotConverged {
        passes: STAR_MAX_PASSES,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::calc::xfmr::{
        change_base, low_side_voltage_exact, per_unit_power, ExactVoltageError, FieldProblem,
        ImpedanceField,
    };
    use crate::model::{CoolingClass, ImpedanceEntry, ResistanceAssumption};
    use crate::result::ImpedanceSource;

    fn z_and_ratio(base: f64, z: f64, x_over_r: f64) -> ImpedanceData {
        ImpedanceData {
            base_mva: Some(base),
            entry: ImpedanceEntry::ZAndXOverR {
                z_percent: Some(z),
                x_over_r: Some(x_over_r),
            },
        }
    }

    fn pure_reactance(base: f64, z: f64) -> ImpedanceData {
        ImpedanceData {
            base_mva: Some(base),
            entry: ImpedanceEntry::ZOnly {
                z_percent: Some(z),
                resistance: Some(ResistanceAssumption::PureReactance),
            },
        }
    }

    fn close(a: Complex, b: Complex, tolerance: f64) -> bool {
        (a - b).abs() <= tolerance
    }

    fn branch(z_pu: Complex, s_pu: Complex) -> StarBranch {
        StarBranch { z_pu, s_pu }
    }

    /// `I = conj(S / V)`, written here for the checks of the tests.
    fn current(s_pu: Complex, v_pu: Complex) -> Complex {
        s_pu.checked_div(v_pu)
            .expect("the voltage is not zero")
            .conj()
    }

    /// Case T1: a three-winding GSU with its high-voltage winding w1 toward
    /// the grid and one generator on each of w2 and w3. Pair impedances on
    /// different bases:
    /// z12 = 12 % on 300 MVA, X/R 40; z13 = 6.5 % on 150 MVA, X/R 35;
    /// z23 = 11 % on 150 MVA, X/R 30.
    fn case_t1() -> ThreeWindingImpedance {
        three_winding_impedance(
            &z_and_ratio(300.0, 12.0, 40.0),
            &z_and_ratio(150.0, 6.5, 35.0),
            &z_and_ratio(150.0, 11.0, 30.0),
        )
        .unwrap()
    }

    /// Loads of case T1 on the 300 MVA base: 150 MVA, 0.85 pf unit reporting
    /// 120 MW on w2; 160 MVA, 0.9 pf unit reporting 140 MW on w3; Q = 150 %
    /// of the nameplate MW (section 8.5).
    fn loads_t1() -> (Complex, Complex) {
        (
            per_unit_power(120.0, 1.5 * (150.0 * 0.85), 300.0).unwrap(),
            per_unit_power(140.0, 1.5 * (160.0 * 0.9), 300.0).unwrap(),
        )
    }

    // -- star equivalent --------------------------------------------------------

    #[test]
    fn star_equivalent_follows_the_rule() {
        // Reactances 0.12, 0.13, 0.22: Z1 = (0.12 + 0.13 - 0.22) / 2 = 0.015,
        // Z2 = (0.12 + 0.22 - 0.13) / 2 = 0.105, Z3 = (0.13 + 0.22 - 0.12) / 2 = 0.115.
        let star = star_equivalent(
            Complex::new(0.0, 0.12),
            Complex::new(0.0, 0.13),
            Complex::new(0.0, 0.22),
        )
        .unwrap();
        assert!(close(star.z1_pu, Complex::new(0.0, 0.015), 1e-16));
        assert!(close(star.z2_pu, Complex::new(0.0, 0.105), 1e-16));
        assert!(close(star.z3_pu, Complex::new(0.0, 0.115), 1e-16));

        // Complex, with resistances 0.004, 0.006, 0.002:
        // R1 = (0.004 + 0.006 - 0.002) / 2 = 0.004, R2 = 0, R3 = 0.002.
        let z12 = Complex::new(0.004, 0.12);
        let z13 = Complex::new(0.006, 0.13);
        let z23 = Complex::new(0.002, 0.22);
        let star = star_equivalent(z12, z13, z23).unwrap();
        assert!(close(star.z1_pu, Complex::new(0.004, 0.015), 1e-16));
        assert!(close(star.z2_pu, Complex::new(0.0, 0.105), 1e-16));
        assert!(close(star.z3_pu, Complex::new(0.002, 0.115), 1e-16));
        // Two legs in series are the pair impedance.
        assert!(close(star.z1_pu + star.z2_pu, z12, 1e-16));
        assert!(close(star.z1_pu + star.z3_pu, z13, 1e-16));
        assert!(close(star.z2_pu + star.z3_pu, z23, 1e-16));

        // A negative leg is a normal result: 0.10, 0.10, 0.30 gives Z1 = -0.05.
        let star = star_equivalent(
            Complex::new(0.0, 0.10),
            Complex::new(0.0, 0.10),
            Complex::new(0.0, 0.30),
        )
        .unwrap();
        assert!(close(star.z1_pu, Complex::new(0.0, -0.05), 1e-16));
        assert!(close(star.z2_pu, Complex::new(0.0, 0.15), 1e-16));
        assert!(close(star.z3_pu, Complex::new(0.0, 0.15), 1e-16));
    }

    #[test]
    fn star_legs_by_port() {
        let star = StarEquivalent {
            z1_pu: Complex::new(0.001, 0.01),
            z2_pu: Complex::new(0.002, 0.02),
            z3_pu: Complex::new(0.003, 0.03),
        };
        assert_eq!(star.leg(WindingPort::W1), Some(star.z1_pu));
        assert_eq!(star.leg(WindingPort::W2), Some(star.z2_pu));
        assert_eq!(star.leg(WindingPort::W3), Some(star.z3_pu));
        assert_eq!(star.leg(WindingPort::Hv), None);
        assert_eq!(star.leg(WindingPort::Lv), None);
    }

    #[test]
    fn pair_names() {
        let names: Vec<(&str, &str)> = WindingPair::ALL
            .iter()
            .map(|pair| (pair.key(), pair.label()))
            .collect();
        assert_eq!(
            names,
            [("z12", "w1-w2"), ("z13", "w1-w3"), ("z23", "w2-w3")]
        );
        // The keys are those of the saved component.
        let json = serde_json::to_value(crate::model::Transformer3W::default()).unwrap();
        for pair in WindingPair::ALL {
            assert!(json[pair.key()]["entry"].is_object(), "{}", pair.key());
        }
    }

    #[test]
    fn star_equivalent_rejects_unusable_arguments() {
        let z = Complex::new(0.003, 0.12);
        for bad in [f64::NAN, f64::INFINITY] {
            assert_eq!(
                star_equivalent(Complex::new(bad, 0.1), z, z),
                Err(ArgumentError::NotFinite {
                    argument: "z12_pu.re"
                })
            );
            assert_eq!(
                star_equivalent(z, Complex::new(0.0, bad), z),
                Err(ArgumentError::NotFinite {
                    argument: "z13_pu.im"
                })
            );
            assert_eq!(
                star_equivalent(z, z, Complex::new(bad, bad)),
                Err(ArgumentError::NotFinite {
                    argument: "z23_pu.re"
                })
            );
        }
        let huge = Complex::new(0.0, f64::MAX);
        assert_eq!(
            star_equivalent(huge, huge, z),
            Err(ArgumentError::NotRepresentable)
        );
    }

    // -- pair impedances on the common base ---------------------------------------

    #[test]
    fn pair_impedances_are_converted_to_the_base_of_z12() {
        let t = case_t1();
        assert_eq!(t.common_base_mva, 300.0);
        // R = (Z/100) / sqrt(1 + (X/R)^2), X = R (X/R), times 300 / base,
        // evaluated outside this code with 60-digit decimals.
        let z12 = Complex::new(0.002_999_062_939_224_368_2, 0.119_962_517_568_974_75);
        let z13 = Complex::new(0.003_712_770_606_854_008_7, 0.129_946_971_239_890_3);
        let z23 = Complex::new(0.007_329_262_651_180_464, 0.219_877_879_535_413_96);
        assert!(
            close(t.z12.z_common_pu, z12, 1e-16),
            "{:?}",
            t.z12.z_common_pu
        );
        assert!(
            close(t.z13.z_common_pu, z13, 1e-16),
            "{:?}",
            t.z13.z_common_pu
        );
        assert!(
            close(t.z23.z_common_pu, z23, 1e-16),
            "{:?}",
            t.z23.z_common_pu
        );
        // z12 is on the common base already: unchanged, bit for bit.
        assert_eq!(t.z12.z_common_pu, t.z12.entered.z_pu());
        // The magnitudes on 300 MVA: 12 %, 13 %, 22 %.
        assert!((t.z12.z_common_pu.abs() - 0.12).abs() < 1e-15);
        assert!((t.z13.z_common_pu.abs() - 0.13).abs() < 1e-15);
        assert!((t.z23.z_common_pu.abs() - 0.22).abs() < 1e-15);
        // What was entered is kept with its own base and rule.
        assert_eq!(
            (t.z12.pair, t.z13.pair, t.z23.pair),
            (WindingPair::W1W2, WindingPair::W1W3, WindingPair::W2W3)
        );
        assert_eq!(
            (
                t.z12.entered.base_mva,
                t.z13.entered.base_mva,
                t.z23.entered.base_mva
            ),
            (300.0, 150.0, 150.0)
        );
        assert_eq!(t.z13.entered.source, ImpedanceSource::EnteredZAndXOverR);
        assert!((t.z13.entered.z_pu().abs() - 0.065).abs() < 1e-16);
        for pair in WindingPair::ALL {
            assert_eq!(t.pair(pair).pair, pair);
        }

        // Star equivalent on the common base.
        let z1 = Complex::new(-0.000_308_714_552_551_043_4, 0.015_015_804_636_725_541);
        let z2 = Complex::new(0.003_307_777_491_775_411_7, 0.104_946_712_932_249_22);
        let z3 = Complex::new(0.004_021_485_159_405_052, 0.114_931_166_603_164_74);
        assert!(close(t.star.z1_pu, z1, 1e-16), "{:?}", t.star.z1_pu);
        assert!(close(t.star.z2_pu, z2, 1e-16), "{:?}", t.star.z2_pu);
        assert!(close(t.star.z3_pu, z3, 1e-16), "{:?}", t.star.z3_pu);
        assert_eq!(
            t.star,
            star_equivalent(t.z12.z_common_pu, t.z13.z_common_pu, t.z23.z_common_pu).unwrap()
        );
    }

    #[test]
    fn common_base_is_the_base_of_z12_whatever_the_others() {
        // The same transformer entered with z12 on 150 MVA: every per-unit
        // impedance is halved, the ohmic values are the same.
        let on_300 = case_t1();
        let on_150 = three_winding_impedance(
            &z_and_ratio(150.0, 6.0, 40.0),
            &z_and_ratio(150.0, 6.5, 35.0),
            &z_and_ratio(300.0, 22.0, 30.0),
        )
        .unwrap();
        assert_eq!(on_150.common_base_mva, 150.0);
        for (half, full) in [
            (on_150.star.z1_pu, on_300.star.z1_pu),
            (on_150.star.z2_pu, on_300.star.z2_pu),
            (on_150.star.z3_pu, on_300.star.z3_pu),
        ] {
            assert!(close(half.scale(2.0), full, 1e-16), "{half:?} {full:?}");
        }
        // A typical X/R of a pair is read with the base and cooling class of that pair.
        let typical = ImpedanceData {
            base_mva: Some(45.0),
            entry: ImpedanceEntry::ZOnly {
                z_percent: Some(8.0),
                resistance: Some(ResistanceAssumption::TypicalXOverR {
                    cooling_class: Some(CoolingClass::Onaf),
                }),
            },
        };
        let t = three_winding_impedance(
            &pure_reactance(90.0, 10.0),
            &typical,
            &pure_reactance(45.0, 9.0),
        )
        .unwrap();
        assert_eq!(t.z13.entered.source, ImpedanceSource::TypicalXOverR);
        assert_eq!(t.z13.entered.lookup_mva(), Some(56.25));
        assert!((t.z13.z_common_pu.abs() - 0.16).abs() < 1e-15);
        assert!((t.z23.z_common_pu.im - 0.18).abs() < 1e-15);
    }

    #[test]
    fn incomplete_pairs_are_named_pair_by_pair() {
        let complete = pure_reactance(100.0, 10.0);
        let empty = ImpedanceData::default();
        let invalid = z_and_ratio(100.0, -4.0, 30.0);

        let pair_errors = |z12: &ImpedanceData, z13: &ImpedanceData, z23: &ImpedanceData| {
            *three_winding_impedance(z12, z13, z23).expect_err("a pair is not usable")
        };

        let errors = pair_errors(&complete, &empty, &complete);
        assert_eq!((errors.z12.as_ref(), errors.z23.as_ref()), (None, None));
        let error = errors.z13.as_ref().expect("z13 is incomplete");
        assert_eq!(
            error.missing,
            [
                ImpedanceField::BaseMva,
                ImpedanceField::ZPercent,
                ImpedanceField::Resistance
            ]
        );
        assert!(error.invalid.is_empty());
        assert_eq!(errors.of(WindingPair::W1W2), None);
        assert_eq!(errors.of(WindingPair::W1W3), Some(error));
        assert_eq!(errors.of(WindingPair::W2W3), None);

        let errors = pair_errors(&empty, &complete, &invalid);
        assert_eq!(errors.z13, None);
        let first = errors.z12.as_ref().expect("z12 is incomplete");
        let third = errors.z23.as_ref().expect("z23 is not usable");
        assert_eq!(first.missing.len(), 3);
        assert!(third.missing.is_empty());
        assert_eq!(third.invalid.len(), 1);
        assert_eq!(third.invalid[0].field, ImpedanceField::ZPercent);
        assert!(matches!(
            third.invalid[0].problem,
            FieldProblem::OutOfRange { value, .. } if value == -4.0
        ));

        let errors = pair_errors(&empty, &empty, &empty);
        for pair in WindingPair::ALL {
            assert!(errors.of(pair).is_some(), "{}", pair.key());
        }

        // One pair that cannot be used beside two complete ones is named
        // alone, for the first and for the last pair as for the middle one;
        // no other pair stands in for it.
        let errors = pair_errors(&invalid, &complete, &complete);
        assert_eq!((errors.z13.as_ref(), errors.z23.as_ref()), (None, None));
        let first = errors.z12.as_ref().expect("z12 is not usable");
        assert!(first.missing.is_empty());
        assert_eq!(first.invalid.len(), 1);
        assert_eq!(first.invalid[0].field, ImpedanceField::ZPercent);

        let errors = pair_errors(&complete, &complete, &empty);
        assert_eq!((errors.z12.as_ref(), errors.z13.as_ref()), (None, None));
        let third = errors.z23.as_ref().expect("z23 is incomplete");
        assert_eq!(
            third.missing,
            [
                ImpedanceField::BaseMva,
                ImpedanceField::ZPercent,
                ImpedanceField::Resistance
            ]
        );
        assert!(third.invalid.is_empty());
        assert_eq!(
            errors.to_string(),
            "the impedance of at least one winding pair cannot be determined"
        );
        // A base outside its hard range (section 19.3, item 8) is a value
        // that cannot be used, named at its pair: a ratio of bases beyond
        // 10^8 is never formed.
        let errors = pair_errors(
            &pure_reactance(1e300, 10.0),
            &pure_reactance(1e-300, 10.0),
            &complete,
        );
        assert_eq!(errors.z23, None);
        for (error, base) in [(&errors.z12, 1e300), (&errors.z13, 1e-300)] {
            let error = error.as_ref().expect("the base is out of range");
            assert!(error.missing.is_empty());
            assert_eq!(error.invalid.len(), 1);
            assert_eq!(error.invalid[0].field, ImpedanceField::BaseMva);
            assert!(matches!(
                error.invalid[0].problem,
                FieldProblem::OutOfRange { value, .. } if value == base
            ));
        }
    }

    #[test]
    fn usable_entries_always_give_a_finite_star() {
        // The ends of the hard ranges of section 19.3, item 8: bases 0.001
        // and 100 000 MVA, Z% from the smallest number above 0 to 50, R%
        // 0 and 10, X/R from the smallest number above 0 to 10 000. Every
        // combination of three such entries gives pair impedances and star
        // legs that are finite; the largest conversion factor is
        // 100 000 / 0.001 = 10^8, and with it a pair impedance of
        // 0.5 x 10^8 per unit.
        let mut entries = Vec::new();
        for base in [0.001, 100.0, 100_000.0] {
            entries.push(pure_reactance(base, 50.0));
            entries.push(pure_reactance(base, 5e-324));
            entries.push(z_and_ratio(base, 50.0, 10_000.0));
            entries.push(z_and_ratio(base, 50.0, 5e-324));
            entries.push(ImpedanceData {
                base_mva: Some(base),
                entry: ImpedanceEntry::RAndX {
                    r_percent: Some(10.0),
                    x_percent: Some(50.0),
                },
            });
            entries.push(ImpedanceData {
                base_mva: Some(base),
                entry: ImpedanceEntry::ZOnly {
                    z_percent: Some(50.0),
                    resistance: Some(ResistanceAssumption::TypicalXOverR {
                        cooling_class: Some(CoolingClass::Onan),
                    }),
                },
            });
        }
        let mut largest: f64 = 0.0;
        for z12 in &entries {
            for z13 in &entries {
                for z23 in &entries {
                    let t = three_winding_impedance(z12, z13, z23).expect("usable entries");
                    for z in [
                        t.z12.z_common_pu,
                        t.z13.z_common_pu,
                        t.z23.z_common_pu,
                        t.star.z1_pu,
                        t.star.z2_pu,
                        t.star.z3_pu,
                    ] {
                        assert!(z.is_finite(), "{z12:?} {z13:?} {z23:?}");
                        largest = largest.max(z.re.abs()).max(z.im.abs());
                    }
                    // The public functions agree with it and find nothing
                    // to refuse.
                    assert_eq!(
                        Ok(t.z13.z_common_pu),
                        change_base(
                            t.z13.entered.z_pu(),
                            t.z13.entered.base_mva,
                            t.common_base_mva
                        )
                    );
                    assert_eq!(
                        Ok(t.star),
                        star_equivalent(t.z12.z_common_pu, t.z13.z_common_pu, t.z23.z_common_pu)
                    );
                }
            }
        }
        // 0.5 per unit on 0.001 MVA, seen from 100 000 MVA: 5 x 10^7.
        assert!((5e7..=1e8).contains(&largest), "{largest}");
    }

    // -- voltages -----------------------------------------------------------------

    /// Newton's method for `n` real equations in `n` real unknowns with a
    /// Jacobian by central differences and Gaussian elimination with partial
    /// pivoting. Generic: it knows nothing of transformers.
    fn newton(f: &dyn Fn(&[f64]) -> Vec<f64>, start: &[f64]) -> Option<Vec<f64>> {
        let n = start.len();
        let mut x = start.to_vec();
        for _ in 0..100 {
            let value = f(&x);
            // Jacobian, column by column.
            let h = 1e-7;
            let mut jacobian = vec![vec![0.0; n]; n];
            for column in 0..n {
                let mut forward = x.clone();
                let mut backward = x.clone();
                forward[column] += h;
                backward[column] -= h;
                let (plus, minus) = (f(&forward), f(&backward));
                for row in 0..n {
                    jacobian[row][column] = (plus[row] - minus[row]) / (2.0 * h);
                }
            }
            // Solve jacobian x step = -value.
            let mut rhs: Vec<f64> = value.iter().map(|v| -v).collect();
            for pivot in 0..n {
                let best = (pivot..n).max_by(|&i, &j| {
                    jacobian[i][pivot]
                        .abs()
                        .total_cmp(&jacobian[j][pivot].abs())
                })?;
                jacobian.swap(pivot, best);
                rhs.swap(pivot, best);
                if jacobian[pivot][pivot] == 0.0 {
                    return None;
                }
                let pivot_row = jacobian[pivot].clone();
                let pivot_rhs = rhs[pivot];
                for row in pivot + 1..n {
                    let factor = jacobian[row][pivot] / pivot_row[pivot];
                    for (entry, pivot_entry) in jacobian[row].iter_mut().zip(&pivot_row) {
                        *entry -= factor * pivot_entry;
                    }
                    rhs[row] -= factor * pivot_rhs;
                }
            }
            let mut step = vec![0.0; n];
            for row in (0..n).rev() {
                let known: f64 = jacobian[row]
                    .iter()
                    .zip(&step)
                    .skip(row + 1)
                    .map(|(entry, value)| entry * value)
                    .sum();
                step[row] = (rhs[row] - known) / jacobian[row][row];
            }
            for (value, change) in x.iter_mut().zip(&step) {
                *value += change;
            }
            if step.iter().all(|change| change.abs() < 1e-14) {
                return Some(x);
            }
        }
        None
    }

    /// The equations of section 8.6 with `V_g = 0.85` as residuals in the
    /// four real unknowns `Re V_a, Im V_a, Re V_b, Im V_b`, solved by the
    /// generic Newton solver from a flat start of 1.0 per unit.
    fn solve_independently(
        z_g: Complex,
        a: StarBranch,
        b: StarBranch,
    ) -> (Complex, Complex, Complex) {
        let star_point = |v_a: Complex, v_b: Complex| {
            let i_a = current(a.s_pu, v_a);
            let i_b = current(b.s_pu, v_b);
            (Complex::from_real(0.85) + z_g * (i_a + i_b), i_a, i_b)
        };
        let residual = |x: &[f64]| {
            let v_a = Complex::new(x[0], x[1]);
            let v_b = Complex::new(x[2], x[3]);
            let (v_star, i_a, i_b) = star_point(v_a, v_b);
            let f_a = v_a - v_star - a.z_pu * i_a;
            let f_b = v_b - v_star - b.z_pu * i_b;
            vec![f_a.re, f_a.im, f_b.re, f_b.im]
        };
        let x = newton(&residual, &[1.0, 0.0, 1.0, 0.0]).expect("Newton converges");
        let v_a = Complex::new(x[0], x[1]);
        let v_b = Complex::new(x[2], x[3]);
        (v_a, v_b, star_point(v_a, v_b).0)
    }

    #[test]
    fn voltages_of_a_case_with_both_windings_loaded() {
        let t = case_t1();
        let (s_a, s_b) = loads_t1();
        assert!(close(s_a, Complex::new(0.4, 0.6375), 1e-16));
        assert!(close(s_b, Complex::new(140.0 / 300.0, 0.72), 1e-16));
        // Grid side w1; a = w2, b = w3.
        let a = branch(t.star.z2_pu, s_a);
        let b = branch(t.star.z3_pu, s_b);
        let v = three_winding_voltages(t.star.z1_pu, a, b).unwrap();

        // Expected values: the solution of the equations of section 8.6,
        // found outside this code by carrying the iteration of the section
        // on with 60-digit decimals until the voltages no longer change.
        // The iteration of the kernel stops when the change is below 1e-9,
        // so it is within about 1e-9 of them.
        let v_a = Complex::new(0.939_562_068_351_005_3, 0.062_723_466_319_126_88);
        let v_b = Complex::new(0.954_058_609_494_511_7, 0.075_476_162_073_574_53);
        let v_0 = Complex::new(0.870_089_182_134_908_8, 0.015_650_943_118_841_597);
        assert!(close(v.v_a_pu, v_a, 1e-9), "{:?}", v.v_a_pu);
        assert!(close(v.v_b_pu, v_b, 1e-9), "{:?}", v.v_b_pu);
        assert!(close(v.v_star_pu, v_0, 1e-9), "{:?}", v.v_star_pu);
        assert!((v.v_a_pu.abs() - 0.941_653_393_511_171_8).abs() < 1e-9);
        assert!((v.v_b_pu.abs() - 0.957_039_435_651_403_9).abs() < 1e-9);
        assert!((v.v_a_pu.arg_deg() - 3.819_295_697_095_905_8).abs() < 1e-7);
        assert!((v.v_b_pu.arg_deg() - 4.523_283_667_741_053).abs() < 1e-7);
        // The iteration of section 8.6 carried out outside this code with
        // 60-digit decimals meets the tolerance at pass 10.
        assert_eq!(v.passes, 10);

        // The same case solved here by the generic Newton solver.
        let (n_a, n_b, n_0) = solve_independently(t.star.z1_pu, a, b);
        assert!(close(n_a, v_a, 1e-13) && close(n_b, v_b, 1e-13) && close(n_0, v_0, 1e-13));
        assert!(
            close(v.v_a_pu, n_a, 1e-9)
                && close(v.v_b_pu, n_b, 1e-9)
                && close(v.v_star_pu, n_0, 1e-9)
        );

        // The equations of section 8.6 hold with I_k = conj(S_k / V_k) of
        // the voltages returned, within the tolerance of the iteration.
        let i_a = current(s_a, v.v_a_pu);
        let i_b = current(s_b, v.v_b_pu);
        let v_g = Complex::from_real(0.85);
        assert!(close(v.v_star_pu, v_g + t.star.z1_pu * (i_a + i_b), 1e-9));
        assert!(close(v.v_a_pu, v.v_star_pu + a.z_pu * i_a, 1e-9));
        assert!(close(v.v_b_pu, v.v_star_pu + b.z_pu * i_b, 1e-9));
    }

    #[test]
    fn worked_number_of_the_calculation_basis() {
        // docs/calculation-basis.md, three-winding GSU (Rules 8.6): units
        // CTG1 and CTG2, each 60 MVA at 0.85 with 50 MW reported (flow
        // 50 + j76.5 MVA), each on its own low-voltage winding;
        // Z_12 = Z_13 = 10 %, Z_23 = 16 % on 150 MVA, pure reactance;
        // 13.8 kV is 1.0 per unit on the low side.
        //   Z_g = (0.10 + 0.10 - 0.16) / 2 = 0.02    Z_a = Z_b = 0.08 per unit
        //   CTG1 alone:   V_a = 0.90552 per unit   12.496 kV   (8 passes)
        //   CTG1 + CTG2:  V_a = 0.91571 per unit   12.637 kV   (9 passes)
        let t = three_winding_impedance(
            &pure_reactance(150.0, 10.0),
            &pure_reactance(150.0, 10.0),
            &pure_reactance(150.0, 16.0),
        )
        .unwrap();
        assert_eq!(t.common_base_mva, 150.0);
        assert!(close(t.star.z1_pu, Complex::new(0.0, 0.02), 1e-16));
        assert!(close(t.star.z2_pu, Complex::new(0.0, 0.08), 1e-16));
        assert!(close(t.star.z3_pu, Complex::new(0.0, 0.08), 1e-16));
        let unit = per_unit_power(50.0, 76.5, 150.0).unwrap();

        let alone = three_winding_voltages(
            t.star.z1_pu,
            branch(t.star.z2_pu, unit),
            branch(t.star.z3_pu, Complex::ZERO),
        )
        .unwrap();
        assert_eq!(format!("{:.5}", alone.v_a_pu.abs()), "0.90552");
        assert_eq!(format!("{:.3}", alone.v_a_pu.abs() * 13.8), "12.496");
        assert_eq!(alone.passes, 8);
        // "CTG1 alone" equals the two-winding result with 10 %: the flow
        // passes Z_g + Z_a = 0.10.
        let two_winding = low_side_voltage_exact(unit, Complex::new(0.0, 0.10)).unwrap();
        assert!((alone.v_a_pu.abs() - two_winding.v_ls_abs_pu).abs() < 1e-9);

        let both = three_winding_voltages(
            t.star.z1_pu,
            branch(t.star.z2_pu, unit),
            branch(t.star.z3_pu, unit),
        )
        .unwrap();
        assert_eq!(format!("{:.5}", both.v_a_pu.abs()), "0.91571");
        assert_eq!(format!("{:.3}", both.v_a_pu.abs() * 13.8), "12.637");
        assert_eq!(both.passes, 9);
        assert_eq!(both.v_a_pu, both.v_b_pu);
    }

    #[test]
    fn voltages_with_another_grid_side_winding() {
        // Grid side w2: legs g = Z2, a = Z1 (w1), b = Z3 (w3). Expected
        // values: the voltages of pass 12 of the iteration of section 8.6,
        // where it meets the tolerance, carried out outside this code with
        // 60-digit decimals; and the Newton solver here.
        let t = case_t1();
        let a = branch(t.star.z1_pu, Complex::new(0.5, 0.75));
        let b = branch(t.star.z3_pu, Complex::new(0.3, 0.2));
        let v = three_winding_voltages(t.star.z2_pu, a, b).unwrap();
        assert!(close(
            v.v_a_pu,
            Complex::new(0.956_068_385_698_866_2, 0.104_407_964_805_961_28),
            1e-12
        ));
        assert!(close(
            v.v_b_pu,
            Complex::new(0.965_348_004_151_159_2, 0.132_773_610_338_414_56),
            1e-12
        ));
        assert!(close(
            v.v_star_pu,
            Complex::new(0.945_461_024_917_239_6, 0.095_154_514_620_396_56),
            1e-12
        ));
        assert_eq!(v.passes, 12);
        let (n_a, n_b, n_0) = solve_independently(t.star.z2_pu, a, b);
        assert!(
            close(v.v_a_pu, n_a, 1e-9)
                && close(v.v_b_pu, n_b, 1e-9)
                && close(v.v_star_pu, n_0, 1e-9)
        );
    }

    #[test]
    fn one_unloaded_winding_reduces_to_the_two_winding_result() {
        // Case T2: grid side w2, the load on w1, w3 unloaded. The star
        // reduces to the series impedance Z2 + Z1 = Z12.
        let t = case_t1();
        let s = Complex::new(0.6, 0.9);
        let a = branch(t.star.z1_pu, s);
        let b = branch(t.star.z3_pu, Complex::ZERO);
        let v = three_winding_voltages(t.star.z2_pu, a, b).unwrap();

        let series = t.star.z2_pu + t.star.z1_pu;
        assert!(close(series, t.z12.z_common_pu, 1e-16));
        let two_winding = low_side_voltage_exact(s, series).unwrap();
        assert!(
            close(v.v_a_pu, two_winding.v_ls_pu, 1e-9),
            "{:?} {:?}",
            v.v_a_pu,
            two_winding.v_ls_pu
        );
        assert!((v.v_a_pu.abs() - two_winding.v_ls_abs_pu).abs() < 1e-9);
        // The two-winding voltage through Z2 + Z1 from the rectangular form
        // of the equation, evaluated outside this code with 60-digit
        // decimals: 0.9576798385532785 + j0.08150394576009756.
        assert!(close(
            v.v_a_pu,
            Complex::new(0.957_679_838_553_278_5, 0.081_503_945_760_097_56),
            1e-9
        ));
        assert_eq!(v.passes, 11);

        // The unloaded winding carries no current and sits at the star-point
        // voltage: V_0 = V_g + Z_g I_a.
        assert_eq!(v.v_b_pu, v.v_star_pu);
        let star_point = Complex::from_real(0.85) + t.star.z2_pu * current(s, two_winding.v_ls_pu);
        assert!(close(v.v_star_pu, star_point, 1e-9));
        assert!(close(
            v.v_b_pu,
            Complex::new(0.944_681_310_597_203_8, 0.070_699_962_236_277_49),
            1e-9
        ));

        // The same with the roles of a and b exchanged.
        let swapped = three_winding_voltages(t.star.z2_pu, b, a).unwrap();
        assert_eq!(swapped.v_b_pu, v.v_a_pu);
        assert_eq!(swapped.v_a_pu, v.v_b_pu);
        assert_eq!(swapped.v_star_pu, v.v_star_pu);
        assert_eq!(swapped.passes, v.passes);
    }

    #[test]
    fn option_1b_example_through_a_three_winding_transformer() {
        // The GSU of the standard's example as the pair w1-w2 of a
        // three-winding transformer (12.14 % on 903 MVA, pure reactance)
        // with an unloaded third winding: the voltage of w2 is the
        // two-winding result, 0.999615 per unit.
        let z13 = ImpedanceData {
            base_mva: Some(903.0),
            entry: ImpedanceEntry::RAndX {
                r_percent: Some(0.4),
                x_percent: Some(9.0),
            },
        };
        let z23 = ImpedanceData {
            base_mva: Some(903.0),
            entry: ImpedanceEntry::RAndX {
                r_percent: Some(0.6),
                x_percent: Some(25.0),
            },
        };
        let t = three_winding_impedance(&pure_reactance(903.0, 12.14), &z13, &z23).unwrap();
        assert_eq!(t.common_base_mva, 903.0);
        // Z1 = (j0.1214 + 0.004 + j0.09 - 0.006 - j0.25) / 2 = -0.001 - j0.0193.
        assert!(close(t.star.z1_pu, Complex::new(-0.001, -0.0193), 1e-16));
        assert!(close(t.star.z2_pu, Complex::new(0.001, 0.1407), 1e-16));
        assert!(close(t.star.z3_pu, Complex::new(0.005, 0.1093), 1e-16));

        let s = per_unit_power(700.0, 1.5 * (903.0 * 0.85), 903.0).unwrap();
        let v = three_winding_voltages(
            t.star.z1_pu,
            branch(t.star.z2_pu, s),
            branch(t.star.z3_pu, Complex::ZERO),
        )
        .unwrap();
        assert!(
            (v.v_a_pu.abs() - 0.999_614_875_184_980_2).abs() < 1e-9,
            "{}",
            v.v_a_pu.abs()
        );
        assert_eq!(format!("{:.6}", v.v_a_pu.abs()), "0.999615");
        assert!(close(
            v.v_a_pu,
            Complex::new(0.993_464_586_695_392_4, 0.110_715_914_272_685_8),
            1e-9
        ));
        assert_eq!(v.passes, 12);
        // The unloaded third winding is at the star-point voltage,
        // V_g + Z1 I = 0.8262802105643018 - j0.016419708062334802 with the
        // current of the two-winding solution (60-digit decimals, outside
        // this code).
        assert_eq!(v.v_b_pu, v.v_star_pu);
        assert!(close(
            v.v_b_pu,
            Complex::new(0.826_280_210_564_301_8, -0.016_419_708_062_334_802),
            1e-9
        ));
        assert!((v.v_b_pu.abs() - 0.826_443_339_366_371_4).abs() < 1e-9);
    }

    #[test]
    fn two_equal_windings_equally_loaded_reduce_to_the_two_winding_result() {
        // Case T3: both generator-side windings have the same leg and carry
        // the same power. Each sees V = V_g + (2 Z_g + Z_k) conj(S / V); the
        // total 2 S flows through Z_g + Z_k / 2.
        let z_g = Complex::new(0.001, 0.02);
        let z_k = Complex::new(0.004, 0.21);
        let s = Complex::new(0.42, 0.66);
        let v = three_winding_voltages(z_g, branch(z_k, s), branch(z_k, s)).unwrap();
        assert_eq!(v.v_a_pu, v.v_b_pu);

        let each = low_side_voltage_exact(s, z_g.scale(2.0) + z_k).unwrap();
        let total = low_side_voltage_exact(s.scale(2.0), z_g + z_k.scale(0.5)).unwrap();
        assert!(close(each.v_ls_pu, total.v_ls_pu, 1e-15));
        assert!(
            close(v.v_a_pu, each.v_ls_pu, 1e-9),
            "{:?} {:?}",
            v.v_a_pu,
            each.v_ls_pu
        );
        assert!((v.v_a_pu.abs() - each.v_ls_abs_pu).abs() < 1e-9);
        // V_a from the rectangular form of the two-winding equation through
        // 2 Z_g + Z_k, and the star point V_g + Z_g x 2 I with its current,
        // evaluated outside this code with 60-digit decimals.
        assert!(close(
            v.v_a_pu,
            Complex::new(1.002_940_120_819_272_3, 0.118_870_588_235_294_13),
            1e-9
        ));
        assert!(close(
            v.v_star_pu,
            Complex::new(0.874_979_897_060_632_7, 0.018_395_290_680_548_07),
            1e-9
        ));
        assert_eq!(v.passes, 13);
        // The star point: V_g + Z_g x 2 I.
        assert!(close(
            v.v_star_pu,
            Complex::from_real(0.85) + z_g * current(s, each.v_ls_pu).scale(2.0),
            1e-9
        ));
    }

    #[test]
    fn unloaded_transformer_sits_at_the_grid_side_voltage() {
        let t = case_t1();
        let v = three_winding_voltages(
            t.star.z1_pu,
            branch(t.star.z2_pu, Complex::ZERO),
            branch(t.star.z3_pu, Complex::ZERO),
        )
        .unwrap();
        let v_g = Complex::new(0.85, 0.0);
        assert_eq!((v.v_a_pu, v.v_b_pu, v.v_star_pu), (v_g, v_g, v_g));
        // The first pass moves both voltages from 0.95 to 0.85; the second confirms.
        assert_eq!(v.passes, 2);
    }

    #[test]
    fn number_of_passes_follows_the_tolerance() {
        // Loads of case T1 multiplied by a factor. The pass counts are those
        // of the iteration of section 8.6 carried out outside this code with
        // 60-digit decimals.
        let t = case_t1();
        let (s_a, s_b) = loads_t1();
        for (factor, passes) in [
            (1.0, 10),
            (2.0, 14),
            (2.5, 16),
            (3.0, 17),
            (3.5, 19),
            (4.0, 20),
            (6.0, 26),
        ] {
            let a = branch(t.star.z2_pu, s_a.scale(factor));
            let b = branch(t.star.z3_pu, s_b.scale(factor));
            let v = three_winding_voltages(t.star.z1_pu, a, b).unwrap();
            assert_eq!(v.passes, passes, "factor {factor}");
            let (n_a, n_b, _) = solve_independently(t.star.z1_pu, a, b);
            assert!(
                close(v.v_a_pu, n_a, 2e-9) && close(v.v_b_pu, n_b, 2e-9),
                "factor {factor}"
            );
        }
    }

    #[test]
    fn no_convergence_is_a_typed_error() {
        // Pure-reactance star, Z_g = j0.02, Z_a = Z_b = j0.2, Real Power P on
        // each winding. Each winding sees X = 0.24: a solution exists up to
        // P X = V_g^2 / 2, P = 1.5052 (two-winding limit).
        let z_g = Complex::new(0.0, 0.02);
        let z_k = Complex::new(0.0, 0.2);
        let run = |p: f64| {
            let s = Complex::new(p, 0.0);
            three_winding_voltages(z_g, branch(z_k, s), branch(z_k, s))
        };
        let two_winding =
            |p: f64| low_side_voltage_exact(Complex::new(p, 0.0), z_g.scale(2.0) + z_k);

        // Below the limit: converged, to the two-winding voltage; slower and
        // slower as the limit is approached. The pass counts of this test
        // are those of the iteration of section 8.6 carried out outside this
        // code with 60-digit decimals.
        for (p, passes) in [(1.0, 21), (1.4, 49), (1.48, 94), (1.5, 189)] {
            let v = run(p).unwrap();
            assert_eq!(v.passes, passes, "P = {p}");
            let exact = two_winding(p).unwrap();
            assert!((v.v_a_pu.abs() - exact.v_ls_abs_pu).abs() < 1e-8, "P = {p}");
        }
        // Beyond the limit there is no solution: not converged after 200 passes.
        for p in [1.51, 1.6, 2.0, 5.0] {
            assert!(matches!(
                two_winding(p),
                Err(ExactVoltageError::Infeasible { .. })
            ));
            assert_eq!(
                run(p),
                Err(StarVoltageError::NotConverged {
                    passes: STAR_MAX_PASSES
                }),
                "P = {p}"
            );
        }
        // Just below the limit a solution exists but 200 passes do not reach
        // it: also not converged (no voltage is returned).
        assert!(two_winding(1.505).is_ok());
        assert_eq!(
            run(1.505),
            Err(StarVoltageError::NotConverged { passes: 200 })
        );
        // Next to the limit, P = V_g^2 / (2 X) = 0.7225 / 0.48, on either
        // side of it and at it: never a voltage (section 8.6, step 4).
        let limit = 0.7225 / 0.48;
        for step in [0.0, 1e-12, 1e-9, 1e-6, 1e-4] {
            for side in [-1.0, 1.0] {
                assert_eq!(
                    run(limit * (1.0 + side * step)),
                    Err(StarVoltageError::NotConverged { passes: 200 }),
                    "P = limit x (1 + {})",
                    side * step
                );
            }
        }

        // Case T1 with Real Power only: 2.0 per unit on each winding
        // converges in 26 passes, 3.0 does not converge.
        let t = case_t1();
        let run = |p: f64| {
            let s = Complex::new(p, 0.0);
            three_winding_voltages(
                t.star.z1_pu,
                branch(t.star.z2_pu, s),
                branch(t.star.z3_pu, s),
            )
        };
        assert_eq!(run(2.0).unwrap().passes, 26);
        for p in [3.0, 4.0, 10.0] {
            assert_eq!(
                run(p),
                Err(StarVoltageError::NotConverged { passes: 200 }),
                "P = {p}"
            );
        }
        assert_eq!(
            StarVoltageError::NotConverged { passes: 200 }.to_string(),
            "the three-winding voltage iteration did not converge in 200 passes"
        );
    }

    #[test]
    fn a_voltage_of_zero_stops_the_iteration() {
        // Chosen so that the first pass gives V_a = 0 exactly: Z_g = 0,
        // Z_a = -0.85, S_a = 0.95: I_a = 0.95 / 0.95 = 1,
        // V_a = 0.85 - 0.85 = 0. The second pass cannot form conj(S_a / V_a).
        let a = branch(Complex::new(-0.85, 0.0), Complex::new(0.95, 0.0));
        let b = branch(Complex::new(0.0, 0.1), Complex::ZERO);
        assert_eq!(
            three_winding_voltages(Complex::ZERO, a, b),
            Err(StarVoltageError::NotConverged { passes: 2 })
        );
        // A winding without power at zero voltage is not a failure: its
        // current is zero whatever its voltage.
        assert_eq!(
            branch_current(Complex::ZERO, Complex::ZERO),
            Some(Complex::ZERO)
        );
        assert_eq!(branch_current(Complex::new(0.95, 0.0), Complex::ZERO), None);
    }

    #[test]
    fn a_value_too_large_for_f64_stops_the_iteration_at_that_pass() {
        // Z_a = 1e300 with S_a = 1e10: the first pass gives
        // I_a = 1e10 / 0.95 and V_a = 0.85 + 1e300 x 1.05e10,
        // which f64 cannot hold. The iteration ends at that pass, with no
        // voltage; it does not carry the value into another pass.
        let a = branch(Complex::new(1e300, 0.0), Complex::new(1e10, 0.0));
        let b = branch(Complex::new(0.0, 0.1), Complex::ZERO);
        assert_eq!(
            three_winding_voltages(Complex::ZERO, a, b),
            Err(StarVoltageError::NotConverged { passes: 1 })
        );
        // The same through the leg of the grid-side winding: the star-point
        // voltage is the value that cannot be held.
        let a = branch(Complex::new(0.0, 0.1), Complex::new(1e10, 0.0));
        assert_eq!(
            three_winding_voltages(Complex::new(0.0, 1e300), a, b),
            Err(StarVoltageError::NotConverged { passes: 1 })
        );
    }

    #[test]
    fn voltages_reject_unusable_arguments() {
        let z = Complex::new(0.001, 0.05);
        let s = Complex::new(0.4, 0.6);
        let good = branch(z, s);
        let not_finite = |argument| {
            Err(StarVoltageError::Argument(ArgumentError::NotFinite {
                argument,
            }))
        };
        for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            assert_eq!(
                three_winding_voltages(Complex::new(bad, 0.0), good, good),
                not_finite("z_g_pu.re")
            );
            assert_eq!(
                three_winding_voltages(Complex::new(0.0, bad), good, good),
                not_finite("z_g_pu.im")
            );
            assert_eq!(
                three_winding_voltages(z, branch(Complex::new(bad, 0.0), s), good),
                not_finite("a.z_pu.re")
            );
            assert_eq!(
                three_winding_voltages(z, branch(z, Complex::new(0.0, bad)), good),
                not_finite("a.s_pu.im")
            );
            assert_eq!(
                three_winding_voltages(z, good, branch(Complex::new(0.0, bad), s)),
                not_finite("b.z_pu.im")
            );
            assert_eq!(
                three_winding_voltages(z, good, branch(z, Complex::new(bad, 0.0))),
                not_finite("b.s_pu.re")
            );
        }
    }

    #[test]
    fn voltages_never_hold_a_non_finite_value() {
        let numbers = [
            0.0,
            5e-324,
            1e-200,
            1e-9,
            0.02,
            0.6,
            1.3,
            40.0,
            1e9,
            1e160,
            f64::MAX,
            -1e-9,
            -0.7,
            -1e300,
        ];
        let (mut converged, mut refused) = (0, 0);
        for &p in &numbers {
            for &q in &numbers {
                for &x in &[0.0, 5e-324, 0.1, 0.5, 1e300, -0.05] {
                    let a = branch(Complex::new(0.002, x), Complex::new(p, q));
                    let b = branch(Complex::new(-0.001, 0.07), Complex::new(q, p));
                    match three_winding_voltages(Complex::new(0.0005, x), a, b) {
                        Ok(v) => {
                            converged += 1;
                            for value in [v.v_a_pu, v.v_b_pu, v.v_star_pu] {
                                assert!(value.is_finite(), "{p} {q} {x}: {v:?}");
                            }
                            assert!((1..=STAR_MAX_PASSES).contains(&v.passes));
                        }
                        Err(StarVoltageError::NotConverged { passes }) => {
                            refused += 1;
                            assert!((1..=STAR_MAX_PASSES).contains(&passes));
                        }
                        Err(other) => panic!("{p} {q} {x}: {other:?}"),
                    }
                }
            }
        }
        assert!(converged > 100 && refused > 100, "{converged} {refused}");
    }
}
