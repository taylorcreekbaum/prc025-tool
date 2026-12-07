//! Operating time of time-overcurrent elements, tolerances and restraint characteristics: sections 13.1, 14.1 and 14.2 of `docs/architecture.md`.
//!
//! What is here
//! - Operating time `t(M)` of every curve family of the model, with the
//!   equations and constants of architecture 14.1: [`resolve_curve`],
//!   [`resolve_element_curve`], [`ResolvedCurve::time_at`],
//!   [`operating_time`]. Custom curves are read by the three rules of 14.1.
//! - The inverse: the multiple and the current at which a curve operates
//!   in a given time, [`ResolvedCurve::multiple_for_time`] and
//!   [`ResolvedCurve::current_for_time`].
//! - Tolerances of architecture 14.2: [`lowest_pickup`], [`time_margin`],
//!   and the fastest characteristic of an element,
//!   [`FastestCharacteristic`], with `t_low(I)`
//!   ([`FastestCharacteristic::time_at`]) and the current `I_op(tau)` of
//!   architecture 14.4 ([`FastestCharacteristic::current_for_time`]).
//! - The restraint multiplier `m(v)` of architecture 13.1:
//!   [`resolve_restraint`], [`RestraintCurve::multiplier_at`],
//!   [`restraint_multiplier`].
//! - Sampling of curves for the time-current plot of architecture 17.5:
//!   [`sample_nominal`], [`sample_fastest`].
//!
//! Conventions
//! - Times are in seconds. A multiple `M` is a current divided by the
//!   pickup it refers to and has no unit. Currents are plain numbers in
//!   one unit chosen by the caller, the same for the pickup and for every
//!   current passed with it; in the engine this is primary amperes at the
//!   relay location. Voltages of the restraint characteristic are in per
//!   unit of the full restraint voltage.
//! - Every function is total. A value that is not entered is a missing
//!   input and an entered value that cannot be used is an invalid input;
//!   both are reported in a [`CurveError`] that names the field by its
//!   path in the element (architecture 19.1). No result contains NaN or an
//!   infinite number: an infinite operating time is
//!   [`Operation::DoesNotOperate`], an unbounded current is
//!   [`FastestBoundary::NeverWithin`] or [`TimeBoundary::NeverWithin`].
//! - An element does not operate at or below its pickup (`M <= 1`), and at
//!   or below its lowest pickup `I_low` when tolerances are applied. These
//!   comparisons are made on the currents themselves.
//! - Places where the rules are silent or ambiguous are marked
//!   `RULE-GAP:` in the code, with the reading implemented.

mod custom;
mod error;
mod inverse;
mod math;
mod restraint;
mod sample;
mod time;
mod tolerance;

pub use custom::{CustomCurve, CustomReading, CUSTOM_CURVE_START_WARNING_MULTIPLE};
pub use error::{Coordinate, CurveError, CurveInput, CurveIssue, Defect, ValueRange};
pub use inverse::{CurrentBoundary, TimeBoundary};
pub use restraint::{
    resolve_restraint, restraint_multiplier, RestraintCurve, RestraintReading, RestraintRegion,
    RESTRAINT_MIN_POINTS, RESTRAINT_MULTIPLE_RANGE, RESTRAINT_VOLTAGE_RANGE,
};
pub use sample::{
    sample_fastest, sample_nominal, SampleGrid, SamplePoint, SampledCurve, MAX_BASE_POINTS,
};
pub use time::{
    family_equation, operating_time, resolve_curve, resolve_element_curve, CurveLaw,
    FamilyEquation, Operation, ResolvedCurve, TimeReading, PARAMETRIC_A, PARAMETRIC_B,
    PARAMETRIC_P,
};
pub use tolerance::{
    highest_pickup, lowest_pickup, time_margin, BoundaryPlace, FastestBasis, FastestBoundary,
    FastestCharacteristic, FastestDetail, FastestReading, PickupBound, PickupBoundRule, TimeMargin,
    PICKUP_MULTIPLE_RANGE, PICKUP_PERCENT_RANGE, TIME_PERCENT_RANGE, TIME_SECONDS_RANGE,
};

#[cfg(test)]
mod tests {
    //! Totality of the kernel: no input makes a function panic, and no
    //! result contains a number that is not finite.

