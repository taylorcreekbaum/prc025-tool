//! The checks on the curve of an element that claims Exclusion 6 or
//! Exclusion 7: architecture 15.

use crate::calc::compare::{is_at_least, is_below};

use super::capability::amperes;
use super::error::{
    check_value, finite_result, positive_result, CurveError, CurveInput, CurveIssue, Defect,
    Issues, ValueRange,
};
use super::time::Operation;
use super::tolerance::{FastestCharacteristic, FastestReading};

/// Exclusion 6, condition (a): the lowest pickup is at least this multiple
/// of the full-load current (architecture 15: `I_low >= 1.15 x I_r`).
const EXCLUSION_6_PICKUP_MULTIPLE: f64 = 1.15;
/// Exclusion 6, condition (b): the multiple of the full-load current at
/// which the time is checked (architecture 15: `t_low(2.18 x I_r)`).
const EXCLUSION_6_CHECK_MULTIPLE: f64 = 2.18;
/// Exclusion 6, condition (b): the element is no faster than this time,
/// seconds.
const EXCLUSION_6_TIME_S: f64 = 7.0;
/// Exclusion 7: the element is no faster than 15 minutes, seconds.
const EXCLUSION_7_TIME_S: f64 = 900.0;

/// A synchronous unit behind the element (architecture 15, Exclusion 6).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct UnitBehind {
    /// `nameplateMva`: nameplate rating, MVA, greater than 0.
    pub nameplate_mva: f64,
    /// `ratedKv`: rated voltage, kV, greater than 0.
    pub rated_kv: f64,
}

/// The check of Exclusion 6 with its numbers (architecture 15), for
/// `ExclusionResult.checkDetail`. Currents in primary amperes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Exclusion6Check {
    /// The curve of the element is of an extremely inverse family
    /// ([`is_extremely_inverse`]), the families the exclusion is open to.
    /// When false the exclusion does not apply to the element
    /// (architecture 15, rule 2, `exclusion-not-applicable-to-element`)
    /// and `holds` is false whatever the two conditions give.
    ///
    /// [`is_extremely_inverse`]: super::is_extremely_inverse
    pub family_holds: bool,
    /// `I_r = sum of 1000 x nameplateMva / (sqrt(3) x ratedKv)`: the
    /// full-load current of the synchronous units behind the element.
    pub rated_current: f64,
    /// `1.15 x I_r`: what the lowest pickup is compared with.
    pub pickup_threshold: f64,
    /// `I_low`: the lowest pickup of the element.
    pub lowest_pickup: f64,
    /// Condition (a): `I_low >= 1.15 x I_r`.
    pub pickup_holds: bool,
    /// `t_low(2.18 x I_r)`: the fastest operating time at 218 % of the
    /// full-load current, with how it was obtained; its `current` is
    /// `2.18 x I_r`.
    pub fastest: FastestReading,
    /// The time the element must be no faster than: 7 s.
    pub time_threshold_s: f64,
    /// Condition (b): `t_low(2.18 x I_r) >= 7 s`. It holds also when the
    /// element does not operate at that current because the current is
    /// below `I_low`; it does not hold when the current equals `I_low`
    /// (architecture 15, rule 5).
    pub time_holds: bool,
    /// The family is extremely inverse and both conditions hold: the
    /// check is `verified`. With that family and a condition that does
    /// not hold it is `failed` and the element is evaluated.
    pub holds: bool,
}

