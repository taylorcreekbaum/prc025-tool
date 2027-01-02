//! The comparison of a value with its limit and the margin: rules, section
//! 10.2 (`docs/architecture.md`), in one place for the whole engine.
//!
//! Values are calculated in double precision (section 9.4), in which a
//! setting that equals its limit can come out one binary place above or
//! below it. Section 10.2: a margin whose magnitude is smaller than
//! `1e-10` %, that is a difference of less than one part in `10^12` of the
//! limit, is 0. The setting then equals its limit, and a strict comparison
//! is not met. No other tolerance is applied and nothing is rounded.
//!
//! One number decides everything here: the difference of the value from
//! its limit in percent of the limit,
//!
//! ```text
//! 100 x ((value - limit) / |limit|),   0 when its magnitude is below 1e-10
//! ```
//!
//! The quotient is formed first, so that a value of 0 gives -100 exactly.
//! The value stands above its limit when this number is greater than 0,
//! below it when it is less than 0, and equals it when it is 0. The margin
//! of an option is this number, with the sign that makes it positive when
//! the option is met.
//!
//! - [`compare`] makes the comparison of a row of the table of section 10.2
//!   and gives the margin and whether the row is met. The calculation
//!   layers call it for every row: the reach of a distance element and the
//!   control voltage of a 51V-C must be below their limit
//!   ([`Requirement::Below`]); a pickup, an effective pickup and the
//!   operating bound of Option 5b must be above theirs
//!   ([`Requirement::Above`]); the checks of section 15 are not strict
//!   ([`Requirement::AtLeast`]).
//! - [`standing`], [`is_above`], [`is_below`] and [`is_at_least`] apply the
//!   same rule where a kernel reads a characteristic at a boundary: a
//!   current at the pickup, a multiple at the last point of a custom curve,
//!   a voltage at a step of a restraint characteristic, a time at a test
//!   time.
//!
//! Nothing here turns a number that is not a number into a pass:
//! [`compare`] refuses it by a typed error, and the three questions
//! [`is_above`], [`is_below`] and [`is_at_least`] are false with a NaN.

/// Magnitude, in percent of the limit, below which a difference is no
/// difference (section 10.2: `1e-10` %, one part in `10^12` of the limit).
pub const EQUAL_BELOW_PERCENT: f64 = 1.0e-10;

/// How a value stands to the limit it is compared with (section 10.2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Standing {
    /// Below the limit by one part in `10^12` of the limit or more.
    Below,
    /// Equal to the limit: the two differ by less than one part in `10^12`
    /// of the limit. A strict comparison ("greater than", "less than") is
    /// then not met; a comparison that is not strict ("at least") holds.
    Equal,
    /// Above the limit by one part in `10^12` of the limit or more.
    Above,
}

/// What a row of the table of section 10.2, or a check of section 15, asks
/// of the value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Requirement {
    /// The value must be less than its limit ("shall be set less than"):
    /// the reach of a distance element along the load ray, the control
    /// voltage of a 51V-C under Options 3 and 6. A value equal to the limit
    /// does not meet it.
    Below,
    /// The value must be greater than its limit: a pickup, the effective
    /// pickup of a 51V-R, the operating bound of Option 5b against the
    /// capability. A value equal to the limit does not meet it.
    Above,
    /// The value must be its limit or more: the checks of Exclusions 6 and
    /// 7 (section 15), which are not strict. A value equal to the limit
    /// meets it.
    AtLeast,
}

/// The outcome of [`compare`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Comparison {
    /// The margin of section 10.2 in percent of the limit, with its sign:
    /// `100 x (limit - value) / limit` for [`Requirement::Below`],
    /// `100 x (value - limit) / limit` for [`Requirement::Above`] and
    /// [`Requirement::AtLeast`]. Exactly 0 when the value equals its limit
    /// by the rule of that section. A finite number.
    pub margin_percent: f64,
    /// Whether the requirement is met: the margin is greater than 0, or,
    /// for [`Requirement::AtLeast`], not less than 0.
    pub met: bool,
}

