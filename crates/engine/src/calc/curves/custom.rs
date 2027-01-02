//! Custom time curves: points entered by the user, read by the rules of
//! architecture 14.1.

use crate::calc::compare::{standing, Standing};
use crate::calc::math;
use crate::model::CurvePoint;

use super::error::{Coordinate, CurveError, CurveInput, CurveIssue, Defect, Issues, ValueRange};

/// Multiple of pickup above which the first point of a custom curve raises
/// `custom-curve-starts-above-pickup` (architecture 14.1, rule 1): the
/// warning is raised when the first multiple is greater than this value.
const START_WARNING_MULTIPLE: f64 = 1.1;
/// Range of the multiple of a point of `points` and of `pointsLower`
/// (catalogue): greater than 1, at most 1000.
const MULTIPLE_RANGE: ValueRange = ValueRange::above(1.0).up_to(1000.0);
/// Range of the time of a point of `points` and of `pointsLower`, seconds
/// (catalogue): greater than 0, at most 1 000 000.
const TIME_RANGE: ValueRange = ValueRange::POSITIVE.up_to(1_000_000.0);

/// How a custom curve was read at a multiple of pickup (architecture 14.1).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum CustomReading {
    /// The multiple is below the first point: the time of the first point
    /// is held (rule 1). The read is outside the entered points.
    BelowFirstPoint {
        /// The first point of the list (multiple of pickup, seconds).
        first: CurvePoint,
    },
    /// The multiple is the multiple of an entered point: its time.
    AtPoint {
        /// Position of the point in the list, counted from 0.
        index: usize,
        /// The point (multiple of pickup, seconds).
        point: CurvePoint,
    },
    /// The multiple lies between two consecutive points: a straight line
    /// between them on log-log axes.
    Between {
        /// Position of `lower` in the list, counted from 0.
        lower_index: usize,
        /// The point below the multiple (multiple of pickup, seconds).
        lower: CurvePoint,
        /// The point above the multiple (multiple of pickup, seconds).
        upper: CurvePoint,
    },
    /// The multiple is above the last point: the element is taken to
    /// operate without delay, 0 s (rule 2). The read is outside the
    /// entered points.
    AboveLastPoint {
        /// The last point of the list (multiple of pickup, seconds).
        last: CurvePoint,
    },
}

impl CustomReading {
    /// True when the read was above the last point, the condition of
    /// `custom-curve-too-short` (architecture 14.1, rule 2).
    pub fn is_above_last_point(&self) -> bool {
        matches!(self, Self::AboveLastPoint { .. })
    }
}

/// A valid list of points of a custom time curve (architecture 14.1 and
/// 19.3, items 4 and 9): at least one point, multiples of pickup greater
/// than 1, at most 1000 and strictly increasing, times in seconds greater
/// than 0, at most 1 000 000 and not increasing.
#[derive(Debug, Clone, PartialEq)]
pub struct CustomCurve {
    points: Vec<CurvePoint>,
    first: CurvePoint,
    last: CurvePoint,
}