/// The check of Exclusion 6 (architecture 15) of the fastest
/// characteristic `fastest` of the element, with its currents in primary
/// amperes, against the synchronous units behind it: (a) `I_low >= 1.15 x
/// I_r`; (b) `t_low(2.18 x I_r) >= 7 s`. The comparisons are not strict
/// (rule 5 of that section) and are made by the rule of architecture
/// 10.2: a value equal to its threshold holds.
///
/// Whether the exclusion applies to the element (a 51 of the application
/// `syncGenerator` with an extremely inverse curve) is decided before
/// this check: the type of the element and its application are not known
/// here. The family of the curve is known, and it is part of the result:
/// the check holds for no curve of another family, whatever was decided
/// before it. The layer that calls this function raises
/// `exclusion-not-applicable-to-element` when `family_holds` is false
/// (architecture 15, rule 2): the element is then `Incomplete`, not an
/// element with a failed check.
///
/// Errors: no unit (missing); a nameplate rating or a rated voltage that
/// is not finite or not greater than 0, with the position of the unit; a
/// current that is not representable.
pub fn exclusion_6_check(
    fastest: &FastestCharacteristic,
    units: &[UnitBehind],
) -> Result<Exclusion6Check, CurveError> {
    let mut issues = Issues::new();
    if units.is_empty() {
        issues.push(CurveIssue::new(CurveInput::Units, Defect::Missing));
    }
    let mut rated_current = 0.0;
    for (index, unit) in units.iter().enumerate() {
        let mut checked =
            |input: CurveInput, value: f64| match check_value(value, ValueRange::POSITIVE) {
                Ok(value) => value,
                Err(defect) => {
                    issues.push(CurveIssue::at_point(input, index, None, defect));
                    f64::NAN
                }
            };
        let nameplate_mva = checked(CurveInput::NameplateMva, unit.nameplate_mva);
        let rated_kv = checked(CurveInput::RatedKv, unit.rated_kv);
        rated_current += amperes(nameplate_mva, rated_kv);
    }
    if !issues.is_empty() {
        return issues.finish(None, CurveInput::Units);
    }
    let rated_current = positive_result(CurveInput::Units, rated_current)?;
    let pickup_threshold = finite_result(
        CurveInput::Units,
        EXCLUSION_6_PICKUP_MULTIPLE * rated_current,
    )?;
    let check_current = finite_result(
        CurveInput::Units,
        EXCLUSION_6_CHECK_MULTIPLE * rated_current,
    )?;
    let lowest_pickup = fastest.lowest_pickup().current;
    let reading = fastest.time_at(check_current)?;
    let pickup_holds = is_at_least(lowest_pickup, pickup_threshold);
    let time_holds = is_no_faster_than(&reading, EXCLUSION_6_TIME_S);
    let family_holds = fastest.curve().is_extremely_inverse();
    Ok(Exclusion6Check {
        family_holds,
        rated_current,
        pickup_threshold,
        lowest_pickup,
        pickup_holds,
        fastest: reading,
        time_threshold_s: EXCLUSION_6_TIME_S,
        time_holds,
        holds: family_holds && pickup_holds && time_holds,
    })
}

/// The check of Exclusion 7 with its numbers (architecture 15), for
/// `ExclusionResult.checkDetail`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Exclusion7Check {
    /// `t_low(I)`: the fastest operating time at the current of the
    /// check, with how it was obtained.
    pub fastest: FastestReading,
    /// The time the element must be no faster than: 900 s.
    pub time_threshold_s: f64,
    /// `t_low(I) >= 900 s`: the check is `verified`. It holds also when
    /// the element does not operate at that current because the current
    /// is below `I_low`; it does not hold when the current equals `I_low`
    /// (architecture 15, rule 5). Otherwise the check is `failed` and the
    /// element is evaluated.
    pub holds: bool,
    /// `Some` when the current of the check lies above the last point of
    /// a `custom` curve, where the element is taken to operate without
    /// delay, so that the check fails: the condition of
    /// `custom-curve-too-short` (architecture 14.1, rule 2, and 15, rule
    /// 7). The value is the multiple of pickup that was needed.
    pub curve_too_short_multiple: Option<f64>,
}

