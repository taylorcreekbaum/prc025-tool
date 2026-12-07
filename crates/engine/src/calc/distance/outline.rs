//! Boundary curves of the operating region: the outline for the R-X plot
//! (architecture 17.5) and the sector question of architecture 12.1.
//!
//! The boundary of the operating region is made of pieces of a few curves:
//! the circles and straight lines of the shape, the two blinders and the
//! boundary of the load region. Every curve is cut at each point where it
//! meets another curve; a piece between two cuts belongs to the outline
//! when the region lies on exactly one side of it. The pieces are then
//! joined into closed loops and the arcs sampled.

use std::f64::consts::TAU;

use super::build::Shape;
use super::geom::{edges, norm_deg, unit};
use super::ray::{checked_angle, checked_magnitude};
use super::{
    Argument, ArgumentProblem, Characteristic, CharacteristicPlot, DistanceError,
    LoadRegionGeometry, Point, Polyline, ShapeGeometry, ARC_STEP_DEG, LIMIT_ARC_DEG, MAX_OHMS,
};

/// Largest clip radius accepted, ohms: three times the largest limit or
/// reach with room to spare.
const MAX_CLIP_OHMS: f64 = 1.0e3 * MAX_OHMS;

/// Points closer than this fraction of the extent of the shape are one
/// corner of the outline.
const SNAP: f64 = 1.0e-9;

/// The modifiers (blinders, load region) are followed out to this multiple
/// of the extent of the shape; no operating point lies beyond the extent.
const FAR: f64 = 2.5;

/// Offset of the probes around a critical angle in
/// [`Characteristic::operates_in_sector`], degrees.
const PROBE_DEG: f64 = 1.0e-7;

#[derive(Debug, Clone, Copy)]
enum Curve {
    Segment { a: Point, b: Point },
    Circle { c: Point, r: f64 },
}

/// Curves with the points where they are already known to meet.
#[derive(Debug, Default)]
struct CurveSet {
    curves: Vec<Curve>,
    /// Meeting points known in closed form (`Z_R` and `Z_F` of a lens).
    known: Vec<Point>,
    /// Pairs of curves whose meeting points are all in `known`.
    known_pairs: Vec<(usize, usize)>,
}

/// A directed piece of the outline, the region on its left.
#[derive(Debug, Clone, Copy)]
struct Piece {
    from: usize,
    to: usize,
    path: Path,
}

#[derive(Debug, Clone, Copy)]
enum Path {
    Line,
    /// Arc of the circle about `c` with radius `r` from the angle `start`
    /// over `sweep` radians (positive counter-clockwise).
    Arc {
        c: Point,
        r: f64,
        start: f64,
        sweep: f64,
    },
}

fn on_circle(c: Point, r: f64, angle: f64) -> Point {
    c.plus(Point::new(r * angle.cos(), r * angle.sin()))
}

fn clip_error(problem: ArgumentProblem) -> DistanceError {
    DistanceError::Argument {
        argument: Argument::ClipRadius,
        problem,
    }
}

fn checked_clip(clip_radius: f64) -> Result<f64, DistanceError> {
    if !clip_radius.is_finite() {
        Err(clip_error(ArgumentProblem::NotFinite))
    } else if clip_radius <= 0.0 {
        Err(clip_error(ArgumentProblem::NotPositive))
    } else if clip_radius > MAX_CLIP_OHMS {
        Err(clip_error(ArgumentProblem::OutOfSupportedRange))
    } else {
        Ok(clip_radius)
    }
}

/// Points of an arc about `c` from `start_deg` over `sweep_deg` degrees, in
/// equal steps of at most [`ARC_STEP_DEG`], both ends included.
fn arc_points(c: Point, r: f64, start_deg: f64, sweep_deg: f64) -> Vec<Point> {
    let steps = arc_steps(sweep_deg.to_radians());
    (0..=steps)
        .map(|i| {
            let deg = start_deg + sweep_deg * f64::from(i) / f64::from(steps);
            c.plus(unit(deg).scaled(r))
        })
        .collect()
}

/// Number of equal steps of at most [`ARC_STEP_DEG`] for a sweep in
/// radians; at least 1 and at most 72.
fn arc_steps(sweep: f64) -> u32 {
    let steps = (sweep.abs().to_degrees() / ARC_STEP_DEG - 1.0e-9).ceil();
    if steps >= 72.0 {
        72
    } else if steps >= 1.0 {
        steps as u32
    } else {
        1
    }
}

