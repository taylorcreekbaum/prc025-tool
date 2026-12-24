//! Boundary curves of the operating region: the geometry of the R-X plot
//! (architecture 17.5) and the question of architecture 12.1 for an
//! element directional toward the generating units.
//!
//! The outline of the shape as set is given by the shape itself: the
//! circle, the two arcs between `Z_R` and `Z_F`, the corners.
//!
//! The boundary of the operating region of a shape that is cut by blinders
//! or by load encroachment is made of pieces of a few curves: the circles
//! and straight lines of the shape, the two blinders and the boundary of
//! the load region. Every curve is cut at each point where it meets
//! another curve; a piece between two cuts belongs to the outline when the
//! region lies on exactly one side of it. The pieces are then joined into
//! closed loops and the arcs sampled. A piece that is part of no loop is
//! left out: no line of an outline is open.

use super::build::{Front, Round, Shape};
use super::geom::{
    edges, intersect, norm_deg, polygon_inside, polygon_inside_on_ray, twice_area, unit, Disc, Ray,
};
use super::ray::{checked_angle, checked_magnitude};
use super::{
    Argument, ArgumentProblem, Characteristic, CharacteristicPlot, DistanceError, Point, Polyline,
};

/// Angular step of circles and arcs in plot geometry, degrees
/// (architecture 17.5: 73 points for a full circle).
const ARC_STEP_DEG: f64 = 5.0;

/// Start and end angle of the arc that shows a limit in the R-X plot,
/// degrees (architecture 17.5).
const LIMIT_ARC_DEG: (f64, f64) = (-30.0, 120.0);

/// Points of the drawing closer than this fraction of the extent of the
/// shape are one corner of the outline of a cut region. It is the
/// resolution of the drawing, a thousand times finer than a pixel of any
/// plot; no test reads it. A part of a cut region narrower than twice this
/// is left out of its outline.
const SNAP: f64 = 1.0e-9;

/// The blinders and the boundary of the load region are followed out to
/// this multiple of the extent of the shape; no operating point lies beyond
/// the extent.
const FAR: f64 = 2.5;

/// A set of the plane that the operating region is made of
/// (architecture 12.1).
#[derive(Debug, Clone, Copy, PartialEq)]
enum Part {
    /// A disc of a `mho` or `lens`.
    Disc(usize),
    /// A side of a `quadrilateral`: 0 above the lower reactance line, 1
    /// left of the right-hand side, 2 below the upper reactance line, 3
    /// right of the left-hand side.
    Side(usize),
    /// The inside of a `polygon`.
    Polygon,
    /// The side of a blinder on which the origin lies: 0 for the
    /// right-hand blinder, 1 for the left-hand one.
    Blinder(usize),
    /// Beyond the near boundary of the load region.
    LoadFront,
    /// Between the angle limits of the load region.
    LoadLimits,
}

#[derive(Debug, Clone, Copy)]
enum Curve {
    Segment { a: Point, b: Point },
    Circle { c: Point, r: f64 },
}

/// A curve that bounds one part.
#[derive(Debug, Clone, Copy)]
struct Boundary {
    curve: Curve,
    part: Part,
    /// Whether the part lies on the left of the curve, followed from `a`
    /// to `b` or counter-clockwise round the circle. `None` for an edge of
    /// a polygon, where the other edges decide.
    part_on_left: Option<bool>,
}

/// Boundaries with the points where they are already known to meet.
#[derive(Debug, Default)]
struct BoundarySet {
    boundaries: Vec<Boundary>,
    /// Meeting points known in closed form (`Z_R` and `Z_F` of a lens).
    known: Vec<Point>,
    /// Pairs of boundaries whose meeting points are all in `known`.
    known_pairs: Vec<(usize, usize)>,
}

impl BoundarySet {
    fn push(&mut self, curve: Curve, part: Part, part_on_left: Option<bool>) {
        self.boundaries.push(Boundary {
            curve,
            part,
            part_on_left,
        });
    }

    /// Every point where two boundaries meet, the end points of the
    /// segments and the known points.
    fn meeting_points(&self) -> Vec<Point> {
        let mut out = self.known.clone();
        for boundary in &self.boundaries {
            if let Curve::Segment { a, b } = boundary.curve {
                out.push(a);
                out.push(b);
            }
        }
        for (i, first) in self.boundaries.iter().enumerate() {
            for (j, second) in self.boundaries.iter().enumerate().skip(i + 1) {
                if !self.known_pairs.contains(&(i, j)) {
                    meet(first.curve, second.curve, &mut out);
                }
            }
        }
        out.retain(|p| p.is_finite());
        out
    }
}