/// The check of Exclusion 7 (architecture 15) of the fastest
/// characteristic `fastest` of the element: `t_low(I) >= 900 s` at
/// `current` = the largest `I_lim` among the available options of the
/// element, in the unit of the pickup (primary amperes). The comparison
/// is not strict (rule 5 of that section) and is made by the rule of
/// architecture 10.2: a time equal to 900 s holds.
///
/// A `custom` curve is read outside its points by the rules of
/// architecture 14.1 (rule 7 of section 15): the check can fail for that
/// reason and never hold for it.
///
/// Errors: `current` not finite or negative; a multiple that is not
/// representable.
pub fn exclusion_7_check(
    fastest: &FastestCharacteristic,
    current: f64,
) -> Result<Exclusion7Check, CurveError> {
    let reading = fastest.time_at(current)?;
    Ok(Exclusion7Check {
        fastest: reading,
        time_threshold_s: EXCLUSION_7_TIME_S,
        holds: is_no_faster_than(&reading, EXCLUSION_7_TIME_S),
        curve_too_short_multiple: reading.multiple_above_last_point(),
    })
}

/// "No faster than" of architecture 15, rule 5: the current of the check
/// is below the lowest pickup, where the element does not operate, or the
/// fastest time is `time_s` or longer by the rule of 10.2.
///
/// A current equal to the lowest pickup by the rule of 10.2 does not hold
/// the check. The element is taken to be able to pick up at that current,
/// as a pickup equal to its limit does not meet an option, and the curve
/// gives no time for it: the boundary counts on the unfavourable side.
fn is_no_faster_than(reading: &FastestReading, time_s: f64) -> bool {
    match reading.operation {
        Operation::DoesNotOperate => is_below(reading.current, reading.lowest_pickup),
        Operation::Operates {
            time_s: operating_s,
        } => is_at_least(operating_s, time_s),
    }
}

#[cfg(test)]
mod tests {
    use super::super::time::is_extremely_inverse;
    use super::super::time::tests::{custom, definite, dial_curve, i2t, parametric};
    use super::*;
    use crate::model::{
        CurveFamily as F, OvercurrentKind, PickupTolerance, TimeCurve, TimeTolerance,
    };

    fn fastest(
        curve: &TimeCurve,
        pickup: f64,
        pickup_minus_percent: f64,
        time_tolerance: (f64, f64),
    ) -> FastestCharacteristic {
        FastestCharacteristic::new(
            Some(curve),
            None,
            pickup,
            Some(&PickupTolerance::Percent {
                minus_percent: Some(pickup_minus_percent),
                plus_percent: None,
            }),
            Some(&TimeTolerance {
                minus_percent: Some(time_tolerance.0),
                minus_seconds: Some(time_tolerance.1),
            }),
        )
        .expect("usable inputs")
    }

    fn time_s(reading: &FastestReading) -> f64 {
        reading.operation.time_s().expect("operates")
    }

    fn close(actual: f64, expected: f64, tolerance: f64) {
        assert!(
            (actual - expected).abs() <= tolerance,
            "actual {actual}, expected {expected}"
        );
    }

    #[test]
    fn the_families_of_exclusion_6() {
        for family in [
            F::IeeeExtremelyInverse,
            F::IecExtremelyInverse,
            F::SelU4,
            F::GeIacExtremelyInverse,
            F::GeAnsiExtremelyInverse,
        ] {
            assert!(is_extremely_inverse(&dial_curve(family, 1.0)), "{family:?}");
        }
        for family in [
            F::IeeeVeryInverse,
            F::IeeeModeratelyInverse,
            F::IecVeryInverse,
            F::IecLongTimeInverse,
            F::SelU3,
            F::GeIacVeryInverse,
            F::GeAnsiVeryInverse,
            F::I2t,
            F::DefiniteTime,
            F::Custom,
        ] {
            assert!(
                !is_extremely_inverse(&dial_curve(family, 1.0)),
                "{family:?}"
            );
        }
        // Parametric: with p = 2 only.
        assert!(is_extremely_inverse(&parametric(1.0, 28.2, 0.1217, 2.0)));
        assert!(!is_extremely_inverse(&parametric(1.0, 19.61, 0.491, 2.1)));
        assert!(!is_extremely_inverse(&parametric(1.0, 0.14, 0.0, 0.02)));
        let no_exponent = TimeCurve {
            family: F::Parametric,
            ..TimeCurve::default()
        };
        assert!(!is_extremely_inverse(&no_exponent));
    }