// ---------------------------------------------------------------------------
// Curves of a characteristic
// ---------------------------------------------------------------------------

impl Characteristic {
    /// The boundary curves of the shape as set.
    fn shape_curves(&self) -> CurveSet {
        let mut set = CurveSet::default();
        match &self.shape {
            Shape::Discs { discs, .. } => {
                for d in discs {
                    set.curves.push(Curve::Circle {
                        c: d.center(),
                        r: d.radius(),
                    });
                }
                if discs.len() == 2 {
                    // The two circles of a lens or tomato meet at Z_R and
                    // Z_F and nowhere else.
                    if let ShapeGeometry::Lens {
                        mta_deg,
                        forward_reach,
                        reverse_reach,
                        ..
                    } = self.geometry
                    {
                        let e = unit(mta_deg);
                        set.known.push(e.scaled(forward_reach));
                        set.known.push(e.scaled(-reverse_reach));
                        set.known_pairs.push((0, 1));
                    }
                }
            }
            Shape::Strips { .. } => {
                if let ShapeGeometry::Quadrilateral { corners, .. } = &self.geometry {
                    for (a, b) in edges(corners) {
                        set.curves.push(Curve::Segment { a, b });
                    }
                }
            }
            Shape::Polygon(pts) => {
                for (a, b) in edges(pts) {
                    set.curves.push(Curve::Segment { a, b });
                }
            }
        }
        set
    }

    /// The boundary curves of the shape, the blinders and the load region.
    /// Lines without an end are followed to `FAR` times the extent.
    fn all_curves(&self) -> CurveSet {
        let mut set = self.shape_curves();
        let far = FAR * self.extent;
        if let Some(pair) = &self.blinders {
            let d = pair.geometry.perpendicular_distance;
            if d < far {
                let n = pair.strip.n;
                let along = n.left();
                let half = ((far - d) * (far + d)).sqrt();
                for side in [1.0, -1.0] {
                    let foot = n.scaled(side * d);
                    set.curves.push(Curve::Segment {
                        a: foot.minus(along.scaled(half)),
                        b: foot.plus(along.scaled(half)),
                    });
                }
            }
        }
        match self.load {
            None => {}
            Some(LoadRegionGeometry::ImpedanceArc {
                reach,
                positive_angle_deg,
                negative_angle_deg,
            }) => {
                if reach < far {
                    set.curves.push(Curve::Circle {
                        c: Point::ORIGIN,
                        r: reach,
                    });
                    for deg in [positive_angle_deg, negative_angle_deg] {
                        set.curves.push(Curve::Segment {
                            a: Point::polar(reach, deg),
                            b: Point::polar(far, deg),
                        });
                    }
                }
            }
            Some(LoadRegionGeometry::ResistiveReach {
                resistive_reach,
                angle_deg,
            }) => {
                if resistive_reach < far {
                    let up = unit(angle_deg);
                    let corner_distance = resistive_reach / up.r;
                    if corner_distance < far {
                        let height = resistive_reach * up.x / up.r;
                        let top = Point::new(resistive_reach, height);
                        let bottom = Point::new(resistive_reach, -height);
                        set.curves.push(Curve::Segment { a: bottom, b: top });
                        set.curves.push(Curve::Segment {
                            a: top,
                            b: Point::polar(far, angle_deg),
                        });
                        set.curves.push(Curve::Segment {
                            a: bottom,
                            b: Point::polar(far, -angle_deg),
                        });
                    } else {
                        let height = ((far - resistive_reach) * (far + resistive_reach)).sqrt();
                        set.curves.push(Curve::Segment {
                            a: Point::new(resistive_reach, -height),
                            b: Point::new(resistive_reach, height),
                        });
                    }
                }
            }
        }
        set
    }
}

// ---------------------------------------------------------------------------
// Meeting points of two curves
// ---------------------------------------------------------------------------

fn meet(first: Curve, second: Curve, tol: f64, out: &mut Vec<Point>) {
    match (first, second) {
        (Curve::Segment { a, b }, Curve::Segment { a: c, b: d }) => {
            segment_segment(a, b, c, d, tol, out);
        }
        (Curve::Segment { a, b }, Curve::Circle { c, r })
        | (Curve::Circle { c, r }, Curve::Segment { a, b }) => {
            segment_circle(a, b, c, r, tol, out);
        }
        (Curve::Circle { c: c1, r: r1 }, Curve::Circle { c: c2, r: r2 }) => {
            circle_circle(c1, r1, c2, r2, tol, out);
        }
    }
}