/// A directed piece of the outline, the region on its left.
#[derive(Debug, Clone, Copy)]
struct Piece {
    from: usize,
    to: usize,
    path: Path,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Path {
    Line,
    /// Arc of the circle about `c` with radius `r`, counter-clockwise from
    /// the first corner to the second when `ccw`; the whole circle when
    /// `full`.
    Arc {
        c: Point,
        r: f64,
        ccw: bool,
        full: bool,
    },
}

/// A difference of two turns (see [`Point::turn`]) brought into [0, 4).
fn turn_from(start: f64, turn: f64) -> f64 {
    let d = (turn - start) % 4.0;
    if d < 0.0 {
        d + 4.0
    } else {
        d
    }
}

/// The middle of the arc about `c` with radius `r` that runs
/// counter-clockwise from `from` to `to`.
fn arc_middle(c: Point, r: f64, from: Point, to: Point, full: bool) -> Point {
    let a = from.minus(c);
    if full {
        return c.minus(a);
    }
    let b = to.minus(c);
    // Sine and cosine of half the angle from a to b, from the chord and
    // from the sum of the two radii; the angle is above 180 degrees when b
    // lies clockwise of a.
    let sin_half = (0.5 * b.minus(a).norm() / r).min(1.0);
    let cos_half = (0.5 * a.plus(b).norm() / r).min(1.0);
    let cos_half = if a.cross(b) < 0.0 {
        -cos_half
    } else {
        cos_half
    };
    let start = a.scaled(1.0 / a.norm());
    c.plus(
        Point::new(
            start.r * cos_half - start.x * sin_half,
            start.r * sin_half + start.x * cos_half,
        )
        .scaled(r),
    )
}

/// The points of the circle about `c` at whole multiples of
/// [`ARC_STEP_DEG`] degrees that lie on the arc running counter-clockwise
/// from `from` to `to`, in that order, without the two ends. A point
/// within `snap` of an end is left out.
fn arc_samples(c: Point, r: f64, from: Point, to: Point, full: bool, snap: f64) -> Vec<Point> {
    let start = from.minus(c).turn();
    let sweep = if full {
        4.0
    } else {
        turn_from(start, to.minus(c).turn())
    };
    let mut samples: Vec<(f64, Point)> = Vec::new();
    let mut deg = 0.0;
    while deg < 360.0 {
        let direction = unit(deg);
        let offset = turn_from(start, direction.turn());
        let p = c.plus(direction.scaled(r));
        if offset > 0.0
            && offset < sweep
            && p.minus(from).norm() > snap
            && p.minus(to).norm() > snap
        {
            samples.push((offset, p));
        }
        deg += ARC_STEP_DEG;
    }
    samples.sort_by(|p, q| p.0.total_cmp(&q.0));
    samples.into_iter().map(|(_, p)| p).collect()
}

/// Points of the circle of radius `r` about the origin from `start_deg` to
/// `end_deg`: the two ends and every whole multiple of [`ARC_STEP_DEG`]
/// degrees between them.
fn arc_by_degrees(r: f64, start_deg: f64, end_deg: f64) -> Vec<Point> {
    let (lo, hi) = (start_deg.min(end_deg), start_deg.max(end_deg));
    let mut degrees = vec![lo];
    let mut step = (lo / ARC_STEP_DEG).floor() + 1.0;
    while step * ARC_STEP_DEG < hi {
        degrees.push(step * ARC_STEP_DEG);
        step += 1.0;
    }
    degrees.push(hi);
    if start_deg > end_deg {
        degrees.reverse();
    }
    degrees
        .into_iter()
        .map(|deg| Point::polar(r, deg))
        .collect()
}

fn clip_error(problem: ArgumentProblem) -> DistanceError {
    DistanceError::Argument {
        argument: Argument::ClipRadius,
        problem,
    }
}

// ---------------------------------------------------------------------------
// Boundaries of a characteristic
// ---------------------------------------------------------------------------

impl Characteristic {
    /// The boundaries of the shape as set.
    fn shape_boundaries(&self) -> BoundarySet {
        let mut set = BoundarySet::default();
        match &self.shape {
            Shape::Round {
                discs,
                axis,
                zf,
                zr,
                ..
            } => {
                for (i, d) in discs.iter().enumerate() {
                    let circle = Curve::Circle {
                        c: d.center(),
                        r: d.radius(),
                    };
                    set.push(circle, Part::Disc(i), Some(true));
                }
                if discs.len() == 2 {
                    // The two circles of a lens or tomato meet at Z_R and
                    // Z_F and nowhere else.
                    set.known.push(axis.e.scaled(*zf));
                    set.known.push(axis.e.scaled(*zr));
                    set.known_pairs.push((0, 1));
                }
            }
            Shape::Quadrilateral { corners, .. } => {
                // Counter-clockwise from the lower right corner: the right
                // side, the upper reactance line, the left side, the lower
                // reactance line.
                for ((a, b), side) in edges(corners).zip([1, 2, 3, 0]) {
                    set.push(Curve::Segment { a, b }, Part::Side(side), Some(true));
                }
            }
            Shape::Polygon(pts) => {
                for (a, b) in edges(pts) {
                    set.push(Curve::Segment { a, b }, Part::Polygon, None);
                }
            }
        }
        set
    }

