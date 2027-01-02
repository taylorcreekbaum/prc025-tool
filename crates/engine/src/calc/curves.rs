//! Time curves of overcurrent elements, their tolerances, the capability test of Option 5b, the checks of Exclusions 6 and 7 and the restraint characteristic of a 51V-R: sections 13.1, 14, 15 (Exclusions 6 and 7) and 17.5 of `docs/architecture.md`, with the equality rule of section 10.2.
//!
//! What is here
//! - Operating time `t(M)` of every curve family of the model, with the
//!   equations and constants of architecture 14.1:
//!   [`resolve_element_curve`], [`ResolvedCurve::time_at`]. Custom curves
//!   are read by the three rules of 14.1.
//! - Tolerances of architecture 14.2: [`lowest_pickup`],
//!   [`highest_pickup`], and the fastest characteristic of an element,
//!   [`FastestCharacteristic`], with `t_low(I)`
//!   ([`FastestCharacteristic::time_at`]) and the bound `I_op(tau)` of
//!   architecture 14.4 ([`FastestCharacteristic::current_for_time`]).
//!   [`FastestCharacteristic::new`] is the one entrance: it lists every
//!   missing and unusable input of an element together.
//! - The capability of the resources behind an element, architecture
//!   14.3: [`resolve_capability`], [`summed_capability`]; and the test of
//!   Option 5b, architecture 14.4: [`option_5b_test`].
//! - The checks on the curve of Exclusions 6 and 7, architecture 15:
//!   [`is_extremely_inverse`], [`exclusion_6_check`],
//!   [`exclusion_7_check`].
//! - The restraint multiplier `m` of architecture 13.1:
//!   [`resolve_restraint`], [`RestraintCurve::multiplier_at`].
//! - The series of the time-current plot, architecture 17.5:
//!   [`nominal_series`], [`fastest_series`], [`capability_series`].
//! - Every comparison of this kernel that decides something is made by
//!   the equality rule of architecture 10.2, with the functions of
//!   `calc::compare`, which the whole engine shares. The margin of the
//!   test of Option 5b is that of [`crate::calc::compare::compare`].
//!
//! Conventions
//! - Times are in seconds. A multiple `M` is a current divided by the
//!   pickup it refers to and has no unit. The currents of an element are
//!   plain numbers in one unit, the same for the pickup and for every
//!   current passed with it; where they meet a capability or a full-load
//!   current that unit is primary amperes at the relay location. Voltages
//!   of the restraint characteristic are in per unit of the full
//!   restraint voltage.
//! - Every function is total. A value that is not entered is a missing
//!   input and an entered value that cannot be used is an invalid input;
//!   both are reported in a [`CurveError`] that names the field by its
//!   path (architecture 19.1), or the argument. No value on the
//!   favourable side has a default. No result contains NaN or an infinite
//!   number: an infinite operating time is [`Operation::DoesNotOperate`],
//!   an unbounded current is [`FastestBoundary::NeverWithin`]. A negative
//!   zero that is entered is read as zero.
//! - Every field of a time curve and of the tolerances has a hard range
//!   with an upper bound, and the exponent of a `parametric` curve a
//!   lower one (architecture 19.3, item 9). A value outside its range is
//!   refused at its own field. With the ranges the operating time of
//!   every curve that is accepted is a finite number at every multiple
//!   above pickup, so that no function here holds a path for a time that
//!   cannot be represented. The pickup, the currents, the voltages and
//!   the ratings are arguments formed outside this kernel, in primary
//!   quantities, from fields that have hard ranges as well (architecture
//!   19.3, item 11). A product or a quotient of them that is not a
//!   finite number all the same is an error that names the argument
//!   ([`Defect::NotRepresentable`]): the option is then `invalidInputs`
//!   and nothing is compared (architecture 19.3, item 11).
//! - Nothing is rounded here: rounding for display is the business of
//!   architecture 17.4.
//! - Logarithms and exponentials are those of `calc::math`, which the
//!   whole engine shares; a power `M^p` is `exp(p x ln M)`. Nothing is
//!   taken from the mathematics library of the platform, so that the same
//!   input gives the same bits on every platform (architecture 2 and
//!   9.4).
//! - A function validates the values it reads. The range of a value that
//!   it does not read (the high side of a pickup tolerance when the low
//!   side is asked, the time tolerance of an instantaneous element) is
//!   the business of the general field validation of architecture 19.3,
//!   item 1, which raises `value-out-of-range` for every field whether or
//!   not an option reads it.

