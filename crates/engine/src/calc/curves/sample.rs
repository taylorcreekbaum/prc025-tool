//! Series of the time-current plot: architecture 17.5, with the reading
//! rules of 14.1 to 14.3. The series are drawings; no verdict reads them.

use crate::calc::math;
use crate::model::CapabilitySum;
use crate::result::TccPoint;

use super::capability::SummedCapability;
use super::custom::CustomCurve;
use super::error::{check_argument, finite_result, CurveError, CurveInput, ValueRange};
use super::inverse::bisect;
use super::time::{CurveLaw, ResolvedCurve, FIRST_MULTIPLE_ABOVE_PICKUP};
use super::tolerance::{FastestBasis, FastestCharacteristic};

/// First multiple of the pickup a series is drawn from (architecture
/// 17.5).
const FROM_MULTIPLE: f64 = 1.03;
/// Last multiple of the pickup a series is drawn to (architecture 17.5).
const TO_MULTIPLE: f64 = 40.0;
/// Number of currents of an inverse curve, equally spaced in `log(I)`
/// (architecture 17.5).
const CURVE_POINTS: u32 = 60;
/// Lowest time drawn, seconds (architecture 17.5).
const MIN_TIME_S: f64 = 0.01;
/// Highest time drawn, seconds (architecture 17.5).
const MAX_TIME_S: f64 = 1000.0;

/// The points of a curve of an element for the time-current plot, drawn
/// with the pickup `pickup` in primary amperes at the relay location
/// (architecture 17.5), ordered by increasing current:
///
/// - an inverse curve at 60 currents equally spaced in `log(I)` from 1.03
///   to 40 times the pickup, times limited to the range 0.01 s to 1000 s;
/// - a `custom` curve by its points, with a horizontal line at the time of
///   the first point from 1.03 times the pickup to the first point and a
///   vertical line from the last point down to 0.01 s (architecture 14.1);
/// - a definite-time or instantaneous element as a vertical line at the
///   pickup from 1000 s down to its delay (0.01 s when instantaneous) and
///   a horizontal line from there to 40 times the pickup.
///
/// The function gives the series `nominal` (the pickup as set),
/// `upperTolerance` (the highest pickup) and `atOptionVoltage` of a 51V-R
/// element (the effective pickup `I_eff`). An empty list means that
/// nothing of the curve lies inside the range of times.
///
/// "Limited to the range 0.01 s to 1000 s" (architecture 17.5): a part
/// slower than 1000 s is not drawn, and the series begins where the curve
/// passes 1000 s (a line at 1000 s would show an operating time the
/// element does not have); a part faster than 0.01 s is drawn at 0.01 s
/// from where the curve passes it, as an instantaneous element is drawn.
///
/// Errors: `pickup` not finite or not greater than 0; a current that is
/// not representable.
pub fn nominal_series(curve: &ResolvedCurve, pickup: f64) -> Result<Vec<TccPoint>, CurveError> {
    let pickup = check_argument(CurveInput::Pickup, pickup, ValueRange::POSITIVE)?;
    match curve.law() {
        CurveLaw::DefiniteTime { delay_s } => step(pickup, *delay_s),
        CurveLaw::Points { nominal, .. } => {
            let time = |multiple: f64| nominal.read(multiple).0;
            custom(nominal, FROM_MULTIPLE, TO_MULTIPLE, pickup, &time)
        }
        CurveLaw::InversePower { .. } | CurveLaw::Rational { .. } | CurveLaw::I2t { .. } => {
            let time = |multiple: f64| {
                curve
                    .time_above_pickup(multiple.max(FIRST_MULTIPLE_ABOVE_PICKUP))
                    .0
            };
            trace(&log_grid(), pickup, &time, false)
        }
    }
}