    /// The boundaries of the shape, the blinders and the load region.
    /// Lines without an end are followed to `FAR` times the extent.
    fn all_boundaries(&self) -> BoundarySet {
        let mut set = self.shape_boundaries();
        let far = FAR * self.extent;
        if let Some(strip) = &self.blinders {
            if strip.half < far {
                let along = strip.n.left();
                let run = ((far - strip.half) * (far + strip.half)).sqrt();
                // Followed along `along`, the origin is on the left of the
                // right-hand blinder and on the right of the left-hand one.
                for (side, index, origin_on_left) in [(1.0, 0, true), (-1.0, 1, false)] {
                    let foot = strip.n.scaled(side * strip.half);
                    let line = Curve::Segment {
                        a: foot.minus(along.scaled(run)),
                        b: foot.plus(along.scaled(run)),
                    };
                    set.push(line, Part::Blinder(index), Some(origin_on_left));
                }
            }
        }
        let Some(load) = &self.load else {
            return set;
        };
        // Where the two angle limits leave the near boundary, when that is
        // within reach of the shape.
        let starts = match load.front {
            Front::Arc(reach) => (reach < far).then(|| {
                let circle = Curve::Circle {
                    c: Point::ORIGIN,
                    r: reach,
                };
                // The load region is outside the circle.
                set.push(circle, Part::LoadFront, Some(false));
                Some((load.up.scaled(reach), load.down.scaled(reach)))
            }),
            Front::Line(resistive_reach) => (resistive_reach < far).then(|| {
                let height = resistive_reach * load.up.x / load.up.r;
                let (top, bottom) = (
                    Point::new(resistive_reach, height),
                    Point::new(resistive_reach, -height),
                );
                let cornered = top.norm() < far;
                let reach_up = if cornered {
                    height
                } else {
                    ((far - resistive_reach) * (far + resistive_reach)).sqrt()
                };
                // Followed upward, the load region is on the right.
                let line = Curve::Segment {
                    a: Point::new(resistive_reach, -reach_up),
                    b: Point::new(resistive_reach, reach_up),
                };
                set.push(line, Part::LoadFront, Some(false));
                cornered.then_some((top, bottom))
            }),
        };
        if let Some(Some((upper, lower))) = starts {
            // Followed outward, the load region is on the right of its
            // upper limit and on the left of its lower one.
            let upper_limit = Curve::Segment {
                a: upper,
                b: load.up.scaled(far),
            };
            set.push(upper_limit, Part::LoadLimits, Some(false));
            let lower_limit = Curve::Segment {
                a: lower,
                b: load.down.scaled(far),
            };
            set.push(lower_limit, Part::LoadLimits, Some(true));
        }
        set
    }