    /// calculation-basis 9.6, worked number of Exclusion 6: the 903 MVA,
    /// 22 kV unit; IEEE extremely inverse, pickup 1.25 x I_r, pickup
    /// tolerance -5 %, time tolerance -5 % and -0.05 s.
    /// I_r = 23697.6 A; 1.15 x I_r = 27252.2 A; 2.18 x I_r = 51660.8 A;
    /// pickup 29622.0 A; I_low = 28140.9 A, (a) holds; M = 1.8358;
    /// TD 0.7: t_low = 7.943 s, (b) holds; TD 0.5: 5.659 s, (b) fails.
    #[test]
    fn exclusion_6_worked_number() {
        let unit = [UnitBehind {
            nameplate_mva: 903.0,
            rated_kv: 22.0,
        }];
        let rated = 903_000.0 / (3.0_f64.sqrt() * 22.0);
        let check = |time_dial: f64| {
            exclusion_6_check(
                &fastest(
                    &dial_curve(F::IeeeExtremelyInverse, time_dial),
                    1.25 * rated,
                    5.0,
                    (5.0, 0.05),
                ),
                &unit,
            )
            .unwrap()
        };
        let holds = check(0.7);
        close(holds.rated_current, 23_697.6, 0.05);
        close(holds.pickup_threshold, 27_252.2, 0.05);
        close(holds.fastest.current, 51_660.8, 0.05);
        close(holds.lowest_pickup, 28_140.9, 0.05);
        assert!(holds.family_holds && holds.pickup_holds);
        close(time_s(&holds.fastest), 7.943, 0.0005);
        assert_eq!(holds.time_threshold_s, 7.0);
        assert!(holds.time_holds && holds.holds);
        let fails = check(0.5);
        close(time_s(&fails.fastest), 5.659, 0.0005);
        assert!(fails.pickup_holds && !fails.time_holds && !fails.holds);
        // Condition (a) alone: a pickup of 1.20 x I_r has I_low =
        // 1.14 x I_r, below 1.15 x I_r.
        let low = exclusion_6_check(
            &fastest(
                &dial_curve(F::IeeeExtremelyInverse, 5.0),
                1.20 * rated,
                5.0,
                (5.0, 0.05),
            ),
            &unit,
        )
        .unwrap();
        assert!(!low.pickup_holds && low.time_holds && !low.holds);
        // Two units: I_r is the sum of the two currents.
        let two = [unit[0], unit[0]];
        let both = exclusion_6_check(
            &fastest(
                &dial_curve(F::IeeeExtremelyInverse, 0.7),
                2.5 * rated,
                5.0,
                (5.0, 0.05),
            ),
            &two,
        )
        .unwrap();
        close(both.rated_current, 2.0 * 23_697.6, 0.1);
        assert!(both.holds);
    }

    /// calculation-basis 9.6, worked number of Exclusion 7: IEC long-time
    /// inverse, pickup 40000 A, pickup tolerance -5 %, time tolerance
    /// -5 % and -0.05 s, I_lim = 42991.15 A. I_low = 38000 A,
    /// M = 1.13135; TD 1.2: t_low = 1041.5 s, holds; TD 1.0: 867.9 s,
    /// fails.
    #[test]
    fn exclusion_7_worked_number() {
        let check = |time_dial: f64| {
            exclusion_7_check(
                &fastest(
                    &dial_curve(F::IecLongTimeInverse, time_dial),
                    40_000.0,
                    5.0,
                    (5.0, 0.05),
                ),
                42_991.15,
            )
            .unwrap()
        };
        let holds = check(1.2);
        assert_eq!(holds.fastest.lowest_pickup, 38_000.0);
        close(time_s(&holds.fastest), 1041.5, 0.05);
        assert_eq!(holds.time_threshold_s, 900.0);
        assert!(holds.holds);
        assert_eq!(holds.curve_too_short_multiple, None);
        let fails = check(1.0);
        close(time_s(&fails.fastest), 867.9, 0.05);
        assert!(!fails.holds);
    }

