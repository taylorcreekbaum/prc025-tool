//! Two-winding GSU transformers in parallel: section 8.5 of
//! `docs/architecture.md`, "Transformers in parallel", rule 2.
//!
//! The transformers of a parallel group connect the same low-voltage node to
//! the same high-voltage node. Each is a series impedance `Z_k`, so all of
//! them have the same voltage difference and their currents divide in
//! proportion to their admittances:
//!
//! ```text
//! Y_k = 1 / Z_k
//! I_k = I x Y_k / sum(Y_j)
//! S_k = V_ls x conj(I_k) = S x conj( Y_k / sum(Y_j) )
//! Z_eq = 1 / sum(Y_j)
//! ```
//!
//! `S` is the whole flow that leaves the low-voltage node toward the group,
//! `S_k` the part that enters the low-voltage terminals of transformer `k`.
//! The low-side voltage of the group is that of the whole flow `S` through
//! `Z_eq`, by the methods of section 8.5
//! ([`low_side_voltage_exact`](super::low_side_voltage_exact),
//! [`low_side_voltage_standard_iteration`](super::low_side_voltage_standard_iteration)).
//!
//! Assumptions, as in the rule: equal turns ratios (no circulating current;
//! the rule accepts ratios that agree within 0.5 %), no phase shift between
//! the transformers, series impedances only.
//!
//! This module holds the arithmetic only. Which transformers form a group
//! (the node test of the rule) is decided by the layer that knows the
//! diagram.

use super::super::complex::Complex;
use super::impedance::TransformerImpedance;
use super::{change_base, finite_complex, positive, representable, ArgumentError};

/// Largest difference between the in-service ratios of the transformers of
/// one parallel group (section 8.5, "Transformers in parallel", rule 2:
/// "their in-service ratios agree within 0.5 %"), as a fraction of the
/// lowest ratio: 0.005.
pub const PARALLEL_RATIO_TOLERANCE: f64 = 0.005;

/// One transformer of a parallel group (section 8.5, rule 2 of "Transformers
/// in parallel"). Per unit on the common MVA base of the group.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ParallelMember {
    /// `Z_k`: series impedance of the transformer, per unit on the common
    /// MVA base.
    pub z_pu: Complex,
    /// `Y_k = 1 / Z_k`: admittance of the transformer, per unit on the
    /// common MVA base.
    pub y_pu: Complex,
    /// `Y_k / sum(Y_j)`: the part of the total current that this transformer
    /// carries, a complex number without unit. The sum of the shares of a
    /// group is 1. A share is real when every transformer has the same X/R
    /// ratio; it is exactly 1 for a group of one transformer.
    pub share: Complex,
}

impl ParallelMember {
    /// Magnitude of the share of the total current (section 8.5; the value
    /// of `TransformerFlow.share` of the result contract, section 17),
    /// without unit. The magnitudes of a group sum to 1 when every
    /// transformer has the same X/R ratio and to slightly more than 1
    /// otherwise.
    pub fn share_abs(&self) -> f64 {
        self.share.abs()
    }
}

/// A parallel group of two-winding transformers (section 8.5, rule 2 of
/// "Transformers in parallel"): every member with its admittance and share,
/// and the impedance that replaces `Z` in the voltage methods. Per unit on
/// the common MVA base of the group.
#[derive(Debug, Clone, PartialEq)]
pub struct ParallelGroup {
    /// The transformers in the order given. Never empty.
    pub members: Vec<ParallelMember>,
    /// `sum(Y_j)`: admittance of the group, per unit on the common MVA base.
    pub y_total_pu: Complex,
    /// `Z_eq = 1 / sum(Y_j)`: impedance of the group, per unit on the common
    /// MVA base. For a group of one transformer it is the impedance of that
    /// transformer, bit for bit. Its resistance is exactly zero when the
    /// resistance of every member is zero.
    pub z_equivalent_pu: Complex,
}

impl ParallelGroup {
    /// Flow of every transformer of the group, in the order of `members`
    /// (section 8.5, rule 2 of "Transformers in parallel"):
    /// `S_k = S x conj( Y_k / sum(Y_j) )`.
    ///
    /// `s_pu` is the whole flow `S = P + jQ` that leaves the low-voltage
    /// node toward the group, per unit on the common MVA base, finite. Each
    /// result is the complex power that enters the low-voltage terminals of
    /// one transformer, per unit on the same base. The results sum to
    /// `s_pu`.
    pub fn flows(&self, s_pu: Complex) -> Result<Vec<Complex>, ArgumentError> {
        let s = finite_complex("s_pu.re", "s_pu.im", s_pu)?;
        self.members
            .iter()
            .map(|member| representable(s * member.share.conj()))
            .collect()
    }
}