    /// Whether the element operates at `p` when the part `forced.0` is
    /// taken to hold (`forced.1` true) or not to hold there, whatever `p`
    /// is. Boundary points of the shape and the blinders count.
    fn operates_with(&self, p: Point, forced: (Part, bool)) -> bool {
        let holds = |part: Part, actual: bool| if part == forced.0 { forced.1 } else { actual };
        let in_shape = match &self.shape {
            Shape::Round { kind, discs, .. } => {
                let mut each = discs
                    .iter()
                    .enumerate()
                    .map(|(i, d)| holds(Part::Disc(i), d.holds(p)));
                if *kind == Round::Tomato {
                    each.any(|inside| inside)
                } else {
                    each.all(|inside| inside)
                }
            }
            Shape::Quadrilateral {
                reach,
                offset,
                sides,
                ..
            } => {
                let across = sides.n.dot(p);
                holds(Part::Side(0), p.x >= -offset)
                    && holds(Part::Side(1), across <= sides.half)
                    && holds(Part::Side(2), p.x <= *reach)
                    && holds(Part::Side(3), across >= -sides.half)
            }
            Shape::Polygon(pts) => holds(Part::Polygon, polygon_inside(pts, p)),
        };
        let between_blinders = self.blinders.as_ref().is_none_or(|strip| {
            let across = strip.n.dot(p);
            holds(Part::Blinder(0), across <= strip.half)
                && holds(Part::Blinder(1), across >= -strip.half)
        });
        let in_load_region = self.load.as_ref().is_some_and(|load| {
            holds(Part::LoadFront, load.beyond_front(p))
                && holds(Part::LoadLimits, load.between_limits(p))
        });
        in_shape && between_blinders && !in_load_region
    }
}

/// Whether the inside of the polygon is on the left of its edge from `a`
/// to `b`, seen at the point `middle` of the edge: a line from `middle` to
/// the left, perpendicular to the edge, crosses the other edges an odd
/// number of times.
fn polygon_on_left(pts: &[Point], a: Point, b: Point, middle: Point) -> bool {
    let left = b.minus(a).left();
    let mut inside = false;
    for (c, d) in edges(pts) {
        if (c, d) == (a, b) {
            continue;
        }
        let (sc, sd) = (left.cross(c.minus(middle)), left.cross(d.minus(middle)));
        if (sc > 0.0) != (sd > 0.0) {
            let crossing = c.plus(d.minus(c).scaled(sc / (sc - sd)));
            if left.dot(crossing.minus(middle)) > 0.0 {
                inside = !inside;
            }
        }
    }
    inside
}

// ---------------------------------------------------------------------------
// Meeting points of two curves
// ---------------------------------------------------------------------------

fn meet(first: Curve, second: Curve, out: &mut Vec<Point>) {
    match (first, second) {
        (Curve::Segment { a, b }, Curve::Segment { a: c, b: d }) => {
            segment_segment(a, b, c, d, out);
        }
        (Curve::Segment { a, b }, Curve::Circle { c, r })
        | (Curve::Circle { c, r }, Curve::Segment { a, b }) => {
            segment_circle(a, b, c, r, out);
        }
        (Curve::Circle { c: c1, r: r1 }, Curve::Circle { c: c2, r: r2 }) => {
            circle_circle(c1, r1, c2, r2, out);
        }
    }
}

fn segment_segment(a: Point, b: Point, c: Point, d: Point, out: &mut Vec<Point>) {
    let r = b.minus(a);
    let s = d.minus(c);
    let denominator = r.cross(s);
    if denominator == 0.0 {
        // Parallel or along each other: no single meeting point. End
        // points are corners already.
        return;
    }
    let t = c.minus(a).cross(s) / denominator;
    let w = c.minus(a).cross(r) / denominator;
    if (0.0..=1.0).contains(&t) && (0.0..=1.0).contains(&w) {
        out.push(a.plus(r.scaled(t)));
    }
}

fn segment_circle(a: Point, b: Point, c: Point, r: f64, out: &mut Vec<Point>) {
    let d = b.minus(a);
    let len = d.norm();
    if len == 0.0 {
        return;
    }
    let u = d.scaled(1.0 / len);
    let f = c.minus(a);
    let along = f.dot(u);
    let h = f.cross(u).abs();
    if h > r {
        return;
    }
    let half = ((r - h) * (r + h)).sqrt();
    for s in [along - half, along + half] {
        if (0.0..=len).contains(&s) {
            out.push(a.plus(u.scaled(s)));
        }
        if half == 0.0 {
            break;
        }
    }
}

fn circle_circle(c1: Point, r1: f64, c2: Point, r2: f64, out: &mut Vec<Point>) {
    let between = c2.minus(c1);
    let d = between.norm();
    if d == 0.0 || d > r1 + r2 || d < (r1 - r2).abs() {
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

    /// The closed line through the pieces of a loop: their corners, and
    /// between the two corners of an arc its points at the whole multiples
    /// of [`ARC_STEP_DEG`] degrees.
    fn closed_line(&self, chain: &[Piece]) -> Polyline {
        let mut points: Vec<Point> = chain
            .first()
            .map(|piece| self.at(piece.from))
            .into_iter()
            .collect();
        for piece in chain {
            let (from, to) = (self.at(piece.from), self.at(piece.to));
            if let Path::Arc { c, r, ccw, full } = piece.path {
                if ccw {
                    points.extend(arc_samples(c, r, from, to, full, self.snap));
                } else {
                    points.extend(arc_samples(c, r, to, from, full, self.snap).into_iter().rev());
                }
            }
            points.push(to);
        }
        Polyline {
            points,
            closed: true,
            open_ended: false,
        }
    }
}

impl Characteristic {
    /// The outline of the shape as set: one closed loop with the shape on
    /// its left. It is put together from the shape itself (the circle, the
    /// two arcs between `Z_R` and `Z_F`, the corners in their order), so
    /// that it is a closed loop whatever the size and the proportions of
    /// the shape.
    fn shape_outline(&self) -> Vec<Polyline> {
        let snap = SNAP * self.extent;
        let mut points = match &self.shape {
            Shape::Round {
                discs, axis, zf, zr, ..
            } => match discs.as_slice() {
                // One circle: its points at the whole multiples of 5
                // degrees, from 0 degrees round.
                [circle] => {
                    let (c, r) = (circle.center(), circle.radius());
                    let mut points = Vec::new();
                    let mut deg = 0.0;
                    while deg < 360.0 {
                        points.push(c.plus(unit(deg).scaled(r)));
                        deg += ARC_STEP_DEG;
                    }
                    points
                }
                // Lens and tomato: from Z_R along the first circle to Z_F
                // and along the second one back, each counter-clockwise
                // about its own centre. The centre of the first circle is on
                // the left of the axis for a lens and on its right for a
                // tomato (`across` is `cos(comparator angle) x chord`), so
                // that the arc on the right of the axis is the shorter one
                // of its circle for a lens and the longer one for a tomato;
                // the second circle is the mirror image.
                [first, second] => {
                    let (tip_r, tip_f) = (axis.e.scaled(*zr), axis.e.scaled(*zf));
                    let arc = |disc: &Disc, from: Point, to: Point| {
                        arc_samples(disc.center(), disc.radius(), from, to, false, snap)
                    };
                    let mut points = vec![tip_r];
                    points.extend(arc(first, tip_r, tip_f));
                    points.push(tip_f);
                    points.extend(arc(second, tip_f, tip_r));
                    points
                }
                _ => Vec::new(),
            },
            Shape::Quadrilateral { corners, .. } => corners.to_vec(),
            // From the second corner entered, in the direction that has the
            // inside on the left.
            Shape::Polygon(pts) if twice_area(pts) < 0.0 => pts
                .iter()
                .rev()
                .cycle()
                .skip(pts.len().saturating_sub(2))
                .take(pts.len())
                .copied()
                .collect(),
            Shape::Polygon(pts) => pts.clone(),
        };
        points.extend(points.first().copied());
        vec![Polyline {
            points,
            closed: true,
            open_ended: false,
        }]
    }

    /// The outline of the operating region of a shape cut by blinders or
    /// by load encroachment, as closed loops with the region on the left of
    /// each.
    fn cut_outline(&self) -> Vec<Polyline> {
        let set = self.all_boundaries();
        let snap = SNAP * self.extent;
        let mut corners = Corners {
            points: Vec::new(),
            snap,
        };
        for p in set.meeting_points() {
            corners.index_of(p);
        }

        // Cut every boundary at the corners that lie on it.
        let mut candidates: Vec<(Piece, Boundary)> = Vec::new();
        for boundary in &set.boundaries {
            match boundary.curve {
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
                        if let [(_, from), (_, to)] = *pair {
                            if from != to {
                                let piece = Piece {
                                    from,
                                    to,
                                    path: Path::Line,
                                };
                                candidates.push((piece, *boundary));
                            }
                        }
                    }
                }
                Curve::Circle { c, r } => {
                    // A very large circle is known less exactly than the
                    // corners on it.
                    let on_circle = (2.0 * snap).max(1.0e-11 * (c.norm() + r));
                    let mut cuts: Vec<(f64, usize)> = corners
                        .points
                        .iter()
                        .enumerate()
                        .filter_map(|(i, p)| {
                            let rel = p.minus(c);
                            ((rel.norm() - r).abs() <= on_circle).then(|| (rel.turn(), i))
                        })
                        .collect();
                    if cuts.is_empty() {
                        cuts.push((0.0, corners.index_of(c.plus(Point::new(r, 0.0)))));
                    }
                    cuts.sort_by(|p, q| p.0.total_cmp(&q.0));
                    cuts.dedup_by_key(|cut| cut.1);
                    if cuts.len() > 1 && cuts.first().map(|f| f.1) == cuts.last().map(|l| l.1) {
                        cuts.pop();
                    }
                    let full = cuts.len() == 1;
                    let following = cuts.iter().cycle().skip(1);
                    for ((_, from), (_, to)) in cuts.iter().zip(following) {
                        let piece = Piece {
                            from: *from,
                            to: *to,
                            path: Path::Arc {
                                c,
                                r,
                                ccw: true,
                                full,
                            },
                        };
                        candidates.push((piece, *boundary));
                    }
                }
            }
        }

        // Keep the pieces with the region on exactly one side, directed so
        // that the region is on the left.
        let mut pieces: Vec<Piece> = Vec::new();
        for (piece, boundary) in candidates {
            let (from, to) = (corners.at(piece.from), corners.at(piece.to));
            let (middle, left, len) = match piece.path {
                Path::Line => {
                    let d = to.minus(from);
                    let len = d.norm();
                    if len == 0.0 {
                        continue;
                    }
                    (from.plus(d.scaled(0.5)), d.left().scaled(1.0 / len), len)
                }
                Path::Arc { c, r, full, .. } => {
                    let middle = arc_middle(c, r, from, to, full);
                    let inward = c.minus(middle);
                    let chord = to.minus(from).norm();
                    let len = if full || chord == 0.0 { 2.0 * r } else { chord };
                    (middle, inward.scaled(1.0 / inward.norm()), len)
                }
            };
            let part_on_left = match (boundary.part_on_left, boundary.curve, &self.shape) {
                (Some(on_left), _, _) => on_left,
                (None, Curve::Segment { a, b }, Shape::Polygon(pts)) => {
                    // The piece runs along its edge from a to b.
                    polygon_on_left(pts, a, b, middle)
                }
                (None, _, _) => continue,
            };
            // The part that this piece bounds holds on one side of it and
            // not on the other. The other parts are read a little to each
            // side, so that a second boundary lying on this one is read on
            // its own two sides. The step is far smaller than the piece and
            // not larger than the resolution of the drawing.
            let step = (1.0e-3 * len).clamp(1.0e-13 * self.extent, snap);
            let on_left = self.operates_with(
                middle.plus(left.scaled(step)),
                (boundary.part, part_on_left),
            );
            let on_right = self.operates_with(
                middle.minus(left.scaled(step)),
                (boundary.part, !part_on_left),
            );
            let directed = match (on_left, on_right) {
                (true, false) => piece,
                (false, true) => Piece {
                    from: piece.to,
                    to: piece.from,
                    path: match piece.path {
                        Path::Line => Path::Line,
                        Path::Arc { c, r, full, .. } => Path::Arc {
                            c,
                            r,
                            ccw: false,
                            full,
                        },
                    },
                },
                _ => continue,
            };
            // Two boundaries that lie on each other give the same piece
            // twice.
            let duplicate = pieces.iter().any(|other| {
                other.from == directed.from
                    && other.to == directed.to
                    && match (other.path, directed.path) {
                        (Path::Line, Path::Line) => true,
                        (
                            Path::Arc {
                                c: c1,
                                r: r1,
                                ccw: ccw1,
                                full: full1,
                            },
                            Path::Arc {
                                c: c2,
                                r: r2,
                                ccw: ccw2,
                                full: full2,
                            },
                        ) => {
                            c1.minus(c2).norm() <= 2.0 * snap
                                && (r1 - r2).abs() <= 2.0 * snap
                                && ccw1 == ccw2
                                && full1 == full2
                        }
                        _ => false,
                    }
            });
            if !duplicate {
                pieces.push(directed);
            }
        }

        // Join the pieces into loops: walk from piece to piece, and when
        // the walk comes back to a corner it has left before, the pieces
        // since then are a loop. A piece from whose end no piece goes on
        // is part of no loop and is left out, so that no line is open; it
        // is what remains of a part too narrow for the drawing.
        let mut unused: Vec<Option<Piece>> = pieces.into_iter().map(Some).collect();
        let mut loops = Vec::new();
        for i in 0..unused.len() {
            let mut walk: Vec<Piece> = unused
                .get_mut(i)
                .and_then(Option::take)
                .into_iter()
                .collect();
            while let Some(at) = walk.last().map(|piece| piece.to) {
                if let Some(start) = walk.iter().position(|piece| piece.from == at) {
                    let chain = walk.split_off(start);
                    let line = corners.closed_line(&chain);
                    // Two straight pieces, there and back, enclose nothing,
                    // and a line of two points is a circle smaller than the
                    // resolution of the drawing.
                    let there_and_back =
                        chain.len() <= 2 && chain.iter().all(|piece| piece.path == Path::Line);
                    if line.points.len() > 2 && !there_and_back {
                        loops.push(line);
                    }
                } else if let Some(next) = unused.iter_mut().find_map(|slot| {
                    if slot.as_ref().is_some_and(|piece| piece.from == at) {
                        slot.take()
                    } else {
                        None
                    }
                }) {
                    walk.push(next);
                } else {
                    walk.pop();
                }
            }
        }
        loops
    }
}