mod capability;
mod custom;
mod error;
mod exclusion;
mod inverse;
mod restraint;
mod sample;
mod time;
mod tolerance;

pub(crate) use capability::amperes;
pub use capability::{
    option_5b_test, resolve_capability, summed_capability, CapabilityCurrents, ClearanceTest,
    Option5bTest, ResolvedCapability, ResourceBehind, SummedCapability,
};
pub use custom::{CustomCurve, CustomReading};
pub use error::{Coordinate, CurveError, CurveInput, CurveIssue, Defect, ValueRange};
pub use exclusion::{
    exclusion_6_check, exclusion_7_check, Exclusion6Check, Exclusion7Check, UnitBehind,
};
pub use restraint::{resolve_restraint, RestraintCurve};
pub use sample::{capability_series, fastest_series, nominal_series};
pub use time::{
    is_extremely_inverse, resolve_element_curve, CurveLaw, Operation, ResolvedCurve, TimeReading,
};
pub use tolerance::{
    highest_pickup, lowest_pickup, FastestBasis, FastestBoundary, FastestCharacteristic,
    FastestDetail, FastestReading, PickupBound, PickupBoundRule, TimeMargin,
};

#[cfg(test)]
mod tests {
    //! Totality of the kernel: no input makes a function panic, and no
    //! result contains a number that is not finite.

    use super::*;
    use crate::calc::compare::{compare, is_above, Requirement};
    use crate::model::{
        CapabilityCurve, CapabilitySum, CurveEquation, CurveFamily, CurveInterpolation, CurvePoint,
        OvercurrentKind, PickupTolerance, RestraintCharacteristic, RestraintPoint, TimeCurve,
        TimeTolerance,
    };
    use crate::result::TccPoint;

    /// Values chosen to break arithmetic: not finite, zero, negative, the
    /// smallest and the largest numbers, and values around pickup.
    const HOSTILE: [f64; 17] = [
        f64::NAN,
        f64::INFINITY,
        f64::NEG_INFINITY,
        0.0,
        -0.0,
        -1.0,
        5e-324,
        1e-300,
        0.5,
        1.0,
        1.0 + f64::EPSILON,
        1.5,
        2.0,
        49.0,
        1e10,
        1e300,
        f64::MAX,
    ];

    /// A shorter list for inputs that are combined four at a time.
    const HOSTILE_SHORT: [f64; 8] = [
        f64::NAN,
        f64::INFINITY,
        0.0,
        -1.0,
        1e-300,
        1.5,
        3.0,
        f64::MAX,
    ];

    fn finite(value: f64) {
        assert!(value.is_finite(), "non-finite number in a result: {value}");
    }

    /// Checks the printed form of a result, value or error, for a number
    /// that is not finite, in any field at any depth, and returns the
    /// value.
    fn seen<T: std::fmt::Debug, E: std::fmt::Debug>(result: Result<T, E>) -> Option<T> {
        no_non_finite_number(&format!("{result:?}"));
        result.ok()
    }

    /// Fails when `text` contains a printed number that is not finite.
    fn no_non_finite_number(text: &str) {
        for token in text.split(|c: char| !c.is_ascii_alphanumeric()) {
            assert!(
                token != "inf" && token != "NaN",
                "non-finite number in a result: {text}"
            );
        }
    }

    fn check_operation(operation: Operation) {
        if let Operation::Operates { time_s } = operation {
            finite(time_s);
            assert!(time_s >= 0.0);
        }
    }

    /// Checks a series number by number (its printed form is long) and an
    /// error by its printed form and its message.
    fn check_series(series: Result<Vec<TccPoint>, CurveError>) {
        match series {
            Ok(points) => {
                let mut previous = 0.0;
                for point in &points {
                    finite(point.current_a);
                    finite(point.time_s);
                    assert!(point.current_a >= previous && point.time_s >= 0.0);
                    previous = point.current_a;
                }
            }
            Err(error) => {
                no_non_finite_number(&format!("{error:?}"));
                assert!(!error.to_string().is_empty());
            }
        }
    }

