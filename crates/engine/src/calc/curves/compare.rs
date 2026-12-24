//! The equality rule of architecture 10.2, in one place.
//!
//! Values are calculated in double precision, in which a value that equals
//! its limit can come out one binary place above or below it. Rule 10.2: a
//! difference of less than one part in 10^12 of the limit is no difference;
//! no other tolerance is applied and nothing is rounded. Every comparison
//! of this kernel that decides something is made here: the clearance of
//! Option 5b, `t_low(I) > tau` inside `I_op`, the checks of Exclusions 6
//! and 7, a current at the pickup or at the lowest pickup, a voltage at a
//! step of a restraint characteristic.

use super::error::{check_argument, CurveError, CurveInput, Defect, ValueRange};

/// Fraction of the limit below which a difference is no difference
/// (architecture 10.2: "one part in 10^12 of the limit", a margin of
/// `1e-10` %).
const EQUAL_WITHIN_FRACTION: f64 = 1e-12;

/// Every finite number.
const ANY_NUMBER: ValueRange = ValueRange {
    min: None,
    min_inclusive: false,
    max: None,
    max_inclusive: false,
};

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

/// The rule on any two numbers. With a NaN the result is
/// [`Standing::Below`], so that neither a "greater than" nor an "at
/// least" built on it holds by accident; an infinite value stands where
/// its sign puts it. A limit of 0 is equalled by 0 alone.
pub(super) fn standing(value: f64, limit: f64) -> Standing {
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

/// True when `value` is above `limit` by the rule of 10.2: the strict
/// "greater than". False at equality.
pub(super) fn is_above(value: f64, limit: f64) -> bool {
    standing(value, limit) == Standing::Above
}

/// True when `value` is the limit or above it by the rule of 10.2: the
/// "at least" of the checks of section 15, which are not strict.
pub(super) fn is_at_least(value: f64, limit: f64) -> bool {
    standing(value, limit) != Standing::Below
}

/// Compares a setting `value` with its limit `limit`, both in the same
/// unit, by the rule of architecture 10.2 ("A setting equal to its
/// limit"). A setting that must be greater than its limit passes with
/// [`Standing::Above`] alone, one that must be less than its limit with
/// [`Standing::Below`] alone: [`Standing::Equal`] never passes a
/// comparison of that section.
///
/// Errors: `value` or `limit` not a finite number.
pub fn compare_with_limit(value: f64, limit: f64) -> Result<Standing, CurveError> {
    let value = check_argument(CurveInput::Compared, value, ANY_NUMBER)?;
    let limit = check_argument(CurveInput::Limit, limit, ANY_NUMBER)?;
    Ok(standing(value, limit))
}

/// The margin of architecture 10.2 for a value that must be greater than
/// its limit (the overcurrent rows of its table), in percent with sign:
/// `100 x (value - limit) / limit`, and 0 when the two are equal by the
/// rule of that section. It is positive exactly when the value is above
/// the limit. This is also the clearance of Option 5b at one test time
/// (architecture 14.4): `100 x (I_op / I_cap - 1)` is the same quantity.
///
/// Errors: `value` not a finite number; `limit` not finite or not
/// greater than 0; a margin that is not representable.
pub fn margin_percent(value: f64, limit: f64) -> Result<f64, CurveError> {
    let value = check_argument(CurveInput::Compared, value, ANY_NUMBER)?;
    let limit = check_argument(CurveInput::Limit, limit, ValueRange::POSITIVE)?;
    if standing(value, limit) == Standing::Equal {
        return Ok(0.0);
    }
    // The quotient first: a value of 0 then gives -100 exactly, where
    // `100 x limit / limit` can come out a binary place beyond it.
    let margin = 100.0 * ((value - limit) / limit);
    if margin.is_finite() {
        Ok(margin)
    } else {
        Err(CurveError::of(
            CurveInput::Compared,
            Defect::NotRepresentable,
        ))
    }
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
        assert_eq!(compare_with_limit(setting, limit), Ok(Standing::Equal));
        assert_eq!(margin_percent(setting, limit), Ok(0.0));
        assert!(!is_above(setting, limit));
        assert!(is_at_least(setting, limit));
    }

    #[test]
    fn one_part_in_ten_to_the_twelve_is_the_boundary() {
        // 10.2: "a difference of less than one part in 10^12 of the limit".
        // 1000 +- 0.5e-9 is half a part, 1000 +- 2e-9 two parts.
        assert_eq!(standing(1000.0 + 0.5e-9, 1000.0), Standing::Equal);
        assert_eq!(standing(1000.0 - 0.5e-9, 1000.0), Standing::Equal);
        assert_eq!(standing(1000.0 + 2e-9, 1000.0), Standing::Above);
        assert_eq!(standing(1000.0 - 2e-9, 1000.0), Standing::Below);
        assert_eq!(
            compare_with_limit(1000.0 + 2e-9, 1000.0),
            Ok(Standing::Above)
        );
        assert!(margin_percent(1000.0 + 2e-9, 1000.0).unwrap() > 0.0);
        assert!(margin_percent(1000.0 - 2e-9, 1000.0).unwrap() < 0.0);
        // The margins of 10.2: pickup 45 000 A against 42 991 A is +4.7 %,
        // the effective pickup 40 500 A is -5.8 %.
        assert!((margin_percent(45_000.0, 42_991.0).unwrap() - 4.673_071_108).abs() < 1e-8);
        assert!((margin_percent(40_500.0, 42_991.0).unwrap() + 5.794_236_003).abs() < 1e-8);
    }

    #[test]
    fn zero_and_numbers_that_are_not_finite() {
        assert_eq!(standing(0.0, 0.0), Standing::Equal);
        assert_eq!(standing(-0.0, 0.0), Standing::Equal);
        assert_eq!(standing(5e-324, 0.0), Standing::Above);
        assert_eq!(standing(-5e-324, 0.0), Standing::Below);
        assert_eq!(standing(f64::NAN, 1.0), Standing::Below);
        assert_eq!(standing(1.0, f64::NAN), Standing::Below);
        assert_eq!(standing(f64::INFINITY, 1.0), Standing::Above);
        assert!(!is_above(f64::NAN, 1.0));
        assert!(!is_at_least(f64::NAN, 1.0));
        // The public functions refuse what is not a number, by name.
        for (value, limit, input) in [
            (f64::NAN, 1.0, CurveInput::Compared),
            (f64::INFINITY, 1.0, CurveInput::Compared),
            (1.0, f64::NAN, CurveInput::Limit),
            (1.0, f64::NEG_INFINITY, CurveInput::Limit),
        ] {
            let error = compare_with_limit(value, limit).unwrap_err();
            assert_eq!(error.issues()[0].input, input);
            let error = margin_percent(value, limit).unwrap_err();
            assert_eq!(error.issues()[0].input, input);
        }
        // A margin needs a limit greater than 0, and is a finite number.
        for limit in [0.0, -1.0] {
            let error = margin_percent(1.0, limit).unwrap_err();
            assert_eq!(error.issues()[0].input, CurveInput::Limit);
        }
        assert!(margin_percent(1e308, 1e-300).is_err());
        // A value of 0 is -100 % exactly, whatever the limit.
        for limit in [5.0, 0.07, 2_788.357_189_761_716_7, 1e-300, 1e300] {
            assert_eq!(margin_percent(0.0, limit), Ok(-100.0));
            assert_eq!(margin_percent(1e-300 * limit, limit), Ok(-100.0));
        }
        assert_eq!(compare_with_limit(-3.0, -3.0), Ok(Standing::Equal));
    }
}