// ---------------------------------------------------------------------------
// Public functions
// ---------------------------------------------------------------------------

impl Characteristic {
    /// The question of architecture 12.1 for an element with `direction`
    /// `towardGeneration`: whether the operating region, turned by 180
    /// degrees, has a point with `R > 0` and `X >= 0`. When it has none the
    /// element cannot operate for exported power at a lagging power factor
    /// and is `NotApplicable` (`directional-toward-generation`).
    ///
    /// The region is taken as architecture 12.1 writes it: a
    /// characteristic that only touches that quarter of the plane with its
    /// boundary (a quadrilateral without reverse reactive reach, a mho
    /// through the origin) has no point there.
    ///
    /// Method: as entered, the question is for a point with `R < 0` and
    /// `X <= 0`: a point on the negative R axis, or a point below it. One
    /// below it exists exactly when a ray from the origin into that
    /// quarter runs through the region over a length greater than zero.
    /// Whether a ray does can change only at the directions of the points
    /// where two boundaries meet, of the tangents from the origin to the
    /// circles and of the angle limits of the load region (the lower
    /// limit starts at a meeting point; the upper one is not in this
    /// quarter). The ray half way between each neighbouring pair of these
    /// directions is tested. Directions are compared as vectors; no angle
    /// is computed.
    pub fn operates_for_export_when_reversed(&self) -> bool {
        self.operates_on_negative_r_axis() || self.operates_below_negative_r_axis()
    }