    /// A capability to test against: two resources with overload steps
    /// and a reactive device. Three test times, so that the test of
    /// Option 5b can be made for every characteristic of this module; the
    /// curves read on log-log axes are exercised in
    /// `capability_and_comparison_are_total`.
    fn a_capability() -> SummedCapability {
        let curve = |points: &[(f64, f64)]| {
            resolve_capability(Some(&CapabilityCurve {
                points: points
                    .iter()
                    .map(|&(time_s, multiple)| CurvePoint { time_s, multiple })
                    .collect(),
                interpolation: CurveInterpolation::Step,
                reference: "Capability sheet 12".to_string(),
            }))
            .expect("a valid curve")
        };
        let first = curve(&[(0.0, 1.5), (2.0, 1.2), (60.0, 1.0)]);
        let second = curve(&[(0.0, 1.3), (2.0, 1.0)]);
        summed_capability(
            13.8,
            &[
                ResourceBehind {
                    mva_basis: 40.0,
                    rated_pf: 0.85,
                    capability: &first,
                },
                ResourceBehind {
                    mva_basis: 12.0,
                    rated_pf: 0.95,
                    capability: &second,
                },
            ],
            &[5.0],
        )
        .expect("usable capability")
    }

    /// Everything that can be done with the fastest characteristic of an
    /// element, with hostile arguments.
    fn exercise_fastest(fastest: &FastestCharacteristic, capability: &SummedCapability) {
        finite(fastest.lowest_pickup().current);
        finite(fastest.pickup());
        for argument in HOSTILE {
            if let Some(reading) = seen(fastest.time_at(argument)) {
                check_operation(reading.operation);
                finite(reading.lowest_pickup);
                if let Some(multiple) = reading.multiple_above_last_point() {
                    finite(multiple);
                }
            }
            if let Some(boundary) = seen(fastest.current_for_time(argument)) {
                if let Some(current) = boundary.current() {
                    finite(current);
                    assert!(current >= fastest.lowest_pickup().current);
                }
            }
            if let Some(check) = seen(exclusion_7_check(fastest, argument)) {
                check_operation(check.fastest.operation);
            }
            let units = [
                UnitBehind {
                    nameplate_mva: argument,
                    rated_kv: 13.8,
                },
                UnitBehind {
                    nameplate_mva: 100.0,
                    rated_kv: argument,
                },
            ];
            for count in 0..=2 {
                if let Some(check) = seen(exclusion_6_check(fastest, &units[..count])) {
                    finite(check.rated_current);
                    finite(check.pickup_threshold);
                    check_operation(check.fastest.operation);
                }
            }
        }
        check_series(fastest_series(fastest));
        // One call makes the test with either sum.
        let sum = CapabilitySum::VectorAtRatedPowerFactor;
        if let Some(test) = seen(option_5b_test(fastest, capability, sum)) {
            for clearance in [test.in_effect, test.other] {
                assert!(
                    (-100.0..=999.0).contains(&clearance.clearance_percent),
                    "{clearance:?}"
                );
                assert_eq!(clearance.met, clearance.clearance_percent > 0.0);
                finite(clearance.limiting_time_s);
                finite(clearance.limiting_capability);
            }
        }
    }

    /// A characteristic built from hostile tolerances, read at a few
    /// currents and times. The numbers are checked one by one: this is
    /// called for every combination of the tolerances.
    fn probe(fastest: &FastestCharacteristic) {
        let lowest = fastest.lowest_pickup().current;
        finite(lowest);
        for factor in [0.5, 1.0, 1.5, 40.0, f64::MAX] {
            match fastest.time_at(lowest * factor) {
                Ok(reading) => check_operation(reading.operation),
                Err(error) => no_non_finite_number(&format!("{error:?}")),
            }
        }
        for time_s in [5e-324, 0.01, 7.0, 900.0, f64::MAX] {
            // An error here is a bound that is not representable.
            match fastest.current_for_time(time_s) {
                Ok(boundary) => {
                    if let Some(current) = boundary.current() {
                        finite(current);
                        assert!(current >= lowest);
                    }
                }
                Err(error) => no_non_finite_number(&format!("{error:?}")),
            }
        }
    }

