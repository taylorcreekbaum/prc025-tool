//! Restraint characteristic of a voltage-restrained overcurrent element
//! (51V-R): the pickup multiplier as a function of voltage, architecture
//! 13.1.

use crate::calc::compare::{standing, Standing};
use crate::model::{RestraintCharacteristic, RestraintPoint};

use super::error::{
    check_argument, check_value, Coordinate, CurveError, CurveInput, CurveIssue, Defect, Issues,
    ValueRange,
};

/// Range of the voltage of a restraint point, per unit of the full
/// restraint voltage (catalogue): 0 to 1.5, both included.
const VOLTAGE_RANGE: ValueRange = ValueRange::NON_NEGATIVE.up_to(1.5);
/// Range of the multiple of a restraint point (catalogue): greater than 0,
/// up to 1 included.
const MULTIPLE_RANGE: ValueRange = ValueRange::POSITIVE.up_to(1.0);
/// Smallest number of points of a restraint characteristic (architecture
/// 19.3, item 4).
const MIN_POINTS: usize = 2;

/// A valid restraint characteristic (architecture 13.1 and 19.3, item 4):
/// two points or more, voltages in per unit of the full restraint voltage
/// that do not decrease from point to point, multiples that do not
/// decrease.
#[derive(Debug, Clone, PartialEq)]
pub struct RestraintCurve {
    points: Vec<RestraintPoint>,
    first: RestraintPoint,
    last: RestraintPoint,
}