/// The equivalent of a parallel group (section 8.5) cannot be formed.
#[derive(Debug, Clone, Copy, PartialEq, thiserror::Error)]
pub enum ParallelGroupError {
    /// No transformer was given.
    #[error("a parallel group needs at least one transformer")]
    Empty,
    /// A value of one transformer cannot be used.
    #[error("transformer at index {index} of the parallel group: {error}")]
    Member {
        /// Position of the transformer in the slice given, from 0.
        index: usize,
        /// What cannot be used. The argument is named as in
        /// [`parallel_group`] (`z_pu.re`, `z_pu.im`) or, from
        /// [`parallel_group_impedance`], as in
        /// [`change_base`](super::change_base) (`z_pu.re`, `z_pu.im`,
        /// `from_base_mva` for the base of the transformer, `to_base_mva`
        /// for the common base).
        error: ArgumentError,
    },
    /// The impedance of one transformer is zero: its admittance is not
    /// finite. Section 8.5 has no rule for it; the field rules of section
    /// 19.3 do not allow such an entry.
    #[error("transformer at index {index} of the parallel group has an impedance of zero")]
    ZeroImpedance {
        /// Position of the transformer in the slice given, from 0.
        index: usize,
    },
    /// Every impedance is finite and not zero, but an admittance, their sum
    /// or the equivalent impedance is not a finite `f64`, or the admittances
    /// sum to zero. Neither can happen with impedances that have a
    /// resistance of zero or more and a reactance above zero.
    #[error("the equivalent of the parallel group cannot be represented as a finite number")]
    NotRepresentable,
}

/// `value` with a negative zero replaced by a positive zero in both parts.
/// The value is not changed otherwise.
fn unsigned_zero(value: Complex) -> Complex {
    Complex {
        re: if value.re == 0.0 { 0.0 } else { value.re },
        im: if value.im == 0.0 { 0.0 } else { value.im },
    }
}

/// Equivalent impedance and current shares of two-winding transformers in
/// parallel (section 8.5, rule 2 of "Transformers in parallel"):
///
/// ```text
/// Y_k = 1 / Z_k        share_k = Y_k / sum(Y_j)        Z_eq = 1 / sum(Y_j)
/// ```
///
/// `z_pu` holds the series impedance of every transformer of the group, all
/// in per unit on one common MVA base, each finite and not zero. The result
/// is on the same base. One transformer gives `Z_eq = Z` (bit for bit) and a
/// share of exactly 1 (rule 1: it carries the whole flow).
///
/// The function does not test whether the transformers form a parallel group
/// (same end nodes, ratios within 0.5 %): see [`in_service_ratios_agree`]
/// for the ratios; the node test belongs to the layer that knows the
/// diagram.
pub fn parallel_group(z_pu: &[Complex]) -> Result<ParallelGroup, ParallelGroupError> {
    if z_pu.is_empty() {
        return Err(ParallelGroupError::Empty);
    }
    let mut admittances = Vec::with_capacity(z_pu.len());
    for (index, &z) in z_pu.iter().enumerate() {
        let z = finite_complex("z_pu.re", "z_pu.im", z)
            .map_err(|error| ParallelGroupError::Member { index, error })?;
        if z == Complex::ZERO {
            return Err(ParallelGroupError::ZeroImpedance { index });
        }
        let y = Complex::ONE
            .checked_div(z)
            .ok_or(ParallelGroupError::NotRepresentable)?;
        admittances.push((z, unsigned_zero(y)));
    }

    if let [(z, y)] = admittances.as_slice() {
        return Ok(ParallelGroup {
            members: vec![ParallelMember {
                z_pu: *z,
                y_pu: *y,
                share: Complex::ONE,
            }],
            y_total_pu: *y,
            z_equivalent_pu: *z,
        });
    }

    let y_total = admittances
        .iter()
        .fold(Complex::ZERO, |sum, &(_, y)| sum + y);
    if !y_total.is_finite() {
        return Err(ParallelGroupError::NotRepresentable);
    }
    let z_equivalent = Complex::ONE
        .checked_div(y_total)
        .ok_or(ParallelGroupError::NotRepresentable)?;
    let mut members = Vec::with_capacity(admittances.len());
    for &(z, y) in &admittances {
        let share = y
            .checked_div(y_total)
            .ok_or(ParallelGroupError::NotRepresentable)?;
        members.push(ParallelMember {
            z_pu: z,
            y_pu: y,
            share: unsigned_zero(share),
        });
    }
    Ok(ParallelGroup {
        members,
        y_total_pu: y_total,
        z_equivalent_pu: unsigned_zero(z_equivalent),
    })
}

/// A parallel group formed from the impedances of its transformers, each on
/// its own MVA base (section 8.5, rule 2 of "Transformers in parallel").
#[derive(Debug, Clone, PartialEq)]
pub struct ParallelGroupImpedance {
    /// Common power base: `baseMva` of the first transformer given,
    /// three-phase MVA. The members, the equivalent impedance and the flow
    /// `S` of the voltage methods are in per unit on it.
    pub common_base_mva: f64,
    /// The group on the common base; `group.members` is in the order given.
    pub group: ParallelGroup,
}