impl CustomCurve {
    /// Checks `points` against the rule of architecture 19.3 for custom
    /// curves. `input` is the list they were read from
    /// ([`CurveInput::Points`] or [`CurveInput::PointsLower`]) and is named
    /// in the issues. A list without a point is a list that is not entered
    /// (architecture 19.3, item 3): a missing input. Every other violation
    /// is an invalid input naming the point and its coordinate.
    pub(super) fn new(points: &[CurvePoint], input: CurveInput) -> Result<Self, CurveError> {
        let (Some(first), Some(last)) = (points.first().copied(), points.last().copied()) else {
            return Err(CurveError::of(input, Defect::Missing));
        };
        let mut issues = Issues::new();
        for (index, point) in points.iter().enumerate() {
            if let Err(defect) = super::error::check_value(point.multiple, MULTIPLE_RANGE) {
                issues.push(CurveIssue::at_point(
                    input,
                    index,
                    Some(Coordinate::Multiple),
                    defect,
                ));
            }
            if let Err(defect) = super::error::check_value(point.time_s, TIME_RANGE) {
                issues.push(CurveIssue::at_point(
                    input,
                    index,
                    Some(Coordinate::TimeS),
                    defect,
                ));
            }
        }
        for (index, pair) in points.windows(2).enumerate() {
            let [previous, point] = pair else { continue };
            if previous.multiple.is_finite()
                && point.multiple.is_finite()
                && point.multiple <= previous.multiple
            {
                issues.push(CurveIssue::at_point(
                    input,
                    index + 1,
                    Some(Coordinate::Multiple),
                    Defect::MultipleNotIncreasing {
                        previous: previous.multiple,
                        value: point.multiple,
                    },
                ));
            }
            if previous.time_s.is_finite()
                && point.time_s.is_finite()
                && point.time_s > previous.time_s
            {
                issues.push(CurveIssue::at_point(
                    input,
                    index + 1,
                    Some(Coordinate::TimeS),
                    Defect::TimeIncreasing {
                        previous: previous.time_s,
                        value: point.time_s,
                    },
                ));
            }
        }
        issues.finish(
            Some(Self {
                points: points.to_vec(),
                first,
                last,
            }),
            input,
        )
    }

    /// The points, in increasing order of multiple. Never empty.
    pub fn points(&self) -> &[CurvePoint] {
        &self.points
    }

    /// The point with the lowest multiple of pickup.
    pub fn first(&self) -> CurvePoint {
        self.first
    }

    /// The point with the highest multiple of pickup.
    pub fn last(&self) -> CurvePoint {
        self.last
    }

    /// True when the first point is above 1.1 times pickup, the condition
    /// of `custom-curve-starts-above-pickup` (architecture 14.1, rule 1).
    /// The two are entered values, compared as entered.
    pub(super) fn starts_above_pickup(&self) -> bool {
        self.first.multiple > START_WARNING_MULTIPLE
    }

    /// Time in seconds at a finite `multiple` of pickup by the rules of
    /// architecture 14.1, and how it was read: the time of the first
    /// point at every multiple below it (the caller decides whether a
    /// multiple at or below 1 operates at all), straight lines on log-log
    /// axes between the points, 0 s above the last point.
    ///
    /// Accuracy: on a segment from `(M1, t1)` to `(M2, t2)` a relative
    /// change `e` of the multiple changes the time by the factor
    /// `(t2 / t1)^(e / ln(M2 / M1))`. Where two multiples differ by less
    /// than about one part in 10^6 (a segment that is almost vertical),
    /// one unit in the last place of the current entered already moves
    /// the time by more than its last places, and the time read is known
    /// no better than that: double precision from the inputs on
    /// (architecture 9.4) cannot give more. The result stays between the
    /// times of the two points and never rises with the multiple.
    pub(super) fn read(&self, multiple: f64) -> (f64, CustomReading) {
        if multiple < self.first.multiple {
            return (
                self.first.time_s,
                CustomReading::BelowFirstPoint { first: self.first },
            );
        }
        // Above the last point the time drops to 0 s, so the comparison
        // with it decides: it is that of architecture 10.2. The quotient
        // of two currents can come out a binary place above the multiple
        // it equals, and is then at the point, not above it.
        match standing(multiple, self.last.multiple) {
            Standing::Above => {
                return (0.0, CustomReading::AboveLastPoint { last: self.last });
            }
            Standing::Equal => {
                return (
                    self.last.time_s,
                    CustomReading::AtPoint {
                        index: self.points.len().saturating_sub(1),
                        point: self.last,
                    },
                );
            }
            Standing::Below => {}
        }
        // Number of points at or below the multiple: at least one here.
        let count = self
            .points
            .partition_point(|point| point.multiple <= multiple);
        let lower_index = count.saturating_sub(1);
        let lower = self.points.get(lower_index).copied().unwrap_or(self.first);
        if lower.multiple == multiple {
            return (
                lower.time_s,
                CustomReading::AtPoint {
                    index: lower_index,
                    point: lower,
                },
            );
        }
        let upper = self.points.get(count).copied().unwrap_or(self.last);
        (
            log_log(lower, upper, multiple),
            CustomReading::Between {
                lower_index,
                lower,
                upper,
            },
        )
    }
}