    /// Everything that can be done with the curve of an element, with
    /// hostile arguments and tolerances.
    fn exercise(curve: Option<&TimeCurve>, kind: Option<OvercurrentKind>) -> bool {
        let capability = a_capability();
        let resolved = seen(resolve_element_curve(curve, kind));
        if let Some(resolved) = &resolved {
            for value in HOSTILE {
                if let Some(reading) = seen(resolved.time_at(value)) {
                    finite(reading.multiple);
                    check_operation(reading.operation);
                }
                check_series(nominal_series(resolved, value));
            }
        }
        for value in HOSTILE {
            let pickup_tolerances = [
                PickupTolerance::Percent {
                    minus_percent: Some(value),
                    plus_percent: Some(value),
                },
                PickupTolerance::Band {
                    no_trip_multiple: Some(value),
                    must_trip_multiple: Some(1.2),
                    curve_multiples_of: Some(crate::model::CurveMultiplesOf::Setting),
                },
                PickupTolerance::Percent {
                    minus_percent: Some(5.0),
                    plus_percent: None,
                },
            ];
            let time_tolerances = [
                TimeTolerance {
                    minus_percent: Some(value),
                    minus_seconds: Some(0.01),
                },
                TimeTolerance {
                    minus_percent: Some(5.0),
                    minus_seconds: Some(value),
                },
                TimeTolerance {
                    minus_percent: None,
                    minus_seconds: Some(value),
                },
            ];
            for pickup_tolerance in &pickup_tolerances {
                for bound in [lowest_pickup, highest_pickup] {
                    if let Some(bound) = seen(bound(250.0, Some(pickup_tolerance))) {
                        finite(bound.current);
                        finite(bound.factor);
                        assert!(bound.current > 0.0);
                    }
                }
                for time_tolerance in &time_tolerances {
                    for pickup in [250.0, value] {
                        let fastest = seen(FastestCharacteristic::new(
                            curve,
                            kind,
                            pickup,
                            Some(pickup_tolerance),
                            Some(time_tolerance),
                        ));
                        // What cannot be resolved cannot be built.
                        assert!(resolved.is_some() || fastest.is_none());
                        if let Some(fastest) = fastest {
                            probe(&fastest);
                        }
                    }
                }
            }
        }
        // With tolerances that are usable: every function, with hostile
        // arguments.
        let fastest = seen(FastestCharacteristic::new(
            curve,
            kind,
            250.0,
            Some(&PickupTolerance::Percent {
                minus_percent: Some(5.0),
                plus_percent: Some(5.0),
            }),
            Some(&TimeTolerance {
                minus_percent: Some(5.0),
                minus_seconds: Some(0.02),
            }),
        ));
        assert_eq!(resolved.is_some(), fastest.is_some());
        if let Some(fastest) = fastest {
            exercise_fastest(&fastest, &capability);
        }
        resolved.is_some()
    }

    #[test]
    fn equation_families_are_total() {
        let families = [
            CurveFamily::DefiniteTime,
            CurveFamily::IeeeModeratelyInverse,
            CurveFamily::IeeeExtremelyInverse,
            CurveFamily::IecVeryInverse,
            CurveFamily::IecShortTimeInverse,
            CurveFamily::SelU5,
            CurveFamily::GeIacShortInverse,
            CurveFamily::GeAnsiNormallyInverse,
            CurveFamily::I2t,
        ];
        let mut usable = 0;
        for family in families {
            // The reference multiple is read by `i2t` only.
            let reference_multiples: &[f64] = if family == CurveFamily::I2t {
                &[f64::NAN, 0.0, 1e-300, 6.0, f64::MAX]
            } else {
                &[6.0]
            };
            for first in HOSTILE {
                for &second in reference_multiples {
                    let curve = TimeCurve {
                        family,
                        time_dial: Some(first),
                        definite_time_s: Some(first),
                        reference_multiple: Some(second),
                        ..TimeCurve::default()
                    };
                    if exercise(Some(&curve), None) {
                        usable += 1;
                    }
                }
            }
        }
        assert!(usable > 50);
    }