/// Why [`compare`] cannot give a margin.
#[derive(Debug, Clone, Copy, PartialEq, thiserror::Error)]
pub enum CompareError {
    /// The value compared is NaN or infinite.
    #[error("the value compared with its limit is not a finite number")]
    ValueNotFinite,
    /// The limit is NaN or infinite.
    #[error("the limit is not a finite number")]
    LimitNotFinite,
    /// The limit is finite but not greater than zero: a margin in percent
    /// of the limit has no meaning.
    #[error("the limit must be greater than zero, it is {limit}")]
    LimitNotPositive {
        /// The limit received.
        limit: f64,
    },
    /// Value and limit are finite and the margin is not (overflow).
    #[error("the margin cannot be represented as a finite number")]
    MarginNotRepresentable,
}

/// The difference of `value` from `limit` in percent of the magnitude of
/// the limit, and exactly 0 where the two are equal by section 10.2. NaN
/// when one of them is NaN; infinite, with the sign of the difference,
/// where the difference or the quotient is.
fn excess_percent(value: f64, limit: f64) -> f64 {
    if value == limit {
        // Also 0 against 0 and an infinite number against itself, where
        // the quotient would not be a number.
        return 0.0;
    }
    let difference = value - limit;
    if difference.is_infinite() {
        // One of the two is infinite or the difference overflows: the sign
        // says how the value stands, and no quotient of two infinite
        // numbers is formed.
        return difference;
    }
    let excess = 100.0 * (difference / limit.abs());
    if excess.abs() < EQUAL_BELOW_PERCENT {
        0.0
    } else {
        excess
    }
}

/// How `value` stands to `limit` by the rule of section 10.2, for the
/// places where a characteristic is read at a boundary and all three cases
/// are told apart. A limit of 0 is equalled by 0 alone. An infinite value
/// stands where its sign puts it.
///
/// With a NaN the result is [`Standing::Below`]. A check is not built on
/// this function but on [`is_above`], [`is_below`] and [`is_at_least`],
/// which are all false with a NaN.
pub fn standing(value: f64, limit: f64) -> Standing {
    let excess = excess_percent(value, limit);
    if excess > 0.0 {
        Standing::Above
    } else if excess == 0.0 {
        Standing::Equal
    } else {
        Standing::Below
    }
}

/// True when `value` is greater than `limit` by the rule of section 10.2:
/// the strict "greater than". False at equality and with a NaN.
pub fn is_above(value: f64, limit: f64) -> bool {
    excess_percent(value, limit) > 0.0
}

/// True when `value` is less than `limit` by the rule of section 10.2: the
/// strict "less than". False at equality and with a NaN.
pub fn is_below(value: f64, limit: f64) -> bool {
    excess_percent(value, limit) < 0.0
}

/// True when `value` is `limit` or more by the rule of section 10.2: the
/// "at least" of the checks of section 15, which are not strict. True at
/// equality, false with a NaN.
pub fn is_at_least(value: f64, limit: f64) -> bool {
    excess_percent(value, limit) >= 0.0
}