    /// Whether a point of the negative R axis lies in the region as
    /// architecture 12.1 writes it. The load region does not reach that
    /// axis: its upper angle limit is below 90 degrees.
    fn operates_on_negative_r_axis(&self) -> bool {
        let ray = Ray::along(Point::new(-1.0, 0.0));
        let in_shape = match &self.shape {
            // The axis is the lower side of a quadrilateral without
            // reverse reactive reach.
            Shape::Quadrilateral { offset, .. } if *offset == 0.0 => Vec::new(),
            Shape::Polygon(pts) => polygon_inside_on_ray(pts, ray.u),
            Shape::Round { .. } | Shape::Quadrilateral { .. } => self.shape_spans(&ray),
        };
        let between_blinders = self
            .blinders
            .as_ref()
            .map_or((0.0, f64::INFINITY), |strip| strip.on_ray(ray.u));
        intersect(&in_shape, &[between_blinders])
            .iter()
            .any(|span| span.0 < span.1)
    }

    /// Whether a point with `R < 0` and `X < 0` lies in the region.
    fn operates_below_negative_r_axis(&self) -> bool {
        let mut directions = vec![Point::new(-1.0, 0.0), Point::new(0.0, -1.0)];
        directions.extend(self.all_boundaries().meeting_points());
        if let Shape::Round { discs, .. } = &self.shape {
            for d in discs.iter().filter(|d| d.c >= 0.0) {
                // The origin is outside the circle or on it. The tangents
                // from the origin have the length sqrt(c / a) and touch the
                // circle in the directions below.
                let length = (d.c / d.a).sqrt();
                let toward = d.center().scaled(length);
                let across = d.center().left().scaled(d.radius());
                directions.push(toward.plus(across));
                directions.push(toward.minus(across));
            }
        }
        let mut turns: Vec<(f64, Point)> = directions
            .into_iter()
            .filter(|p| p.is_finite() && p.r <= 0.0 && p.x <= 0.0 && (p.r < 0.0 || p.x < 0.0))
            .map(|p| (p.turn(), p.scaled(1.0 / p.norm())))
            .filter(|(turn, p)| turn.is_finite() && p.is_finite())
            .collect();
        turns.sort_by(|p, q| p.0.total_cmp(&q.0));
        turns.windows(2).any(|pair| match *pair {
            [(first, a), (second, b)] if first < second => self
                .spans(&Ray::along(a.plus(b)))
                .iter()
                .any(|span| span.0 < span.1),
            _ => false,
        })
    }

