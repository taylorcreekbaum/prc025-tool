//! Sampling of time-current curves for the time-current plot: architecture
//! 17.5, with the reading rules of 14.1 and 14.2.

use super::custom::CustomCurve;
use super::error::{
    check_argument, finite_result, CurveError, CurveInput, CurveIssue, Defect, Issues, ValueRange,
};
use super::inverse::bisect;
use super::math;
use super::time::{CurveLaw, ResolvedCurve, FIRST_MULTIPLE_ABOVE_PICKUP};
use super::tolerance::{FastestBasis, FastestCharacteristic};

/// Largest number of base points of a sampling.
pub const MAX_BASE_POINTS: usize = 10_000;
/// Number of times an interval between two base points can be halved by
/// the refinement.
const MAX_REFINEMENT_DEPTH: u32 = 8;
/// Largest number of points of a sampled curve; the refinement stops
/// adding points when it is reached.
const MAX_SAMPLE_POINTS: usize = 20_000;

/// The range and density of a sampling (architecture 17.5).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SampleGrid {
    /// First multiple of the pickup the series is drawn with; greater
    /// than 1.
    pub from_multiple: f64,
    /// Last multiple of that pickup; greater than `from_multiple`.
    pub to_multiple: f64,
    /// Number of points of an inverse curve, equally spaced in `log(I)`
    /// from `from_multiple` to `to_multiple`; 2 to [`MAX_BASE_POINTS`].
    pub base_points: usize,
    /// Lowest time drawn, seconds, greater than 0. A faster part of the
    /// curve, down to 0 s, is drawn at this time.
    pub min_time_s: f64,
    /// Highest time drawn, seconds, greater than `min_time_s`. A slower
    /// part of the curve is not drawn.
    pub max_time_s: f64,
    /// `None`: the base points only. `Some(d)`: between two consecutive
    /// points further points are added, halving the interval in `log(I)`,
    /// until the straight line between neighbours on log-log axes is
    /// within `d` of the curve in `ln(t)` at the middle of every interval
    /// (0.01 is 1 % of the time). The base points are kept.
    ///
    /// RULE-GAP: architecture 17.5 fixes an inverse curve at 60 currents
    /// equally spaced in `log(I)`. Near pickup the curve bends so sharply
    /// on log-log axes that straight lines between those points lie up to
    /// 16 % above it (IEEE very inverse between 1.03 and 1.096 times
    /// pickup). [`SampleGrid::PLOT`] is the rule as written, without
    /// refinement; the refinement is offered for the layer above to
    /// choose. It affects the drawing only, never a verdict.
    pub refinement: Option<f64>,
}

impl SampleGrid {
    /// The sampling of architecture 17.5: 60 currents equally spaced in
    /// `log(I)` from 1.03 to 40 times the pickup, times from 0.01 s to
    /// 1000 s, no refinement.
    pub const PLOT: Self = Self {
        from_multiple: 1.03,
        to_multiple: 40.0,
        base_points: 60,
        min_time_s: 0.01,
        max_time_s: 1000.0,
        refinement: None,
    };

    /// Refinement tolerance used by [`SampleGrid::refined`]: 0.01 in
    /// `ln(t)`, 1 % of the time.
    pub const DEFAULT_REFINEMENT: f64 = 0.01;

    /// The same sampling with points added where the curve bends, to
    /// [`SampleGrid::DEFAULT_REFINEMENT`].
    pub const fn refined(self) -> Self {
        Self {
            refinement: Some(Self::DEFAULT_REFINEMENT),
            ..self
        }
    }

    fn check(&self) -> Result<(), CurveError> {
        let mut issues = Issues::new();
        let from = issues.checked(
            CurveInput::SampleFromMultiple,
            self.from_multiple,
            ValueRange::above(1.0),
        );
        let to = issues.checked(
            CurveInput::SampleToMultiple,
            self.to_multiple,
            ValueRange::above(1.0),
        );
        if let (Some(from), Some(to)) = (from, to) {
            if to <= from {
                issues.push(CurveIssue::new(
                    CurveInput::SampleToMultiple,
                    Defect::NotAboveStart {
                        start: from,
                        value: to,
                    },
                ));
            }
        }
        if self.base_points < 2 || self.base_points > MAX_BASE_POINTS {
            issues.push(CurveIssue::new(
                CurveInput::SampleBasePoints,
                Defect::OutOfRange {
                    value: self.base_points as f64,
                    allowed: ValueRange::at_least(2.0).up_to(MAX_BASE_POINTS as f64),
                },
            ));
        }
        let min = issues.checked(
            CurveInput::SampleMinTime,
            self.min_time_s,
            ValueRange::POSITIVE,
        );
        let max = issues.checked(
            CurveInput::SampleMaxTime,
            self.max_time_s,
            ValueRange::POSITIVE,
        );
        if let (Some(min), Some(max)) = (min, max) {
            if max <= min {
                issues.push(CurveIssue::new(
                    CurveInput::SampleMaxTime,
                    Defect::NotAboveStart {
                        start: min,
                        value: max,
                    },
                ));
            }
        }
        if let Some(refinement) = self.refinement {
            issues.checked(
                CurveInput::SampleRefinement,
                refinement,
                ValueRange::POSITIVE,
            );
        }
        issues.finish(Some(()), CurveInput::SampleFromMultiple)
    }
}

/// A point of a sampled curve.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SamplePoint {
    /// Current, in the unit of the pickup the curve was sampled with (in
    /// the engine: primary amperes at the relay location).
    pub current: f64,
    /// Time in seconds, between the lowest and the highest time of the
    /// sampling.
    pub time_s: f64,
}