    /// Fixture `v18-exclusion-7-at-a-generator`: definite time 1200 s,
    /// pickup 30000 A, time tolerance -5 %: 1140 s at the largest limit,
    /// 42991 A, which is 900 s or more. Fixture
    /// `v01-custom-curve-exclusion-7`: points (2, 100 s), (10, 1 s),
    /// pickup 2400 A at -5 % (I_low 2280 A), limit 3765.3 A = 1.65 times
    /// the lowest pickup, below the first point: the time of the first
    /// point, 100 s, is used and the check fails.
    #[test]
    fn exclusion_7_fixture_values() {
        let delayed = exclusion_7_check(
            &fastest(&definite(1200.0), 30_000.0, 5.0, (5.0, 0.0)),
            42_991.0,
        )
        .unwrap();
        close(time_s(&delayed.fastest), 1140.0, 1e-9);
        assert!(delayed.holds);
        let held = exclusion_7_check(
            &fastest(
                &custom(&[(2.0, 100.0), (10.0, 1.0)]),
                2400.0,
                5.0,
                (0.0, 0.0),
            ),
            3765.3,
        )
        .unwrap();
        assert_eq!(held.fastest.lowest_pickup, 2280.0);
        assert_eq!(time_s(&held.fastest), 100.0);
        assert!(!held.holds);
        assert_eq!(held.curve_too_short_multiple, None);
    }

    /// Architecture 15, rule 7: above the last point the element is taken
    /// to operate without delay; the check fails and names the multiple
    /// that was needed. Points (1.05, 2000 s), (1.5, 1200 s), pickup
    /// 1000 A at 0 %: at 1400 A the time is between the points, above
    /// 1200 s; at 1600 A the current is 1.6 times pickup, above the last
    /// point.
    #[test]
    fn exclusion_7_above_the_last_point_fails_and_names_the_multiple() {
        let element = fastest(
            &custom(&[(1.05, 2000.0), (1.5, 1200.0)]),
            1000.0,
            0.0,
            (0.0, 0.0),
        );
        let inside = exclusion_7_check(&element, 1400.0).unwrap();
        assert!(inside.holds);
        assert_eq!(inside.curve_too_short_multiple, None);
        let above = exclusion_7_check(&element, 1600.0).unwrap();
        assert_eq!(time_s(&above.fastest), 0.0);
        assert!(!above.holds);
        assert_eq!(above.curve_too_short_multiple, Some(1.6));
    }

    /// CURVES-02. A current that equals the last point of the curve is at
    /// the point. Pickup 1.2 A at -5 % is 1.14 A; the last point is 2.5
    /// times that, 2.85 A, and 2.85 / 1.14 is 2.5000000000000004 in double
    /// precision: read as above the point, the check would fail on 0 s
    /// where the curve says 1000 s.
    #[test]
    fn exclusion_7_at_the_last_point_reads_the_point() {
        let element = fastest(
            &custom(&[(1.2, 4000.0), (2.5, 1000.0)]),
            1.2,
            5.0,
            (0.0, 0.0),
        );
        let at = exclusion_7_check(&element, 2.85).unwrap();
        assert_eq!(time_s(&at.fastest), 1000.0);
        assert!(at.holds);
        assert_eq!(at.curve_too_short_multiple, None);
        // 2.86 A is above it.
        let above = exclusion_7_check(&element, 2.86).unwrap();
        assert!(!above.holds);
        assert!(above.curve_too_short_multiple.is_some());
    }

