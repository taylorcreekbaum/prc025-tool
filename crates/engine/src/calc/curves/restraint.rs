//! Restraint characteristic of a voltage-restrained overcurrent element
//! (51V-R): the pickup multiplier as a function of voltage, architecture
//! 13.1.

use crate::model::{RestraintCharacteristic, RestraintPoint};

use super::error::{
    check_argument, check_value, Coordinate, CurveError, CurveInput, CurveIssue, Defect, Issues,
    ValueRange,
};

/// Range of the voltage of a restraint point, per unit of the full
/// restraint voltage (architecture 19.3): 0 to 1.5, both included.
pub const RESTRAINT_VOLTAGE_RANGE: ValueRange = ValueRange::NON_NEGATIVE.up_to(1.5);
/// Range of the multiple of a restraint point (architecture 19.3): greater
/// than 0, up to 1 included.
pub const RESTRAINT_MULTIPLE_RANGE: ValueRange = ValueRange::POSITIVE.up_to(1.0);
/// Smallest number of points of a restraint characteristic.
pub const RESTRAINT_MIN_POINTS: usize = 2;

/// Where on the characteristic a voltage was read (architecture 13.1).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum RestraintRegion {
    /// Below the voltage of the first point: its multiple is held.
    BelowFirstPoint {
        /// The first point (voltage in per unit of the full restraint
        /// voltage, multiple of the pickup setting).
        first: RestraintPoint,
    },
    /// Above the voltage of the last point: its multiple is held.
    AboveLastPoint {
        /// The last point (per-unit voltage, multiple of the pickup
        /// setting).
        last: RestraintPoint,
    },
    /// At the voltage of a single point: its multiple.
    AtPoint {
        /// The point (per-unit voltage, multiple of the pickup setting).
        point: RestraintPoint,
    },
    /// At a voltage that two or more points share (a step): the lower
    /// multiple applies.
    AtStep {
        /// The first point entered at that voltage; its multiple is the
        /// lower one and is the multiplier.
        lower: RestraintPoint,
        /// The last point entered at that voltage.
        upper: RestraintPoint,
    },
    /// Between two consecutive points: a straight line between them.
    Between {
        /// The point below the voltage (per-unit voltage, multiple of
        /// the pickup setting).
        lower: RestraintPoint,
        /// The point above the voltage.
        upper: RestraintPoint,
    },
}

/// The pickup multiplier at a voltage, with what the report needs to print
/// the step (architecture 13.1).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RestraintReading {
    /// `v = V / V_full`, per unit of the full restraint voltage.
    pub voltage_pu: f64,
    /// The multiplier `m` of the pickup at that voltage, greater than 0
    /// and not greater than 1. The effective pickup is `m x I_pickup`.
    pub multiplier: f64,
    /// Where the voltage lies on the characteristic.
    pub region: RestraintRegion,
}

/// A valid restraint characteristic (architecture 13.1 and 19.3): at least
/// two points, voltages in per unit of the full restraint voltage that do
/// not decrease from point to point, multiples that do not decrease.
#[derive(Debug, Clone, PartialEq)]
pub struct RestraintCurve {
    points: Vec<RestraintPoint>,
    first: RestraintPoint,
    last: RestraintPoint,
}