/// A time-current curve as a list of points to be joined by straight
/// lines on log-log axes (architecture 17.5). Every number is finite.
#[derive(Debug, Clone, PartialEq)]
pub struct SampledCurve {
    /// Ordered by current, not decreasing; times not increasing. Two
    /// consecutive points with the same current are a vertical line.
    pub points: Vec<SamplePoint>,
    /// True when a part of the curve inside the range of currents is
    /// slower than the highest time and is therefore not drawn. The first
    /// point is then where the curve passes the highest time. With no
    /// point at all, the whole curve is slower than the highest time.
    pub cut_at_max_time: bool,
    /// True when a part of the curve inside the range of currents is
    /// faster than the lowest time, down to operation without delay, and
    /// is drawn at the lowest time.
    pub raised_to_min_time: bool,
}

/// Samples the nominal curve for the pickup `pickup` (any one unit of
/// current; in the engine primary amperes at the relay location), by the
/// rules of architecture 17.5:
///
/// - an inverse curve at `grid.base_points` currents equally spaced in
///   `log(I)` from `from_multiple` to `to_multiple` times the pickup;
/// - a `custom` curve by its points, with a horizontal line at the time of
///   the first point from `from_multiple` times the pickup to the first
///   point and a vertical line from the last point down to the lowest
///   time (architecture 14.1);
/// - a definite-time or instantaneous element as a vertical line at the
///   pickup from the highest time down to its delay and a horizontal line
///   from there to `to_multiple` times the pickup.
///
/// The same function gives the `upperTolerance` series (pass the highest
/// pickup) and the `atOptionVoltage` series of a 51V-R element (pass the
/// effective pickup).
///
/// Errors: an invalid `grid`; `pickup` not finite or not greater than 0;
/// a current that is not representable.
pub fn sample_nominal(
    curve: &ResolvedCurve,
    pickup: f64,
    grid: &SampleGrid,
) -> Result<SampledCurve, CurveError> {
    grid.check()?;
    let pickup = check_argument(CurveInput::Pickup, pickup, ValueRange::POSITIVE)?;
    match curve.law() {
        CurveLaw::DefiniteTime { delay_s } => step(pickup, *delay_s, grid),
        CurveLaw::Points { nominal, .. } => {
            let time = |multiple: f64| nominal.read(multiple).0;
            custom(
                nominal,
                grid.from_multiple,
                grid.to_multiple,
                pickup,
                &time,
                grid,
            )
        }
        CurveLaw::InversePower { .. } | CurveLaw::Rational { .. } | CurveLaw::I2t { .. } => {
            let time = |multiple: f64| {
                curve
                    .time_above_pickup(multiple.max(FIRST_MULTIPLE_ABOVE_PICKUP))
                    .0
            };
            let knots = log_grid(grid.from_multiple, grid.to_multiple, grid.base_points);
            trace(&knots, pickup, &time, false, grid)
        }
    }
}

/// Samples the fastest characteristic of an element (architecture 14.2)
/// for the `lowerTolerance` series of architecture 17.5: the curve drawn
/// with the lowest pickup `I_low` and the fastest time. The range of
/// currents is `from_multiple` to `to_multiple` times `I_low`. The shapes
/// are those of [`sample_nominal`]; with `pointsLower` the horizontal line
/// at the time of its first point starts at `from_multiple` times `I_low`
/// and the points are at their multiples of `I_pickup`.
///
/// RULE-GAP: architecture 17.5 gives the range of an inverse curve as
/// 1.03 to 40 times "the pickup" and says that the `lowerTolerance`
/// series is drawn with the lowest pickup. Read here as 1.03 to 40 times
/// `I_low`, so that the series shows the part between `I_low` and the
/// setting, where the fastest characteristic operates and the nominal one
/// does not. It affects the drawing only.
///
/// Errors: an invalid `grid`; a current that is not representable.
pub fn sample_fastest(
    fastest: &FastestCharacteristic,
    grid: &SampleGrid,
) -> Result<SampledCurve, CurveError> {
    grid.check()?;
    let lowest = fastest.lowest_pickup().current;
    let pickup = fastest.pickup();
    let margin = fastest.margin();
    let curve = fastest.curve();
    if let FastestBasis::LowerPoints { lower } = fastest.basis() {
        // Positions in multiples of the pickup setting, in which
        // `pointsLower` is entered.
        let from = check_argument(
            CurveInput::Pickup,
            grid.from_multiple * lowest / pickup,
            ValueRange::POSITIVE,
        )?;
        let to = check_argument(
            CurveInput::Pickup,
            grid.to_multiple * lowest / pickup,
            ValueRange::POSITIVE,
        )?;
        let time = |multiple: f64| lower.read(multiple).0;
        return custom(lower, from, to, pickup, &time, grid);
    }
    match curve.law() {
        CurveLaw::DefiniteTime { delay_s } => step(lowest, margin.fastest(*delay_s), grid),
        CurveLaw::Points { nominal, .. } => {
            let time = |multiple: f64| margin.fastest(nominal.read(multiple).0);
            custom(
                nominal,
                grid.from_multiple,
                grid.to_multiple,
                lowest,
                &time,
                grid,
            )
        }
        CurveLaw::InversePower { .. } | CurveLaw::Rational { .. } | CurveLaw::I2t { .. } => {
            let time = |multiple: f64| {
                margin.fastest(
                    curve
                        .time_above_pickup(multiple.max(FIRST_MULTIPLE_ABOVE_PICKUP))
                        .0,
                )
            };
            let knots = log_grid(grid.from_multiple, grid.to_multiple, grid.base_points);
            trace(&knots, lowest, &time, false, grid)
        }
    }
}