    /// CURVES-02, the not-strict side. The exact results of the formulas
    /// of 14.2 on the numbers as typed are the thresholds themselves:
    /// 1028.6 s x 0.875 - 0.025 s = 900 s (899.9999999999999 in binary)
    /// and 10.0 s x 0.704 - 0.04 s = 7 s (6.999999999999999). "At least"
    /// holds at equality (architecture 15, rule 5).
    #[test]
    fn a_time_equal_to_the_threshold_holds() {
        let fifteen_minutes = exclusion_7_check(
            &fastest(&definite(1028.6), 1000.0, 5.0, (12.5, 0.025)),
            1500.0,
        )
        .unwrap();
        assert!(time_s(&fifteen_minutes.fastest) < 900.0);
        assert!(fifteen_minutes.holds);
        // A time shorter by a real amount does not hold.
        let shorter = exclusion_7_check(
            &fastest(&definite(1028.5), 1000.0, 5.0, (12.5, 0.025)),
            1500.0,
        )
        .unwrap();
        assert!(!shorter.holds);
        // Exclusion 6 (b) at 7 s, with the numbers as typed: a definite
        // time stands in for the curve. Condition (b) holds at equality.
        // The check does not hold: a definite time is not an extremely
        // inverse curve (CURVES-C10).
        let unit = [UnitBehind {
            nameplate_mva: 100.0,
            rated_kv: 13.8,
        }];
        let seven =
            exclusion_6_check(&fastest(&definite(10.0), 6000.0, 5.0, (29.6, 0.04)), &unit).unwrap();
        assert!(time_s(&seven.fastest) < 7.0);
        assert!(seven.pickup_holds && seven.time_holds);
        assert!(!seven.family_holds && !seven.holds);
        // With an extremely inverse curve the check holds at equality.
        // IEEE extremely inverse, time dial 0.5, I_low = 5700 A: at
        // 2.18 x I_r = 9120.46 A, M = 1.60008 and t = 9.0978 s. The fixed
        // term of the tolerance is chosen so that the fastest time is 7 s
        // less three parts in 10^14, which is 7 s by the rule of 10.2.
        let curve = dial_curve(F::IeeeExtremelyInverse, 0.5);
        let check = |minus_seconds: f64| {
            exclusion_6_check(&fastest(&curve, 6000.0, 5.0, (0.0, minus_seconds)), &unit).unwrap()
        };
        let nominal = time_s(&check(0.0).fastest);
        close(nominal, 9.097_813, 1e-6);
        let equal = check((nominal - 7.0) * (1.0 + 1e-13));
        assert!(time_s(&equal.fastest) < 7.0);
        assert!(equal.family_holds && equal.pickup_holds && equal.time_holds && equal.holds);
        // Shorter by a real amount: condition (b) fails.
        let shorter = check((nominal - 7.0) * (1.0 + 1e-9));
        assert!(shorter.family_holds && shorter.pickup_holds);
        assert!(!shorter.time_holds && !shorter.holds);
    }

