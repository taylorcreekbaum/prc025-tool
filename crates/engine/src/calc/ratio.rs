//! The comparison of two ratios: rules, section 11.3, item 1
//! (`docs/architecture.md`), in one place for the whole engine.
//!
//! Two ratios `a` and `b` are *equal* when they differ by no more than one
//! part in a million of the larger of them:
//!
//! ```text
//! |a - b| <= 1e-6 x max(a, b)
//! ```
//!
//! Otherwise they *differ*. This is the one comparison of ratios of the
//! rules. The calculation layers call it wherever the rules compare ratios:
//!
//! - a programmed CT or VT ratio with the installed one (section 11.3:
//!   `ctMismatch`, `vtMismatch`);
//! - the CT ratios of the current inputs that an element sums (section
//!   5.1, item 4: `summed-inputs-different-ratio`);
//! - the in-service ratios of several GSU transformers that serve one
//!   generator zone (section 6, rule 5, and section 8.5: all equal, or
//!   `parallel-gsu`), with [`ratios_all_equal`].
//!
//! A ratio is a positive number: turns, or kV over kV. A value that is not
//! a finite number greater than 0 is no ratio and is equal to nothing,
//! itself included, so that a value that cannot be used is never read as
//! "the ratios agree". The comparison is made on the numbers as computed
//! in double precision (section 9.4); the band of one part in a million is
//! many orders wider than the last binary place, so that two ratios formed
//! from the same voltages in a different order of operations are equal.

/// Part of the larger of two ratios by which they may differ and still be
/// equal (section 11.3, item 1: one part in a million). Dimensionless.
pub const RATIO_EQUAL_WITHIN: f64 = 1.0e-6;

/// True when `ratio` can be compared: a finite number greater than 0.
fn is_ratio(ratio: f64) -> bool {
    ratio.is_finite() && ratio > 0.0
}

/// True when the ratios `a` and `b` are equal by section 11.3, item 1:
/// `|a - b| <= 1e-6 x max(a, b)`. A difference of exactly one part in a
/// million of the larger is equal ("no more than").
///
/// `a` and `b` are ratios of the same kind (both turns ratios of a CT, both
/// in-service ratios of a winding), dimensionless and greater than 0. The
/// result does not depend on their order. False when one of them is not a
/// finite number greater than 0.
pub fn ratios_equal(a: f64, b: f64) -> bool {
    is_ratio(a) && is_ratio(b) && (a - b).abs() <= RATIO_EQUAL_WITHIN * a.max(b)
}