/// Checks a restraint characteristic of the model and returns it ready to
/// be read (architecture 13.1; rules of 19.3, item 4: at least two
/// points, voltages do not decrease from point to point, two points at
/// one voltage being a step, and multiples do not decrease; ranges of the
/// catalogue: voltages 0 to 1.5 per unit, multiples greater than 0 and
/// not greater than 1).
///
/// Errors: no characteristic entered (missing `function.restraint`) or no
/// point entered (missing `function.restraint.points`: a list without a
/// point is a list that is not entered); a single point (a characteristic
/// needs two: one point would be a multiplier that does not depend on the
/// voltage, read from a convention and not from the relay); a voltage or
/// multiple that is not finite or outside its range; a voltage or a
/// multiple lower than that of the point before it. Every issue about a
/// point names the point and the coordinate.
///
/// More than two points at one voltage are accepted: the multiples do not
/// decrease, so the lower multiple at the voltage is that of the first of
/// them.
pub fn resolve_restraint(
    characteristic: Option<&RestraintCharacteristic>,
) -> Result<RestraintCurve, CurveError> {
    let Some(characteristic) = characteristic else {
        return Err(CurveError::of(CurveInput::Restraint, Defect::Missing));
    };
    let input = CurveInput::RestraintPoints;
    if characteristic.points.is_empty() {
        return Err(CurveError::of(input, Defect::Missing));
    }
    let mut issues = Issues::new();
    if characteristic.points.len() < MIN_POINTS {
        issues.push(CurveIssue::new(input, Defect::TooFewPoints));
    }
    let mut points = Vec::with_capacity(characteristic.points.len());
    for (index, point) in characteristic.points.iter().enumerate() {
        // A value that cannot be used keeps its place in the list, as not
        // a number, so that it is not compared with its neighbours.
        let mut checked =
            |coordinate: Coordinate, value: f64, allowed: ValueRange| match check_value(
                value, allowed,
            ) {
                Ok(value) => value,
                Err(defect) => {
                    issues.push(CurveIssue::at_point(input, index, Some(coordinate), defect));
                    f64::NAN
                }
            };
        let voltage_pu = checked(Coordinate::VoltagePu, point.voltage_pu, VOLTAGE_RANGE);
        let multiple = checked(Coordinate::Multiple, point.multiple, MULTIPLE_RANGE);
        points.push(RestraintPoint {
            voltage_pu,
            multiple,
        });
    }
    for (index, pair) in points.windows(2).enumerate() {
        let [previous, point] = pair else { continue };
        if point.voltage_pu < previous.voltage_pu {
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
        if point.multiple < previous.multiple {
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
    let curve = points
        .first()
        .copied()
        .zip(points.last().copied())
        .map(|(first, last)| RestraintCurve {
            points,
            first,
            last,
        });
    issues.finish(curve, input)
}

impl RestraintCurve {
    /// The points, in the order entered: voltages not decreasing.
    pub fn points(&self) -> &[RestraintPoint] {
        &self.points
    }

    /// The pickup multiplier `m` at the voltage `voltage_pu = V / V_full`,
    /// per unit of the full restraint voltage (architecture 13.1):
    /// piecewise linear through the points, the first and the last
    /// multiple held outside them, the lower multiple at a step. The
    /// result is greater than 0 and not greater than 1; the effective
    /// pickup is `m x I_pickup`.
    ///
    /// Whether the voltage lies at a point is decided by the equality
    /// rule of architecture 10.2: `V / V_full` of two typed values is at
    /// the step when the exact quotient is, whatever the last binary
    /// place of the division. Because the multiples do not decrease with
    /// the voltage, the lower multiple at a step is that of the first
    /// point entered there, and `m` never decreases as the voltage rises.
    ///
    /// Errors: `voltage_pu` not finite or negative.
    pub fn multiplier_at(&self, voltage_pu: f64) -> Result<f64, CurveError> {
        let voltage_pu =
            check_argument(CurveInput::VoltagePu, voltage_pu, ValueRange::NON_NEGATIVE)?;
        // The last point below the voltage, then the first point at it or
        // above it.
        let mut below: Option<RestraintPoint> = None;
        for point in &self.points {
            match standing(voltage_pu, point.voltage_pu) {
                Standing::Above => below = Some(*point),
                Standing::Equal => return Ok(point.multiple),
                Standing::Below => {
                    return Ok(match below {
                        Some(lower) => on_the_line(lower, *point, voltage_pu),
                        None => self.first.multiple,
                    })
                }
            }
        }
        Ok(self.last.multiple)
    }
}

/// The multiple at `voltage_pu` on the straight line from `lower` to
/// `upper`. The voltage lies between the two points by the rule of
/// architecture 10.2, at least one part in 10^12 of its voltage away from
/// each. The fraction is therefore above 0 and below 1 by far more than
/// the rounding of the arithmetic, and the result lies between the two
/// multiples without being limited to them.
fn on_the_line(lower: RestraintPoint, upper: RestraintPoint, voltage_pu: f64) -> f64 {
    let fraction = (voltage_pu - lower.voltage_pu) / (upper.voltage_pu - lower.voltage_pu);
    lower.multiple + (upper.multiple - lower.multiple) * fraction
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
        resolve_restraint(Some(characteristic))
            .unwrap()
            .multiplier_at(voltage_pu)
            .unwrap()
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
        }
    }

    /// CURVES-02, the voltage: an option voltage of 11.88 kV on a full
    /// restraint voltage of 13.2 kV is 0.9 per unit exactly, the step of
    /// the GE presets, where the lower multiple 0.9 applies. The division
    /// gives 0.9000000000000001 in binary, which is not above the step.
    #[test]
    fn a_voltage_equal_to_the_step_voltage_takes_the_lower_multiple() {
        let v = 11.88 / 13.2;
        assert!(v > 0.9);
        assert_eq!(m(&preset("ge-ur"), v), 0.9);
        // The same from below: 12.42 kV on 13.8 kV is 0.8999999999999999.
        let v = 12.42 / 13.8;
        assert!(v < 0.9);
        assert_eq!(m(&preset("ge-ur"), v), 0.9);
        // One part in 10^9 above the step is above it.
        assert_eq!(m(&preset("ge-ur"), 0.9 * (1.0 + 1e-9)), 1.0);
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
        // Three points at one voltage: the lowest multiple at the voltage,
        // the line above it from the highest: 0.6 + 0.4 x 0.5 = 0.8.
        let c = characteristic(&[(0.0, 0.2), (0.5, 0.2), (0.5, 0.4), (0.5, 0.6), (1.0, 1.0)]);
        close(m(&c, 0.5), 0.2);
        close(m(&c, 0.75), 0.8);
    }

    /// A characteristic that is not proportional: (0.2, 0.3), (0.6, 0.5),
    /// (1.0, 1.0). By hand: 0.3 held below 0.2 pu; at 0.4 pu
    /// 0.3 + 0.2 x 0.5 = 0.4; at 0.6 pu the point; at 0.7 pu
    /// 0.5 + 0.5 x 0.25 = 0.625; at 0.8 pu 0.75; 1.0 held above 1.0 pu.
    #[test]
    fn sloped_characteristic() {
        let c = characteristic(&[(0.2, 0.3), (0.6, 0.5), (1.0, 1.0)]);
        close(m(&c, 0.1), 0.3);
        close(m(&c, 0.4), 0.4);
        assert_eq!(m(&c, 0.6), 0.5);
        close(m(&c, 0.7), 0.625);
        close(m(&c, 0.8), 0.75);
        assert_eq!(m(&c, 1.2), 1.0);
    }

    /// Architecture 19.3, item 4: a restraint characteristic has at least
    /// two points. One point would be a multiplier that does not depend on
    /// the voltage, 1.0 at every voltage for the point (1.0, 1.0), which
    /// is no restraint and favours the comparison at the option's voltage:
    /// it is refused by name. A list without a point is not entered.
    #[test]
    fn one_point_is_no_characteristic() {
        for point in [(1.0, 1.0), (0.5, 0.4)] {
            let error = resolve_restraint(Some(&characteristic(&[point]))).unwrap_err();
            assert!(!error.is_missing_only());
            assert_eq!(
                error.issues(),
                [CurveIssue::new(
                    CurveInput::RestraintPoints,
                    Defect::TooFewPoints
                )]
            );
            assert_eq!(
                error.issues()[0].path().as_deref(),
                Some("function.restraint.points")
            );
        }
        let error = resolve_restraint(Some(&characteristic(&[]))).unwrap_err();
        assert!(error.is_missing_only());
        // Two points are a characteristic, also two at one voltage (a
        // step): 0.25 below 0.8 pu and at it, 1.0 above.
        let step = characteristic(&[(0.8, 0.25), (0.8, 1.0)]);
        assert_eq!(m(&step, 0.5), 0.25);
        assert_eq!(m(&step, 0.8), 0.25);
        assert_eq!(m(&step, 0.9), 1.0);
    }

    #[test]
    fn multiplier_never_decreases_with_voltage_and_stays_in_range() {
        let characteristics = [
            preset("sel"),
            preset("ge-ur"),
            preset("beckwith"),
            characteristic(&[(0.0, 0.25), (0.5, 0.25), (0.5, 0.5), (0.8, 0.5), (0.8, 1.0)]),
            characteristic(&[(0.2, 0.3), (0.6, 0.5), (1.0, 1.0)]),
            characteristic(&[(0.7, 0.7), (0.7, 0.7)]),
        ];
        for c in &characteristics {
            let mut previous = 0.0;
            for step in 0..=15_000 {
                let v = f64::from(step) / 10_000.0;
                let multiplier = m(c, v);
                assert!(multiplier > 0.0 && multiplier <= 1.0);
                assert!(multiplier >= previous, "decreases at {v}");
                previous = multiplier;
            }
        }
    }

    /// CURVES-C08. On a line between two points the multiplier lies
    /// between their two multiples, also at the voltages closest to a
    /// point that are not at it by the rule of 10.2, on segments that are
    /// short, nearly flat or far from 1: nothing limits the result to the
    /// two multiples, and nothing has to.
    #[test]
    fn the_line_stays_between_its_two_points() {
        let next =
            |value: f64, steps: i64| f64::from_bits(value.to_bits().wrapping_add_signed(steps));
        let segments = [
            ((0.2, 0.3), (0.6, 0.5)),
            ((0.0, 0.25), (1.0, 1.0)),
            ((0.5, 0.999_999_999_999_999_9), (0.9, 1.0)),
            ((0.5, 0.4), (0.500_000_000_01, 0.9)),
            ((0.7, 0.123_456_789), (0.700_001, 0.123_456_789_000_000_02)),
            ((1e-9, 1e-9), (1.5, 1.0)),
            ((0.3, 0.1), (1.2, 0.3)),
            ((0.9, 0.5), (1.0, 0.5)),
        ];
        for (lower, upper) in segments {
            let c = characteristic(&[lower, upper]);
            // As far inside the segment as the rule of 10.2 asks, and the
            // numbers around those places.
            let near_upper = upper.0 * (1.0 - 1e-12);
            let near_lower = lower.0 * (1.0 + 1e-12);
            let middle = (lower.0 + upper.0) / 2.0;
            let mut read_on_the_line = 0;
            for base in [near_lower, middle, near_upper] {
                for steps in -3..=3 {
                    if base == 0.0 && steps < 0 {
                        // No number below 0.
                        continue;
                    }
                    let v = next(base, steps);
                    let multiplier = m(&c, v);
                    assert!(
                        multiplier >= lower.1 && multiplier <= upper.1,
                        "{lower:?} to {upper:?} at {v}: {multiplier}"
                    );
                    if multiplier > lower.1 && multiplier < upper.1 {
                        read_on_the_line += 1;
                    }
                }
            }
            // The middle of a segment that is not flat is strictly between.
            if upper.1 > next(lower.1, 1) {
                assert!(read_on_the_line >= 7, "{lower:?} to {upper:?}");
            }
        }
    }

    /// CURVES-06. A voltage entered as -0.0 is 0.
    #[test]
    fn negative_zero_is_read_as_zero() {
        let curve = resolve_restraint(Some(&characteristic(&[(-0.0, 0.5), (1.0, 1.0)]))).unwrap();
        assert_eq!(curve.points()[0].voltage_pu.to_bits(), 0.0_f64.to_bits());
        assert_eq!(curve.multiplier_at(-0.0).unwrap(), 0.5);
    }

    #[test]
    fn invalid_characteristics_are_typed_errors() {
        let paths = |c: &RestraintCharacteristic| -> Vec<(String, Defect)> {
            resolve_restraint(Some(c))
                .unwrap_err()
                .issues()
                .iter()
                .map(|issue| (issue.path().unwrap_or_default(), issue.defect))
                .collect()
        };
        // Not entered.
        let error = resolve_restraint(None).unwrap_err();
        assert!(error.is_missing_only());
        assert_eq!(
            error.issues()[0].path().as_deref(),
            Some("function.restraint")
        );
        let error = resolve_restraint(Some(&characteristic(&[]))).unwrap_err();
        assert!(error.is_missing_only());
        assert_eq!(
            error.issues()[0].path().as_deref(),
            Some("function.restraint.points")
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
        // Values outside their ranges and not finite, one issue each.
        let found = paths(&characteristic(&[
            (-0.1, 0.5),
            (0.2, 0.0),
            (0.3, 1.2),
            (1.6, 1.0),
            (f64::NAN, 1.0),
            (1.0, f64::INFINITY),
        ]));
        assert_eq!(
            found.iter().map(|(p, _)| p.as_str()).collect::<Vec<_>>(),
            vec![
                "function.restraint.points[0].voltagePu",
                "function.restraint.points[1].multiple",
                "function.restraint.points[2].multiple",
                "function.restraint.points[3].voltagePu",
                "function.restraint.points[4].voltagePu",
                "function.restraint.points[5].multiple",
            ]
        );
        // The voltage argument.
        let c = resolve_restraint(Some(&preset("sel"))).unwrap();
        for bad in [-0.01, f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            let error = c.multiplier_at(bad).unwrap_err();
            assert_eq!(error.issues()[0].input, CurveInput::VoltagePu);
        }
        // A very high voltage is not an error: the last multiple is held.
        assert_eq!(c.multiplier_at(1e6).unwrap(), 1.0);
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
            VOLTAGE_RANGE
        );
        assert_eq!(
            range_of("function.restraint.points[].multiple"),
            MULTIPLE_RANGE
        );
    }
}