    /// CURVES-C10. The check holds for no curve outside the extremely
    /// inverse families, also where both conditions hold. Whether the
    /// exclusion applies is decided before the check (architecture 15,
    /// rule 2); a caller that does not decide it gets no exclusion from
    /// the check. 100 MVA at 13.8 kV: I_r = 4183.7 A. Every element has
    /// I_low = 5700 A, above 1.15 x I_r = 4811.3 A, and is slower than
    /// 7 s at 2.18 x I_r = 9120.5 A (M = 1.6).
    #[test]
    fn exclusion_6_holds_for_no_other_family() {
        let unit = [UnitBehind {
            nameplate_mva: 100.0,
            rated_kv: 13.8,
        }];
        let check = |curve: &TimeCurve| {
            exclusion_6_check(&fastest(curve, 6000.0, 5.0, (0.0, 0.0)), &unit).unwrap()
        };
        for curve in [
            definite(10.0),
            dial_curve(F::IeeeModeratelyInverse, 5.0),
            dial_curve(F::IeeeVeryInverse, 1.0),
            dial_curve(F::IecStandardInverse, 1.0),
            dial_curve(F::IecVeryInverse, 1.0),
            dial_curve(F::IecLongTimeInverse, 1.0),
            dial_curve(F::SelU3, 5.0),
            dial_curve(F::GeIacVeryInverse, 10.0),
            dial_curve(F::GeAnsiVeryInverse, 10.0),
            i2t(10.0, 2.0),
            custom(&[(1.2, 100.0), (3.0, 20.0)]),
            parametric(1.0, 19.61, 0.491, 2.1),
            parametric(1.0, 28.2, 0.1217, 1.999_999),
        ] {
            let check = check(&curve);
            assert!(check.pickup_holds && check.time_holds, "{curve:?}");
            assert!(!check.family_holds && !check.holds, "{curve:?}");
        }
        // The same element with a curve of each extremely inverse family:
        // the check holds.
        for curve in [
            dial_curve(F::IeeeExtremelyInverse, 1.0),
            dial_curve(F::IecExtremelyInverse, 1.0),
            dial_curve(F::SelU4, 5.0),
            dial_curve(F::GeIacExtremelyInverse, 10.0),
            dial_curve(F::GeAnsiExtremelyInverse, 10.0),
            parametric(1.0, 28.2, 0.1217, 2.0),
        ] {
            let check = check(&curve);
            assert!(check.pickup_holds && check.time_holds, "{curve:?}");
            assert!(check.family_holds && check.holds, "{curve:?}");
        }
        // An instantaneous element without a curve has no family.
        let instantaneous = FastestCharacteristic::new(
            None,
            Some(OvercurrentKind::Instantaneous50),
            6000.0,
            Some(&PickupTolerance::Percent {
                minus_percent: Some(5.0),
                plus_percent: None,
            }),
            None,
        )
        .unwrap();
        let check = exclusion_6_check(&instantaneous, &unit).unwrap();
        assert!(check.pickup_holds && !check.family_holds && !check.time_holds && !check.holds);
    }

    /// CURVES-02, condition (a): 1.15 x I_r against I_low of typed values.
    /// I_r of 100 MVA at 13.8 kV is 4183.697602 A; the pickup is chosen
    /// so that I_low is 1.15 x I_r to the last place or one place off.
    #[test]
    fn a_lowest_pickup_equal_to_its_threshold_holds() {
        let unit = [UnitBehind {
            nameplate_mva: 100.0,
            rated_kv: 13.8,
        }];
        let rated = 100_000.0 / (3.0_f64.sqrt() * 13.8);
        let threshold = 1.15 * rated;
        for pickup in [
            threshold / 0.95,
            f64::from_bits((threshold / 0.95).to_bits() - 1),
            f64::from_bits((threshold / 0.95).to_bits() + 1),
        ] {
            let check = exclusion_6_check(
                &fastest(
                    &dial_curve(F::IeeeExtremelyInverse, 5.0),
                    pickup,
                    5.0,
                    (0.0, 0.0),
                ),
                &unit,
            )
            .unwrap();
            assert!(check.pickup_holds, "pickup {pickup}");
        }
        // One part in 10^9 below it does not hold.
        let check = exclusion_6_check(
            &fastest(
                &dial_curve(F::IeeeExtremelyInverse, 5.0),
                threshold / 0.95 * (1.0 - 1e-9),
                5.0,
                (0.0, 0.0),
            ),
            &unit,
        )
        .unwrap();
        assert!(!check.pickup_holds && !check.holds);
    }

    /// A current below the lowest pickup: the element does not operate,
    /// which is "no faster than" any time.
    #[test]
    fn an_element_that_does_not_operate_is_no_faster() {
        let element = fastest(&dial_curve(F::IecVeryInverse, 0.1), 5000.0, 5.0, (5.0, 0.0));
        for current in [0.0, 3000.0, 4749.0] {
            let check = exclusion_7_check(&element, current).unwrap();
            assert_eq!(check.fastest.operation, Operation::DoesNotOperate);
            assert!(check.holds);
        }
        assert!(!exclusion_7_check(&element, 6000.0).unwrap().holds);
    }