/// Checks a restraint characteristic of the model and returns it ready to
/// be evaluated (architecture 13.1; rules of 19.3: voltages 0 to 1.5 per
/// unit and not decreasing from point to point, two points at one voltage
/// being a step; multiples greater than 0, not greater than 1 and not
/// decreasing).
///
/// Errors: no characteristic entered (missing `function.restraint`) or no
/// point entered (missing `function.restraint.points`); fewer than two
/// points; a voltage or multiple that is not finite or outside its range;
/// a voltage or a multiple lower than that of the point before it. Every
/// issue names the point and the coordinate.
pub fn resolve_restraint(
    characteristic: Option<&RestraintCharacteristic>,
) -> Result<RestraintCurve, CurveError> {
    let Some(characteristic) = characteristic else {
        return Err(CurveError::of(CurveInput::Restraint, Defect::Missing));
    };
    let points = &characteristic.points;
    let input = CurveInput::RestraintPoints;
    let (Some(first), Some(last)) = (points.first().copied(), points.last().copied()) else {
        return Err(CurveError::of(input, Defect::Missing));
    };
    let mut issues = Issues::new();
    if points.len() < RESTRAINT_MIN_POINTS {
        issues.push(CurveIssue::new(
            input,
            Defect::TooFewPoints {
                found: points.len(),
                required: RESTRAINT_MIN_POINTS,
            },
        ));
    }
    for (index, point) in points.iter().enumerate() {
        if let Err(defect) = check_value(point.voltage_pu, RESTRAINT_VOLTAGE_RANGE) {
            issues.push(CurveIssue::at_point(
                input,
                index,
                Some(Coordinate::VoltagePu),
                defect,
            ));
        }
        if let Err(defect) = check_value(point.multiple, RESTRAINT_MULTIPLE_RANGE) {
            issues.push(CurveIssue::at_point(
                input,
                index,
                Some(Coordinate::Multiple),
                defect,
            ));
        }
    }
    for (index, pair) in points.windows(2).enumerate() {
        let [previous, point] = pair else { continue };
        if previous.voltage_pu.is_finite()
            && point.voltage_pu.is_finite()
            && point.voltage_pu < previous.voltage_pu
        {
            issues.push(CurveIssue::at_point(
                input,
                index + 1,
                Some(Coordinate::VoltagePu),
                Defect::VoltageDecreasing {
                    previous: previous.voltage_pu,
                    value: point.voltage_pu,
                },
            ));
        }
        if previous.multiple.is_finite()
            && point.multiple.is_finite()
            && point.multiple < previous.multiple
        {
            issues.push(CurveIssue::at_point(
                input,
                index + 1,
                Some(Coordinate::Multiple),
                Defect::MultipleDecreasing {
                    previous: previous.multiple,
                    value: point.multiple,
                },
            ));
        }
    }
    issues.finish(
        Some(RestraintCurve {
            points: points.clone(),
            first,
            last,
        }),
        input,
    )
}

impl RestraintCurve {
    /// The points, in the order entered: voltages not decreasing.
    pub fn points(&self) -> &[RestraintPoint] {
        &self.points
    }

    /// The pickup multiplier `m(v)` at the voltage `voltage_pu`, per unit
    /// of the full restraint voltage (architecture 13.1): piecewise linear
    /// through the points, the first and the last multiple held outside
    /// them, the lower multiple at a step.
    ///
    /// Because the multiples do not decrease with the voltage, the lower
    /// multiple at a step is the multiple of the first point entered at
    /// that voltage, and `m` never decreases as the voltage rises.
    ///
    /// Errors: `voltage_pu` not finite or negative.
    pub fn multiplier_at(&self, voltage_pu: f64) -> Result<RestraintReading, CurveError> {
        let voltage_pu =
            check_argument(CurveInput::VoltagePu, voltage_pu, ValueRange::NON_NEGATIVE)?;
        let reading = |multiplier: f64, region: RestraintRegion| RestraintReading {
            voltage_pu,
            multiplier,
            region,
        };
        if voltage_pu < self.first.voltage_pu {
            return Ok(reading(
                self.first.multiple,
                RestraintRegion::BelowFirstPoint { first: self.first },
            ));
        }
        if voltage_pu > self.last.voltage_pu {
            return Ok(reading(
                self.last.multiple,
                RestraintRegion::AboveLastPoint { last: self.last },
            ));
        }
        // Points below the voltage, and points at or below it.
        let below = self
            .points
            .partition_point(|point| point.voltage_pu < voltage_pu);
        let at_or_below = self
            .points
            .partition_point(|point| point.voltage_pu <= voltage_pu);
        if at_or_below > below {
            // One or more points at exactly this voltage. The first has
            // the lowest multiple.
            // RULE-GAP: architecture 19.3 says that two points at one
            // voltage are a step and is silent on three or more. They are
            // accepted: the multiples do not decrease, so the lower
            // multiple at the voltage is that of the first of them, and
            // the line above the voltage starts from the last.
            let lower = self.points.get(below).copied().unwrap_or(self.first);
            let upper = self
                .points
                .get(at_or_below.saturating_sub(1))
                .copied()
                .unwrap_or(lower);
            let region = if at_or_below - below > 1 {
                RestraintRegion::AtStep { lower, upper }
            } else {
                RestraintRegion::AtPoint { point: lower }
            };
            return Ok(reading(lower.multiple, region));
        }
        // Strictly between the point before `below` and the point at it.
        let lower = self
            .points
            .get(below.saturating_sub(1))
            .copied()
            .unwrap_or(self.first);
        let upper = self.points.get(below).copied().unwrap_or(self.last);
        let span = upper.voltage_pu - lower.voltage_pu;
        let multiplier = if span > 0.0 {
            let fraction = (voltage_pu - lower.voltage_pu) / span;
            (lower.multiple + (upper.multiple - lower.multiple) * fraction)
                .max(lower.multiple)
                .min(upper.multiple)
        } else {
            lower.multiple
        };
        Ok(reading(
            multiplier,
            RestraintRegion::Between { lower, upper },
        ))
    }
}