/// `count` multiples equally spaced in `ln(M)` from `from` to `to`, both
/// included, strictly increasing.
fn log_grid(from: f64, to: f64, count: usize) -> Vec<f64> {
    let count = count.clamp(2, MAX_BASE_POINTS);
    let log_from = math::ln(from);
    let log_span = math::ln(to / from);
    let last = count - 1;
    let mut knots: Vec<f64> = Vec::with_capacity(count);
    for index in 0..count {
        let multiple = if index == 0 {
            from
        } else if index == last {
            to
        } else {
            math::exp(log_from + log_span * (index as f64 / last as f64))
        };
        let increasing = knots.last().is_none_or(|previous| multiple > *previous);
        if increasing && multiple.is_finite() && multiple <= to {
            knots.push(multiple);
        }
    }
    knots
}

/// A definite-time or instantaneous element: a vertical line at `base`
/// from the highest time down to the delay, and a horizontal line from
/// there to `to_multiple` times `base` (architecture 17.5).
fn step(base: f64, delay_s: f64, grid: &SampleGrid) -> Result<SampledCurve, CurveError> {
    if delay_s > grid.max_time_s {
        return Ok(SampledCurve {
            points: Vec::new(),
            cut_at_max_time: true,
            raised_to_min_time: false,
        });
    }
    let end = finite_result(CurveInput::Pickup, base * grid.to_multiple)?;
    let time_s = delay_s.max(grid.min_time_s);
    let mut points = Vec::with_capacity(3);
    if time_s < grid.max_time_s {
        points.push(SamplePoint {
            current: base,
            time_s: grid.max_time_s,
        });
    }
    points.push(SamplePoint {
        current: base,
        time_s,
    });
    points.push(SamplePoint {
        current: end,
        time_s,
    });
    Ok(SampledCurve {
        points,
        cut_at_max_time: false,
        raised_to_min_time: delay_s < grid.min_time_s,
    })
}

/// A list of custom points between the multiples `from` and `to` of
/// `scale`: the horizontal line before the first point, the points, and
/// the vertical line after the last point (architecture 17.5 and 14.1).
/// `time` reads the curve at a multiple of `scale`.
///
/// RULE-GAP: architecture 17.5 describes the series for a range that
/// contains the whole list of points. Read here for the other cases: a
/// range that begins after the first point or ends before the last one
/// begins or ends on the curve at that multiple; after the vertical line
/// at the last point nothing more is drawn, as written; a range that lies
/// wholly above the last point, where the element is taken to operate
/// without delay, is drawn as a horizontal line at the lowest time, as an
/// instantaneous element is. It affects the drawing only.
fn custom(
    points: &CustomCurve,
    from: f64,
    to: f64,
    scale: f64,
    time: &dyn Fn(f64) -> f64,
    grid: &SampleGrid,
) -> Result<SampledCurve, CurveError> {
    let last = points.last().multiple;
    if from > last {
        // The whole range is above the last point, where the element is
        // taken to operate without delay: a horizontal line at the lowest
        // time.
        let ends = [from, to];
        let mut line = Vec::with_capacity(2);
        for multiple in ends {
            line.push(SamplePoint {
                current: finite_result(CurveInput::Pickup, multiple * scale)?,
                time_s: grid.min_time_s,
            });
        }
        return Ok(SampledCurve {
            points: line,
            cut_at_max_time: false,
            raised_to_min_time: true,
        });
    }
    let end = to.min(last);
    let mut knots = vec![from];
    knots.extend(
        points
            .points()
            .iter()
            .map(|point| point.multiple)
            .filter(|multiple| *multiple > from && *multiple < end),
    );
    if end > from {
        knots.push(end);
    }
    trace(&knots, scale, time, to > last, grid)
}

/// Samples a curve that is continuous and does not rise between the
/// multiples `knots` (strictly increasing), and applies the time window of
/// the grid: the part slower than the highest time is cut where the curve
/// passes it, the part faster than the lowest time is drawn at the lowest
/// time from where the curve passes it. With `drop_after_last` a vertical
/// line down to the lowest time follows the last knot. Currents are
/// `multiple x scale`.
///
/// RULE-GAP: architecture 17.5 says the times are "limited to the range
/// 0.01 s to 1000 s" and does not say how. Read here as follows. Above
/// 1000 s the curve is cut, and the series begins at the point where the
/// curve passes 1000 s: a horizontal line at 1000 s would show an
/// operating time the element does not have. Below 0.01 s the curve is
/// drawn at 0.01 s, with a point where the curve passes 0.01 s: this is
/// how the same section draws an instantaneous element and the 0 s above
/// the last point of a custom curve. It affects the drawing only.
fn trace(
    knots: &[f64],
    scale: f64,
    time: &dyn Fn(f64) -> f64,
    drop_after_last: bool,
    grid: &SampleGrid,
) -> Result<SampledCurve, CurveError> {
    let (min_time, max_time) = (grid.min_time_s, grid.max_time_s);
    let values: Vec<(f64, f64)> = knots
        .iter()
        .map(|multiple| (*multiple, time(*multiple)))
        .collect();
    let mut cut_at_max_time = false;
    let mut raised_to_min_time = false;
    let mut outline: Vec<(f64, f64)> = Vec::with_capacity(values.len() + 3);

    // The highest time: drop the knots slower than it, and begin where the
    // curve passes it.
    let first_drawn = values.iter().position(|(_, time_s)| *time_s <= max_time);
    match first_drawn {
        None => {
            cut_at_max_time = true;
            if let (true, Some((multiple, _))) = (drop_after_last, values.last()) {
                outline.push((*multiple, max_time));
            }
        }
        Some(index) => {
            if let (Some((slow, _)), Some((fast, _))) = (
                index.checked_sub(1).and_then(|i| values.get(i)),
                values.get(index),
            ) {
                cut_at_max_time = true;
                let passing = bisect(*slow, *fast, |multiple| time(multiple) > max_time);
                if passing > *slow && passing < *fast {
                    outline.push((passing, max_time));
                }
            }
            outline.extend(values.iter().skip(index).copied());
        }
    }

    // The lowest time: add the point where the curve passes it, and draw
    // everything faster at it.
    if let Some(index) = outline.iter().position(|(_, time_s)| *time_s < min_time) {
        raised_to_min_time = true;
        if let (Some((slow, slow_time)), Some((fast, _))) = (
            index.checked_sub(1).and_then(|i| outline.get(i)).copied(),
            outline.get(index).copied(),
        ) {
            if slow_time > min_time {
                let passing = bisect(slow, fast, |multiple| time(multiple) > min_time);
                if passing > slow && passing < fast {
                    outline.insert(index, (passing, min_time));
                }
            }
        }
        for (_, time_s) in outline.iter_mut() {
            *time_s = time_s.max(min_time);
        }
    }

    // Refinement: more points where the curve bends.
    let mut traced: Vec<(f64, f64)> = Vec::with_capacity(outline.len());
    let drawn = |multiple: f64| time(multiple).max(min_time).min(max_time);
    let mut previous: Option<(f64, f64)> = None;
    for point in outline {
        if let (Some(tolerance), Some(before)) = (grid.refinement, previous) {
            let both_at_min_time = before.1 <= min_time && point.1 <= min_time;
            if !both_at_min_time {
                refine(
                    before,
                    point,
                    &drawn,
                    tolerance,
                    MAX_REFINEMENT_DEPTH,
                    &mut traced,
                );
            }
        }
        traced.push(point);
        previous = Some(point);
    }

    // The vertical line after the last point of a custom curve.
    if drop_after_last {
        raised_to_min_time = true;
        if let Some((multiple, time_s)) = traced.last().copied() {
            if time_s > min_time {
                traced.push((multiple, min_time));
            }
        }
    }

    let mut points = Vec::with_capacity(traced.len());
    for (multiple, time_s) in traced {
        points.push(SamplePoint {
            current: finite_result(CurveInput::Pickup, multiple * scale)?,
            time_s: finite_result(CurveInput::Time, time_s)?,
        });
    }
    Ok(SampledCurve {
        points,
        cut_at_max_time,
        raised_to_min_time,
    })
}

