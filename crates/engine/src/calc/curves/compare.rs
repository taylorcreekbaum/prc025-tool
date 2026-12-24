//! The equality rule of architecture 10.2, in one place.
//!
//! Values are calculated in double precision, in which a value that equals
//! its limit can come out one binary place above or below it. Rule 10.2: a
//! difference of less than one part in 10^12 of the limit is no difference;
//! no other tolerance is applied and nothing is rounded. Every comparison
//! of this kernel that decides something is made here: the clearance of
//! Option 5b, `t_low(I) > tau` inside `I_op`, the checks of Exclusions 6
//! and 7, a current at the lowest pickup, a voltage at a step of a
//! restraint characteristic.

/// Fraction of the limit below which a difference is no difference
/// (architecture 10.2: "one part in 10^12 of the limit", a margin of
/// `1e-10` %).
const EQUAL_WITHIN_FRACTION: f64 = 1e-12;

/// How a value stands against the limit it is compared with
/// (architecture 10.2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Standing {
    /// Below the limit by one part in 10^12 of the limit or more.
    Below,
    /// Equal to the limit: the two differ by less than one part in 10^12
    /// of the limit. A strict comparison ("greater than", "less than") is
    /// then not met; a comparison that is not strict ("at least") holds.
    Equal,
    /// Above the limit by one part in 10^12 of the limit or more.
    Above,
}

/// Compares `value` with `limit` by the rule of architecture 10.2. Both
/// are in the same unit. A limit of 0 is equalled by 0 alone.
///
/// The function is total. With a NaN it returns [`Standing::Below`], so
/// that neither a "greater than" nor an "at least" built on it is met by
/// accident; an infinite value stands where its sign puts it.
pub fn compare_with_limit(value: f64, limit: f64) -> Standing {
    if value == limit {
        return Standing::Equal;
    }
    let difference = value - limit;
    if difference.abs() < EQUAL_WITHIN_FRACTION * limit.abs() {
        Standing::Equal
    } else if difference > 0.0 {
        Standing::Above
    } else {
        Standing::Below
    }
}

/// The margin of architecture 10.2 for a value that must be greater than
/// its limit, in percent with sign: `100 x (value - limit) / limit`, and 0
/// when the two are equal by [`compare_with_limit`]. It is positive exactly
/// when the value is above the limit. `limit` is greater than 0. This is
/// also the clearance of Option 5b at one test time (architecture 14.4):
/// `100 x (I_op / I_cap - 1)` is the same quantity.
pub fn margin_percent(value: f64, limit: f64) -> f64 {
    match compare_with_limit(value, limit) {
        Standing::Equal => 0.0,
        Standing::Below | Standing::Above => 100.0 * (value - limit) / limit,
    }
}

/// True when `value` is above `limit` by the rule of 10.2: the strict
/// "greater than". False at equality.
pub(super) fn is_above(value: f64, limit: f64) -> bool {
    compare_with_limit(value, limit) == Standing::Above
}

/// True when `value` is the limit or above it by the rule of 10.2: the
/// "at least" of the checks of section 15, which are not strict.
pub(super) fn is_at_least(value: f64, limit: f64) -> bool {
    compare_with_limit(value, limit) != Standing::Below
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_setting_equal_to_its_limit() {
        // Architecture 10.2, the example of fixture
        // `m12-setting-equal-to-its-limit`: 86.25 V x 120 = 10.35 kV against
        // 0.75 x 13.8 kV, which is 10.350000000000001 in double precision.
        let setting = 86.25 * 120.0 / 1000.0;
        let limit = 0.75 * 13.8;
        assert_ne!(setting, limit);
        assert_eq!(compare_with_limit(setting, limit), Standing::Equal);
        assert_eq!(margin_percent(setting, limit), 0.0);
        assert!(!is_above(setting, limit));
        assert!(is_at_least(setting, limit));
    }

    #[test]
    fn one_part_in_ten_to_the_twelve_is_the_boundary() {
        // 10.2: "a difference of less than one part in 10^12 of the limit".
        // 1000 +- 0.5e-9 is half a part, 1000 +- 2e-9 two parts.
        assert_eq!(compare_with_limit(1000.0 + 0.5e-9, 1000.0), Standing::Equal);
        assert_eq!(compare_with_limit(1000.0 - 0.5e-9, 1000.0), Standing::Equal);
        assert_eq!(compare_with_limit(1000.0 + 2e-9, 1000.0), Standing::Above);
        assert_eq!(compare_with_limit(1000.0 - 2e-9, 1000.0), Standing::Below);
        assert!(margin_percent(1000.0 + 2e-9, 1000.0) > 0.0);
        assert!(margin_percent(1000.0 - 2e-9, 1000.0) < 0.0);
        // The margins of 10.2: pickup 45 000 A against 42 991 A is +4.7 %,
        // the effective pickup 40 500 A is -5.8 %.
        assert!((margin_percent(45_000.0, 42_991.0) - 4.673_071_108).abs() < 1e-8);
        assert!((margin_percent(40_500.0, 42_991.0) + 5.794_236_003).abs() < 1e-8);
    }

    #[test]
    fn zero_and_numbers_that_are_not_finite() {
        assert_eq!(compare_with_limit(0.0, 0.0), Standing::Equal);
        assert_eq!(compare_with_limit(-0.0, 0.0), Standing::Equal);
        assert_eq!(compare_with_limit(5e-324, 0.0), Standing::Above);
        assert_eq!(compare_with_limit(-5e-324, 0.0), Standing::Below);
        assert_eq!(compare_with_limit(f64::NAN, 1.0), Standing::Below);
        assert_eq!(compare_with_limit(1.0, f64::NAN), Standing::Below);
        assert_eq!(compare_with_limit(f64::INFINITY, 1.0), Standing::Above);
        assert!(!is_above(f64::NAN, 1.0));
        assert!(!is_at_least(f64::NAN, 1.0));
    }
}