fn segment_segment(a: Point, b: Point, c: Point, d: Point, tol: f64, out: &mut Vec<Point>) {
    let r = b.minus(a);
    let s = d.minus(c);
    let (len_r, len_s) = (r.norm(), s.norm());
    let denominator = r.cross(s);
    if len_r == 0.0 || len_s == 0.0 || denominator.abs() <= 1.0e-14 * len_r * len_s {
        // Parallel or along each other: no single meeting point. End
        // points are corners already.
        return;
    }
    let t = c.minus(a).cross(s) / denominator;
    let w = c.minus(a).cross(r) / denominator;
    let within = |param: f64, len: f64| param * len >= -tol && param * len <= len + tol;
    if within(t, len_r) && within(w, len_s) {
        out.push(a.plus(r.scaled(t)));
    }
}

fn segment_circle(a: Point, b: Point, c: Point, r: f64, tol: f64, out: &mut Vec<Point>) {
    let d = b.minus(a);
    let len = d.norm();
    if len == 0.0 {
        return;
    }
    let u = d.scaled(1.0 / len);
    let f = c.minus(a);
    let along = f.dot(u);
    let h = f.cross(u).abs();
    if h > r + tol {
        return;
    }
    let half = if h >= r {
        0.0
    } else {
        ((r - h) * (r + h)).sqrt()
    };
    for s in [along - half, along + half] {
        if s >= -tol && s <= len + tol {
            out.push(a.plus(u.scaled(s)));
        }
        if half == 0.0 {
            break;
        }
    }
}

fn circle_circle(c1: Point, r1: f64, c2: Point, r2: f64, tol: f64, out: &mut Vec<Point>) {
    let between = c2.minus(c1);
    let d = between.norm();
    if d == 0.0 || d > r1 + r2 + tol || d < (r1 - r2).abs() - tol {
        return;
    }
    let u = between.scaled(1.0 / d);
    let x = 0.5 * (d + (r1 - r2) * (r1 + r2) / d);
    let y2 = (r1 - x) * (r1 + x);
    let y = if y2 > 0.0 { y2.sqrt() } else { 0.0 };
    let base = c1.plus(u.scaled(x));
    out.push(base.plus(u.left().scaled(y)));
    if y > 0.0 {
        out.push(base.minus(u.left().scaled(y)));
    }
}

impl CurveSet {
    /// Every point where two curves meet, the end points of the segments
    /// and the known points.
    fn meeting_points(&self, tol: f64) -> Vec<Point> {
        let mut out = self.known.clone();
        for curve in &self.curves {
            if let Curve::Segment { a, b } = curve {
                out.push(*a);
                out.push(*b);
            }
        }
        for (i, first) in self.curves.iter().enumerate() {
            for (j, second) in self.curves.iter().enumerate().skip(i + 1) {
                if !self.known_pairs.contains(&(i, j)) {
                    meet(*first, *second, tol, &mut out);
                }
            }
        }
        out.retain(|p| p.is_finite());
        out
    }
}

// ---------------------------------------------------------------------------
// Outline
// ---------------------------------------------------------------------------

struct Corners {
    points: Vec<Point>,
    snap: f64,
}

impl Corners {
    /// Index of the corner at `p`, added when none is within `snap`.
    fn index_of(&mut self, p: Point) -> usize {
        match self
            .points
            .iter()
            .position(|q| q.minus(p).norm() <= self.snap)
        {
            Some(i) => i,
            None => {
                let index = self.points.len();
                self.points.push(p);
                index
            }
        }
    }

    fn at(&self, index: usize) -> Point {
        self.points.get(index).copied().unwrap_or(Point::ORIGIN)
    }
}