/// The comparison of section 10.2 of `value` with its `limit`, both in the
/// same unit, and its margin.
///
/// ```text
/// Below:    margin = 100 x (limit - value) / limit    met when margin > 0
/// Above:    margin = 100 x (value - limit) / limit    met when margin > 0
/// AtLeast:  margin = 100 x (value - limit) / limit    met when margin >= 0
/// ```
///
/// A margin whose magnitude is smaller than `1e-10` % is 0: the value
/// equals its limit, and neither [`Requirement::Below`] nor
/// [`Requirement::Above`] is met. The margin is positive exactly when a
/// strict requirement is met, as section 10.2 has it.
///
/// Errors: `value` or `limit` not a finite number; `limit` not greater
/// than 0; a margin that is not a finite number. Nothing is assumed for
/// such an input and nothing passes with it.
pub fn compare(
    requirement: Requirement,
    value: f64,
    limit: f64,
) -> Result<Comparison, CompareError> {
    if !value.is_finite() {
        return Err(CompareError::ValueNotFinite);
    }
    if !limit.is_finite() {
        return Err(CompareError::LimitNotFinite);
    }
    if limit <= 0.0 {
        return Err(CompareError::LimitNotPositive { limit });
    }
    let excess = excess_percent(value, limit);
    if !excess.is_finite() {
        return Err(CompareError::MarginNotRepresentable);
    }
    Ok(match requirement {
        // Adding zero keeps a margin of 0 without a sign.
        Requirement::Below => Comparison {
            margin_percent: -excess + 0.0,
            met: excess < 0.0,
        },
        Requirement::Above => Comparison {
            margin_percent: excess,
            met: excess > 0.0,
        },
        Requirement::AtLeast => Comparison {
            margin_percent: excess,
            met: excess >= 0.0,
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [Requirement; 3] = [Requirement::Below, Requirement::Above, Requirement::AtLeast];

    fn margin(requirement: Requirement, value: f64, limit: f64) -> f64 {
        compare(requirement, value, limit).unwrap().margin_percent
    }

    fn met(requirement: Requirement, value: f64, limit: f64) -> bool {
        compare(requirement, value, limit).unwrap().met
    }

    #[test]
    fn an_excess_of_exactly_the_band_is_not_equal() {
        // Section 10.2: a margin whose magnitude is smaller than 1e-10 %
        // is 0. A margin of exactly 1e-10 % is not smaller: the two
        // values differ. Three pairs for which the excess, formed as this
        // module forms it, is the double 1e-10 bit for bit, found by
        // search (script excess_equal_band.py of the stage that added
        // this test): value - limit is exact for each.
        for (value, limit) in [
            (1.000_088_900_583_341_f64, 1.000_088_900_582_341_f64),
            (1.000_310_945_188_266_4, 1.000_310_945_187_266),
            (1.000_532_989_793_191_6, 1.000_532_989_792_191),
        ] {
            assert_eq!(100.0 * ((value - limit) / limit), 1.0e-10);
            assert_eq!(excess_percent(value, limit), EQUAL_BELOW_PERCENT);
            assert_eq!(standing(value, limit), Standing::Above);
            assert!(is_above(value, limit) && !is_below(value, limit));
            // A reach that must be below its limit: not met, by -1e-10 %.
            let outcome = compare(Requirement::Below, value, limit).unwrap();
            assert_eq!(outcome.margin_percent, -1.0e-10);
            assert!(!outcome.met);
            // A pickup that must be above its limit: met, by +1e-10 %.
            let outcome = compare(Requirement::Above, value, limit).unwrap();
            assert_eq!(outcome.margin_percent, 1.0e-10);
            assert!(outcome.met);
            // One unit in the last place less in the value: the excess is
            // 9.9978e-11 %, below the band, and the two are equal.
            let nearer = f64::from_bits(value.to_bits() - 1);
            assert_eq!(standing(nearer, limit), Standing::Equal);
            assert!(!met(Requirement::Above, nearer, limit));
            assert_eq!(
                compare(Requirement::Above, nearer, limit)
                    .unwrap()
                    .margin_percent,
                0.0
            );
        }
    }

    #[test]
    fn a_setting_equal_to_its_limit() {
        // Section 10.2, the example of fixture
        // `m12-setting-equal-to-its-limit`: 86.25 V x 120 = 10.35 kV against
        // 0.75 x 13.8 kV, which is 10.350000000000001 in double precision.
        // The control voltage of a 51V-C must be below its limit.
        let setting = 86.25 * 120.0 / 1000.0;
        let limit = 0.75 * 13.8;
        assert_ne!(setting, limit);
        assert!(setting < limit);
        assert_eq!(standing(setting, limit), Standing::Equal);
        let outcome = compare(Requirement::Below, setting, limit).unwrap();
        assert_eq!(outcome.margin_percent.to_bits(), 0.0_f64.to_bits());
        assert!(!outcome.met);
        // Equal in the other direction too, and a check that is not strict
        // holds.
        assert!(!met(Requirement::Above, setting, limit));
        assert!(met(Requirement::AtLeast, setting, limit));
        assert!(!is_above(setting, limit));
        assert!(!is_below(setting, limit));
        assert!(is_at_least(setting, limit));
        // One step of the setting below the limit meets it: 86.24 V.
        assert!(met(Requirement::Below, 86.24 * 120.0 / 1000.0, limit));
    }

    #[test]
    fn one_part_in_ten_to_the_twelve_is_the_boundary() {
        // 10.2: "a difference of less than one part in 10^12 of the limit".
        // 1000 +- 0.5e-9 is half a part, 1000 +- 2e-9 two parts.
        assert_eq!(standing(1000.0 + 0.5e-9, 1000.0), Standing::Equal);
        assert_eq!(standing(1000.0 - 0.5e-9, 1000.0), Standing::Equal);
        assert_eq!(standing(1000.0 + 2e-9, 1000.0), Standing::Above);
        assert_eq!(standing(1000.0 - 2e-9, 1000.0), Standing::Below);
        assert_eq!(standing(1.0 - 0.9e-12, 1.0), Standing::Equal);
        assert_eq!(standing(1.0 + 0.9e-12, 1.0), Standing::Equal);
        assert_eq!(standing(1.0 - 1.1e-12, 1.0), Standing::Below);
        assert_eq!(standing(1.0 + 1.1e-12, 1.0), Standing::Above);
        for requirement in ALL {
            assert_eq!(margin(requirement, 1.0 - 0.9e-12, 1.0), 0.0);
            assert_eq!(margin(requirement, 1.0 + 0.9e-12, 1.0), 0.0);
        }
        // Outside the band the margin is the difference in percent, with
        // the sign of the requirement, and no margin other than 0 is
        // smaller than 1e-10 %.
        let below = margin(Requirement::Below, 1.0 - 1.1e-12, 1.0);
        assert!(below > 1.0e-10 && below < 1.2e-10, "{below:e}");
        let below = margin(Requirement::Below, 1.0 + 1.1e-12, 1.0);
        assert!(below < -1.0e-10 && below > -1.2e-10, "{below:e}");
        assert!(met(Requirement::Below, 1.0 - 1.1e-12, 1.0));
        assert!(!met(Requirement::Below, 1.0 + 1.1e-12, 1.0));
        assert!(met(Requirement::Above, 1000.0 + 2e-9, 1000.0));
        assert!(!met(Requirement::Above, 1000.0 - 2e-9, 1000.0));
        // The band is measured on the limit, whatever its size.
        for limit in [1.0e-150, 6.9865, 42_991.0, 1.0e150] {
            assert_eq!(standing(limit * (1.0 + 4.0e-13), limit), Standing::Equal);
            assert_eq!(standing(limit * (1.0 - 4.0e-13), limit), Standing::Equal);
            assert_eq!(standing(limit * (1.0 + 4.0e-12), limit), Standing::Above);
            assert_eq!(standing(limit * (1.0 - 4.0e-12), limit), Standing::Below);
        }
    }

    #[test]
    fn the_margins_of_the_table() {
        // 10.2: pickup 45 000 A against 42 991 A is +4.7 %, the effective
        // pickup 40 500 A is -5.8 %.
        let above = margin(Requirement::Above, 45_000.0, 42_991.0);
        assert!((above - 4.673_071_108).abs() < 1e-8, "{above}");
        let effective = margin(Requirement::Above, 40_500.0, 42_991.0);
        assert!((effective + 5.794_236_003).abs() < 1e-8, "{effective}");
        assert!(met(Requirement::Above, 45_000.0, 42_991.0));
        assert!(!met(Requirement::Above, 40_500.0, 42_991.0));
        // A reach of 5 ohm against a limit of 8 ohm: 37.5 %.
        assert_eq!(margin(Requirement::Below, 5.0, 8.0), 37.5);
        assert!(met(Requirement::Below, 5.0, 8.0));
        assert_eq!(margin(Requirement::Below, 10.0, 8.0), -25.0);
        assert!(!met(Requirement::Below, 10.0, 8.0));
        // The two strict directions are the same number with the other
        // sign.
        for (value, limit) in [
            (5.0, 8.0),
            (6.986_355, 6.986_544_585_6),
            (45_000.0, 42_991.0),
        ] {
            assert_eq!(
                margin(Requirement::Below, value, limit),
                -margin(Requirement::Above, value, limit)
            );
            assert_eq!(
                margin(Requirement::Above, value, limit),
                margin(Requirement::AtLeast, value, limit)
            );
        }
        // A value of 0 is 100 % below and -100 % above, exactly, whatever
        // the limit.
        for limit in [5.0, 0.07, 2_788.357_189_761_716_7, 1e-300, 1e300] {
            assert_eq!(margin(Requirement::Below, 0.0, limit), 100.0);
            assert_eq!(margin(Requirement::Above, 0.0, limit), -100.0);
            assert_eq!(margin(Requirement::Above, 1e-300 * limit, limit), -100.0);
        }
        // The margin is positive exactly when a strict requirement is met,
        // and a margin of 0 carries no sign.
        for (value, limit) in [(1.0, 2.0), (2.0, 1.0), (1.0, 1.0), (10.35, 0.75 * 13.8)] {
            for requirement in [Requirement::Below, Requirement::Above] {
                let outcome = compare(requirement, value, limit).unwrap();
                assert_eq!(outcome.met, outcome.margin_percent > 0.0);
                if outcome.margin_percent == 0.0 {
                    assert!(outcome.margin_percent.is_sign_positive());
                }
            }
            let outcome = compare(Requirement::AtLeast, value, limit).unwrap();
            assert_eq!(outcome.met, outcome.margin_percent >= 0.0);
        }
    }

    #[test]
    fn zero_and_numbers_that_are_not_finite() {
        assert_eq!(standing(0.0, 0.0), Standing::Equal);
        assert_eq!(standing(-0.0, 0.0), Standing::Equal);
        assert_eq!(standing(5e-324, 0.0), Standing::Above);
        assert_eq!(standing(-5e-324, 0.0), Standing::Below);
        assert_eq!(standing(-3.0, -3.0), Standing::Equal);
        assert_eq!(standing(-2.0, -3.0), Standing::Above);
        assert_eq!(standing(-4.0, -3.0), Standing::Below);
        assert_eq!(standing(f64::INFINITY, 1.0), Standing::Above);
        assert_eq!(standing(f64::NEG_INFINITY, 1.0), Standing::Below);
        assert_eq!(standing(1.0, f64::INFINITY), Standing::Below);
        assert_eq!(standing(1.0, f64::NEG_INFINITY), Standing::Above);
        assert_eq!(standing(f64::INFINITY, f64::INFINITY), Standing::Equal);
        assert_eq!(standing(f64::MAX, f64::MIN), Standing::Above);
        assert_eq!(standing(f64::NAN, 1.0), Standing::Below);
        assert_eq!(standing(1.0, f64::NAN), Standing::Below);
        // No question is answered with yes for a NaN.
        for (value, limit) in [(f64::NAN, 1.0), (1.0, f64::NAN), (f64::NAN, f64::NAN)] {
            assert!(!is_above(value, limit));
            assert!(!is_below(value, limit));
            assert!(!is_at_least(value, limit));
        }
        assert!(is_above(f64::INFINITY, 1.0));
        assert!(is_at_least(f64::INFINITY, 1.0));
        assert!(is_below(f64::NEG_INFINITY, 1.0));
        // The comparison of a row refuses what is not a number, by name,
        // in every direction.
        for requirement in ALL {
            for value in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
                assert_eq!(
                    compare(requirement, value, 1.0),
                    Err(CompareError::ValueNotFinite)
                );
                assert_eq!(
                    compare(requirement, 1.0, value),
                    Err(CompareError::LimitNotFinite)
                );
            }
            // A margin needs a limit greater than 0.
            for limit in [0.0, -0.0, -1.0] {
                assert_eq!(
                    compare(requirement, 1.0, limit),
                    Err(CompareError::LimitNotPositive { limit })
                );
            }
            // And is a finite number.
            assert_eq!(
                compare(requirement, 1e308, 1e-300),
                Err(CompareError::MarginNotRepresentable)
            );
        }
    }

    /// Whatever the numbers, the outcome is consistent: a margin is finite,
    /// it is positive exactly when a strict requirement is met, the three
    /// questions agree with the standing, and no two of "below", "equal"
    /// and "above" hold together.
    #[test]
    fn total_and_consistent_on_hostile_numbers() {
        const HOSTILE: [f64; 17] = [
            f64::NAN,
            f64::INFINITY,
            f64::NEG_INFINITY,
            f64::MAX,
            f64::MIN,
            f64::MIN_POSITIVE,
            5e-324,
            -5e-324,
            0.0,
            -0.0,
            1.0,
            -1.0,
            1.000_000_000_000_5,
            0.999_999_999_999_5,
            1e150,
            1e-150,
            42_991.0,
        ];
        for value in HOSTILE {
            for limit in HOSTILE {
                let stands = standing(value, limit);
                let nan = value.is_nan() || limit.is_nan();
                assert_eq!(is_above(value, limit), !nan && stands == Standing::Above);
                assert_eq!(is_below(value, limit), !nan && stands == Standing::Below);
                assert_eq!(is_at_least(value, limit), !nan && stands != Standing::Below);
                for requirement in ALL {
                    let Ok(outcome) = compare(requirement, value, limit) else {
                        continue;
                    };
                    assert!(outcome.margin_percent.is_finite());
                    let expected = match requirement {
                        Requirement::Below => stands == Standing::Below,
                        Requirement::Above => stands == Standing::Above,
                        Requirement::AtLeast => stands != Standing::Below,
                    };
                    assert_eq!(outcome.met, expected, "{requirement:?} {value} {limit}");
                    if requirement != Requirement::AtLeast {
                        assert_eq!(outcome.met, outcome.margin_percent > 0.0);
                    }
                    assert_eq!(outcome.margin_percent == 0.0, stands == Standing::Equal);
                }
            }
        }
    }

    /// The comparison never decreases with the value: a larger value never
    /// stands lower. The search of `Limit.inSettingUnit` (section 10.2)
    /// rests on this.
    #[test]
    fn the_standing_never_falls_as_the_value_rises() {
        let rank = |stands: Standing| match stands {
            Standing::Below => 0,
            Standing::Equal => 1,
            Standing::Above => 2,
        };
        for limit in [6.986_544_585_6_f64, 0.75 * 13.8, 42_991.0, 1.0e-3] {
            // Doubles next to the limit and next to both ends of the band.
            for centre in [limit, limit * (1.0 - 1.0e-12), limit * (1.0 + 1.0e-12)] {
                let mut previous = 0;
                let first = centre.to_bits() - 2_000;
                for bits in first..first + 4_000 {
                    let now = rank(standing(f64::from_bits(bits), limit));
                    assert!(now >= previous, "{limit} {bits:x}");
                    previous = now;
                }
            }
        }
    }
}