    /// Radius at which the lines without an end are clipped in the R-X
    /// plot (architecture 17.5): three times the largest of the limit
    /// magnitudes `limits` and the forward reach, all in the ohms of the
    /// characteristic.
    ///
    /// A `polygon` has no forward reach, and a circle that lies behind the
    /// origin has one that is not greater than zero; architecture 17.5
    /// does not say what is taken then. The largest distance of a point of
    /// the shape from the origin is used in its place.
    ///
    /// Errors: [`Argument::Limit`] when a limit is not finite, not greater
    /// than zero or outside `1e-150` to `1e150` ohms.
    pub fn plot_clip_radius(&self, limits: &[f64]) -> Result<f64, DistanceError> {
        let mut largest = match self.shape.forward_reach() {
            Some(reach) if reach > 0.0 => reach,
            _ => self.extent,
        };
        for limit in limits {
            largest = largest.max(checked_magnitude(*limit, Argument::Limit)?);
        }
        Ok(3.0 * largest)
    }

    /// Geometry of the characteristic for the R-X plot (architecture
    /// 17.5), in the plane and the ohms of the characteristic as entered.
    /// Circles and arcs are given by their points at the whole multiples
    /// of 5 degrees about their centre (73 points for a full circle) and
    /// by their ends, straight lines by their end points. Blinders and the
    /// boundary of the load region have no end: they are clipped at
    /// `clip_radius` ohms from the origin
    /// ([`Characteristic::plot_clip_radius`]) and marked `open_ended`; one
    /// that lies entirely beyond the clip radius is left out.
    ///
    /// Every line of `characteristic` and of `operating_region` is a
    /// closed loop with the region on its left. `characteristic` is the
    /// shape as set, one loop whatever the size and the proportions of the
    /// shape. `operating_region` is the same loop when nothing cuts the
    /// shape. Where blinders or load encroachment cut it, the outline
    /// follows the cut edges; it is then put together at a resolution of a
    /// billionth of the largest distance of the shape from the origin, and
    /// a part of the region that is narrower than a few billionths of that
    /// distance is left out of it, so that `operating_region` can be empty
    /// for an element that operates. The test along a ray does not read
    /// the outline and has no such limit.
    ///
    /// Errors: [`Argument::ClipRadius`] when `clip_radius` is not finite,
    /// not greater than zero or outside `1e-150` to `1e150` ohms, or when
    /// a coordinate of the drawing is not a finite number.
    pub fn plot(&self, clip_radius: f64) -> Result<CharacteristicPlot, DistanceError> {
        let clip = checked_magnitude(clip_radius, Argument::ClipRadius)?;
        let characteristic = self.shape_outline();
        let operating_region = if self.blinders.is_some() || self.load.is_some() {
            self.cut_outline()
        } else {
            characteristic.clone()
        };
        let open = |points: Vec<Point>| Polyline {
            points,
            closed: false,
            open_ended: true,
        };

        let mut blinders = Vec::new();
        if let Some(strip) = self.blinders.as_ref().filter(|strip| strip.half < clip) {
            let along = strip.n.left();
            let run = ((clip - strip.half) * (clip + strip.half)).sqrt();
            for side in [1.0, -1.0] {
                let foot = strip.n.scaled(side * strip.half);
                blinders.push(open(vec![
                    foot.minus(along.scaled(run)),
                    foot.plus(along.scaled(run)),
                ]));
            }
        }

        let mut load_encroachment = Vec::new();
        if let Some(load) = &self.load {
            let (upper, lower) = (load.up.scaled(clip), load.down.scaled(clip));
            match load.front {
                Front::Arc(reach) if reach < clip => {
                    let mut points = vec![upper];
                    points.extend(arc_by_degrees(
                        reach,
                        load.positive_deg,
                        load.negative_deg.max(-180.0),
                    ));
                    points.push(lower);
                    load_encroachment.push(open(points));
                }
                Front::Line(resistive_reach) if resistive_reach < clip => {
                    let height = resistive_reach * load.up.x / load.up.r;
                    let points = if Point::new(resistive_reach, height).norm() < clip {
                        vec![
                            upper,
                            Point::new(resistive_reach, height),
                            Point::new(resistive_reach, -height),
                            lower,
                        ]
                    } else {
                        let height = ((clip - resistive_reach) * (clip + resistive_reach)).sqrt();
                        vec![
                            Point::new(resistive_reach, height),
                            Point::new(resistive_reach, -height),
                        ]
                    };
                    load_encroachment.push(open(points));
                }
                Front::Arc(_) | Front::Line(_) => {}
            }
        }

        let mta_line = match &self.shape {
            Shape::Round { axis, zf, zr, .. } => Some(vec![axis.e.scaled(*zr), axis.e.scaled(*zf)]),
            Shape::Quadrilateral {
                reach, offset, cot, ..
            } => Some(vec![
                Point::new(-offset * cot, -offset),
                Point::new(reach * cot, *reach),
            ]),
            Shape::Polygon(_) => None,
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
            Err(clip_error(ArgumentProblem::NotRepresentable))
        }
    }
}