    #[test]
    fn parametric_curves_are_total() {
        let parametric = |time_dial: f64, a: f64, b: f64, p: f64| TimeCurve {
            family: CurveFamily::Parametric,
            time_dial: Some(time_dial),
            equation: Some(CurveEquation {
                a: Some(a),
                b: Some(b),
                p: Some(p),
            }),
            ..TimeCurve::default()
        };
        let mut usable = 0;
        for time_dial in HOSTILE_SHORT {
            for a in HOSTILE_SHORT {
                for b in HOSTILE_SHORT {
                    for p in HOSTILE_SHORT {
                        let curve = parametric(time_dial, a, b, p);
                        assert!(!is_extremely_inverse(&curve));
                        let Some(resolved) = seen(resolve_element_curve(Some(&curve), None)) else {
                            continue;
                        };
                        usable += 1;
                        for value in HOSTILE {
                            if let Some(reading) = seen(resolved.time_at(value)) {
                                check_operation(reading.operation);
                            }
                        }
                        check_series(nominal_series(&resolved, 100.0));
                    }
                }
            }
        }
        assert!(usable > 20);
        // A time dial or a constant far outside any relay is refused when
        // the curve is resolved, by the range of its field (architecture
        // 19.3, item 9).
        for (time_dial, a, b, p) in [
            (f64::MAX, 3.0, 1.5, 3.0),
            (1.5, 3.0, f64::MAX, 3.0),
            (1e-300, 1e-300, 0.0, 1e-300),
            (0.5, f64::MAX, f64::MAX, f64::MAX),
        ] {
            let curve = parametric(time_dial, a, b, p);
            assert!(resolve_element_curve(Some(&curve), None).is_err());
        }
        // The whole exercise on parametric curves at the corners of the
        // ranges.
        for (time_dial, a, b, p) in [
            (1e-300, 1e-300, 0.0, 0.001),
            (5e-324, 5e-324, 0.0, 100.0),
            (10_000.0, 100_000.0, 0.0, 0.001),
            (10_000.0, 100_000.0, 100_000.0, 100.0),
        ] {
            assert!(exercise(Some(&parametric(time_dial, a, b, p)), None));
        }
    }

    #[test]
    fn custom_curves_are_total() {
        let mut usable = 0;
        for m1 in HOSTILE_SHORT {
            for t1 in HOSTILE_SHORT {
                for m2 in HOSTILE_SHORT {
                    for t2 in HOSTILE_SHORT {
                        let points = vec![
                            CurvePoint {
                                time_s: t1,
                                multiple: m1,
                            },
                            CurvePoint {
                                time_s: t2,
                                multiple: m2,
                            },
                        ];
                        for with_lower in [false, true] {
                            let curve = TimeCurve {
                                family: CurveFamily::Custom,
                                points: points.clone(),
                                points_lower: if with_lower {
                                    points.clone()
                                } else {
                                    Vec::new()
                                },
                                ..TimeCurve::default()
                            };
                            if let Err(error) = resolve_element_curve(Some(&curve), None) {
                                let message = error.to_string();
                                assert!(!message.is_empty());
                                no_non_finite_number(&message);
                                continue;
                            }
                            usable += 1;
                            assert!(exercise(Some(&curve), None));
                        }
                    }
                }
            }
        }
        // The only usable combinations: the multiples 1.5 and 3 with
        // times inside their range that do not increase; a lower list
        // that repeats the points is not slower than they are.
        assert!(usable >= 6);
    }

    #[test]
    fn element_curve_and_restraint_are_total() {
        for kind in [
            None,
            Some(OvercurrentKind::Instantaneous50),
            Some(OvercurrentKind::Time51),
            Some(OvercurrentKind::TripUnitLongTime),
            Some(OvercurrentKind::TripUnitShortTime),
            Some(OvercurrentKind::TripUnitInstantaneous),
        ] {
            exercise(None, kind);
            exercise(Some(&TimeCurve::default()), kind);
        }
        for v1 in HOSTILE_SHORT {
            for m1 in HOSTILE_SHORT {
                for v2 in HOSTILE_SHORT {
                    for m2 in [f64::NAN, 0.0, 0.3, 1.0, 1.5] {
                        let characteristic = RestraintCharacteristic {
                            points: vec![
                                RestraintPoint {
                                    voltage_pu: v1,
                                    multiple: m1,
                                },
                                RestraintPoint {
                                    voltage_pu: v2,
                                    multiple: m2,
                                },
                            ],
                            reference: String::new(),
                        };
                        let Some(curve) = seen(resolve_restraint(Some(&characteristic))) else {
                            continue;
                        };
                        for voltage in HOSTILE {
                            if let Some(multiplier) = seen(curve.multiplier_at(voltage)) {
                                assert!(multiplier > 0.0 && multiplier <= 1.0);
                            }
                        }
                    }
                }
            }
        }
        // Lists of every length from 0 to 3 with hostile values.
        for length in 0..=3 {
            for value in HOSTILE {
                let characteristic = RestraintCharacteristic {
                    points: vec![
                        RestraintPoint {
                            voltage_pu: value,
                            multiple: value,
                        };
                        length
                    ],
                    reference: String::new(),
                };
                seen(resolve_restraint(Some(&characteristic)));
                let curve = TimeCurve {
                    family: CurveFamily::Custom,
                    points: vec![
                        CurvePoint {
                            time_s: value,
                            multiple: value,
                        };
                        length
                    ],
                    ..TimeCurve::default()
                };
                seen(resolve_element_curve(Some(&curve), None));
            }
        }
        assert!(resolve_restraint(None).is_err());
    }