/// Parallel group from the impedances of its transformers (section 8.5, rule
/// 2 of "Transformers in parallel"): "the currents divide in inverse
/// proportion to the impedances on a common MVA base (that of the first
/// transformer of the group in file order)".
///
/// `impedances` holds the result of
/// [`transformer_impedance`](super::transformer_impedance) for every
/// transformer of the group, in file order; each is in per unit on its own
/// `base_mva`. Each is converted to the base of the first,
/// `Z_k x S_c / baseMva_k` ([`change_base`](super::change_base)), then
/// [`parallel_group`] is applied. The voltage `|V_ls|` in per unit and the
/// flows in MW and Mvar do not depend on which transformer is first.
pub fn parallel_group_impedance(
    impedances: &[TransformerImpedance],
) -> Result<ParallelGroupImpedance, ParallelGroupError> {
    let Some(first) = impedances.first() else {
        return Err(ParallelGroupError::Empty);
    };
    let common_base_mva = first.base_mva;
    let mut z_common = Vec::with_capacity(impedances.len());
    for (index, impedance) in impedances.iter().enumerate() {
        let z = change_base(impedance.z_pu(), impedance.base_mva, common_base_mva)
            .map_err(|error| ParallelGroupError::Member { index, error })?;
        z_common.push(z);
    }
    Ok(ParallelGroupImpedance {
        common_base_mva,
        group: parallel_group(&z_common)?,
    })
}