/// Adds to `traced` the points needed between `from` and `to` (neither is
/// added): the middle of the interval in `ln(M)` when the curve there is
/// further than `tolerance` in `ln(t)` from the straight line between the
/// two ends on log-log axes, and so on in each half.
fn refine(
    from: (f64, f64),
    to: (f64, f64),
    drawn: &dyn Fn(f64) -> f64,
    tolerance: f64,
    depth: u32,
    traced: &mut Vec<(f64, f64)>,
) {
    if depth == 0 || traced.len() >= MAX_SAMPLE_POINTS {
        return;
    }
    let middle = from.0.sqrt() * to.0.sqrt();
    if middle.is_nan() || middle <= from.0 || middle >= to.0 {
        return;
    }
    let time_s = drawn(middle);
    let chord = from.1.sqrt() * to.1.sqrt();
    let deviation = (math::ln(time_s) - math::ln(chord)).abs();
    if deviation.is_nan() || deviation <= tolerance {
        return;
    }
    refine(from, (middle, time_s), drawn, tolerance, depth - 1, traced);
    traced.push((middle, time_s));
    refine((middle, time_s), to, drawn, tolerance, depth - 1, traced);
}

#[cfg(test)]
mod tests {
    use super::super::time::tests::{
        custom as custom_curve, definite, dial_curve, i2t, ALL_FAMILIES,
    };
    use super::super::time::{family_equation, resolve_curve, FamilyEquation};
    use super::*;
    use crate::model::{CurveFamily as F, CurvePoint, PickupTolerance, TimeTolerance};

    fn percent(minus: f64) -> PickupTolerance {
        PickupTolerance::Percent {
            minus_percent: Some(minus),
            plus_percent: Some(minus),
        }
    }

    fn time_tolerance(minus_percent: f64, minus_seconds: f64) -> TimeTolerance {
        TimeTolerance {
            minus_percent: Some(minus_percent),
            minus_seconds: Some(minus_seconds),
        }
    }

    fn pairs(sampled: &SampledCurve) -> Vec<(f64, f64)> {
        sampled
            .points
            .iter()
            .map(|point| (point.current, point.time_s))
            .collect()
    }

    fn close(actual: f64, expected: f64) {
        assert!(
            ((actual - expected) / expected).abs() < 1e-9,
            "actual {actual}, expected {expected}"
        );
    }

    /// Every number finite, inside the time window, currents not
    /// decreasing, times not increasing.
    fn assert_well_formed(sampled: &SampledCurve, grid: &SampleGrid) {
        let mut previous: Option<SamplePoint> = None;
        for point in &sampled.points {
            assert!(point.current.is_finite() && point.current > 0.0);
            assert!(point.time_s.is_finite());
            assert!(point.time_s >= grid.min_time_s && point.time_s <= grid.max_time_s);
            if let Some(before) = previous {
                assert!(point.current >= before.current);
                assert!(point.time_s <= before.time_s);
            }
            previous = Some(*point);
        }
    }