    #[test]
    fn capability_and_comparison_are_total() {
        // Curves of every length from 0 to 3 with hostile values, and two
        // points in every combination of a short list.
        let entered =
            |points: Vec<CurvePoint>, interpolation: CurveInterpolation| CapabilityCurve {
                points,
                interpolation,
                reference: "Capability sheet 12".to_string(),
            };
        let mut usable = Vec::new();
        for interpolation in [CurveInterpolation::Step, CurveInterpolation::LogLog] {
            for length in 0..=3 {
                for value in HOSTILE {
                    let point = CurvePoint {
                        time_s: value,
                        multiple: value,
                    };
                    seen(resolve_capability(Some(&entered(
                        vec![point; length],
                        interpolation,
                    ))));
                }
            }
            for t2 in HOSTILE {
                for m1 in HOSTILE_SHORT {
                    for m2 in HOSTILE_SHORT {
                        let points = vec![
                            CurvePoint {
                                time_s: 0.0,
                                multiple: m1,
                            },
                            CurvePoint {
                                time_s: t2,
                                multiple: m2,
                            },
                            // The largest time of the range
                            // (architecture 19.3, item 11).
                            CurvePoint {
                                time_s: 1_000_000.0,
                                multiple: 1.0,
                            },
                        ];
                        if let Some(curve) =
                            seen(resolve_capability(Some(&entered(points, interpolation))))
                        {
                            usable.push(curve);
                        }
                    }
                }
            }
        }
        assert!(usable.len() >= 20);
        assert!(resolve_capability(None).is_err());
        let fastest = FastestCharacteristic::new(
            None,
            Some(OvercurrentKind::Instantaneous50),
            2500.0,
            Some(&PickupTolerance::Percent {
                minus_percent: Some(5.0),
                plus_percent: None,
            }),
            None,
        )
        .expect("usable inputs");
        for curve in &usable {
            for voltage in HOSTILE {
                for number in HOSTILE_SHORT {
                    let resources = [
                        ResourceBehind {
                            mva_basis: number,
                            rated_pf: 0.9,
                            capability: curve,
                        },
                        ResourceBehind {
                            mva_basis: 40.0,
                            rated_pf: number,
                            capability: curve,
                        },
                    ];
                    for count in 0..=2 {
                        let Some(capability) =
                            seen(summed_capability(voltage, &resources[..count], &[number]))
                        else {
                            continue;
                        };
                        for time_s in HOSTILE {
                            seen(capability.at(time_s));
                            seen(capability.just_before(time_s));
                        }
                        let times = capability.test_times();
                        assert_eq!(times.last(), Some(&900.0));
                        assert!(times.iter().all(|time_s| *time_s > 0.0 && *time_s <= 900.0));
                        for sum in [
                            CapabilitySum::VectorAtRatedPowerFactor,
                            CapabilitySum::Arithmetic,
                        ] {
                            check_series(capability_series(&capability, sum));
                            seen(option_5b_test(&fastest, &capability, sum));
                        }
                    }
                }
            }
        }
        // The comparison of 10.2 is that of `calc::compare`, which holds
        // the same test over its own functions. Here: what it refuses
        // arrives as an error of this kernel that names the argument.
        for value in HOSTILE {
            for limit in HOSTILE {
                let outcome: Result<_, CurveError> =
                    compare(Requirement::Above, value, limit).map_err(CurveError::from);
                if let Some(outcome) = seen(outcome) {
                    finite(outcome.margin_percent);
                    assert_eq!(outcome.met, is_above(value, limit));
                }
            }
        }
    }
}