/// True when the in-service ratios of the transformers of a candidate
/// parallel group agree within 0.5 % (section 8.5, rule 2 of "Transformers
/// in parallel"; rule 3: "ratios that differ by more than 0.5 %" are not one
/// group).
///
/// `ratios` holds the in-service ratio `N` of every transformer (section
/// 8.3): voltage of the low-voltage winding over voltage of the high-voltage
/// winding, or its inverse for all of them alike; without unit, finite and
/// greater than zero. The test is
///
/// ```text
/// N_max - N_min <= 0.005 x N_min
/// ```
///
/// A difference of exactly 0.5 % agrees. Fewer than two ratios agree.
pub fn in_service_ratios_agree(ratios: &[f64]) -> Result<bool, ArgumentError> {
    let mut lowest = f64::INFINITY;
    let mut highest = 0.0_f64;
    for &ratio in ratios {
        let ratio = positive("ratios", ratio)?;
        lowest = lowest.min(ratio);
        highest = highest.max(ratio);
    }
    if ratios.len() < 2 {
        return Ok(true);
    }
    // RULE-GAP: section 8.5 says "agree within 0.5 %" without naming the
    // value the percentage refers to, nor the pairs compared when there are
    // more than two transformers. The largest difference between any two
    // ratios is compared with 0.5 % of the lowest ratio: of the readings
    // (lowest, highest, first or mean ratio as reference; neighbours or all
    // pairs) this one finds a disagreement first. A disagreement makes the
    // calculated-voltage options not available (rule 3), which cannot make
    // a setting pass.
    Ok(highest - lowest <= PARALLEL_RATIO_TOLERANCE * lowest)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::calc::xfmr::{
        low_side_voltage_exact, low_side_voltage_standard_iteration, per_unit_power,
        transformer_impedance, HIGH_SIDE_VOLTAGE_PU,
    };
    use crate::model::{ImpedanceData, ImpedanceEntry, ResistanceAssumption};

    fn z_and_ratio(base: f64, z: f64, x_over_r: f64) -> TransformerImpedance {
        transformer_impedance(&ImpedanceData {
            base_mva: Some(base),
            entry: ImpedanceEntry::ZAndXOverR {
                z_percent: Some(z),
                x_over_r: Some(x_over_r),
            },
        })
        .unwrap()
    }

    fn pure_reactance(base: f64, z: f64) -> TransformerImpedance {
        transformer_impedance(&ImpedanceData {
            base_mva: Some(base),
            entry: ImpedanceEntry::ZOnly {
                z_percent: Some(z),
                resistance: Some(ResistanceAssumption::PureReactance),
            },
        })
        .unwrap()
    }

    fn close(a: Complex, b: Complex, tolerance: f64) -> bool {
        (a - b).abs() <= tolerance
    }

    /// The flow of the standard's Option 1b example on the 903 MVA base of
    /// the GSU: 700 MW and 1.5 x 767.55 Mvar.
    fn flow_1b() -> Complex {
        per_unit_power(700.0, 1.5 * 767.55, 903.0).unwrap()
    }

    #[test]
    fn one_transformer_carries_the_whole_flow() {
        // Rule 1. The group of one transformer is that transformer, bit for bit.
        let z = Complex::new(0.002_507_729_265_910_795_8, 0.121_374_096_470_082_52);
        let group = parallel_group(&[z]).unwrap();
        assert_eq!(group.members.len(), 1);
        assert_eq!(group.z_equivalent_pu, z);
        assert_eq!(group.members[0].z_pu, z);
        assert_eq!(group.members[0].share, Complex::ONE);
        assert_eq!(group.members[0].share_abs(), 1.0);
        assert_eq!(group.y_total_pu, group.members[0].y_pu);
        assert!(close(group.members[0].y_pu * z, Complex::ONE, 1e-15));
        let s = flow_1b();
        assert_eq!(group.flows(s).unwrap(), vec![s]);
        // and the voltage is that of the transformer alone
        let alone = low_side_voltage_exact(s, z, HIGH_SIDE_VOLTAGE_PU).unwrap();
        let grouped =
            low_side_voltage_exact(s, group.z_equivalent_pu, HIGH_SIDE_VOLTAGE_PU).unwrap();
        assert_eq!(alone, grouped);
    }

    #[test]
    fn check_of_the_rule_two_identical_transformers() {
        // Section 8.5: "903 MVA, 700 MW, Q = 1.5 x 767.55 Mvar through two
        // identical GSUs of 12.14 % on 903 MVA gives 0.9316 per unit
        // (20.406 kV at the standard's ratio), against 0.9996 per unit
        // (21.896 kV) when the whole flow is put through one of them."
        // Expected values from the scratch script expected_parallel.py, which
        // solves the node equations numerically without the admittance rule.
        let gsu = pure_reactance(903.0, 12.14);
        let parallel = parallel_group_impedance(&[gsu, gsu]).unwrap();
        assert_eq!(parallel.common_base_mva, 903.0);
        let group = &parallel.group;
        assert_eq!(group.members.len(), 2);
        // Z_eq = j 0.1214 / 2, with a resistance of exactly zero
        assert_eq!(group.z_equivalent_pu.re, 0.0);
        assert!(group.z_equivalent_pu.re.is_sign_positive());
        assert!((group.z_equivalent_pu.im - 0.0607).abs() < 2e-17);
        for member in &group.members {
            assert_eq!(member.z_pu, Complex::new(0.0, 12.14 / 100.0));
            assert_eq!(member.share, Complex::new(0.5, 0.0));
            assert!(member.share.im.is_sign_positive());
            assert_eq!(member.share_abs(), 0.5);
        }

        let s = flow_1b();
        let together =
            low_side_voltage_exact(s, group.z_equivalent_pu, HIGH_SIDE_VOLTAGE_PU).unwrap();
        assert!((together.v_ls_abs_pu - 0.931_574_956_074_915_5).abs() < 1e-15);
        assert!(close(
            together.v_ls_pu,
            Complex::new(0.929_928_704_454_094_9, 0.055_357_957_136_342_92),
            1e-15
        ));
        // the standard's ratio: 22 kV / 346.5 kV, on the 345 kV system
        let kv = |v_pu: f64| v_pu * 345.0 * 22.0 / 346.5;
        assert!((kv(together.v_ls_abs_pu) - 20.405_927_609_260_054).abs() < 1e-13);
        assert_eq!((together.v_ls_abs_pu * 1e4).round() / 1e4, 0.9316);
        assert_eq!((kv(together.v_ls_abs_pu) * 1e3).round() / 1e3, 20.406);

        // the whole flow through one of them
        let one = low_side_voltage_exact(s, gsu.z_pu(), HIGH_SIDE_VOLTAGE_PU).unwrap();
        assert_eq!((one.v_ls_abs_pu * 1e4).round() / 1e4, 0.9996);
        assert_eq!((kv(one.v_ls_abs_pu) * 1e3).round() / 1e3, 21.896);
        // the group gives the lower voltage
        assert!(together.v_ls_abs_pu < one.v_ls_abs_pu);

        // "Two identical transformers carry half the flow each."
        let flows = group.flows(s).unwrap();
        assert_eq!(flows.len(), 2);
        for flow in &flows {
            assert_eq!(*flow, s.scale(0.5));
        }
        // "Every transformer of the group then gives the same |V_ls|": half
        // the flow through one transformer.
        let each = low_side_voltage_exact(s.scale(0.5), gsu.z_pu(), HIGH_SIDE_VOLTAGE_PU).unwrap();
        assert!((each.v_ls_abs_pu - together.v_ls_abs_pu).abs() < 1e-15);

        // The group of pure reactances is a pure reactance: the standard's
        // iteration accepts it.
        let iteration =
            low_side_voltage_standard_iteration(s, group.z_equivalent_pu, HIGH_SIDE_VOLTAGE_PU)
                .unwrap();
        assert!((iteration.v_ls_abs_pu - together.v_ls_abs_pu).abs() < 1e-4);
    }

    #[test]
    fn two_unequal_reactances_divide_in_inverse_proportion() {
        // X1 = 12.14 % on 903 MVA; X2 = 8 % on 600 MVA = 12.04 % on 903 MVA.
        // share_1 = X2 / (X1 + X2), share_2 = X1 / (X1 + X2),
        // X_eq = X1 X2 / (X1 + X2): rational arithmetic in expected_parallel.py.
        let first = pure_reactance(903.0, 12.14);
        let second = pure_reactance(600.0, 8.0);
        let parallel = parallel_group_impedance(&[first, second]).unwrap();
        assert_eq!(parallel.common_base_mva, 903.0);
        let group = &parallel.group;
        assert!((group.members[1].z_pu.im - 0.1204).abs() < 1e-16);
        assert_eq!(group.z_equivalent_pu.re, 0.0);
        assert!((group.z_equivalent_pu.im - 0.060_448_966_087_675_76).abs() < 1e-16);
        assert!((group.members[0].share.re - 0.497_932_175_351_530_17).abs() < 1e-15);
        assert!((group.members[1].share.re - 0.502_067_824_648_469_8).abs() < 1e-15);
        // the shares are real, exactly
        assert_eq!(group.members[0].share.im, 0.0);
        assert_eq!(group.members[1].share.im, 0.0);
        // the transformer of the lower impedance carries more
        assert!(group.members[1].share_abs() > group.members[0].share_abs());
        // both flows have the power factor of the total
        let s = flow_1b();
        let flows = group.flows(s).unwrap();
        assert!(close(flows[0], s.scale(0.497_932_175_351_530_17), 1e-15));
        assert!(close(flows[1], s.scale(0.502_067_824_648_469_8), 1e-15));
        assert!(low_side_voltage_standard_iteration(
            s,
            group.z_equivalent_pu,
            HIGH_SIDE_VOLTAGE_PU
        )
        .is_ok());
    }

    /// Three transformers with different sizes, impedances and X/R ratios:
    /// 12 % on 300 MVA, X/R 40; 10 % on 200 MVA, X/R 30; 8 % on 150 MVA,
    /// pure reactance.
    fn three_unequal() -> ParallelGroupImpedance {
        parallel_group_impedance(&[
            z_and_ratio(300.0, 12.0, 40.0),
            z_and_ratio(200.0, 10.0, 30.0),
            pure_reactance(150.0, 8.0),
        ])
        .unwrap()
    }

    #[test]
    fn three_unequal_transformers_on_different_bases() {
        // Expected values from expected_parallel.py: Newton solution of
        //   sum_k (V - V_hs) / Z_k = conj(S / V)
        // then I_k = (V - V_hs) / Z_k and S_k = V conj(I_k).
        let parallel = three_unequal();
        assert_eq!(parallel.common_base_mva, 300.0);
        let group = &parallel.group;
        let z = [
            Complex::new(0.002_999_062_939_224_368_2, 0.119_962_517_568_974_75),
            Complex::new(0.004_997_224_534_895_772, 0.149_916_736_046_873_17),
            Complex::new(0.0, 0.16),
        ];
        for (member, expected) in group.members.iter().zip(z) {
            assert!(close(member.z_pu, expected, 1e-16), "{:?}", member.z_pu);
            assert!(close(member.y_pu * member.z_pu, Complex::ONE, 1e-15));
        }
        assert!(close(
            group.z_equivalent_pu,
            Complex::new(0.000_953_236_615_233_816_3, 0.047_053_475_906_886_47),
            1e-16
        ));

        let s = per_unit_power(480.0, 690.0, parallel.common_base_mva).unwrap();
        let voltage =
            low_side_voltage_exact(s, group.z_equivalent_pu, HIGH_SIDE_VOLTAGE_PU).unwrap();
        assert!(close(
            voltage.v_ls_pu,
            Complex::new(0.956_957_297_019_402, 0.085_991_902_630_565_43),
            1e-13
        ));
        assert!((voltage.v_ls_abs_pu - 0.960_813_132_527_186_4).abs() < 1e-13);

        let shares = [
            Complex::new(0.392_188_350_469_878_9, 0.001_858_588_302_198_243_9),
            Complex::new(0.313_727_425_112_080_46, 0.004_099_140_543_013_266_5),
            Complex::new(0.294_084_224_418_040_4, -0.005_957_728_845_211_306),
        ];
        let expected_flows = [
            Complex::new(0.631_776_113_846_862_3, 0.899_059_464_797_204_2),
            Complex::new(0.511_391_903_428_259_4, 0.715_014_452_888_963_8),
            Complex::new(0.456_831_982_724_878_74, 0.685_926_082_313_831),
        ];
        let flows = group.flows(s).unwrap();
        let mut sum_of_shares = Complex::ZERO;
        let mut sum_of_flows = Complex::ZERO;
        for index in 0..3 {
            let member = group.members[index];
            assert!(close(member.share, shares[index], 1e-12), "{index}");
            assert!(close(flows[index], expected_flows[index], 1e-12), "{index}");
            sum_of_shares = sum_of_shares + member.share;
            sum_of_flows = sum_of_flows + flows[index];

            // The same flow from the circuit, without the admittance rule:
            // the current of the transformer is the voltage difference over
            // its impedance.
            let current =
                (voltage.v_ls_pu - Complex::from_real(HIGH_SIDE_VOLTAGE_PU)) / member.z_pu;
            let from_circuit = voltage.v_ls_pu * current.conj();
            assert!(close(flows[index], from_circuit, 1e-14), "{index}");

            // "Every transformer of the group then gives the same |V_ls|":
            // its own flow through its own impedance.
            let alone =
                low_side_voltage_exact(flows[index], member.z_pu, HIGH_SIDE_VOLTAGE_PU).unwrap();
            assert!(
                (alone.v_ls_abs_pu - voltage.v_ls_abs_pu).abs() < 1e-14,
                "{index}"
            );
            assert!(close(alone.v_ls_pu, voltage.v_ls_pu, 1e-14), "{index}");
        }
        assert!(close(sum_of_shares, Complex::ONE, 1e-15));
        assert!(close(sum_of_flows, s, 1e-15));
        // With unequal X/R ratios the magnitudes of the shares sum to more
        // than 1 (the currents are not in phase).
        let magnitudes: f64 = group.members.iter().map(ParallelMember::share_abs).sum();
        assert!(magnitudes > 1.0 && magnitudes < 1.001, "{magnitudes}");
    }

    #[test]
    fn the_first_transformer_sets_the_base_and_nothing_else() {
        // The same three transformers in another order: another common base,
        // the same voltage in per unit and the same flows in MW and Mvar.
        let in_order = three_unequal();
        let reordered = parallel_group_impedance(&[
            pure_reactance(150.0, 8.0),
            z_and_ratio(300.0, 12.0, 40.0),
            z_and_ratio(200.0, 10.0, 30.0),
        ])
        .unwrap();
        assert_eq!(reordered.common_base_mva, 150.0);
        // the impedance of the group changes base like any impedance
        let converted = change_base(reordered.group.z_equivalent_pu, 150.0, 300.0).unwrap();
        assert!(close(converted, in_order.group.z_equivalent_pu, 1e-16));

        let (p_mw, q_mvar) = (480.0, 690.0);
        let s_a = per_unit_power(p_mw, q_mvar, in_order.common_base_mva).unwrap();
        let s_b = per_unit_power(p_mw, q_mvar, reordered.common_base_mva).unwrap();
        let v_a = low_side_voltage_exact(s_a, in_order.group.z_equivalent_pu, HIGH_SIDE_VOLTAGE_PU)
            .unwrap();
        let v_b =
            low_side_voltage_exact(s_b, reordered.group.z_equivalent_pu, HIGH_SIDE_VOLTAGE_PU)
                .unwrap();
        assert!((v_a.v_ls_abs_pu - v_b.v_ls_abs_pu).abs() < 1e-15);
        let flows_a = in_order.group.flows(s_a).unwrap();
        let flows_b = reordered.group.flows(s_b).unwrap();
        // member 0 of the first order is member 1 of the second, and so on
        for (index_a, index_b) in [(0, 1), (1, 2), (2, 0)] {
            let mva_a = flows_a[index_a].scale(in_order.common_base_mva);
            let mva_b = flows_b[index_b].scale(reordered.common_base_mva);
            assert!(close(mva_a, mva_b, 1e-11), "{mva_a:?} {mva_b:?}");
            assert!(close(
                in_order.group.members[index_a].share,
                reordered.group.members[index_b].share,
                1e-15
            ));
        }
    }

    #[test]
    fn shares_and_flows_sum_to_the_total() {
        let resistances = [0.0, 0.001, 0.004, 0.02];
        let reactances = [0.05, 0.08, 0.1214, 0.2, 0.35];
        let s = Complex::new(1.3, 1.9);
        for &r_1 in &resistances {
            for &x_1 in &reactances {
                for &r_2 in &resistances {
                    for &x_2 in &reactances {
                        for &x_3 in &reactances {
                            let z = [
                                Complex::new(r_1, x_1),
                                Complex::new(r_2, x_2),
                                Complex::new(0.0, x_3),
                            ];
                            let group = parallel_group(&z).unwrap();
                            let shares = group
                                .members
                                .iter()
                                .fold(Complex::ZERO, |sum, member| sum + member.share);
                            assert!(close(shares, Complex::ONE, 4.0 * f64::EPSILON));
                            let flows = group.flows(s).unwrap();
                            let total = flows.iter().fold(Complex::ZERO, |sum, &flow| sum + flow);
                            assert!(close(total, s, 1e-14));
                            // the equivalent is smaller than every member and
                            // has no negative part
                            for member in &group.members {
                                assert!(group.z_equivalent_pu.abs() < member.z_pu.abs());
                                // share_k = Z_eq / Z_k
                                let ratio = group.z_equivalent_pu / member.z_pu;
                                assert!(close(member.share, ratio, 1e-15));
                            }
                            assert!(group.z_equivalent_pu.re >= 0.0);
                            assert!(group.z_equivalent_pu.im > 0.0);
                            // series-parallel rule for the first two members,
                            // then the third: Z_a Z_b / (Z_a + Z_b)
                            let pair = z[0] * z[1] / (z[0] + z[1]);
                            let all = pair * z[2] / (pair + z[2]);
                            assert!(close(group.z_equivalent_pu, all, 1e-16));
                            // pure reactances give a pure reactance
                            if r_1 == 0.0 && r_2 == 0.0 {
                                assert_eq!(group.z_equivalent_pu.re, 0.0);
                                assert!(group.members.iter().all(|m| m.share.im == 0.0));
                            }
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn more_transformers_in_parallel_lower_the_voltage() {
        // The same flow through 1, 2, 3, 4 identical transformers: the
        // voltage rise falls with every transformer added, toward V_hs.
        let gsu = z_and_ratio(903.0, 12.14, 48.4);
        let s = flow_1b();
        let mut previous = f64::INFINITY;
        for count in 1..=4 {
            let group = parallel_group_impedance(&vec![gsu; count]).unwrap().group;
            let expected = gsu.z_pu().scale(1.0 / count as f64);
            assert!(close(group.z_equivalent_pu, expected, 1e-16), "{count}");
            for member in &group.members {
                assert!(close(
                    member.share,
                    Complex::from_real(1.0 / count as f64),
                    1e-16
                ));
            }
            let voltage =
                low_side_voltage_exact(s, group.z_equivalent_pu, HIGH_SIDE_VOLTAGE_PU).unwrap();
            assert!(voltage.v_ls_abs_pu < previous, "{count}");
            assert!(voltage.v_ls_abs_pu > HIGH_SIDE_VOLTAGE_PU);
            previous = voltage.v_ls_abs_pu;
        }
    }

    #[test]
    fn unusable_arguments_are_rejected() {
        assert_eq!(parallel_group(&[]), Err(ParallelGroupError::Empty));
        assert_eq!(
            parallel_group_impedance(&[]),
            Err(ParallelGroupError::Empty)
        );
        let z = Complex::new(0.0, 0.1);
        assert_eq!(
            parallel_group(&[z, Complex::new(f64::NAN, 0.1)]),
            Err(ParallelGroupError::Member {
                index: 1,
                error: ArgumentError::NotFinite {
                    argument: "z_pu.re"
                }
            })
        );
        assert_eq!(
            parallel_group(&[Complex::new(0.0, f64::INFINITY), z]),
            Err(ParallelGroupError::Member {
                index: 0,
                error: ArgumentError::NotFinite {
                    argument: "z_pu.im"
                }
            })
        );
        assert_eq!(
            parallel_group(&[z, z, Complex::ZERO]),
            Err(ParallelGroupError::ZeroImpedance { index: 2 })
        );
        assert_eq!(
            parallel_group(&[Complex::new(-0.0, 0.0)]),
            Err(ParallelGroupError::ZeroImpedance { index: 0 })
        );
        // admittances that cancel: Z and -Z
        assert_eq!(
            parallel_group(&[z, -z]),
            Err(ParallelGroupError::NotRepresentable)
        );
        // an admittance that is not finite
        assert_eq!(
            parallel_group(&[Complex::new(0.0, 1e-320)]),
            Err(ParallelGroupError::NotRepresentable)
        );

        // a base that cannot be used, named by the position of the transformer
        let good = pure_reactance(903.0, 12.14);
        let mut bad = good;
        bad.base_mva = -903.0;
        assert_eq!(
            parallel_group_impedance(&[good, bad]),
            Err(ParallelGroupError::Member {
                index: 1,
                error: ArgumentError::NotPositive {
                    argument: "from_base_mva",
                    value: -903.0
                }
            })
        );
        assert_eq!(
            parallel_group_impedance(&[bad, good]),
            Err(ParallelGroupError::Member {
                index: 0,
                error: ArgumentError::NotPositive {
                    argument: "from_base_mva",
                    value: -903.0
                }
            })
        );
        let mut not_a_number = good;
        not_a_number.x_pu = f64::NAN;
        assert_eq!(
            parallel_group_impedance(&[good, good, not_a_number]),
            Err(ParallelGroupError::Member {
                index: 2,
                error: ArgumentError::NotFinite {
                    argument: "z_pu.im"
                }
            })
        );

        // flows
        let group = parallel_group(&[z, z]).unwrap();
        assert_eq!(
            group.flows(Complex::new(f64::NAN, 1.0)),
            Err(ArgumentError::NotFinite {
                argument: "s_pu.re"
            })
        );
        assert_eq!(
            group.flows(Complex::new(1.0, f64::NEG_INFINITY)),
            Err(ArgumentError::NotFinite {
                argument: "s_pu.im"
            })
        );
        // A share above 1 (an inductive and a capacitive branch, which no
        // transformer entry can give) and the largest power: the flow is not
        // representable.
        let resonant = parallel_group(&[Complex::new(0.0, 1.0), Complex::new(0.0, -2.0)]).unwrap();
        assert_eq!(resonant.members[0].share, Complex::new(2.0, 0.0));
        assert_eq!(resonant.members[1].share, Complex::new(-1.0, 0.0));
        assert_eq!(
            resonant.flows(Complex::new(f64::MAX, 0.0)),
            Err(ArgumentError::NotRepresentable)
        );
    }

    #[test]
    fn errors_read_as_plain_sentences() {
        assert_eq!(
            ParallelGroupError::Empty.to_string(),
            "a parallel group needs at least one transformer"
        );
        assert_eq!(
            ParallelGroupError::Member {
                index: 1,
                error: ArgumentError::NotFinite {
                    argument: "z_pu.re"
                }
            }
            .to_string(),
            "transformer at index 1 of the parallel group: the argument `z_pu.re` is not a finite number"
        );
        assert_eq!(
            ParallelGroupError::ZeroImpedance { index: 0 }.to_string(),
            "transformer at index 0 of the parallel group has an impedance of zero"
        );
        assert_eq!(
            ParallelGroupError::NotRepresentable.to_string(),
            "the equivalent of the parallel group cannot be represented as a finite number"
        );
    }

    #[test]
    fn no_result_holds_a_non_finite_value() {
        let parts = [
            0.0,
            -0.0,
            5e-324,
            1e-320,
            1e-300,
            1e-160,
            1e-9,
            0.1214,
            1.0,
            1e9,
            1e160,
            1e300,
            f64::MAX,
            -0.1214,
            -1e300,
            f64::NAN,
            f64::INFINITY,
            f64::NEG_INFINITY,
        ];
        let flows_in = [
            Complex::new(0.775, 1.275),
            Complex::new(1e300, -1e300),
            Complex::new(f64::MAX, f64::MAX),
            Complex::ZERO,
        ];
        let mut formed = 0_u32;
        let mut refused = 0_u32;
        for &re_1 in &parts {
            for &im_1 in &parts {
                for &re_2 in &parts {
                    for &im_2 in &parts {
                        let z = [Complex::new(re_1, im_1), Complex::new(re_2, im_2)];
                        for members in [&z[..1], &z[..]] {
                            match parallel_group(members) {
                                Ok(group) => {
                                    formed += 1;
                                    assert_eq!(group.members.len(), members.len());
                                    assert!(group.y_total_pu.is_finite());
                                    assert!(group.z_equivalent_pu.is_finite());
                                    for member in &group.members {
                                        assert!(member.z_pu.is_finite());
                                        assert!(member.y_pu.is_finite());
                                        assert!(member.share.is_finite());
                                        assert!(member.share_abs().is_finite());
                                    }
                                    for &s in &flows_in {
                                        if let Ok(flows) = group.flows(s) {
                                            assert!(flows.iter().all(|flow| flow.is_finite()));
                                        }
                                    }
                                }
                                Err(_) => refused += 1,
                            }
                        }
                    }
                }
            }
        }
        assert!(formed > 10_000 && refused > 10_000, "{formed} {refused}");
    }

    #[test]
    fn in_service_ratios_within_half_a_percent() {
        // nothing to compare
        assert_eq!(in_service_ratios_agree(&[]), Ok(true));
        assert_eq!(in_service_ratios_agree(&[22.0 / 346.5]), Ok(true));
        // equal ratios
        assert_eq!(
            in_service_ratios_agree(&[22.0 / 346.5, 22.0 / 346.5, 22.0 / 346.5]),
            Ok(true)
        );
        // 22 kV / 346.5 kV against 22 kV / 345 kV: 0.43 % apart
        assert_eq!(
            in_service_ratios_agree(&[22.0 / 346.5, 22.0 / 345.0]),
            Ok(true)
        );
        // 22 kV / 346.5 kV against 22 kV / 344 kV: 0.73 % apart
        assert_eq!(
            in_service_ratios_agree(&[22.0 / 346.5, 22.0 / 344.0]),
            Ok(false)
        );
        // the order does not matter
        assert_eq!(
            in_service_ratios_agree(&[22.0 / 344.0, 22.0 / 346.5]),
            Ok(false)
        );
        // exactly 0.5 % of the lowest ratio agrees (200 and 201 are exact)
        assert_eq!(in_service_ratios_agree(&[200.0, 201.0]), Ok(true));
        assert_eq!(in_service_ratios_agree(&[201.0, 200.0]), Ok(true));
        assert_eq!(in_service_ratios_agree(&[200.0, 201.001]), Ok(false));
        // The percentage refers to the lowest ratio: 199 and 200 differ by
        // 0.5 % of 200 but by 0.5025 % of 199.
        assert_eq!(in_service_ratios_agree(&[199.0, 200.0]), Ok(false));
        // Every pair is compared: neighbours 0.3 % apart, the ends 0.6 %.
        assert_eq!(in_service_ratios_agree(&[1.000, 1.003, 1.006]), Ok(false));
        assert_eq!(in_service_ratios_agree(&[1.000, 1.003]), Ok(true));
        assert_eq!(in_service_ratios_agree(&[1.003, 1.006]), Ok(true));
        // the inverse ratios give the same answer
        assert_eq!(
            in_service_ratios_agree(&[346.5 / 22.0, 345.0 / 22.0]),
            Ok(true)
        );
        assert_eq!(
            in_service_ratios_agree(&[346.5 / 22.0, 344.0 / 22.0]),
            Ok(false)
        );

        // values that cannot be ratios
        assert_eq!(
            in_service_ratios_agree(&[1.0, f64::NAN]),
            Err(ArgumentError::NotFinite { argument: "ratios" })
        );
        assert_eq!(
            in_service_ratios_agree(&[f64::INFINITY]),
            Err(ArgumentError::NotFinite { argument: "ratios" })
        );
        assert_eq!(
            in_service_ratios_agree(&[1.0, 0.0]),
            Err(ArgumentError::NotPositive {
                argument: "ratios",
                value: 0.0
            })
        );
        assert_eq!(
            in_service_ratios_agree(&[-1.0, 1.0]),
            Err(ArgumentError::NotPositive {
                argument: "ratios",
                value: -1.0
            })
        );
        // extremes do not overflow
        assert_eq!(in_service_ratios_agree(&[f64::MAX, f64::MAX]), Ok(true));
        assert_eq!(in_service_ratios_agree(&[5e-324, f64::MAX]), Ok(false));
        assert_eq!(in_service_ratios_agree(&[5e-324, 5e-324]), Ok(true));
    }
}