impl Polyline {
    /// The line multiplied by `scale` and then turned by the unit vector
    /// `turn`.
    fn transformed_by(&self, scale: f64, turn: Point) -> Polyline {
        Polyline {
            points: self
                .points
                .iter()
                .map(|p| {
                    Point::new(
                        scale * (p.r * turn.r - p.x * turn.x) + 0.0,
                        scale * (p.r * turn.x + p.x * turn.r) + 0.0,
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

impl CharacteristicPlot {
    /// Every line multiplied by `scale` and then turned by `rotation_deg`
    /// degrees counter-clockwise about the origin.
    ///
    /// This takes the geometry from the plane of the characteristic as
    /// entered to the plane of the plot (architecture 17.5: primary ohms,
    /// exported power at +R): `scale` is the factor from the ohms of the
    /// characteristic to primary ohms through the installed ratios
    /// (architecture 11.2), `rotation_deg` is 180 for the reversed
    /// orientation of architecture 12.1. A turn by a whole multiple of 90
    /// degrees changes signs and exchanges coordinates without rounding.
    ///
    /// Errors: [`Argument::Factor`] when `scale` is not finite or not
    /// greater than zero, or when a coordinate of the result is not a
    /// finite number; [`Argument::RotationDeg`] when the angle is not
    /// finite.
    pub fn transformed(
        &self,
        scale: f64,
        rotation_deg: f64,
    ) -> Result<CharacteristicPlot, DistanceError> {
        let refused = |problem| DistanceError::Argument {
            argument: Argument::Factor,
            problem,
        };
        if !scale.is_finite() {
            return Err(refused(ArgumentProblem::NotFinite));
        }
        if scale <= 0.0 {
            return Err(refused(ArgumentProblem::NotPositive));
        }
        let turn = unit(checked_angle(rotation_deg, Argument::RotationDeg)?);
        let all = |lines: &[Polyline]| -> Vec<Polyline> {
            lines
                .iter()
                .map(|l| l.transformed_by(scale, turn))
                .collect()
        };
        let out = CharacteristicPlot {
            characteristic: all(&self.characteristic),
            operating_region: all(&self.operating_region),
            blinders: all(&self.blinders),
            load_encroachment: all(&self.load_encroachment),
            mta_line: self
                .mta_line
                .as_ref()
                .map(|l| l.transformed_by(scale, turn)),
        };
        if out.is_finite() {
            Ok(out)
        } else {
            Err(refused(ArgumentProblem::NotRepresentable))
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

/// The limit of an option in the R-X plot (architecture 17.5): the arc of
/// radius `limit` (`|Z_lim|`, ohms) about the origin from -30 to +120
/// degrees in steps of 5 degrees, 31 points. The arc is in the plane of
/// the plot (exported power at +R); it is not turned with the
/// characteristic.
///
/// Errors: [`Argument::Limit`] when `limit` is not finite, not greater
/// than zero or outside `1e-150` to `1e150` ohms.
pub fn limit_arc(limit: f64) -> Result<Polyline, DistanceError> {
    let limit = checked_magnitude(limit, Argument::Limit)?;
    let (start, end) = LIMIT_ARC_DEG;
    Ok(Polyline {
        points: arc_by_degrees(limit, start, end),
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
/// finite, not greater than zero, outside `1e-150` to `1e150` ohms or not
/// greater than `limit`.
pub fn load_ray(theta_deg: f64, limit: f64, clip_radius: f64) -> Result<Polyline, DistanceError> {
    let start = limit_point(theta_deg, limit)?;
    let clip = checked_magnitude(clip_radius, Argument::ClipRadius)?;
    if clip <= limit {
        return Err(clip_error(ArgumentProblem::NotBeyondLimit));
    }
    Ok(Polyline {
        points: vec![start, Point::polar(clip, norm_deg(theta_deg))],
        closed: false,
        open_ended: true,
    })
}