    /// IEEE very inverse, TD 1, pickup 1000 A: 60 currents from 1030 A to
    /// 40 000 A with a constant ratio (40/1.03)^(1/59), each time that of
    /// the equation. At 1.03 the time is 19.61/0.0609 + 0.491 = 322.5 s,
    /// inside the window.
    #[test]
    fn inverse_curve_by_the_rule_of_section_17_5() {
        let curve = resolve_curve(&dial_curve(F::IeeeVeryInverse, 1.0)).unwrap();
        let sampled = sample_nominal(&curve, 1000.0, &SampleGrid::PLOT).unwrap();
        assert_eq!(sampled.points.len(), 60);
        assert!(!sampled.cut_at_max_time && !sampled.raised_to_min_time);
        assert_eq!(sampled.points[0].current, 1030.0);
        assert_eq!(sampled.points[59].current, 40_000.0);
        close(
            sampled.points[0].time_s,
            19.61 / (1.03 * 1.03 - 1.0) + 0.491,
        );
        close(sampled.points[59].time_s, 19.61 / 1599.0 + 0.491);
        let ratio = (40.0_f64 / 1.03).powf(1.0 / 59.0);
        for (index, pair) in sampled.points.windows(2).enumerate() {
            close(pair[1].current / pair[0].current, ratio);
            let multiple = pair[1].current / 1000.0;
            close(pair[1].time_s, 19.61 / (multiple * multiple - 1.0) + 0.491);
            assert!(pair[1].time_s < pair[0].time_s, "index {index}");
        }
        assert_well_formed(&sampled, &SampleGrid::PLOT);
    }

    /// IEC long-time inverse, TMS 1: 120/(M - 1) is 4000 s at 1.03 and
    /// passes 1000 s at M = 1.12. On a 500 A pickup the series begins at
    /// (560 A, 1000 s) and continues with the grid points above 560 A.
    #[test]
    fn slower_part_is_cut_where_the_curve_passes_the_highest_time() {
        let curve = resolve_curve(&dial_curve(F::IecLongTimeInverse, 1.0)).unwrap();
        let sampled = sample_nominal(&curve, 500.0, &SampleGrid::PLOT).unwrap();
        assert!(sampled.cut_at_max_time);
        assert!(!sampled.raised_to_min_time);
        close(sampled.points[0].current, 560.0);
        assert_eq!(sampled.points[0].time_s, 1000.0);
        // Grid points above 1.12: index k with 1.03 x r^k > 1.12.
        let ratio = (40.0_f64 / 1.03).powf(1.0 / 59.0);
        let dropped = (0..60).filter(|k| 1.03 * ratio.powi(*k) <= 1.12).count();
        assert_eq!(dropped, 2);
        assert_eq!(sampled.points.len(), 1 + 60 - dropped);
        close(sampled.points[1].current, 500.0 * 1.03 * ratio * ratio);
        assert_well_formed(&sampled, &SampleGrid::PLOT);
        // A curve slower than the highest time over the whole range is
        // not drawn.
        let slow = resolve_curve(&dial_curve(F::IecLongTimeInverse, 400.0)).unwrap();
        let sampled = sample_nominal(&slow, 500.0, &SampleGrid::PLOT).unwrap();
        assert!(sampled.points.is_empty());
        assert!(sampled.cut_at_max_time);
    }

    /// IEC extremely inverse, TMS 0.05: 4/(M^2 - 1) reaches 0.01 s at
    /// M = sqrt(401) = 20.02498. From there on the curve is drawn at
    /// 0.01 s.
    #[test]
    fn faster_part_is_drawn_at_the_lowest_time() {
        let curve = resolve_curve(&dial_curve(F::IecExtremelyInverse, 0.05)).unwrap();
        let sampled = sample_nominal(&curve, 100.0, &SampleGrid::PLOT).unwrap();
        assert!(sampled.raised_to_min_time);
        assert!(!sampled.cut_at_max_time);
        let passing = 100.0 * 401.0_f64.sqrt();
        let knee = sampled
            .points
            .iter()
            .find(|point| point.time_s == 0.01)
            .unwrap();
        close(knee.current, passing);
        for point in &sampled.points {
            if point.current > passing {
                assert_eq!(point.time_s, 0.01);
            } else if point.current < passing * (1.0 - 1e-9) {
                assert!(point.time_s > 0.01);
            }
        }
        assert_eq!(sampled.points.len(), 61);
        assert_eq!(sampled.points[60].current, 4000.0);
        assert_well_formed(&sampled, &SampleGrid::PLOT);
    }

    /// Custom points (2, 10 s), (4, 2.5 s), (10, 1 s) on a 100 A pickup:
    /// horizontal line from 103 A to 200 A at 10 s, the points, and the
    /// vertical line at 1000 A down to 0.01 s.
    #[test]
    fn custom_curve_by_its_points() {
        let curve = resolve_curve(&custom_curve(&[(2.0, 10.0), (4.0, 2.5), (10.0, 1.0)])).unwrap();
        let sampled = sample_nominal(&curve, 100.0, &SampleGrid::PLOT).unwrap();
        assert_eq!(
            pairs(&sampled),
            vec![
                (103.0, 10.0),
                (200.0, 10.0),
                (400.0, 2.5),
                (1000.0, 1.0),
                (1000.0, 0.01)
            ]
        );
        assert!(sampled.raised_to_min_time);
        assert!(!sampled.cut_at_max_time);
        // Refinement adds nothing: the lines are straight on log-log axes.
        let refined = sample_nominal(&curve, 100.0, &SampleGrid::PLOT.refined()).unwrap();
        assert_eq!(pairs(&refined), pairs(&sampled));
        // A range that ends before the last point: no vertical line, the
        // last point is read from the curve (t = 10/M at M = 8: 1.25 s).
        let grid = SampleGrid {
            to_multiple: 8.0,
            ..SampleGrid::PLOT
        };
        let sampled = sample_nominal(&curve, 100.0, &grid).unwrap();
        let found = pairs(&sampled);
        assert_eq!(found.len(), 4);
        assert_eq!(found[3].0, 800.0);
        close(found[3].1, 1.25);
        assert!(!sampled.raised_to_min_time);
        // A range that begins between two points: t = 40/M^2 at M = 3.
        let grid = SampleGrid {
            from_multiple: 3.0,
            ..SampleGrid::PLOT
        };
        let found = pairs(&sample_nominal(&curve, 100.0, &grid).unwrap());
        assert_eq!(found.len(), 4);
        assert_eq!(found[0].0, 300.0);
        close(found[0].1, 40.0 / 9.0);
        // A range that lies above the last point: a line at the lowest
        // time.
        let grid = SampleGrid {
            from_multiple: 12.0,
            ..SampleGrid::PLOT
        };
        let sampled = sample_nominal(&curve, 100.0, &grid).unwrap();
        assert_eq!(pairs(&sampled), vec![(1200.0, 0.01), (4000.0, 0.01)]);
        assert!(sampled.raised_to_min_time);
    }