/// The pickup multiplier of `characteristic` at `voltage_pu`, per unit of
/// the full restraint voltage (architecture 13.1): [`resolve_restraint`]
/// followed by [`RestraintCurve::multiplier_at`].
pub fn restraint_multiplier(
    characteristic: &RestraintCharacteristic,
    voltage_pu: f64,
) -> Result<RestraintReading, CurveError> {
    resolve_restraint(Some(characteristic))?.multiplier_at(voltage_pu)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::{field_specs, relay_presets, FieldScope};

    fn characteristic(points: &[(f64, f64)]) -> RestraintCharacteristic {
        RestraintCharacteristic {
            points: points
                .iter()
                .map(|&(voltage_pu, multiple)| RestraintPoint {
                    voltage_pu,
                    multiple,
                })
                .collect(),
            reference: String::new(),
        }
    }

    fn preset(id: &str) -> RestraintCharacteristic {
        relay_presets()
            .into_iter()
            .find(|preset| preset.id == id)
            .and_then(|preset| preset.restraint)
            .unwrap_or_else(|| panic!("preset {id} has no restraint characteristic"))
    }

    fn m(characteristic: &RestraintCharacteristic, voltage_pu: f64) -> f64 {
        restraint_multiplier(characteristic, voltage_pu)
            .unwrap()
            .multiplier
    }

    fn close(actual: f64, expected: f64) {
        assert!(
            (actual - expected).abs() < 1e-12,
            "actual {actual}, expected {expected}"
        );
    }

    /// SEL preset: pickup proportional to voltage, minimum 12.5 %.
    /// Expected by hand: m = 0.125 up to 0.125 pu, m = v from there to
    /// 1.0 pu, 1.0 above.
    #[test]
    fn sel_preset_shape() {
        let c = preset("sel");
        assert_eq!(
            c.points
                .iter()
                .map(|p| (p.voltage_pu, p.multiple))
                .collect::<Vec<_>>(),
            vec![(0.0, 0.125), (0.125, 0.125), (1.0, 1.0)]
        );
        for (v, expected) in [
            (0.0, 0.125),
            (0.05, 0.125),
            (0.125, 0.125),
            (0.3, 0.3),
            (0.5, 0.5),
            (0.85, 0.85),
            (0.9512, 0.9512),
            (1.0, 1.0),
            (1.2, 1.0),
        ] {
            close(m(&c, v), expected);
        }
    }

    /// GE presets (UR and SR): multiplier equal to voltage between 0.1 and
    /// 0.9 per unit, 1.0 above, with a step at 0.9. Expected by hand:
    /// m = 0.1 up to 0.1 pu, m = v up to and including 0.9 pu (the lower
    /// multiple at the step), 1.0 above 0.9 pu.
    #[test]
    fn ge_preset_shape_with_step() {
        for id in ["ge-ur", "ge-sr"] {
            let c = preset(id);
            assert_eq!(
                c.points
                    .iter()
                    .map(|p| (p.voltage_pu, p.multiple))
                    .collect::<Vec<_>>(),
                vec![(0.0, 0.1), (0.1, 0.1), (0.9, 0.9), (0.9, 1.0)]
            );
            for (v, expected) in [
                (0.0, 0.1),
                (0.05, 0.1),
                (0.1, 0.1),
                (0.5, 0.5),
                (0.85, 0.85),
                (0.8999, 0.8999),
                (0.9, 0.9),
                (0.9000001, 1.0),
                (0.95, 1.0),
                (1.0, 1.0),
                (1.1, 1.0),
            ] {
                close(m(&c, v), expected);
            }
            let at_step = restraint_multiplier(&c, 0.9).unwrap();
            assert_eq!(
                at_step.region,
                RestraintRegion::AtStep {
                    lower: RestraintPoint {
                        voltage_pu: 0.9,
                        multiple: 0.9
                    },
                    upper: RestraintPoint {
                        voltage_pu: 0.9,
                        multiple: 1.0
                    },
                }
            );
        }
    }

    /// Beckwith preset: pickup proportional to voltage, minimum 25 %.
    #[test]
    fn beckwith_preset_shape() {
        let c = preset("beckwith");
        assert_eq!(
            c.points
                .iter()
                .map(|p| (p.voltage_pu, p.multiple))
                .collect::<Vec<_>>(),
            vec![(0.0, 0.25), (0.25, 0.25), (1.0, 1.0)]
        );
        for (v, expected) in [
            (0.0, 0.25),
            (0.1, 0.25),
            (0.25, 0.25),
            (0.5, 0.5),
            (0.85, 0.85),
            (1.0, 1.0),
            (1.3, 1.0),
        ] {
            close(m(&c, v), expected);
        }
    }

    #[test]
    fn every_preset_with_a_restraint_characteristic_is_valid() {
        let mut count = 0;
        for preset in relay_presets() {
            if let Some(restraint) = &preset.restraint {
                assert!(
                    resolve_restraint(Some(restraint)).is_ok(),
                    "preset {}",
                    preset.id
                );
                count += 1;
            }
        }
        assert!(count >= 3);
    }

    /// A staircase: 0.25 up to 0.5 pu, 0.5 up to 0.8 pu, 1.0 above. At
    /// each step voltage the lower multiple applies.
    #[test]
    fn stepped_characteristic() {
        let c = characteristic(&[(0.0, 0.25), (0.5, 0.25), (0.5, 0.5), (0.8, 0.5), (0.8, 1.0)]);
        for (v, expected) in [
            (0.0, 0.25),
            (0.3, 0.25),
            (0.4999999, 0.25),
            (0.5, 0.25),
            (0.5000001, 0.5),
            (0.6, 0.5),
            (0.8, 0.5),
            (0.8000001, 1.0),
            (0.81, 1.0),
            (1.0, 1.0),
            (1.5, 1.0),
        ] {
            close(m(&c, v), expected);
        }
        // A step at the first voltage: below it the first multiple is
        // held, at it the lower multiple, above it the line from the upper
        // multiple: 0.4 + 0.6 x (0.55 - 0.1)/0.9 = 0.7.
        let c = characteristic(&[(0.1, 0.1), (0.1, 0.4), (1.0, 1.0)]);
        close(m(&c, 0.05), 0.1);
        close(m(&c, 0.1), 0.1);
        close(m(&c, 0.55), 0.7);
        // Three points at one voltage: the lowest multiple at the voltage.
        let c = characteristic(&[(0.0, 0.2), (0.5, 0.2), (0.5, 0.4), (0.5, 0.6), (1.0, 1.0)]);
        close(m(&c, 0.5), 0.2);
        close(m(&c, 0.75), 0.8);
        assert!(matches!(
            restraint_multiplier(&c, 0.5).unwrap().region,
            RestraintRegion::AtStep { lower, upper } if lower.multiple == 0.2 && upper.multiple == 0.6
        ));
    }

    /// A characteristic that is not proportional: (0.2, 0.3), (0.6, 0.5),
    /// (1.0, 1.0). By hand: 0.3 held below 0.2 pu; at 0.4 pu
    /// 0.3 + 0.2 x 0.5 = 0.4; at 0.7 pu 0.5 + 0.5 x 0.25 = 0.625; at
    /// 0.8 pu 0.75.
    #[test]
    fn sloped_characteristic_with_regions() {
        let c = characteristic(&[(0.2, 0.3), (0.6, 0.5), (1.0, 1.0)]);
        close(m(&c, 0.1), 0.3);
        close(m(&c, 0.4), 0.4);
        close(m(&c, 0.7), 0.625);
        close(m(&c, 0.8), 0.75);
        let p = |voltage_pu: f64, multiple: f64| RestraintPoint {
            voltage_pu,
            multiple,
        };
        assert_eq!(
            restraint_multiplier(&c, 0.1).unwrap().region,
            RestraintRegion::BelowFirstPoint { first: p(0.2, 0.3) }
        );
        assert_eq!(
            restraint_multiplier(&c, 0.6).unwrap().region,
            RestraintRegion::AtPoint { point: p(0.6, 0.5) }
        );
        assert_eq!(
            restraint_multiplier(&c, 0.7).unwrap().region,
            RestraintRegion::Between {
                lower: p(0.6, 0.5),
                upper: p(1.0, 1.0)
            }
        );
        assert_eq!(
            restraint_multiplier(&c, 1.2).unwrap().region,
            RestraintRegion::AboveLastPoint { last: p(1.0, 1.0) }
        );
        let reading = restraint_multiplier(&c, 0.7).unwrap();
        assert_eq!(reading.voltage_pu, 0.7);
    }

    #[test]
    fn multiplier_never_decreases_with_voltage_and_stays_in_range() {
        let characteristics = [
            preset("sel"),
            preset("ge-ur"),
            preset("beckwith"),
            characteristic(&[(0.0, 0.25), (0.5, 0.25), (0.5, 0.5), (0.8, 0.5), (0.8, 1.0)]),
            characteristic(&[(0.2, 0.3), (0.6, 0.5), (1.0, 1.0)]),
        ];
        for c in &characteristics {
            let mut previous = 0.0;
            for step in 0..=15_000 {
                let v = step as f64 / 10_000.0;
                let multiplier = m(c, v);
                assert!(multiplier > 0.0 && multiplier <= 1.0);
                assert!(multiplier >= previous, "decreases at {v}");
                previous = multiplier;
            }
        }
    }

    #[test]
    fn invalid_characteristics_are_typed_errors() {
        let paths = |c: &RestraintCharacteristic| -> Vec<(String, Defect)> {
            resolve_restraint(Some(c))
                .unwrap_err()
                .issues()
                .iter()
                .map(|issue| (issue.element_path().unwrap_or_default(), issue.defect))
                .collect()
        };
        // Not entered.
        let error = resolve_restraint(None).unwrap_err();
        assert!(error.is_missing_only());
        assert_eq!(
            error.issues()[0].element_path().as_deref(),
            Some("function.restraint")
        );
        let error = resolve_restraint(Some(&characteristic(&[]))).unwrap_err();
        assert!(error.is_missing_only());
        assert_eq!(
            error.issues()[0].element_path().as_deref(),
            Some("function.restraint.points")
        );
        // One point only.
        assert_eq!(
            paths(&characteristic(&[(0.5, 0.5)])),
            vec![(
                "function.restraint.points".to_string(),
                Defect::TooFewPoints {
                    found: 1,
                    required: 2
                }
            )]
        );
        // Voltage decreasing.
        assert_eq!(
            paths(&characteristic(&[(0.5, 0.2), (0.3, 0.6)])),
            vec![(
                "function.restraint.points[1].voltagePu".to_string(),
                Defect::VoltageDecreasing {
                    previous: 0.5,
                    value: 0.3
                }
            )]
        );
        // Multiple decreasing.
        assert_eq!(
            paths(&characteristic(&[(0.2, 0.8), (0.9, 0.6)])),
            vec![(
                "function.restraint.points[1].multiple".to_string(),
                Defect::MultipleDecreasing {
                    previous: 0.8,
                    value: 0.6
                }
            )]
        );
        // Values outside their ranges and not finite.
        let found = paths(&characteristic(&[
            (-0.1, 0.5),
            (0.2, 0.0),
            (0.3, 1.2),
            (1.6, 1.0),
            (f64::NAN, 1.0),
            (1.0, f64::INFINITY),
        ]));
        let has = |path: &str| found.iter().any(|(p, _)| p == path);
        assert!(has("function.restraint.points[0].voltagePu"));
        assert!(has("function.restraint.points[1].multiple"));
        assert!(has("function.restraint.points[2].multiple"));
        assert!(has("function.restraint.points[3].voltagePu"));
        assert!(has("function.restraint.points[4].voltagePu"));
        assert!(has("function.restraint.points[5].multiple"));
        // The voltage argument.
        let c = preset("sel");
        for bad in [-0.01, f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            let error = restraint_multiplier(&c, bad).unwrap_err();
            assert_eq!(error.issues()[0].input, CurveInput::VoltagePu);
        }
        // A very high voltage is not an error: the last multiple is held.
        close(m(&c, 1e6), 1.0);
    }

    #[test]
    fn ranges_are_those_of_the_catalogue() {
        let specs = field_specs();
        let range_of = |path: &str| -> ValueRange {
            let spec = specs
                .iter()
                .find(|spec| spec.scope == FieldScope::Element && spec.path == path)
                .unwrap_or_else(|| panic!("no field rule for {path}"));
            ValueRange {
                min: spec.min,
                min_inclusive: spec.min_inclusive,
                max: spec.max,
                max_inclusive: spec.max_inclusive,
            }
        };
        assert_eq!(
            range_of("function.restraint.points[].voltagePu"),
            RESTRAINT_VOLTAGE_RANGE
        );
        assert_eq!(
            range_of("function.restraint.points[].multiple"),
            RESTRAINT_MULTIPLE_RANGE
        );
    }
}