    /// Architecture 15, rule 5: a current of a check equal to the lowest
    /// pickup does not hold the check. The boundary counts on the
    /// unfavourable side, as a pickup equal to its limit does not meet an
    /// option (architecture 10.2). A definite time of 10 s on a pickup of
    /// 5000 A at -5 %: I_low = 4750 A. With the largest limit of the
    /// options at 4750 A the element could pick up at the limit and trip
    /// in 10 s: Exclusion 7 fails. One ampere below, it holds.
    #[test]
    fn a_current_equal_to_the_lowest_pickup_does_not_hold_a_check() {
        let element = fastest(&definite(10.0), 5000.0, 5.0, (0.0, 0.0));
        assert_eq!(element.lowest_pickup().current, 4750.0);
        let at = exclusion_7_check(&element, 4750.0).unwrap();
        assert_eq!(at.fastest.operation, Operation::DoesNotOperate);
        assert!(!at.holds);
        // Equal by the rule of 10.2: one part in 10^13 above or below.
        for current in [4750.0 * (1.0 + 1e-13), 4750.0 * (1.0 - 1e-13)] {
            assert!(!exclusion_7_check(&element, current).unwrap().holds);
        }
        assert!(exclusion_7_check(&element, 4749.0).unwrap().holds);
        assert!(!exclusion_7_check(&element, 4751.0).unwrap().holds);
        // The same for the time check of Exclusion 6: one unit of
        // 100 MVA at 13.8 kV, I_r = 4183.698 A, checked at 2.18 x I_r =
        // 9120.46 A. An extremely inverse curve whose lowest pickup is
        // that current holds (a), and (b) does not hold at the pickup.
        let unit = [UnitBehind {
            nameplate_mva: 100.0,
            rated_kv: 13.8,
        }];
        let check_current = 2.18 * (1000.0 * 100.0 / (3.0_f64.sqrt() * 13.8));
        let element = fastest(
            &dial_curve(F::IeeeExtremelyInverse, 5.0),
            check_current,
            0.0,
            (0.0, 0.0),
        );
        let check = exclusion_6_check(&element, &unit).unwrap();
        assert!(check.family_holds && check.pickup_holds);
        assert_eq!(check.fastest.operation, Operation::DoesNotOperate);
        assert!(!check.time_holds && !check.holds);
    }

    #[test]
    fn unusable_arguments_are_typed_errors() {
        let element = FastestCharacteristic::new(
            None,
            Some(OvercurrentKind::Instantaneous50),
            1000.0,
            Some(&PickupTolerance::Percent {
                minus_percent: Some(0.0),
                plus_percent: None,
            }),
            None,
        )
        .unwrap();
        // No unit.
        let error = exclusion_6_check(&element, &[]).unwrap_err();
        assert!(error.is_missing_only());
        assert_eq!(error.issues()[0].input, CurveInput::Units);
        // Unusable values name the unit.
        let units = [
            UnitBehind {
                nameplate_mva: 100.0,
                rated_kv: 13.8,
            },
            UnitBehind {
                nameplate_mva: f64::NAN,
                rated_kv: 0.0,
            },
        ];
        let error = exclusion_6_check(&element, &units).unwrap_err();
        let found: Vec<_> = error
            .issues()
            .iter()
            .map(|issue| (issue.input, issue.index))
            .collect();
        assert_eq!(
            found,
            vec![
                (CurveInput::NameplateMva, Some(1)),
                (CurveInput::RatedKv, Some(1)),
            ]
        );
        assert_eq!(
            error.issues()[1].to_string(),
            "rated voltage of the unit (entry 2) = 0 is not usable: it must be greater than 0"
        );
        // A full-load current that is not representable.
        let huge = [UnitBehind {
            nameplate_mva: 1e308,
            rated_kv: 1e-300,
        }];
        assert!(exclusion_6_check(&element, &huge).is_err());
        // The current of the check of Exclusion 7.
        for bad in [-1.0, f64::NAN, f64::INFINITY] {
            let error = exclusion_7_check(&element, bad).unwrap_err();
            assert_eq!(error.issues()[0].input, CurveInput::Current);
        }
    }
}