/// The outline of the region `inside` as closed loops, from the curves
/// that carry its boundary. `extent` is the reference of the tolerances.
fn trace(set: &CurveSet, inside: &dyn Fn(Point) -> bool, extent: f64) -> Vec<Polyline> {
    let snap = SNAP * extent;
    let mut corners = Corners {
        points: Vec::new(),
        snap,
    };
    for p in set.meeting_points(snap) {
        corners.index_of(p);
    }

    // Cut every curve at the corners that lie on it.
    let mut candidates: Vec<Piece> = Vec::new();
    for curve in &set.curves {
        match *curve {
            Curve::Segment { a, b } => {
                let d = b.minus(a);
                let len = d.norm();
                if len <= snap {
                    continue;
                }
                let u = d.scaled(1.0 / len);
                let mut cuts: Vec<(f64, usize)> = corners
                    .points
                    .iter()
                    .enumerate()
                    .filter_map(|(i, p)| {
                        let rel = p.minus(a);
                        let s = rel.dot(u);
                        let off = rel.cross(u).abs();
                        (off <= 2.0 * snap && s >= -2.0 * snap && s <= len + 2.0 * snap)
                            .then_some((s, i))
                    })
                    .collect();
                cuts.sort_by(|p, q| p.0.total_cmp(&q.0));
                for pair in cuts.windows(2) {
                    if let [(_, from), (_, to)] = pair {
                        if from != to {
                            candidates.push(Piece {
                                from: *from,
                                to: *to,
                                path: Path::Line,
                            });
                        }
                    }
                }
            }
            Curve::Circle { c, r } => {
                let on_tol = (2.0 * snap).max(1.0e-11 * (c.norm() + r));
                let mut cuts: Vec<(f64, usize)> = corners
                    .points
                    .iter()
                    .enumerate()
                    .filter_map(|(i, p)| {
                        let rel = p.minus(c);
                        ((rel.norm() - r).abs() <= on_tol).then(|| (rel.x.atan2(rel.r), i))
                    })
                    .collect();
                if cuts.is_empty() {
                    cuts.push((0.0, corners.index_of(on_circle(c, r, 0.0))));
                }
                cuts.sort_by(|p, q| p.0.total_cmp(&q.0));
                cuts.dedup_by_key(|cut| cut.1);
                if cuts.len() > 1 && cuts.first().map(|f| f.1) == cuts.last().map(|l| l.1) {
                    cuts.pop();
                }
                let following = cuts.iter().cycle().skip(1);
                for ((start, from), (end, to)) in cuts.iter().zip(following) {
                    let mut sweep = end - start;
                    if sweep <= 0.0 {
                        sweep += TAU;
                    }
                    candidates.push(Piece {
                        from: *from,
                        to: *to,
                        path: Path::Arc {
                            c,
                            r,
                            start: *start,
                            sweep,
                        },
                    });
                }
            }
        }
    }

    // Keep the pieces with the region on exactly one side, directed so
    // that the region is on the left.
    let mut pieces: Vec<Piece> = Vec::new();
    for piece in candidates {
        let (from, to) = (corners.at(piece.from), corners.at(piece.to));
        let (middle, left, len) = match piece.path {
            Path::Line => {
                let d = to.minus(from);
                let len = d.norm();
                if len == 0.0 {
                    continue;
                }
                (
                    from.plus(d.scaled(0.5)),
                    d.left().scaled(1.0 / len),
                    len,
                )
            }
            Path::Arc { c, r, start, sweep } => {
                let middle = on_circle(c, r, start + 0.5 * sweep);
                (middle, c.minus(middle).scaled(1.0 / r), r * sweep)
            }
        };
        let probe = (1.0e-3 * len).clamp(1.0e-13 * extent, 1.0e-6 * extent);
        let on_left = inside(middle.plus(left.scaled(probe)));
        let on_right = inside(middle.minus(left.scaled(probe)));
        let directed = match (on_left, on_right) {
            (true, false) => piece,
            (false, true) => Piece {
                from: piece.to,
                to: piece.from,
                path: match piece.path {
                    Path::Line => Path::Line,
                    Path::Arc { c, r, start, sweep } => Path::Arc {
                        c,
                        r,
                        start: start + sweep,
                        sweep: -sweep,
                    },
                },
            },
            _ => continue,
        };
        // Two curves that coincide give the same piece twice.
        let duplicate = pieces.iter().any(|other| {
            other.from == directed.from
                && other.to == directed.to
                && match (other.path, directed.path) {
                    (Path::Line, Path::Line) => true,
                    (
                        Path::Arc {
                            c: c1,
                            r: r1,
                            sweep: s1,
                            ..
                        },
                        Path::Arc {
                            c: c2,
                            r: r2,
                            sweep: s2,
                            ..
                        },
                    ) => {
                        c1.minus(c2).norm() <= 2.0 * snap
                            && (r1 - r2).abs() <= 2.0 * snap
                            && (s1 - s2).abs() <= 1.0e-6
                    }
                    _ => false,
                }
        });
        if !duplicate {
            pieces.push(directed);
        }
    }

    // Join the pieces into loops.
    let mut remaining: Vec<Option<Piece>> = pieces.into_iter().map(Some).collect();
    let mut loops = Vec::new();
    for i in 0..remaining.len() {
        let Some(first) = remaining.get_mut(i).and_then(Option::take) else {
            continue;
        };
        let mut chain = vec![first];
        let mut at = first.to;
        while at != first.from {
            let next = remaining.iter_mut().find_map(|slot| {
                if slot.as_ref().is_some_and(|p| p.from == at) {
                    slot.take()
                } else {
                    None
                }
            });
            let Some(piece) = next else { break };
            at = piece.to;
            chain.push(piece);
        }
        let mut points = vec![corners.at(first.from)];
        for piece in &chain {
            if let Path::Arc { c, r, start, sweep } = piece.path {
                let steps = arc_steps(sweep);
                for k in 1..steps {
                    points.push(on_circle(
                        c,
                        r,
                        start + sweep * f64::from(k) / f64::from(steps),
                    ));
                }
            }
            points.push(corners.at(piece.to));
        }
        loops.push(Polyline {
            points,
            closed: at == first.from,
            open_ended: false,
        });
    }
    loops
}