/// The points of the series `lowerTolerance` of the time-current plot
/// (architecture 17.5): the fastest characteristic of an element
/// (architecture 14.2), in the unit of the pickup (primary amperes),
/// ordered by increasing current. The shapes are those of
/// [`nominal_series`]. The series covers 1.03 to 40 times the lowest
/// pickup `I_low`, so that it shows the part between `I_low` and the
/// setting, where the fastest characteristic operates and the nominal one
/// does not. The times are the fastest times, read at the multiples of
/// `I_b` (architecture 14.2): with `pointsLower`, and with a band above
/// the setting, the points of the curve stand at their multiples of the
/// pickup setting.
///
/// Errors: a current that is not representable.
pub fn fastest_series(fastest: &FastestCharacteristic) -> Result<Vec<TccPoint>, CurveError> {
    let lowest = fastest.lowest_pickup().current;
    let base = fastest.curve_base();
    let margin = fastest.margin();
    let curve = fastest.curve();
    // A multiple of `I_low` as a multiple of `I_b`, in which the curve is
    // read. The factor is exactly 1 where the two are the same current.
    let factor = check_argument(CurveInput::Pickup, lowest / base, ValueRange::POSITIVE)?;
    let position = |multiple: f64| {
        check_argument(CurveInput::Pickup, multiple * factor, ValueRange::POSITIVE)
    };
    if let FastestBasis::LowerPoints { lower, .. } = fastest.basis() {
        let time = |multiple: f64| margin.fastest(lower.read(multiple).0);
        return custom(
            lower,
            position(FROM_MULTIPLE)?,
            position(TO_MULTIPLE)?,
            base,
            &time,
        );
    }
    match curve.law() {
        CurveLaw::DefiniteTime { delay_s } => step(lowest, margin.fastest(*delay_s)),
        CurveLaw::Points { nominal, .. } => {
            let time = |multiple: f64| margin.fastest(nominal.read(multiple).0);
            custom(
                nominal,
                position(FROM_MULTIPLE)?,
                position(TO_MULTIPLE)?,
                base,
                &time,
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
            let mut knots = Vec::with_capacity(log_grid().len());
            for multiple in log_grid() {
                knots.push(position(multiple)?);
            }
            trace(&knots, base, &time, false)
        }
    }
}

/// The points of the series `capability` of the time-current plot
/// (architecture 17.5: "a capability curve by its breakpoints, as steps,
/// from 0.01 s to 1000 s"): `I_cap(t)` of architecture 14.3 by the sum
/// `sum`, in primary amperes, ordered by increasing current, that is from
/// 1000 s down to 0.01 s.
///
/// Each step is drawn at the capability at its beginning. For a curve
/// entered as `logLog` that is the largest value inside the step: the
/// drawing never shows less capability than the rules calculate.
///
/// Errors: a current that is not representable.
pub fn capability_series(
    capability: &SummedCapability,
    sum: CapabilitySum,
) -> Result<Vec<TccPoint>, CurveError> {
    // In order of time: the value from 0.01 s, then a step down at every
    // breakpoint inside the range.
    let mut current = capability.at(MIN_TIME_S)?.by(sum);
    let mut outline = vec![(current, MIN_TIME_S)];
    for time_s in capability.breakpoint_times() {
        if time_s <= MIN_TIME_S || time_s >= MAX_TIME_S {
            continue;
        }
        let after = capability.at(time_s)?.by(sum);
        if after < current {
            outline.push((current, time_s));
            outline.push((after, time_s));
            current = after;
        }
    }
    outline.push((current, MAX_TIME_S));
    // The capability does not increase with time: reversed, the currents
    // do not decrease.
    Ok(outline
        .into_iter()
        .rev()
        .map(|(current_a, time_s)| TccPoint { current_a, time_s })
        .collect())
}

/// The 60 multiples of an inverse curve: equally spaced in `ln(M)` from
/// 1.03 to 40, both included, strictly increasing.
fn log_grid() -> Vec<f64> {
    let log_from = math::ln(FROM_MULTIPLE);
    let log_span = math::ln(TO_MULTIPLE / FROM_MULTIPLE);
    let last = CURVE_POINTS - 1;
    (0..=last)
        .map(|index| {
            if index == 0 {
                FROM_MULTIPLE
            } else if index == last {
                TO_MULTIPLE
            } else {
                math::exp(log_from + log_span * (f64::from(index) / f64::from(last)))
            }
        })
        .collect()
}

/// A definite-time or instantaneous element: a vertical line at `base`
/// from 1000 s down to the delay, and a horizontal line from there to 40
/// times `base` (architecture 17.5). A delay above 1000 s is outside the
/// range of times: nothing is drawn.
fn step(base: f64, delay_s: f64) -> Result<Vec<TccPoint>, CurveError> {
    if delay_s > MAX_TIME_S {
        return Ok(Vec::new());
    }
    let end = finite_result(CurveInput::Pickup, base * TO_MULTIPLE)?;
    let time_s = delay_s.max(MIN_TIME_S);
    let mut points = Vec::with_capacity(3);
    if time_s < MAX_TIME_S {
        points.push(TccPoint {
            current_a: base,
            time_s: MAX_TIME_S,
        });
    }
    points.push(TccPoint {
        current_a: base,
        time_s,
    });
    points.push(TccPoint {
        current_a: end,
        time_s,
    });
    Ok(points)
}

/// A list of custom points between the multiples `from` and `to` of
/// `scale`: the horizontal line before the first point, the points, and
/// the vertical line after the last point (architecture 17.5 and 14.1).
/// `time` reads the curve at a multiple of `scale`.
///
/// Architecture 17.5 for a range that does not contain the whole list of
/// points: a range that begins after the first point or ends before the
/// last one begins or ends on the curve at that multiple; after the
/// vertical line at the last point nothing more is drawn; a range that
/// lies wholly above the last point, where the element is taken to
/// operate without delay, is drawn as a horizontal line at 0.01 s, as an
/// instantaneous element is.
fn custom(
    points: &CustomCurve,
    from: f64,
    to: f64,
    scale: f64,
    time: &dyn Fn(f64) -> f64,
) -> Result<Vec<TccPoint>, CurveError> {
    let last = points.last().multiple;
    if from > last {
        let mut line = Vec::with_capacity(2);
        for multiple in [from, to] {
            line.push(TccPoint {
                current_a: finite_result(CurveInput::Pickup, multiple * scale)?,
                time_s: MIN_TIME_S,
            });
        }
        return Ok(line);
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
    trace(&knots, scale, time, to > last)
}

/// Draws a curve that is continuous and does not rise between the
/// multiples `knots` (strictly increasing), inside the range of times:
/// the part slower than 1000 s is left out and the series begins where
/// the curve passes 1000 s; the part faster than 0.01 s is drawn at
/// 0.01 s from where the curve passes it. With `drop_after_last` a
/// vertical line down to 0.01 s follows the last knot. Currents are
/// `multiple x scale`.
fn trace(
    knots: &[f64],
    scale: f64,
    time: &dyn Fn(f64) -> f64,
    drop_after_last: bool,
) -> Result<Vec<TccPoint>, CurveError> {
    let values: Vec<(f64, f64)> = knots
        .iter()
        .map(|multiple| (*multiple, time(*multiple)))
        .collect();
    let mut outline: Vec<(f64, f64)> = Vec::with_capacity(values.len() + 3);

    // The highest time: leave out the knots slower than it, and begin
    // where the curve passes it.
    match values.iter().position(|(_, time_s)| *time_s <= MAX_TIME_S) {
        None => {
            if let (true, Some((multiple, _))) = (drop_after_last, values.last()) {
                outline.push((*multiple, MAX_TIME_S));
            }
        }
        Some(index) => {
            if let (Some((slow, _)), Some((fast, _))) = (
                index.checked_sub(1).and_then(|i| values.get(i)),
                values.get(index),
            ) {
                let passing = bisect(*slow, *fast, |multiple| time(multiple) > MAX_TIME_S);
                if passing > *slow && passing < *fast {
                    outline.push((passing, MAX_TIME_S));
                }
            }
            outline.extend(values.iter().skip(index).copied());
        }
    }

    // The lowest time: add the point where the curve passes it, and draw
    // everything faster at it.
    if let Some(index) = outline.iter().position(|(_, time_s)| *time_s < MIN_TIME_S) {
        if let (Some((slow, slow_time)), Some((fast, _))) = (
            index.checked_sub(1).and_then(|i| outline.get(i)).copied(),
            outline.get(index).copied(),
        ) {
            if slow_time > MIN_TIME_S {
                let passing = bisect(slow, fast, |multiple| time(multiple) > MIN_TIME_S);
                if passing > slow && passing < fast {
                    outline.insert(index, (passing, MIN_TIME_S));
                }
            }
        }
        for (_, time_s) in outline.iter_mut() {
            *time_s = time_s.max(MIN_TIME_S);
        }
    }

    // The vertical line after the last point of a custom curve.
    if drop_after_last {
        if let Some((multiple, time_s)) = outline.last().copied() {
            if time_s > MIN_TIME_S {
                outline.push((multiple, MIN_TIME_S));
            }
        }
    }

    let mut points = Vec::with_capacity(outline.len());
    for (multiple, time_s) in outline {
        points.push(TccPoint {
            current_a: finite_result(CurveInput::Pickup, multiple * scale)?,
            time_s: finite_result(CurveInput::Curve, time_s)?,
        });
    }
    Ok(points)
}

#[cfg(test)]
mod tests {
    use super::super::capability::tests::{curve as capability_curve, summed};
    use super::super::time::tests::{
        custom as custom_curve, definite, dial_curve, i2t, parametric, ALL_FAMILIES,
    };
    use super::super::time::{resolve_curve, resolve_element_curve};
    use super::*;
    use crate::model::{
        CurveFamily as F, CurveInterpolation, CurvePoint, OvercurrentKind, PickupTolerance,
        TimeCurve, TimeTolerance,
    };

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

    fn fastest_of(
        curve: &TimeCurve,
        pickup: f64,
        pickup_tolerance: &PickupTolerance,
        time_tolerance: Option<&TimeTolerance>,
    ) -> FastestCharacteristic {
        FastestCharacteristic::new(
            Some(curve),
            None,
            pickup,
            Some(pickup_tolerance),
            time_tolerance,
        )
        .expect("usable inputs")
    }

    fn pairs(points: &[TccPoint]) -> Vec<(f64, f64)> {
        points
            .iter()
            .map(|point| (point.current_a, point.time_s))
            .collect()
    }

    fn close(actual: f64, expected: f64) {
        assert!(
            ((actual - expected) / expected).abs() < 1e-9,
            "actual {actual}, expected {expected}"
        );
    }

    /// Every number finite, inside the range of times, currents not
    /// decreasing, times not increasing.
    fn assert_well_formed(points: &[TccPoint]) {
        let mut previous: Option<TccPoint> = None;
        for point in points {
            assert!(point.current_a.is_finite() && point.current_a > 0.0);
            assert!(point.time_s.is_finite());
            assert!(point.time_s >= MIN_TIME_S && point.time_s <= MAX_TIME_S);
            if let Some(before) = previous {
                assert!(point.current_a >= before.current_a);
                assert!(point.time_s <= before.time_s);
            }
            previous = Some(*point);
        }
    }

    /// IEEE very inverse, TD 1, pickup 1000 A: 60 currents from 1030 A to
    /// 40 000 A with a constant ratio (40/1.03)^(1/59), each time that of
    /// the equation. At 1.03 the time is 19.61/0.0609 + 0.491 = 322.5 s,
    /// inside the range.
    #[test]
    fn inverse_curve_by_the_rule_of_section_17_5() {
        let curve = resolve_curve(&dial_curve(F::IeeeVeryInverse, 1.0)).unwrap();
        let points = nominal_series(&curve, 1000.0).unwrap();
        assert_eq!(points.len(), 60);
        assert_eq!(points[0].current_a, 1030.0);
        assert_eq!(points[59].current_a, 40_000.0);
        close(points[0].time_s, 19.61 / (1.03 * 1.03 - 1.0) + 0.491);
        close(points[59].time_s, 19.61 / 1599.0 + 0.491);
        let ratio = math::exp(math::ln(40.0 / 1.03) / 59.0);
        for (index, pair) in points.windows(2).enumerate() {
            close(pair[1].current_a / pair[0].current_a, ratio);
            let multiple = pair[1].current_a / 1000.0;
            close(pair[1].time_s, 19.61 / (multiple * multiple - 1.0) + 0.491);
            assert!(pair[1].time_s < pair[0].time_s, "index {index}");
        }
        assert_well_formed(&points);
    }

    /// IEC long-time inverse, TMS 1: 120/(M - 1) is 4000 s at 1.03 and
    /// passes 1000 s at M = 1.12. On a 500 A pickup the series begins at
    /// (560 A, 1000 s) and continues with the grid points above 560 A.
    #[test]
    fn slower_part_is_left_out_where_the_curve_passes_the_highest_time() {
        let curve = resolve_curve(&dial_curve(F::IecLongTimeInverse, 1.0)).unwrap();
        let points = nominal_series(&curve, 500.0).unwrap();
        close(points[0].current_a, 560.0);
        assert_eq!(points[0].time_s, 1000.0);
        // Grid points above 1.12: index k with 1.03 x r^k > 1.12.
        let ratio = math::exp(math::ln(40.0 / 1.03) / 59.0);
        let mut grid_multiple = 1.03;
        let mut dropped = 0;
        for _ in 0..60 {
            if grid_multiple <= 1.12 {
                dropped += 1;
            }
            grid_multiple *= ratio;
        }
        assert_eq!(dropped, 2);
        assert_eq!(points.len(), 1 + 60 - dropped);
        close(points[1].current_a, 500.0 * 1.03 * ratio * ratio);
        assert_well_formed(&points);
        // A curve slower than the highest time over the whole range is
        // not drawn.
        let slow = resolve_curve(&dial_curve(F::IecLongTimeInverse, 400.0)).unwrap();
        assert!(nominal_series(&slow, 500.0).unwrap().is_empty());
    }

    /// IEC extremely inverse, TMS 0.05: 4/(M^2 - 1) reaches 0.01 s at
    /// M = sqrt(401) = 20.02498. From there on the curve is drawn at
    /// 0.01 s.
    #[test]
    fn faster_part_is_drawn_at_the_lowest_time() {
        let curve = resolve_curve(&dial_curve(F::IecExtremelyInverse, 0.05)).unwrap();
        let points = nominal_series(&curve, 100.0).unwrap();
        let passing = 100.0 * 401.0_f64.sqrt();
        let knee = points.iter().find(|point| point.time_s == 0.01).unwrap();
        close(knee.current_a, passing);
        for point in &points {
            if point.current_a > passing {
                assert_eq!(point.time_s, 0.01);
            } else if point.current_a < passing * (1.0 - 1e-9) {
                assert!(point.time_s > 0.01);
            }
        }
        assert_eq!(points.len(), 61);
        assert_eq!(points[60].current_a, 4000.0);
        assert_well_formed(&points);
    }

    /// Custom points (2, 10 s), (4, 2.5 s), (10, 1 s) on a 100 A pickup:
    /// horizontal line from 103 A to 200 A at 10 s, the points, and the
    /// vertical line at 1000 A down to 0.01 s.
    #[test]
    fn custom_curve_by_its_points() {
        let curve = resolve_curve(&custom_curve(&[(2.0, 10.0), (4.0, 2.5), (10.0, 1.0)])).unwrap();
        assert_eq!(
            pairs(&nominal_series(&curve, 100.0).unwrap()),
            vec![
                (103.0, 10.0),
                (200.0, 10.0),
                (400.0, 2.5),
                (1000.0, 1.0),
                (1000.0, 0.01)
            ]
        );
        // A list that reaches beyond 40 times the pickup: no vertical
        // line, the last point is read from the curve. Points (2, 100 s),
        // (80, 2.5 s): t = 200 / M, at M = 40 it is 5 s.
        let long = resolve_curve(&custom_curve(&[(2.0, 100.0), (80.0, 2.5)])).unwrap();
        let found = pairs(&nominal_series(&long, 100.0).unwrap());
        assert_eq!(found.len(), 3);
        assert_eq!(found[0], (103.0, 100.0));
        assert_eq!(found[1], (200.0, 100.0));
        assert_eq!(found[2].0, 4000.0);
        close(found[2].1, 5.0);
        // A list that begins at 1.02 times the pickup, below the range:
        // the series begins on the curve at 1.03. Points (1.02, 10 s),
        // (1.0404, 2.5 s): t = 10 x (1.02 / M)^70.006..., read between.
        let early = resolve_curve(&custom_curve(&[(1.02, 10.0), (1.0404, 2.5)])).unwrap();
        let found = pairs(&nominal_series(&early, 100.0).unwrap());
        assert_eq!(found.len(), 3);
        assert_eq!(found[0].0, 103.0);
        assert!(found[0].1 < 10.0 && found[0].1 > 2.5);
        close(found[1].0, 104.04);
        assert_eq!(found[1].1, 2.5);
        assert_eq!(found[2], (found[1].0, 0.01));
    }

    /// Custom points that begin above the highest time: (1.5, 5000 s),
    /// (3, 100 s), (6, 0.004 s). Between the first two the curve passes
    /// 1000 s at M = 1.5 x 2^(ln(0.2)/ln(0.02)) = 1.99548; between the
    /// last two it passes 0.01 s at M = 3 x 2^(ln(1e-4)/ln(4e-5)) =
    /// 5.62711.
    #[test]
    fn custom_curve_through_the_range_of_times() {
        let curve =
            resolve_curve(&custom_curve(&[(1.5, 5000.0), (3.0, 100.0), (6.0, 0.004)])).unwrap();
        let points = nominal_series(&curve, 1000.0).unwrap();
        let found = pairs(&points);
        assert_eq!(found.len(), 4);
        close(
            found[0].0,
            1000.0 * 1.5 * math::exp(math::ln(2.0) * (math::ln(0.2) / math::ln(0.02))),
        );
        assert_eq!(found[0].1, 1000.0);
        assert_eq!(found[1], (3000.0, 100.0));
        close(
            found[2].0,
            1000.0 * 3.0 * math::exp(math::ln(2.0) * (math::ln(1e-4) / math::ln(4e-5))),
        );
        assert_eq!(found[2].1, 0.01);
        assert_eq!(found[3], (6000.0, 0.01));
        assert_well_formed(&points);
        // Every point above the highest time: only the vertical line at
        // the last point is inside the range.
        let slow = resolve_curve(&custom_curve(&[(1.5, 9000.0), (3.0, 2000.0)])).unwrap();
        assert_eq!(
            pairs(&nominal_series(&slow, 1000.0).unwrap()),
            vec![(3000.0, 1000.0), (3000.0, 0.01)]
        );
    }

    /// A definite-time element of 0.5 s on a 2000 A pickup: vertical line
    /// at 2000 A from 1000 s to 0.5 s, horizontal line to 80 000 A. An
    /// instantaneous element: the same at 0.01 s.
    #[test]
    fn definite_time_and_instantaneous_elements() {
        let curve = resolve_curve(&definite(0.5)).unwrap();
        assert_eq!(
            pairs(&nominal_series(&curve, 2000.0).unwrap()),
            vec![(2000.0, 1000.0), (2000.0, 0.5), (80_000.0, 0.5)]
        );
        let instantaneous =
            resolve_element_curve(None, Some(OvercurrentKind::Instantaneous50)).unwrap();
        assert_eq!(
            pairs(&nominal_series(&instantaneous, 2000.0).unwrap()),
            vec![(2000.0, 1000.0), (2000.0, 0.01), (80_000.0, 0.01)]
        );
        // A delay equal to the highest time: the horizontal line only.
        let curve = resolve_curve(&definite(1000.0)).unwrap();
        assert_eq!(
            pairs(&nominal_series(&curve, 2000.0).unwrap()),
            vec![(2000.0, 1000.0), (80_000.0, 1000.0)]
        );
        // A longer delay is outside the range.
        let curve = resolve_curve(&definite(1200.0)).unwrap();
        assert!(nominal_series(&curve, 2000.0).unwrap().is_empty());
    }

    /// The fastest series is drawn with the lowest pickup: IEEE extremely
    /// inverse TD 2 on 1000 A, -5 % pickup, -10 % and -0.05 s: 60 currents
    /// from 1.03 x 950 A to 40 x 950 A, each at
    /// max(0, t(I/950) x 0.9 - 0.05).
    #[test]
    fn fastest_series_of_an_inverse_curve() {
        let fastest = fastest_of(
            &dial_curve(F::IeeeExtremelyInverse, 2.0),
            1000.0,
            &percent(5.0),
            Some(&time_tolerance(10.0, 0.05)),
        );
        let points = fastest_series(&fastest).unwrap();
        assert_eq!(points.len(), 60);
        close(points[0].current_a, 978.5);
        close(points[59].current_a, 38_000.0);
        for point in &points {
            let multiple = point.current_a / 950.0;
            let expected = 2.0 * (28.2 / (multiple * multiple - 1.0) + 0.1217) * 0.9 - 0.05;
            close(point.time_s, expected);
            // The same number as the fastest time at that current.
            let direct = fastest
                .time_at(point.current_a)
                .unwrap()
                .operation
                .time_s()
                .unwrap();
            close(point.time_s, direct);
        }
        assert_well_formed(&points);
        // Definite time 0.5 s, -5 % and -0.02 s: 0.455 s from 1900 A.
        let fastest = fastest_of(
            &definite(0.5),
            2000.0,
            &percent(5.0),
            Some(&time_tolerance(5.0, 0.02)),
        );
        let found = pairs(&fastest_series(&fastest).unwrap());
        assert_eq!(found.len(), 3);
        assert_eq!(found[0], (1900.0, 1000.0));
        assert_eq!(found[1].0, 1900.0);
        close(found[1].1, 0.455);
        assert_eq!(found[2].0, 76_000.0);
    }

    fn with_lower(points: &[(f64, f64)], lower: &[(f64, f64)]) -> TimeCurve {
        let mut curve = custom_curve(points);
        curve.points_lower = lower
            .iter()
            .map(|&(multiple, time_s)| CurvePoint { time_s, multiple })
            .collect();
        curve
    }

    /// pointsLower (1.2, 50 s), (2, 8 s), (10, 0.5 s) on a 1000 A pickup
    /// with -10 % (I_low = 900 A): horizontal line at 50 s from 927 A
    /// (1.03 x 900 A) to 1200 A, the points at their multiples of 1000 A,
    /// and the vertical line at 10 000 A.
    #[test]
    fn fastest_series_from_points_lower() {
        let curve = with_lower(
            &[(1.2, 70.0), (2.0, 11.0), (10.0, 0.7)],
            &[(1.2, 50.0), (2.0, 8.0), (10.0, 0.5)],
        );
        // Both terms of the time tolerance entered as 0: the list states
        // the fastest times.
        let entered = time_tolerance(0.0, 0.0);
        let fastest = fastest_of(&curve, 1000.0, &percent(10.0), Some(&entered));
        let found = pairs(&fastest_series(&fastest).unwrap());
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
        // A time tolerance of 5 % and 0.05 s is applied to the times of
        // the list (architecture 14.2): 50 x 0.95 - 0.05 = 47.45 s,
        // 8 x 0.95 - 0.05 = 7.55 s, 0.5 x 0.95 - 0.05 = 0.425 s.
        let reduced = fastest_of(
            &curve,
            1000.0,
            &percent(10.0),
            Some(&time_tolerance(5.0, 0.05)),
        );
        let found_reduced = pairs(&fastest_series(&reduced).unwrap());
        assert_eq!(found_reduced.len(), 5);
        for (point, (current, time_s)) in found_reduced.iter().zip([
            (927.0, 47.45),
            (1200.0, 47.45),
            (2000.0, 7.55),
            (10_000.0, 0.425),
            (10_000.0, 0.01),
        ]) {
            close(point.0, current);
            close(point.1, time_s);
        }
        // A band far above the setting, with lists that end at 8 times
        // the setting: the lowest pickup, 9000 A, lies above the last
        // point, where the element is taken to operate without delay: a
        // line at 0.01 s from 1.03 to 40 times it.
        let short = with_lower(
            &[(1.2, 70.0), (2.0, 11.0), (8.0, 0.9)],
            &[(1.2, 50.0), (2.0, 8.0), (8.0, 0.6)],
        );
        let band = PickupTolerance::Band {
            no_trip_multiple: Some(9.0),
            must_trip_multiple: Some(9.5),
            curve_multiples_of: Some(crate::model::CurveMultiplesOf::Setting),
        };
        let fastest = fastest_of(&short, 1000.0, &band, Some(&entered));
        let found = pairs(&fastest_series(&fastest).unwrap());
        assert_eq!(found.len(), 2);
        close(found[0].0, 9270.0);
        close(found[1].0, 360_000.0);
        assert!(found.iter().all(|point| point.1 == 0.01));
    }

    /// A band above the setting (architecture 14.2 and 17.5): the series
    /// covers 1.03 to 40 times the lowest pickup, and the times are read
    /// in multiples of the setting. IEC very inverse TMS 1 on 100 A, band
    /// 1.10 / 1.20, no time tolerance: I_low = 110 A; from 113.3 A, where
    /// M = 1.133 and t = 13.5 / 0.133 = 101.50 s, to 4400 A, where M = 44
    /// and t = 13.5 / 43 = 0.31395 s.
    #[test]
    fn fastest_series_of_a_band_above_the_setting() {
        let band = PickupTolerance::Band {
            no_trip_multiple: Some(1.10),
            must_trip_multiple: Some(1.20),
            curve_multiples_of: Some(crate::model::CurveMultiplesOf::Setting),
        };
        let fastest = fastest_of(
            &dial_curve(F::IecVeryInverse, 1.0),
            100.0,
            &band,
            Some(&time_tolerance(0.0, 0.0)),
        );
        let points = fastest_series(&fastest).unwrap();
        assert_eq!(points.len(), 60);
        close(points[0].current_a, 113.3);
        close(points[0].time_s, 13.5 / 0.133);
        close(points[59].current_a, 4400.0);
        close(points[59].time_s, 13.5 / 43.0);
        for point in &points {
            close(point.time_s, 13.5 / (point.current_a / 100.0 - 1.0));
        }
        assert_well_formed(&points);
    }

    /// Custom points with a time tolerance: the points are at their
    /// multiples of the lowest pickup, each at its fastest time. Points
    /// (2, 10 s), (4, 2.5 s), (10, 1 s), pickup 100 A, -5 % (I_low =
    /// 95 A), -0 % and -0.5 s.
    #[test]
    fn fastest_series_of_custom_points_with_time_tolerance() {
        let fastest = fastest_of(
            &custom_curve(&[(2.0, 10.0), (4.0, 2.5), (10.0, 1.0)]),
            100.0,
            &percent(5.0),
            Some(&time_tolerance(0.0, 0.5)),
        );
        let found = pairs(&fastest_series(&fastest).unwrap());
        assert_eq!(found.len(), 5);
        close(found[0].0, 97.85);
        assert_eq!(found[0].1, 9.5);
        assert_eq!(found[1], (190.0, 9.5));
        assert_eq!(found[2], (380.0, 2.0));
        assert_eq!(found[3], (950.0, 0.5));
        assert_eq!(found[4], (950.0, 0.01));
    }

    /// The capability of calculation-basis 4.6 as steps: one 40 MVA
    /// resource at 21.905 kV (I_k = 1054.29 A), 1.20 from 0 s, 1.10 from
    /// 1 s, 1.00 from 10 s. Ordered by current: 1054.29 A from 1000 s
    /// down to 10 s, 1159.72 A down to 1 s, 1265.15 A down to 0.01 s.
    #[test]
    fn capability_series_by_its_breakpoints() {
        let curve = capability_curve(
            &[(0.0, 1.2), (1.0, 1.1), (10.0, 1.0)],
            CurveInterpolation::Step,
        );
        let voltage = 345.0 * 22.0 / 346.5;
        let capability = summed(voltage, &[(40.0, 0.85, &curve)], &[]);
        let basis = 40_000.0 / (3.0_f64.sqrt() * voltage);
        for sum in [
            CapabilitySum::VectorAtRatedPowerFactor,
            CapabilitySum::Arithmetic,
        ] {
            let points = capability_series(&capability, sum).unwrap();
            let found = pairs(&points);
            assert_eq!(found.len(), 6);
            for (index, (multiple, time_s)) in [
                (1.0, 1000.0),
                (1.0, 10.0),
                (1.1, 10.0),
                (1.1, 1.0),
                (1.2, 1.0),
                (1.2, 0.01),
            ]
            .into_iter()
            .enumerate()
            {
                close(found[index].0, multiple * basis);
                assert_eq!(found[index].1, time_s);
            }
            assert_well_formed(&points);
        }
        // 40 MVA at 21.9048 kV (scripts/option5b_ref.py of the fix stage).
        close(basis, 1_054.291_795_911_49);
        // A flat capability: one line from 1000 s down to 0.01 s. A
        // breakpoint outside the range of times, or one at which this
        // sum does not change, adds no point.
        let flat = capability_curve(&[(0.0, 1.0)], CurveInterpolation::Step);
        let late = capability_curve(
            &[(0.0, 1.5), (0.005, 1.2), (5.0, 1.2), (2000.0, 1.0)],
            CurveInterpolation::Step,
        );
        let found = pairs(
            &capability_series(
                &summed(voltage, &[(40.0, 0.85, &flat)], &[]),
                CapabilitySum::Arithmetic,
            )
            .unwrap(),
        );
        assert_eq!(found.len(), 2);
        assert_eq!((found[0].1, found[1].1), (1000.0, 0.01));
        let found = pairs(
            &capability_series(
                &summed(voltage, &[(40.0, 0.85, &late)], &[]),
                CapabilitySum::Arithmetic,
            )
            .unwrap(),
        );
        assert_eq!(found.len(), 2);
        close(found[0].0, 1.2 * basis);
        close(found[1].0, 1.2 * basis);
        // CURVES-C07. Breakpoints at the two ends of the range of times
        // themselves, 0.01 s and 1000 s: the step at 0.01 s lies before
        // the range and the step at 1000 s after it. One line at the
        // capability from 0.01 s on, 1.2 x 1054.2918 A = 1265.1502 A.
        let ends = capability_curve(
            &[(0.0, 1.3), (0.01, 1.2), (1000.0, 1.0)],
            CurveInterpolation::Step,
        );
        for sum in [
            CapabilitySum::VectorAtRatedPowerFactor,
            CapabilitySum::Arithmetic,
        ] {
            let points =
                capability_series(&summed(voltage, &[(40.0, 0.85, &ends)], &[]), sum).unwrap();
            let found = pairs(&points);
            assert_eq!(found.len(), 2, "{found:?}");
            close(found[0].0, 1_265.150_155_093_79);
            assert_eq!(found[0].1, 1000.0);
            close(found[1].0, 1_265.150_155_093_79);
            assert_eq!(found[1].1, 0.01);
            assert_well_formed(&points);
        }
    }

    /// A curve entered as `logLog` is drawn as steps at its points, each
    /// at the capability at its beginning: (0, 2.0), (1, 2.0), (100, 1.0)
    /// falls on a line between 1 s and 100 s; the step from 1 s is at
    /// 2.0, the step from 100 s at 1.0.
    #[test]
    fn capability_series_of_a_log_log_curve() {
        let curve = capability_curve(
            &[(0.0, 2.0), (1.0, 2.0), (100.0, 1.0)],
            CurveInterpolation::LogLog,
        );
        let capability = summed(13.8, &[(10.0, 1.0, &curve)], &[]);
        let basis = 10_000.0 / (3.0_f64.sqrt() * 13.8);
        let found = pairs(&capability_series(&capability, CapabilitySum::Arithmetic).unwrap());
        assert_eq!(found.len(), 4);
        close(found[0].0, basis);
        assert_eq!(found[0].1, 1000.0);
        close(found[1].0, basis);
        assert_eq!(found[1].1, 100.0);
        close(found[2].0, 2.0 * basis);
        assert_eq!(found[2].1, 100.0);
        close(found[3].0, 2.0 * basis);
        assert_eq!(found[3].1, 0.01);
    }

    #[test]
    fn no_series_contains_a_number_that_is_not_finite() {
        let mut curves: Vec<TimeCurve> = ALL_FAMILIES
            .iter()
            .filter(|family| {
                !matches!(family, F::DefiniteTime | F::I2t | F::Parametric | F::Custom)
            })
            .flat_map(|family| [0.01, 1.0, 600.0].map(|dial| dial_curve(*family, dial)))
            .collect();
        curves.extend([
            definite(0.0),
            definite(0.004),
            definite(999.0),
            definite(5000.0),
            i2t(10.0, 6.0),
            i2t(0.001, 6.0),
            parametric(1.0, 0.0515, 0.114, 0.02),
            parametric(3.0, 80.0, 0.0, 2.0),
            custom_curve(&[(1.001, 1e6), (1.5, 100.0), (50.0, 1e-5)]),
            custom_curve(&[(45.0, 3.0)]),
            with_lower(&[(1.5, 300.0), (9.0, 2.0)], &[(1.4, 200.0), (60.0, 0.001)]),
        ]);
        let tolerances = [
            (percent(0.0), time_tolerance(0.0, 0.0)),
            (percent(49.0), time_tolerance(49.0, 30.0)),
        ];
        for curve in &curves {
            let resolved = resolve_curve(curve).unwrap();
            for pickup in [1e-3, 1.0, 5000.0, 1e9] {
                assert_well_formed(&nominal_series(&resolved, pickup).unwrap());
                for (pickup_tolerance, time_tol) in &tolerances {
                    let fastest = fastest_of(curve, pickup, pickup_tolerance, Some(time_tol));
                    assert_well_formed(&fastest_series(&fastest).unwrap());
                }
            }
        }
    }

    #[test]
    fn unusable_arguments_are_typed_errors() {
        let curve = resolve_curve(&dial_curve(F::IecVeryInverse, 1.0)).unwrap();
        for bad in [0.0, -5.0, f64::NAN, f64::INFINITY] {
            let error = nominal_series(&curve, bad).unwrap_err();
            assert_eq!(error.issues()[0].input, CurveInput::Pickup);
        }
        // A current beyond the largest number.
        assert!(nominal_series(&curve, 1e308).is_err());
        assert!(nominal_series(&resolve_curve(&definite(1.0)).unwrap(), 1e308).is_err());
    }
}