    /// Custom points that begin above the highest time: (1.5, 5000 s),
    /// (3, 100 s), (6, 0.004 s). Between the first two the curve passes
    /// 1000 s at M = 1.5 x 2^(ln(0.2)/ln(0.02)) = 1.99548; between the
    /// last two it passes 0.01 s at M = 3 x 2^(ln(1e-4)/ln(4e-5)) =
    /// 5.62711.
    #[test]
    fn custom_curve_through_the_time_window() {
        let curve =
            resolve_curve(&custom_curve(&[(1.5, 5000.0), (3.0, 100.0), (6.0, 0.004)])).unwrap();
        let sampled = sample_nominal(&curve, 1000.0, &SampleGrid::PLOT).unwrap();
        let found = pairs(&sampled);
        assert_eq!(found.len(), 4);
        close(
            found[0].0,
            1000.0 * 1.5 * 2.0_f64.powf(0.2_f64.ln() / 0.02_f64.ln()),
        );
        assert_eq!(found[0].1, 1000.0);
        assert_eq!(found[1], (3000.0, 100.0));
        close(
            found[2].0,
            1000.0 * 3.0 * 2.0_f64.powf(1e-4_f64.ln() / 4e-5_f64.ln()),
        );
        assert_eq!(found[2].1, 0.01);
        assert_eq!(found[3], (6000.0, 0.01));
        assert!(sampled.cut_at_max_time && sampled.raised_to_min_time);
        assert_well_formed(&sampled, &SampleGrid::PLOT);
        // Every point above the highest time: only the vertical line at
        // the last point is inside the window.
        let slow = resolve_curve(&custom_curve(&[(1.5, 9000.0), (3.0, 2000.0)])).unwrap();
        let sampled = sample_nominal(&slow, 1000.0, &SampleGrid::PLOT).unwrap();
        assert_eq!(pairs(&sampled), vec![(3000.0, 1000.0), (3000.0, 0.01)]);
        assert!(sampled.cut_at_max_time && sampled.raised_to_min_time);
    }

    /// A definite-time element of 0.5 s on a 2000 A pickup: vertical line
    /// at 2000 A from 1000 s to 0.5 s, horizontal line to 80 000 A. An
    /// instantaneous element: the same at 0.01 s.
    #[test]
    fn definite_time_and_instantaneous_elements() {
        let curve = resolve_curve(&definite(0.5)).unwrap();
        let sampled = sample_nominal(&curve, 2000.0, &SampleGrid::PLOT).unwrap();
        assert_eq!(
            pairs(&sampled),
            vec![(2000.0, 1000.0), (2000.0, 0.5), (80_000.0, 0.5)]
        );
        assert!(!sampled.raised_to_min_time && !sampled.cut_at_max_time);
        let sampled =
            sample_nominal(&ResolvedCurve::instantaneous(), 2000.0, &SampleGrid::PLOT).unwrap();
        assert_eq!(
            pairs(&sampled),
            vec![(2000.0, 1000.0), (2000.0, 0.01), (80_000.0, 0.01)]
        );
        assert!(sampled.raised_to_min_time);
        // A delay equal to the highest time: the horizontal line only.
        let curve = resolve_curve(&definite(1000.0)).unwrap();
        let sampled = sample_nominal(&curve, 2000.0, &SampleGrid::PLOT).unwrap();
        assert_eq!(pairs(&sampled), vec![(2000.0, 1000.0), (80_000.0, 1000.0)]);
        // A longer delay is outside the window.
        let curve = resolve_curve(&definite(1200.0)).unwrap();
        let sampled = sample_nominal(&curve, 2000.0, &SampleGrid::PLOT).unwrap();
        assert!(sampled.points.is_empty() && sampled.cut_at_max_time);
    }

    /// The fastest series is drawn with the lowest pickup: IEEE extremely
    /// inverse TD 2 on 1000 A, -5 % pickup, -10 % and -0.05 s: 60 currents
    /// from 1.03 x 950 A to 40 x 950 A, each at
    /// max(0, t(I/950) x 0.9 - 0.05).
    #[test]
    fn fastest_series_of_an_inverse_curve() {
        let curve = resolve_curve(&dial_curve(F::IeeeExtremelyInverse, 2.0)).unwrap();
        let fastest = FastestCharacteristic::new(
            &curve,
            1000.0,
            Some(&percent(5.0)),
            Some(&time_tolerance(10.0, 0.05)),
        )
        .unwrap();
        let sampled = sample_fastest(&fastest, &SampleGrid::PLOT).unwrap();
        assert_eq!(sampled.points.len(), 60);
        close(sampled.points[0].current, 978.5);
        close(sampled.points[59].current, 38_000.0);
        for point in &sampled.points {
            let multiple = point.current / 950.0;
            let expected = 2.0 * (28.2 / (multiple * multiple - 1.0) + 0.1217) * 0.9 - 0.05;
            close(point.time_s, expected);
            // The same number as the fastest time at that current.
            let direct = fastest
                .time_at(point.current)
                .unwrap()
                .operation
                .time_s()
                .unwrap();
            close(point.time_s, direct);
        }
        assert_well_formed(&sampled, &SampleGrid::PLOT);
        // Definite time 0.5 s, -5 % and -0.02 s: 0.455 s from 1900 A.
        let curve = resolve_curve(&definite(0.5)).unwrap();
        let fastest = FastestCharacteristic::new(
            &curve,
            2000.0,
            Some(&percent(5.0)),
            Some(&time_tolerance(5.0, 0.02)),
        )
        .unwrap();
        let found = pairs(&sample_fastest(&fastest, &SampleGrid::PLOT).unwrap());
        assert_eq!(found.len(), 3);
        assert_eq!(found[0], (1900.0, 1000.0));
        assert_eq!(found[1].0, 1900.0);
        close(found[1].1, 0.455);
        assert_eq!(found[2].0, 76_000.0);
    }