/// Time in seconds on the straight line through `lower` and `upper` on
/// log-log axes, at a `multiple` between theirs:
/// `ln t = ln t1 + (ln t2 - ln t1) x ln(M / M1) / ln(M2 / M1)`. The result
/// is kept between the two times, so that the curve never rises with the
/// multiple because of rounding.
fn log_log(lower: CurvePoint, upper: CurvePoint, multiple: f64) -> f64 {
    let span = math::ln(upper.multiple / lower.multiple);
    if span.is_nan() || span <= 0.0 {
        // The two multiples are so close that their ratio rounds to 1: the
        // faster of the two times is used.
        return upper.time_s.min(lower.time_s);
    }
    let fraction = math::ln(multiple / lower.multiple) / span;
    let log_time_ratio = math::ln(upper.time_s) - math::ln(lower.time_s);
    let time = lower.time_s * math::exp(fraction * log_time_ratio);
    time.max(upper.time_s).min(lower.time_s)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::{field_specs, FieldScope};

    fn point(multiple: f64, time_s: f64) -> CurvePoint {
        CurvePoint { time_s, multiple }
    }

    /// The ranges applied to the points are the hard ranges of the
    /// catalogue (architecture 19.3, item 9), the same for `points` and
    /// `pointsLower`: a value the catalogue refuses is never used and a
    /// value it accepts is never refused.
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
        for list in ["points", "pointsLower"] {
            assert_eq!(
                range_of(&format!("function.curve.{list}[].multiple")),
                MULTIPLE_RANGE
            );
            assert_eq!(
                range_of(&format!("function.curve.{list}[].timeS")),
                TIME_RANGE
            );
        }
        // The bounds are inside the ranges, the next numbers are not: a
        // multiple of 1000 and a time of 1 000 000 s are accepted.
        let above = |value: f64| f64::from_bits(value.to_bits() + 1);
        assert!(CustomCurve::new(&[point(1000.0, 1_000_000.0)], CurveInput::Points).is_ok());
        for (bad, coordinate) in [
            (point(above(1000.0), 5.0), Coordinate::Multiple),
            (point(2.0, above(1_000_000.0)), Coordinate::TimeS),
        ] {
            let error = CustomCurve::new(&[bad], CurveInput::Points).unwrap_err();
            let [issue] = error.issues() else {
                panic!("one issue expected: {error}");
            };
            assert_eq!(issue.coordinate, Some(coordinate));
            assert!(matches!(issue.defect, Defect::OutOfRange { .. }));
        }
    }

    fn curve(points: &[(f64, f64)]) -> CustomCurve {
        let points: Vec<CurvePoint> = points.iter().map(|&(m, t)| point(m, t)).collect();
        CustomCurve::new(&points, CurveInput::Points).expect("valid points")
    }

    fn close(actual: f64, expected: f64) {
        let scale = expected.abs().max(1e-300);
        assert!(
            ((actual - expected) / scale).abs() < 1e-12,
            "actual {actual}, expected {expected}"
        );
    }

    #[test]
    fn empty_list_is_a_missing_input() {
        let error = CustomCurve::new(&[], CurveInput::PointsLower).unwrap_err();
        assert!(error.is_missing_only());
        assert_eq!(error.issues().len(), 1);
        assert_eq!(
            error.issues()[0].path().as_deref(),
            Some("function.curve.pointsLower")
        );
    }

    #[test]
    fn invalid_points_are_named_with_index_and_coordinate() {
        // Unsorted, duplicate, non-positive and non-finite values.
        let points = [
            point(2.0, 10.0),
            point(1.5, 12.0),          // multiple not increasing; time increasing
            point(1.5, 12.0),          // duplicate multiple
            point(1.0, 5.0),           // multiple not greater than 1
            point(4.0, 0.0),           // time not positive
            point(5.0, -1.0),          // time negative
            point(f64::NAN, 1.0),      // multiple not finite
            point(8.0, f64::INFINITY), // time not finite
        ];
        let error = CustomCurve::new(&points, CurveInput::Points).unwrap_err();
        assert!(!error.is_missing_only());
        let paths: Vec<(String, Defect)> = error
            .issues()
            .iter()
            .map(|issue| (issue.path().unwrap_or_default(), issue.defect))
            .collect();
        let has = |path: &str, test: &dyn Fn(&Defect) -> bool| {
            paths.iter().any(|(p, d)| p == path && test(d))
        };
        assert!(has("function.curve.points[1].multiple", &|d| matches!(
            d,
            Defect::MultipleNotIncreasing { previous, value } if *previous == 2.0 && *value == 1.5
        )));
        assert!(has("function.curve.points[1].timeS", &|d| matches!(
            d,
            Defect::TimeIncreasing { previous, value } if *previous == 10.0 && *value == 12.0
        )));
        assert!(has("function.curve.points[2].multiple", &|d| matches!(
            d,
            Defect::MultipleNotIncreasing { .. }
        )));
        assert!(has("function.curve.points[3].multiple", &|d| matches!(
            d,
            Defect::OutOfRange { value, .. } if *value == 1.0
        )));
        assert!(has("function.curve.points[4].timeS", &|d| matches!(
            d,
            Defect::OutOfRange { value, .. } if *value == 0.0
        )));
        assert!(has("function.curve.points[5].timeS", &|d| matches!(
            d,
            Defect::OutOfRange { value, .. } if *value == -1.0
        )));
        assert!(has("function.curve.points[6].multiple", &|d| matches!(
            d,
            Defect::NotFinite
        )));
        assert!(has("function.curve.points[7].timeS", &|d| matches!(
            d,
            Defect::NotFinite
        )));
        // Every message is plain text without a non-finite number in a
        // place where a value is expected to be read by a person.
        assert!(!error.to_string().is_empty());
    }

    #[test]
    fn equal_times_are_allowed_and_equal_multiples_are_not() {
        assert!(CustomCurve::new(&[point(2.0, 5.0), point(3.0, 5.0)], CurveInput::Points).is_ok());
        assert!(CustomCurve::new(&[point(2.0, 5.0), point(2.0, 4.0)], CurveInput::Points).is_err());
    }

    /// Expected values computed by hand:
    /// between (2, 10 s) and (4, 2.5 s) the line on log-log axes is
    /// t = 40 / M^2, so t(3) = 4.444... s and t(2 sqrt 2) = 5 s;
    /// between (4, 2.5 s) and (10, 1 s): slope ln(0.4)/ln(2.5) = -1, so
    /// t = 10 / M and t(5) = 2 s, t(8) = 1.25 s.
    #[test]
    fn reads_by_the_rules_of_section_14_1() {
        let c = curve(&[(2.0, 10.0), (4.0, 2.5), (10.0, 1.0)]);
        // Below the first point: its time is held.
        let (t, reading) = c.read(1.2);
        assert_eq!(t, 10.0);
        assert_eq!(
            reading,
            CustomReading::BelowFirstPoint {
                first: point(2.0, 10.0)
            }
        );
        assert!(!reading.is_above_last_point());
        // At the points: exactly their times.
        for (index, (m, expected)) in [(2.0, 10.0), (4.0, 2.5), (10.0, 1.0)].iter().enumerate() {
            let (t, reading) = c.read(*m);
            assert_eq!(t, *expected);
            assert_eq!(
                reading,
                CustomReading::AtPoint {
                    index,
                    point: point(*m, *expected)
                }
            );
            assert!(!reading.is_above_last_point());
        }
        // Between the points.
        close(c.read(3.0).0, 40.0 / 9.0);
        close(c.read(2.0 * 2.0_f64.sqrt()).0, 5.0);
        close(c.read(5.0).0, 2.0);
        close(c.read(8.0).0, 1.25);
        assert_eq!(
            c.read(5.0).1,
            CustomReading::Between {
                lower_index: 1,
                lower: point(4.0, 2.5),
                upper: point(10.0, 1.0)
            }
        );
        // Above the last point: 0 s, flagged.
        let (t, reading) = c.read(10.000001);
        assert_eq!(t, 0.0);
        assert!(reading.is_above_last_point());
    }

    /// CURVES-02. A multiple that equals the last point is at the point:
    /// 2.85 / 1.14 is 2.5000000000000004 in double precision, and read as
    /// above the point it would give 0 s for a curve that says 1000 s.
    #[test]
    fn a_multiple_equal_to_the_last_point_is_at_the_point() {
        let c = curve(&[(1.2, 4000.0), (2.5, 1000.0)]);
        let multiple = 2.85 / 1.14;
        assert!(multiple > 2.5);
        assert_eq!(
            c.read(multiple),
            (
                1000.0,
                CustomReading::AtPoint {
                    index: 1,
                    point: point(2.5, 1000.0)
                }
            )
        );
        assert_eq!(c.read(2.5 * (1.0 - 5e-13)).0, 1000.0);
        // A real difference is above the point.
        let (t, reading) = c.read(2.5 * (1.0 + 2e-12));
        assert_eq!(t, 0.0);
        assert!(reading.is_above_last_point());
    }

    #[test]
    fn continuous_at_the_points_and_never_rising() {
        let c = curve(&[
            (1.05, 800.0),
            (1.5, 90.0),
            (2.0, 30.0),
            (3.0, 30.0),
            (6.0, 4.0),
            (20.0, 0.35),
        ]);
        let points = c.points().to_vec();
        for (index, p) in points.iter().enumerate() {
            let below = p.multiple * (1.0 - 1e-12);
            let above = p.multiple * (1.0 + 1e-12);
            let (t_below, _) = c.read(below);
            let (t_at, _) = c.read(p.multiple);
            assert_eq!(t_at, p.time_s);
            // Continuous from below at every point.
            assert!(
                ((t_below - p.time_s) / p.time_s).abs() < 1e-9,
                "point {index}: {t_below} just below, {} at the point",
                p.time_s
            );
            // Continuous from above at every point except the last, where
            // the rule makes the time 0 s.
            let (t_above, _) = c.read(above);
            if index + 1 < points.len() {
                assert!(((t_above - p.time_s) / p.time_s).abs() < 1e-9);
            } else {
                assert_eq!(t_above, 0.0);
            }
        }
        // Never rising with the multiple, over a fine grid.
        let mut previous = f64::INFINITY;
        let steps = 20_000;
        for step in 0..=steps {
            let m = 1.01 * math::exp(math::ln(30.0 / 1.01) * (step as f64 / steps as f64));
            let (t, _) = c.read(m);
            assert!(t.is_finite() && t >= 0.0);
            assert!(
                t <= previous,
                "time rises at multiple {m}: {previous} -> {t}"
            );
            previous = t;
        }
    }

    #[test]
    fn single_point_curve() {
        let c = curve(&[(3.0, 2.0)]);
        assert_eq!(c.read(1.5).0, 2.0);
        assert_eq!(c.read(3.0).0, 2.0);
        assert_eq!(c.read(3.1).0, 0.0);
        assert!(c.starts_above_pickup());
    }

    #[test]
    fn start_warning_is_strictly_above_1_1() {
        assert!(!curve(&[(1.1, 100.0), (2.0, 10.0)]).starts_above_pickup());
        assert!(!curve(&[(1.05, 100.0), (2.0, 10.0)]).starts_above_pickup());
        assert!(curve(&[(1.1000001, 100.0), (2.0, 10.0)]).starts_above_pickup());
    }

    #[test]
    fn adjacent_multiples_do_not_produce_a_non_finite_time() {
        let m1 = 1.9999_f64;
        let m2 = f64::from_bits(m1.to_bits() + 1);
        let c = curve(&[(m1, 10.0), (m2, 1.0)]);
        for m in [m1, m2] {
            let (t, _) = c.read(m);
            assert!(t.is_finite());
        }
    }
}