    use super::*;
    use crate::model::{
        CurveEquation, CurveFamily, CurvePoint, OvercurrentKind, PickupTolerance,
        RestraintCharacteristic, RestraintPoint, TimeCurve, TimeTolerance,
    };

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

    /// Checks a sampled curve number by number (its printed form is long)
    /// and an error by its printed form.
    fn check_sampled(sampled: Result<SampledCurve, CurveError>) {
        match sampled {
            Ok(sampled) => {
                let mut previous = 0.0;
                for point in &sampled.points {
                    finite(point.current);
                    finite(point.time_s);
                    assert!(point.current >= previous && point.time_s >= 0.0);
                    previous = point.current;
                }
            }
            Err(error) => no_non_finite_number(&format!("{error:?}")),
        }
    }

    /// Everything that can be done with a resolved curve, with hostile
    /// arguments.
    fn exercise(curve: &ResolvedCurve) {
        finite(curve.limit_time_s());
        for value in HOSTILE {
            if let Some(reading) = seen(curve.time_at(value)) {
                finite(reading.multiple);
                check_operation(reading.operation);
            }
            if let Some(boundary) = seen(curve.multiple_for_time(value)) {
                if let Some(multiple) = boundary.multiple() {
                    finite(multiple);
                    assert!(multiple >= 1.0);
                }
            }
            for pickup in [value, 100.0] {
                if let Some(reading) = seen(curve.time_at_current(value, pickup)) {
                    check_operation(reading.operation);
                }
                if let Some(boundary) = seen(curve.current_for_time(value, pickup)) {
                    if let Some(current) = boundary.current {
                        finite(current);
                    }
                }
            }
            check_sampled(sample_nominal(curve, value, &SampleGrid::PLOT));
            let grid = SampleGrid {
                from_multiple: value,
                to_multiple: 30.0,
                base_points: 5,
                min_time_s: 0.01,
                max_time_s: 1000.0,
                refinement: Some(0.05),
            };
            check_sampled(sample_nominal(curve, 100.0, &grid));
        }
        // Tolerances with hostile values.
        for value in HOSTILE {
            let pickup_tolerances = [
                PickupTolerance::Percent {
                    minus_percent: Some(value),
                    plus_percent: Some(value),
                },
                PickupTolerance::Band {
                    no_trip_multiple: Some(value),
                    must_trip_multiple: Some(1.2),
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
                        let Some(fastest) = seen(FastestCharacteristic::new(
                            curve,
                            pickup,
                            Some(pickup_tolerance),
                            Some(time_tolerance),
                        )) else {
                            continue;
                        };
                        finite(fastest.lowest_pickup().current);
                        for argument in HOSTILE {
                            if let Some(reading) = seen(fastest.time_at(argument)) {
                                check_operation(reading.operation);
                                finite(reading.lowest_pickup);
                            }
                            if let Some(boundary) = seen(fastest.current_for_time(argument)) {
                                if let Some(current) = boundary.current() {
                                    finite(current);
                                    assert!(current >= fastest.lowest_pickup().current);
                                }
                            }
                        }
                        check_sampled(sample_fastest(&fastest, &SampleGrid::PLOT));
                    }
                }
            }
        }
        // The refined grid on the fastest characteristic, once per curve.
        let pickup_tolerance = PickupTolerance::Percent {
            minus_percent: Some(5.0),
            plus_percent: Some(5.0),
        };
        let time_tolerance = TimeTolerance {
            minus_percent: Some(5.0),
            minus_seconds: Some(0.02),
        };
        if let Some(fastest) = seen(FastestCharacteristic::new(
            curve,
            250.0,
            Some(&pickup_tolerance),
            Some(&time_tolerance),
        )) {
            check_sampled(sample_fastest(&fastest, &SampleGrid::PLOT.refined()));
        }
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
                    if let Some(resolved) = seen(resolve_curve(&curve)) {
                        usable += 1;
                        exercise(&resolved);
                    }
                    if let Some(reading) = seen(operating_time(&curve, first)) {
                        check_operation(reading.operation);
                    }
                }
            }
        }
        assert!(usable > 50);
    }

    #[test]
    fn parametric_curves_are_total() {
        let mut usable = 0;
        for time_dial in HOSTILE_SHORT {
            for a in HOSTILE_SHORT {
                for b in HOSTILE_SHORT {
                    for p in HOSTILE_SHORT {
                        let curve = TimeCurve {
                            family: CurveFamily::Parametric,
                            time_dial: Some(time_dial),
                            equation: Some(CurveEquation {
                                a: Some(a),
                                b: Some(b),
                                p: Some(p),
                            }),
                            ..TimeCurve::default()
                        };
                        if let Some(resolved) = seen(resolve_curve(&curve)) {
                            usable += 1;
                            for value in HOSTILE {
                                if let Some(reading) = seen(resolved.time_at(value)) {
                                    check_operation(reading.operation);
                                }
                                if let Some(boundary) = seen(resolved.multiple_for_time(value)) {
                                    if let Some(multiple) = boundary.multiple() {
                                        finite(multiple);
                                    }
                                }
                            }
                            check_sampled(sample_nominal(
                                &resolved,
                                100.0,
                                &SampleGrid::PLOT.refined(),
                            ));
                        }
                    }
                }
            }
        }
        assert!(usable > 20);
        // The whole exercise on usable parametric curves at the edge of
        // what numbers can represent. A limit time `TD x b` that is not
        // representable is refused by `resolve_curve`.
        for (time_dial, b) in [(f64::MAX, 1.5), (1.5, f64::MAX)] {
            let curve = TimeCurve {
                family: CurveFamily::Parametric,
                time_dial: Some(time_dial),
                equation: Some(CurveEquation {
                    a: Some(3.0),
                    b: Some(b),
                    p: Some(3.0),
                }),
                ..TimeCurve::default()
            };
            assert!(resolve_curve(&curve).is_err());
        }
        for (time_dial, a, b, p) in [
            (1e-300, 1e-300, 0.0, 1e-300),
            (f64::MAX, 3.0, 0.5, 3.0),
            (0.5, f64::MAX, f64::MAX, f64::MAX),
        ] {
            let curve = TimeCurve {
                family: CurveFamily::Parametric,
                time_dial: Some(time_dial),
                equation: Some(CurveEquation {
                    a: Some(a),
                    b: Some(b),
                    p: Some(p),
                }),
                ..TimeCurve::default()
            };
            exercise(&resolve_curve(&curve).expect("usable constants"));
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
                            let resolved = resolve_curve(&curve);
                            if let Err(error) = &resolved {
                                let message = error.to_string();
                                assert!(!message.is_empty());
                                no_non_finite_number(&message);
                            }
                            if let Some(resolved) = seen(resolved) {
                                usable += 1;
                                exercise(&resolved);
                            }
                        }
                    }
                }
            }
        }
        // The only usable combinations: multiples 1.5 < 3 < MAX with
        // positive times that do not increase.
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
            if let Some(resolved) = seen(resolve_element_curve(None, kind)) {
                exercise(&resolved);
            }
            seen(resolve_element_curve(Some(&TimeCurve::default()), kind));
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
                        for voltage in HOSTILE {
                            if let Some(reading) =
                                seen(restraint_multiplier(&characteristic, voltage))
                            {
                                finite(reading.multiplier);
                                assert!(reading.multiplier > 0.0 && reading.multiplier <= 1.0);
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
                seen(resolve_curve(&curve));
            }
        }
        assert!(resolve_restraint(None).is_err());
    }

    #[test]
    fn hostile_sampling_grids_are_total() {
        let curve = resolve_curve(&TimeCurve {
            family: CurveFamily::IeeeVeryInverse,
            time_dial: Some(1.0),
            ..TimeCurve::default()
        })
        .expect("usable curve");
        for from in HOSTILE_SHORT {
            for to in HOSTILE_SHORT {
                for min in HOSTILE_SHORT {
                    for max in HOSTILE_SHORT {
                        for (base_points, refinement) in [
                            (0, None),
                            (2, Some(f64::NAN)),
                            (60, Some(1e-300)),
                            (usize::MAX, None),
                        ] {
                            let grid = SampleGrid {
                                from_multiple: from,
                                to_multiple: to,
                                base_points,
                                min_time_s: min,
                                max_time_s: max,
                                refinement,
                            };
                            check_sampled(sample_nominal(&curve, 100.0, &grid));
                        }
                    }
                }
            }
        }
    }
}