// ---------------------------------------------------------------------------
// Public functions
// ---------------------------------------------------------------------------

impl Characteristic {
    /// Whether the element operates anywhere in a sector of the plane of
    /// the characteristic as entered: true when a point `Z` other than the
    /// origin with `from_deg <= arg(Z) < to_deg` lies in the operating
    /// region or on its boundary. Angles in degrees; `to_deg` must be
    /// greater than `from_deg` by at most 360.
    ///
    /// Architecture 12.1, direction `towardGeneration`: the reversed
    /// operating region has a point with `R > 0` and `X >= 0` exactly when
    /// the region as entered has a point in the sector from 180 degrees
    /// (included) to 270 degrees (excluded), so the element is
    /// `NotApplicable` when `operates_in_sector(180.0, 270.0)` is false.
    ///
    /// Method: the pattern of crossings of a ray with the boundaries can
    /// change only at the angles of the points where two boundaries meet,
    /// at the tangents from the origin to the circles, at the directions
    /// of the straight boundaries and at the angle limits of the load
    /// region. The ray test is made at each of these angles inside the
    /// sector, a ten-millionth of a degree to either side of it, and half
    /// way between each neighbouring pair. Boundary points count
    /// (module documentation, "Boundaries"), which can only keep an
    /// element in the study.
    ///
    /// Errors: [`Argument::Sector`] when an angle is not finite or the
    /// sector is empty or wider than 360 degrees.
    pub fn operates_in_sector(&self, from_deg: f64, to_deg: f64) -> Result<bool, DistanceError> {
        let from = checked_angle(from_deg, Argument::Sector)?;
        let to = checked_angle(to_deg, Argument::Sector)?;
        let width = to - from;
        if !(width > 0.0 && width <= 360.0) {
            return Err(DistanceError::Argument {
                argument: Argument::Sector,
                problem: ArgumentProblem::EmptySector,
            });
        }
        let set = self.all_curves();
        let tol = SNAP * self.extent;
        let mut critical: Vec<f64> = Vec::new();
        for p in set.meeting_points(tol) {
            if p.norm() > tol {
                critical.push(p.arg_deg());
            }
        }
        for curve in &set.curves {
            match *curve {
                Curve::Segment { a, b } => {
                    let direction = b.minus(a).arg_deg();
                    critical.push(direction);
                    critical.push(direction + 180.0);
                }
                Curve::Circle { c, r } => {
                    let distance = c.norm();
                    if distance > 0.0 && distance >= r - tol {
                        let half = (r / distance).min(1.0).asin().to_degrees();
                        critical.push(c.arg_deg() + half);
                        critical.push(c.arg_deg() - half);
                    }
                }
            }
        }
        match self.load {
            None => {}
            Some(LoadRegionGeometry::ImpedanceArc {
                positive_angle_deg,
                negative_angle_deg,
                ..
            }) => {
                critical.push(positive_angle_deg);
                critical.push(negative_angle_deg);
            }
            Some(LoadRegionGeometry::ResistiveReach { angle_deg, .. }) => {
                critical.push(angle_deg);
                critical.push(-angle_deg);
            }
        }
        // Offsets from the start of the sector, in [0, width].
        let mut offsets: Vec<f64> = critical
            .into_iter()
            .filter(|a| a.is_finite())
            .map(|a| (a - from).rem_euclid(360.0))
            .filter(|o| *o <= width)
            .collect();
        offsets.push(0.0);
        offsets.push(width);
        offsets.sort_by(|a, b| a.total_cmp(b));
        offsets.dedup();

        let mut probes: Vec<f64> = Vec::with_capacity(4 * offsets.len());
        for pair in offsets.windows(2) {
            if let [lo, hi] = pair {
                probes.push(0.5 * (lo + hi));
            }
        }
        for o in &offsets {
            probes.extend([*o, o - PROBE_DEG, o + PROBE_DEG]);
        }
        for offset in probes {
            // The start of the sector is included, its end is not.
            if offset >= 0.0 && offset < width && self.ray_test(from + offset)?.reach > 0.0 {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// Radius at which the lines without an end are clipped in the R-X
    /// plot (architecture 17.5): three times the largest of the limit
    /// magnitudes `limits` and the forward reach. Relay ohms when the
    /// limits are in relay ohms.
    ///
    /// RULE-GAP (architecture 17.5): a `polygon` has no forward reach and a
    /// circle that lies behind the origin has a forward reach that is not
    /// positive. The largest distance of the shape from the origin
    /// ([`Characteristic::extent`]) is used in their place.
    ///
    /// Errors: [`Argument::Limit`] when a limit is not finite, not greater
    /// than zero or outside [`MIN_OHMS`](super::MIN_OHMS) to [`MAX_OHMS`].
    pub fn plot_clip_radius(&self, limits: &[f64]) -> Result<f64, DistanceError> {
        let reach = match self.forward_reach() {
            Some(reach) if reach > 0.0 => reach,
            _ => self.extent,
        };
        plot_clip_radius(limits, reach)
    }

    /// Geometry of the characteristic for the R-X plot (architecture
    /// 17.5), in relay ohms in the plane of the characteristic as entered.
    /// Circles and arcs are sampled in equal steps of at most
    /// [`ARC_STEP_DEG`] degrees, straight lines are given by their end
    /// points. Blinders and the boundary of the load region have no end:
    /// they are clipped at `clip_radius` ohms from the origin
    /// ([`Characteristic::plot_clip_radius`]) and marked `open_ended`; one
    /// that lies entirely beyond the clip radius is left out.
    ///
    /// The outline of the operating region follows the shape and, where
    /// blinders or load encroachment cut it, the cut edges.
    ///
    /// Errors: [`Argument::ClipRadius`] when `clip_radius` is not finite,
    /// not greater than zero or above `1e12`.
    pub fn plot(&self, clip_radius: f64) -> Result<CharacteristicPlot, DistanceError> {
        let clip = checked_clip(clip_radius)?;
        let shape_set = self.shape_curves();
        let characteristic = trace(
            &shape_set,
            &|p| self.inside_shape_as_written(p),
            self.extent,
        );
        let operating_region = if self.is_cut() {
            trace(
                &self.all_curves(),
                &|p| self.inside_as_written(p),
                self.extent,
            )
        } else {
            characteristic.clone()
        };

        let mut blinders = Vec::new();
        if let Some(pair) = &self.blinders {
            let d = pair.geometry.perpendicular_distance;
            if d < clip {
                let n = pair.strip.n;
                let along = n.left();
                let half = ((clip - d) * (clip + d)).sqrt();
                for side in [1.0, -1.0] {
                    let foot = n.scaled(side * d);
                    blinders.push(Polyline {
                        points: vec![
                            foot.minus(along.scaled(half)),
                            foot.plus(along.scaled(half)),
                        ],
                        closed: false,
                        open_ended: true,
                    });
                }
            }
        }

        let mut load_encroachment = Vec::new();
        match self.load {
            None => {}
            Some(LoadRegionGeometry::ImpedanceArc {
                reach,
                positive_angle_deg,
                negative_angle_deg,
            }) => {
                if reach < clip {
                    let mut points = vec![Point::polar(clip, positive_angle_deg)];
                    points.extend(arc_points(
                        Point::ORIGIN,
                        reach,
                        positive_angle_deg,
                        negative_angle_deg - positive_angle_deg,
                    ));
                    points.push(Point::polar(clip, negative_angle_deg));
                    load_encroachment.push(Polyline {
                        points,
                        closed: false,
                        open_ended: true,
                    });
                }
            }
            Some(LoadRegionGeometry::ResistiveReach {
                resistive_reach,
                angle_deg,
            }) => {
                if resistive_reach < clip {
                    let up = unit(angle_deg);
                    let points = if resistive_reach / up.r < clip {
                        let height = resistive_reach * up.x / up.r;
                        vec![
                            Point::polar(clip, angle_deg),
                            Point::new(resistive_reach, height),
                            Point::new(resistive_reach, -height),
                            Point::polar(clip, -angle_deg),
                        ]
                    } else {
                        let height = ((clip - resistive_reach) * (clip + resistive_reach)).sqrt();
                        vec![
                            Point::new(resistive_reach, height),
                            Point::new(resistive_reach, -height),
                        ]
                    };
                    load_encroachment.push(Polyline {
                        points,
                        closed: false,
                        open_ended: true,
                    });
                }
            }
        }

        let mta_line = match &self.geometry {
            ShapeGeometry::Mho {
                mta_deg,
                forward_reach,
                reverse_reach,
                ..
            }
            | ShapeGeometry::Lens {
                mta_deg,
                forward_reach,
                reverse_reach,
                ..
            } => {
                let e = unit(*mta_deg);
                Some(vec![e.scaled(-reverse_reach), e.scaled(*forward_reach)])
            }
            ShapeGeometry::Quadrilateral {
                mta_deg,
                reactive_reach,
                reverse_reactive_reach,
                ..
            } => {
                let e = unit(*mta_deg);
                let cot = e.r / e.x;
                Some(vec![
                    Point::new(-reverse_reactive_reach * cot, -reverse_reactive_reach),
                    Point::new(reactive_reach * cot, *reactive_reach),
                ])
            }
            ShapeGeometry::Polygon { .. } => None,
        }
        .map(|points| Polyline {
            points,
            closed: false,
            open_ended: false,
        });

        let plot = CharacteristicPlot {
            characteristic,
            operating_region,
            blinders,
            load_encroachment,
            mta_line,
        };
        if plot.is_finite() {
            Ok(plot)
        } else {
            Err(clip_error(ArgumentProblem::OutOfSupportedRange))
        }
    }
}

impl Polyline {
    /// The line multiplied by `scale` and then turned by `rotation_deg`
    /// degrees counter-clockwise about the origin. Turning by exactly 180
    /// degrees changes the sign of both coordinates without rounding.
    ///
    /// Errors: [`Argument::Factor`] when `scale` is not finite or not
    /// greater than zero, [`Argument::RotationDeg`] when the angle is not
    /// finite; [`Argument::Factor`] with
    /// [`ArgumentProblem::OutOfSupportedRange`] when a coordinate of the
    /// result is not finite.
    pub fn transformed(&self, scale: f64, rotation_deg: f64) -> Result<Polyline, DistanceError> {
        let turn = checked_transform(scale, rotation_deg)?;
        let out = self.transformed_by(scale, turn);
        if out.is_finite() {
            Ok(out)
        } else {
            Err(factor_error(ArgumentProblem::OutOfSupportedRange))
        }
    }

    fn transformed_by(&self, scale: f64, turn: Point) -> Polyline {
        Polyline {
            points: self
                .points
                .iter()
                .map(|p| {
                    Point::new(
                        scale * (p.r * turn.r - p.x * turn.x),
                        scale * (p.r * turn.x + p.x * turn.r),
                    )
                })
                .collect(),
            closed: self.closed,
            open_ended: self.open_ended,
        }
    }

    fn is_finite(&self) -> bool {
        self.points.iter().all(|p| p.is_finite())
    }
}

fn factor_error(problem: ArgumentProblem) -> DistanceError {
    DistanceError::Argument {
        argument: Argument::Factor,
        problem,
    }
}

/// Checks the arguments of a transformation and gives the unit vector of
/// the rotation.
fn checked_transform(scale: f64, rotation_deg: f64) -> Result<Point, DistanceError> {
    if !scale.is_finite() {
        return Err(factor_error(ArgumentProblem::NotFinite));
    }
    if scale <= 0.0 {
        return Err(factor_error(ArgumentProblem::NotPositive));
    }
    Ok(unit(checked_angle(rotation_deg, Argument::RotationDeg)?))
}

impl CharacteristicPlot {
    /// Every line multiplied by `scale` and then turned by `rotation_deg`
    /// degrees counter-clockwise about the origin.
    ///
    /// This takes the geometry from the plane of the characteristic as
    /// entered, in relay ohms, to the plane of the plot (architecture
    /// 17.5: primary ohms, exported power at +R): `scale` is the factor
    /// from relay ohms to primary ohms through the installed ratios
    /// (architecture 11.2 step 2), `rotation_deg` is 180 for the reversed
    /// orientation of architecture 12.1, plus `angleDeg` of a delta CT
    /// conversion.
    ///
    /// Errors: as [`Polyline::transformed`].
    pub fn transformed(
        &self,
        scale: f64,
        rotation_deg: f64,
    ) -> Result<CharacteristicPlot, DistanceError> {
        let turn = checked_transform(scale, rotation_deg)?;
        let all = |lines: &[Polyline]| -> Vec<Polyline> {
            lines.iter().map(|l| l.transformed_by(scale, turn)).collect()
        };
        let out = CharacteristicPlot {
            characteristic: all(&self.characteristic),
            operating_region: all(&self.operating_region),
            blinders: all(&self.blinders),
            load_encroachment: all(&self.load_encroachment),
            mta_line: self.mta_line.as_ref().map(|l| l.transformed_by(scale, turn)),
        };
        if out.is_finite() {
            Ok(out)
        } else {
            Err(factor_error(ArgumentProblem::OutOfSupportedRange))
        }
    }

    fn is_finite(&self) -> bool {
        self.characteristic
            .iter()
            .chain(&self.operating_region)
            .chain(&self.blinders)
            .chain(&self.load_encroachment)
            .chain(&self.mta_line)
            .all(Polyline::is_finite)
    }
}

/// Radius at which the lines without an end are clipped in the R-X plot
/// (architecture 17.5): three times the largest of the limit magnitudes
/// `limits` and the forward reach `forward_reach`, all in the same ohms.
///
/// Errors: [`Argument::Limit`] when a limit, [`Argument::ForwardReach`]
/// when the forward reach is not finite, not greater than zero or outside
/// [`MIN_OHMS`](super::MIN_OHMS) to [`MAX_OHMS`].
pub fn plot_clip_radius(limits: &[f64], forward_reach: f64) -> Result<f64, DistanceError> {
    let mut largest = checked_magnitude(forward_reach, Argument::ForwardReach)?;
    for limit in limits {
        largest = largest.max(checked_magnitude(*limit, Argument::Limit)?);
    }
    Ok(3.0 * largest)
}

/// The limit of an option in the R-X plot (architecture 17.5): the arc of
/// radius `limit` (`|Z_lim|`, ohms) about the origin from -30 to +120
/// degrees in steps of [`ARC_STEP_DEG`] degrees, 31 points. The arc is in
/// the plane of the plot (exported power at +R); it is not turned with the
/// characteristic.
///
/// Errors: [`Argument::Limit`] when `limit` is not finite, not greater
/// than zero or outside [`MIN_OHMS`](super::MIN_OHMS) to [`MAX_OHMS`].
pub fn limit_arc(limit: f64) -> Result<Polyline, DistanceError> {
    let limit = checked_magnitude(limit, Argument::Limit)?;
    let (start, end) = LIMIT_ARC_DEG;
    Ok(Polyline {
        points: arc_points(Point::ORIGIN, limit, start, end - start),
        closed: false,
        open_ended: false,
    })
}

/// The limit point `Z_lim` of an option: `limit` ohms at `theta_deg`
/// degrees from the +R axis (`RxLoadPoint` of architecture 17.5).
///
/// Errors: [`Argument::ThetaDeg`] when the angle is not finite,
/// [`Argument::Limit`] as for [`limit_arc`].
pub fn limit_point(theta_deg: f64, limit: f64) -> Result<Point, DistanceError> {
    let limit = checked_magnitude(limit, Argument::Limit)?;
    let theta = norm_deg(checked_angle(theta_deg, Argument::ThetaDeg)?);
    Ok(Point::polar(limit, theta))
}

/// The load ray of an option in the R-X plot (architecture 17.5): the
/// straight line at `theta_deg` degrees from `limit` ohms outward, clipped
/// at `clip_radius` ohms and marked `open_ended`. Two points, the limit
/// point first.
///
/// Errors: [`Argument::ThetaDeg`] and [`Argument::Limit`] as for
/// [`limit_point`]; [`Argument::ClipRadius`] when `clip_radius` is not
/// finite, not greater than zero, above `1e12` or not greater than `limit`.
pub fn load_ray(theta_deg: f64, limit: f64, clip_radius: f64) -> Result<Polyline, DistanceError> {
    let start = limit_point(theta_deg, limit)?;
    let clip = checked_clip(clip_radius)?;
    if clip <= limit {
        return Err(clip_error(ArgumentProblem::OutOfSupportedRange));
    }
    let theta = norm_deg(theta_deg);
    Ok(Polyline {
        points: vec![start, Point::polar(clip, theta)],
        closed: false,
        open_ended: true,
    })
}