    /// pointsLower (1.2, 50 s), (2, 8 s), (10, 0.5 s) on a 1000 A pickup
    /// with -10 % (I_low = 900 A): horizontal line at 50 s from 927 A
    /// (1.03 x 900 A) to 1200 A, the points at their multiples of 1000 A,
    /// and the vertical line at 10 000 A.
    #[test]
    fn fastest_series_from_points_lower() {
        let mut curve = custom_curve(&[(1.2, 70.0), (2.0, 11.0), (10.0, 0.7)]);
        curve.points_lower = [(1.2, 50.0), (2.0, 8.0), (10.0, 0.5)]
            .iter()
            .map(|&(multiple, time_s)| CurvePoint { time_s, multiple })
            .collect();
        let resolved = resolve_curve(&curve).unwrap();
        let fastest =
            FastestCharacteristic::new(&resolved, 1000.0, Some(&percent(10.0)), None).unwrap();
        let sampled = sample_fastest(&fastest, &SampleGrid::PLOT).unwrap();
        let found = pairs(&sampled);
        assert_eq!(found.len(), 5);
        close(found[0].0, 927.0);
        assert_eq!(found[0].1, 50.0);
        assert_eq!(
            &found[1..],
            &[
                (1200.0, 50.0),
                (2000.0, 8.0),
                (10_000.0, 0.5),
                (10_000.0, 0.01)
            ]
        );
        assert!(sampled.raised_to_min_time);
    }

    /// Custom points with a time tolerance in seconds: the lines between
    /// the points are no longer straight on log-log axes, and the
    /// refinement adds points between them. Points (2, 10 s), (4, 2.5 s),
    /// (10, 1 s), pickup 100 A, -5 % (I_low = 95 A), -0 % and -0.5 s.
    #[test]
    fn fastest_series_of_custom_points_with_time_tolerance() {
        let resolved =
            resolve_curve(&custom_curve(&[(2.0, 10.0), (4.0, 2.5), (10.0, 1.0)])).unwrap();
        let fastest = FastestCharacteristic::new(
            &resolved,
            100.0,
            Some(&percent(5.0)),
            Some(&time_tolerance(0.0, 0.5)),
        )
        .unwrap();
        let sampled = sample_fastest(&fastest, &SampleGrid::PLOT).unwrap();
        let found = pairs(&sampled);
        assert_eq!(found.len(), 5);
        close(found[0].0, 97.85);
        assert_eq!(found[0].1, 9.5);
        assert_eq!(found[1], (190.0, 9.5));
        assert_eq!(found[2], (380.0, 2.0));
        assert_eq!(found[3], (950.0, 0.5));
        assert_eq!(found[4], (950.0, 0.01));
        let refined = sample_fastest(&fastest, &SampleGrid::PLOT.refined()).unwrap();
        assert!(refined.points.len() > sampled.points.len());
        for point in &refined.points {
            if point.current > 190.0 && point.current < 950.0 {
                let direct = fastest
                    .time_at(point.current)
                    .unwrap()
                    .operation
                    .time_s()
                    .unwrap();
                close(point.time_s, direct);
            }
        }
        assert_well_formed(&refined, &SampleGrid::PLOT);
    }

    /// With refinement the base points are kept and, between neighbours,
    /// the straight line on log-log axes is within the tolerance of the
    /// curve at the middle of every interval.
    #[test]
    fn refinement_is_dense_where_the_curve_bends() {
        let grid = SampleGrid::PLOT.refined();
        for family in ALL_FAMILIES {
            let curve = match family_equation(family) {
                FamilyEquation::InversePower { .. } | FamilyEquation::Rational { .. } => {
                    dial_curve(family, 1.0)
                }
                FamilyEquation::I2t => i2t(10.0, 6.0),
                _ => continue,
            };
            let resolved = resolve_curve(&curve).unwrap();
            let base = sample_nominal(&resolved, 1.0, &SampleGrid::PLOT).unwrap();
            let refined = sample_nominal(&resolved, 1.0, &grid).unwrap();
            assert!(refined.points.len() >= base.points.len());
            for point in &base.points {
                assert!(refined.points.contains(point), "{family:?}");
            }
            assert_well_formed(&refined, &grid);
            let mut largest: f64 = 0.0;
            for pair in refined.points.windows(2) {
                let middle = (pair[0].current * pair[1].current).sqrt();
                let chord = (pair[0].time_s * pair[1].time_s).sqrt();
                let exact = resolved
                    .time_at(middle)
                    .unwrap()
                    .operation
                    .time_s()
                    .unwrap()
                    .clamp(grid.min_time_s, grid.max_time_s);
                largest = largest.max((exact.ln() - chord.ln()).abs());
            }
            // Each remaining interval was accepted at 0.01 or is half of
            // an interval whose two halves were examined.
            assert!(largest <= 0.0101, "{family:?}: {largest}");
            // The steep part near pickup needs more points than the flat
            // part at high currents.
            let near_pickup = refined.points.iter().filter(|p| p.current < 2.0).count();
            let base_near_pickup = base.points.iter().filter(|p| p.current < 2.0).count();
            assert!(near_pickup >= base_near_pickup);
        }
        // IEEE very inverse: points are added, and all of them below
        // 3 times pickup, where the curve bends on log-log axes.
        let resolved = resolve_curve(&dial_curve(F::IeeeVeryInverse, 1.0)).unwrap();
        let base = sample_nominal(&resolved, 1.0, &SampleGrid::PLOT).unwrap();
        let refined = sample_nominal(&resolved, 1.0, &grid).unwrap();
        let added: Vec<&SamplePoint> = refined
            .points
            .iter()
            .filter(|point| !base.points.contains(point))
            .collect();
        assert!(!added.is_empty());
        assert!(added.iter().all(|point| point.current < 3.0));
    }