/// True when the ratios are *all equal* in the sense of section 8.5,
/// "Several transformers in `G`": the largest and the smallest of them are
/// equal by section 11.3, item 1 ([`ratios_equal`]).
///
/// The comparison of two ratios does not carry over a chain: `a` equal to
/// `b` and `b` equal to `c` does not make `a` equal to `c`. Comparing the
/// two ends is the same as comparing every pair, and it does not depend on
/// the order of the list.
///
/// False for an empty list, which has no ratios to be equal, and when one
/// of the values is not a finite number greater than 0. One ratio alone is
/// equal to itself.
pub fn ratios_all_equal(ratios: &[f64]) -> bool {
    let Some(&first) = ratios.first() else {
        return false;
    };
    if !ratios.iter().copied().all(is_ratio) {
        return false;
    }
    let smallest = ratios.iter().copied().fold(first, f64::min);
    let largest = ratios.iter().copied().fold(first, f64::max);
    ratios_equal(smallest, largest)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_band_is_one_part_in_a_million() {
        // Section 11.3, item 1.
        assert_eq!(RATIO_EQUAL_WITHIN, 1.0e-6);
    }

    #[test]
    fn ratios_of_the_fixtures_and_of_the_standard() {
        // Fixture v04-parallel-gsu-different-taps: two GSU transformers of
        // 22 kV to 346.5 kV, one on the 346.5 kV tap and one on the
        // 337.8375 kV tap. In-service ratios 22 / 346.5 = 0.0634921 and
        // 22 / 337.8375 = 0.0651201, 2.5 % apart: they differ.
        let on_nominal_tap = 22.0 / 346.5;
        assert!(!ratios_equal(on_nominal_tap, 22.0 / 337.8375));
        // The same pair with the second transformer on a 345.0 kV tap:
        // 22 / 345 = 0.0637681, 0.43 % apart (own calculation:
        // 1 - 345 / 346.5 = 0.004329). They differ; an agreement within
        // 0.5 % would have called them equal.
        let on_345 = 22.0 / 345.0;
        assert!(((on_345 - on_nominal_tap) / on_345 - 0.004_329).abs() < 1e-6);
        assert!(!ratios_equal(on_nominal_tap, on_345));
        // Two transformers on the same tap.
        assert!(ratios_equal(on_nominal_tap, 22.0 / 346.5));
        // Fixture v19-two-unverified-ratios (section 11.3): CT 25000/5
        // drawn and 20000/5 programmed, VT 200 drawn and 180 programmed.
        assert!(!ratios_equal(25_000.0 / 5.0, 20_000.0 / 5.0));
        assert!(!ratios_equal(200.0, 180.0));
        // The CT and VT of the standard's Option 1a example, entered once
        // as a ratio and once as primary over secondary: 25000/5 = 5000
        // and 24000/120 = 200.
        assert!(ratios_equal(25_000.0 / 5.0, 5000.0));
        assert!(ratios_equal(24_000.0 / 120.0, 200.0));
    }

    #[test]
    fn the_last_binary_place_decides_nothing() {
        // One ratio obtained in two ways: 13.8 kV over 230 kV is
        // 0.060000000000000005 in double precision, the double next to
        // 0.06. The two are equal.
        let direct: f64 = 13.8 / 230.0;
        assert_eq!(direct.to_bits(), 0.06_f64.to_bits() + 1);
        assert!(ratios_equal(direct, 0.06) && ratios_equal(0.06, direct));
        // 13.8 kV over 138 kV and the decimal 0.1.
        assert!(ratios_equal(13.8 / 138.0, 0.1));
        // A ratio is equal to itself at every size.
        for ratio in [1e-300, 0.0635, 1.0, 5000.0, 1e300, f64::MAX] {
            assert!(ratios_equal(ratio, ratio), "{ratio}");
        }
    }

    #[test]
    fn at_the_edge_of_the_band() {
        // Whole numbers, for which the difference and the band are exact:
        // 1 000 000 and 999 999 differ by 1, one part in a million of the
        // larger, and are equal ("no more than"); 999 998 is two parts
        // away and differs.
        assert!(ratios_equal(1_000_000.0, 999_999.0));
        assert!(ratios_equal(999_999.0, 1_000_000.0));
        assert!(!ratios_equal(1_000_000.0, 999_998.0));
        assert!(!ratios_equal(999_998.0, 1_000_000.0));
        // The band is a part of the larger ratio: 2 000 000 and 1 999 998
        // differ by 2 of 2 000 000 and are equal; 1 999 997 differs.
        assert!(ratios_equal(2_000_000.0, 1_999_998.0));
        assert!(!ratios_equal(2_000_000.0, 1_999_997.0));
        // Half a part and two parts in a million of a GSU ratio.
        let ratio = 22.0 / 346.5;
        assert!(ratios_equal(ratio, ratio * (1.0 + 0.5e-6)));
        assert!(ratios_equal(ratio, ratio * (1.0 - 0.5e-6)));
        assert!(!ratios_equal(ratio, ratio * (1.0 + 2.0e-6)));
        assert!(!ratios_equal(ratio, ratio * (1.0 - 2.0e-6)));
    }

    #[test]
    fn a_value_that_is_no_ratio_is_equal_to_nothing() {
        let unusable = [
            f64::NAN,
            f64::INFINITY,
            f64::NEG_INFINITY,
            0.0,
            -0.0,
            -1.0,
            -5000.0,
        ];
        for bad in unusable {
            for other in [bad, 1.0, 5000.0, f64::INFINITY, 0.0] {
                assert!(!ratios_equal(bad, other), "{bad} {other}");
                assert!(!ratios_equal(other, bad), "{other} {bad}");
            }
            assert!(!ratios_all_equal(&[bad]), "{bad}");
            assert!(!ratios_all_equal(&[1.0, bad, 1.0]), "{bad}");
        }
    }

    #[test]
    fn ratios_of_the_parallel_gsu_cases() {
        // The in-service ratios of T1 and T2 of every v04 case, and what
        // the case expects of the element at the unit: `parallel-gsu`
        // exactly when the ratios differ (section 6, rule 5). Three of the
        // cases tell the comparison from an agreement within 0.5 %.
        for (text, equal) in [
            (
                include_str!("../../tests/fixtures/cases/v04-parallel-gsu-transformers.json"),
                true,
            ),
            (
                include_str!("../../tests/fixtures/cases/v04-parallel-gsu-ratios-equal-within-one-part-in-a-million.json"),
                true,
            ),
            (
                include_str!("../../tests/fixtures/cases/v04-parallel-gsu-ratios-just-apart.json"),
                false,
            ),
            (
                include_str!("../../tests/fixtures/cases/v04-parallel-gsu-ratios-0-43-percent-apart.json"),
                false,
            ),
            (
                include_str!("../../tests/fixtures/cases/v04-parallel-gsu-different-taps.json"),
                false,
            ),
        ] {
            let case: serde_json::Value = serde_json::from_str(text).unwrap();
            let name = &case["id"];
            let ratio = |id: &str| {
                let nodes = case["project"]["nodes"].as_array().unwrap();
                let component = &nodes.iter().find(|node| node["id"] == id).unwrap()["component"];
                component["lvKv"].as_f64().unwrap()
                    / component["detc"]["inServiceKv"].as_f64().unwrap()
            };
            let (first, second) = (ratio("t1"), ratio("t2"));
            assert_eq!(ratios_all_equal(&[first, second]), equal, "{name}");
            let reasons = &case["expected"]["elements"]["rg-51"]["notSupported"];
            assert_eq!(
                reasons == &serde_json::json!(["parallel-gsu"]),
                !equal,
                "{name}"
            );
            // Equal and not identical: the case of the edge.
            if name.as_str().unwrap().contains("one-part-in-a-million") {
                assert!(first != second);
            }
        }
    }

    #[test]
    fn all_equal_is_the_largest_against_the_smallest() {
        // The comparison of two ratios is not transitive: 1.0 and
        // 1.0000009 are equal, 1.0000009 and 1.0000018 are equal, 1.0 and
        // 1.0000018 differ. The three are not all equal, in any order.
        let (a, b, c) = (1.0, 1.000_000_9, 1.000_001_8);
        assert!(ratios_equal(a, b) && ratios_equal(b, c) && !ratios_equal(a, c));
        for list in [
            [a, b, c],
            [a, c, b],
            [b, a, c],
            [b, c, a],
            [c, a, b],
            [c, b, a],
        ] {
            assert!(!ratios_all_equal(&list), "{list:?}");
        }
        assert!(ratios_all_equal(&[a, b]) && ratios_all_equal(&[b, c]));
        // A three-winding GSU and a two-winding GSU on one generator bus
        // (section 8.5: one ratio for each low-voltage terminal): three
        // ratios of 13.8 kV to 230 kV, formed in three ways.
        let ratio = 13.8 / 230.0;
        assert!(ratios_all_equal(&[ratio, 0.06, 138.0 / 2300.0]));
        // One of them on another tap, 2.5 % away (13.8 / 224.25).
        assert!(!ratios_all_equal(&[ratio, 0.06, 13.8 / 224.25]));
        assert!(!ratios_all_equal(&[13.8 / 224.25, ratio, 0.06]));
        // One ratio alone; no ratio at all.
        assert!(ratios_all_equal(&[ratio]));
        assert!(!ratios_all_equal(&[]));
        // It is the same as comparing every pair.
        let lists: [&[f64]; 4] = [
            &[1.0, 1.000_000_5, 1.000_001],
            &[1.0, 1.000_000_5, 1.000_001_2],
            &[5000.0, 5000.004, 4999.996],
            &[5000.0, 5000.004, 4999.99],
        ];
        for list in lists {
            let every_pair = list
                .iter()
                .all(|&x| list.iter().all(|&y| ratios_equal(x, y)));
            assert_eq!(ratios_all_equal(list), every_pair, "{list:?}");
        }
    }
}