    #[test]
    fn no_sampling_contains_a_non_finite_number() {
        let grids = [
            SampleGrid::PLOT,
            SampleGrid::PLOT.refined(),
            SampleGrid {
                from_multiple: 1.000001,
                to_multiple: 1e6,
                base_points: 7,
                min_time_s: 1e-6,
                max_time_s: 1e7,
                refinement: Some(0.001),
            },
            SampleGrid {
                from_multiple: 5.0,
                to_multiple: 5.000001,
                base_points: 2,
                min_time_s: 0.5,
                max_time_s: 0.6,
                refinement: None,
            },
        ];
        let pickup_tolerance = percent(5.0);
        let time_tol = time_tolerance(5.0, 0.02);
        for family in ALL_FAMILIES {
            let curves = match family_equation(family) {
                FamilyEquation::DefiniteTime => {
                    vec![definite(0.0), definite(0.3), definite(5000.0)]
                }
                FamilyEquation::InversePower { .. } | FamilyEquation::Rational { .. } => vec![
                    dial_curve(family, 0.01),
                    dial_curve(family, 1.0),
                    dial_curve(family, 1e4),
                ],
                FamilyEquation::I2t => vec![i2t(10.0, 6.0), i2t(0.0, 6.0), i2t(1e6, 100.0)],
                FamilyEquation::Parametric => continue,
                FamilyEquation::Custom => vec![
                    custom_curve(&[(1.01, 2000.0), (2.0, 10.0), (30.0, 0.001)]),
                    custom_curve(&[(50.0, 3.0)]),
                    custom_curve(&[(1.5, 1e-5)]),
                ],
            };
            for curve in curves {
                let resolved = resolve_curve(&curve).unwrap();
                let fastest = FastestCharacteristic::new(
                    &resolved,
                    640.0,
                    Some(&pickup_tolerance),
                    Some(&time_tol),
                )
                .unwrap();
                for grid in &grids {
                    let nominal = sample_nominal(&resolved, 640.0, grid).unwrap();
                    assert_well_formed(&nominal, grid);
                    let fast = sample_fastest(&fastest, grid).unwrap();
                    assert_well_formed(&fast, grid);
                    assert!(nominal.points.len() <= MAX_SAMPLE_POINTS + MAX_BASE_POINTS);
                }
            }
        }
    }

    #[test]
    fn invalid_grids_and_pickups_are_typed_errors() {
        let curve = resolve_curve(&dial_curve(F::SelU2, 1.0)).unwrap();
        let rejected = |grid: SampleGrid, input: CurveInput| {
            let error = sample_nominal(&curve, 100.0, &grid).unwrap_err();
            assert!(error.concerns(input), "{error}");
        };
        let plot = SampleGrid::PLOT;
        for bad in [1.0, 0.5, -1.0, f64::NAN, f64::INFINITY] {
            rejected(
                SampleGrid {
                    from_multiple: bad,
                    ..plot
                },
                CurveInput::SampleFromMultiple,
            );
        }
        for bad in [1.03, 1.0, f64::NAN, f64::INFINITY] {
            rejected(
                SampleGrid {
                    to_multiple: bad,
                    ..plot
                },
                CurveInput::SampleToMultiple,
            );
        }
        for bad in [0, 1, MAX_BASE_POINTS + 1, usize::MAX] {
            rejected(
                SampleGrid {
                    base_points: bad,
                    ..plot
                },
                CurveInput::SampleBasePoints,
            );
        }
        for bad in [0.0, -1.0, f64::NAN] {
            rejected(
                SampleGrid {
                    min_time_s: bad,
                    ..plot
                },
                CurveInput::SampleMinTime,
            );
        }
        for bad in [0.01, 0.001, f64::INFINITY] {
            rejected(
                SampleGrid {
                    max_time_s: bad,
                    ..plot
                },
                CurveInput::SampleMaxTime,
            );
        }
        for bad in [0.0, -0.1, f64::NAN] {
            rejected(
                SampleGrid {
                    refinement: Some(bad),
                    ..plot
                },
                CurveInput::SampleRefinement,
            );
        }
        for bad in [0.0, -1.0, f64::NAN, f64::INFINITY] {
            let error = sample_nominal(&curve, bad, &plot).unwrap_err();
            assert!(error.concerns(CurveInput::Pickup));
        }
        // A current that is not representable.
        assert!(sample_nominal(&curve, 1e307, &plot).is_err());
        assert!(sample_nominal(&ResolvedCurve::instantaneous(), 1e307, &plot).is_err());
    }

    #[test]
    fn log_grid_is_exact_at_its_ends_and_increasing() {
        let knots = log_grid(1.03, 40.0, 60);
        assert_eq!(knots.len(), 60);
        assert_eq!(knots[0], 1.03);
        assert_eq!(knots[59], 40.0);
        assert!(knots.windows(2).all(|pair| pair[1] > pair[0]));
        // Two numbers next to each other: the two ends only.
        let from = 5.0_f64;
        let to = f64::from_bits(from.to_bits() + 1);
        assert_eq!(log_grid(from, to, 60), vec![from, to]);
    }
}
