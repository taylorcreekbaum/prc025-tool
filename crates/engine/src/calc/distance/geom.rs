//! Plane geometry of the distance kernel: points, rays, sets of intervals on
//! a ray and the crossings of a ray with the regions of architecture 12.1
//! (disc, strip, polygon).
//!
//! Everything here is private to the kernel. Angles are in degrees. No
//! function compares with a tolerance. Two decisions are taken with the
//! bound on the rounding error of the number they read, to the side of the
//! larger reach (architecture 12.2): whether a ray meets a corner of a
//! polygon ([`CORNER_ROUNDING`]) and whether, and how far out, it meets a
//! circle it does not start in ([`TANGENT_ROUNDING`]). The two other
//! questions of that rule are answered where they arise: the area of a
//! polygon and the side of an edge on which a corner lies in `build`, the
//! rounding of a reach against a limit in `ray`. For that last question
//! every part of a ray is kept twice ([`OnRay`]): as it is computed, and
//! with every crossing moved outward by the bound on its rounding.

use super::trig::{sin_cos_deg, RAD_PER_DEG};
use super::Point;

/// A closed interval `[lo, hi]` of distances along a ray, `lo <= hi`. `hi`
/// may be `f64::INFINITY` inside the kernel; no such value leaves it.
pub(super) type Span = (f64, f64);

/// Bound on the rounding error of the distance of a point `p` from the line
/// of a ray along the unit vector `u`, `u.r p.x - u.x p.r`, as a multiple
/// of `|u.r p.x| + |u.x p.r|`: the sine and cosine of the angle of the ray
/// are right to 2 units in the last place, each product and the difference
/// to half a unit; 3 units together, taken as 4.
///
/// A distance within the bound cannot be told from zero: the point is then
/// taken to lie on the ray, because the ray of the same angle in exact
/// arithmetic may pass through it, and a corner that the ray meets counts
/// (module documentation, "Boundaries"). Without this the last binary
/// place of the sine decided whether a ray aimed at a corner reaches it.
const CORNER_ROUNDING: f64 = 4.0 * f64::EPSILON;

/// Bound on the rounding error of `k - g` in [`Disc::on_ray`], where `k` is
/// `2a` times the distance of the centre of a circle from the line of the
/// ray and `g` is `2a` times its radius, as a multiple of
/// `|along| + |across|`: the difference of the two angles (half a unit in
/// the last place of up to 270 degrees, 2.3 units of a radian), its sine
/// and cosine (2 units), the coefficients of the circle (up to 3.5: a sum,
/// a sine or cosine and a product), the two products, their difference and
/// the chord `g` (half a unit each); 9.3 units together, taken as 10.
///
/// Next to a tangent `k - g` is all rounding, and the chord, the root of
/// it, is held to half the digits of a double only. The chord is therefore
/// taken at the upper end of the bound (architecture 12.2): a ray that
/// passes the circle within the bound meets it, for the same reason as a
/// ray aimed at a corner, and the loss of digits never shortens the reach.
const TANGENT_ROUNDING: f64 = 10.0 * f64::EPSILON;

impl Point {
    pub(super) const ORIGIN: Point = Point { r: 0.0, x: 0.0 };

    pub(super) fn new(r: f64, x: f64) -> Self {
        Self { r, x }
    }

    /// The point at distance `mag` from the origin at `deg` degrees from the
    /// +R axis.
    pub(super) fn polar(mag: f64, deg: f64) -> Self {
        unit(deg).scaled(mag)
    }

    pub(super) fn plus(self, o: Point) -> Point {
        Point::new(self.r + o.r, self.x + o.x)
    }

    pub(super) fn minus(self, o: Point) -> Point {
        Point::new(self.r - o.r, self.x - o.x)
    }

    pub(super) fn scaled(self, k: f64) -> Point {
        Point::new(self.r * k, self.x * k)
    }

    pub(super) fn dot(self, o: Point) -> f64 {
        self.r * o.r + self.x * o.x
    }

    /// z component of the vector product `self x o`: positive when `o` lies
    /// counter-clockwise of `self`.
    pub(super) fn cross(self, o: Point) -> f64 {
        self.r * o.x - self.x * o.r
    }

    pub(super) fn norm(self) -> f64 {
        self.dot(self).sqrt()
    }

    /// The vector turned by +90 degrees (counter-clockwise).
    pub(super) fn left(self) -> Point {
        Point::new(-self.x, self.r)
    }

    pub(super) fn is_finite(self) -> bool {
        self.r.is_finite() && self.x.is_finite()
    }

    /// A measure of the direction of the vector that grows with its angle:
    /// 0 on the +R axis, 1 on +X, 2 on -R, 3 on -X, below 4. It orders
    /// directions without an inverse tangent. The vector must not be zero.
    pub(super) fn turn(self) -> f64 {
        let t = self.x / (self.r.abs() + self.x.abs());
        if self.r < 0.0 {
            2.0 - t
        } else if self.x < 0.0 {
            4.0 + t
        } else {
            t
        }
    }
}

/// An angle in degrees brought into (-180, 180], the range in which
/// `arg(Z)` of architecture 12.1 is measured. Exact: the remainder and the
/// one addition or subtraction of 360 are exact in binary floating point.
/// The argument must be finite.
pub(super) fn norm_deg(deg: f64) -> f64 {
    let m = deg % 360.0;
    if m > 180.0 {
        m - 360.0
    } else if m <= -180.0 {
        m + 360.0
    } else {
        m
    }
}

/// Unit vector at `deg` degrees from the +R axis.
pub(super) fn unit(deg: f64) -> Point {
    let (sin, cos) = sin_cos_deg(deg);
    Point::new(cos, sin)
}

/// A direction of the plane, as an angle and as a unit vector.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Axis {
    pub deg: f64,
    pub e: Point,
}

impl Axis {
    pub(super) fn at(deg: f64) -> Self {
        Self { deg, e: unit(deg) }
    }
}

/// The sum of two doubles without its rounding: the double nearest to
/// `a + b`, and what the sum is more than that double, which is a double
/// itself (the error-free sum of Knuth: six additions and subtractions, no
/// condition on the two numbers). Both must be finite and the sum must
/// not overflow.
fn two_sum(a: f64, b: f64) -> (f64, f64) {
    let sum = a + b;
    let of_b = sum - a;
    let of_a = sum - of_b;
    (sum, (a - of_a) + (b - of_b))
}

/// The angle of a ray of the test in the plane of the characteristic as
/// entered, with nothing of it rounded away (architecture 12.2, "The
/// angle of that ray is not rounded").
///
/// A characteristic that is turned in the plane of the test, by the angle
/// of a delta CT conversion or by the half turn of the orientation
/// *reversed*, is tested as entered along the ray turned back. The angle
/// of that ray, `theta - turn` and 180 degrees more or less, is seldom a
/// double. Next to the direction of a blinder, of a side or of a
/// reactance line the distance to the line is the distance of the line
/// from the origin over the sine of the small angle between the two, and
/// the rounding of the angle of the ray, half a unit in the last place of
/// up to 360 degrees, is any multiple of that small angle. The angle is
/// therefore held as it is: the double nearest to `theta - turn`, what the
/// difference is more than that double, and the half turn as a fact.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct RayAngle {
    /// The double nearest to `theta - turn`, in (-180, 180].
    pub deg: f64,
    /// What `theta - turn` is more than `deg`, degrees: itself a double,
    /// at most half a unit in the last place of `deg` in magnitude, and 0
    /// where the difference is a double, as it always is without a turn.
    pub rest: f64,
    /// The ray points the opposite way: the orientation *reversed* of
    /// architecture 12.1. The opposite of a direction is exact, so no
    /// angle is formed for it.
    pub reversed: bool,
}

impl RayAngle {
    /// The angle `theta_deg - turn_deg` and, for `reversed`, the opposite
    /// direction. Both angles must be finite.
    fn of(theta_deg: f64, turn_deg: f64, reversed: bool) -> Self {
        // Each angle is first brought into (-180, 180], which is exact, so
        // that the rounding of the difference is at most half a unit in the
        // last place of 360 degrees.
        let (difference, rest) = two_sum(norm_deg(theta_deg), -norm_deg(turn_deg));
        // Into (-180, 180] again. The double has become smaller where the
        // difference was beyond 180 degrees: the rest is added to it and
        // what that addition rounds away is the rest that is kept, at most
        // half a unit in the last place of the angle.
        let (deg, rest) = two_sum(norm_deg(difference), rest);
        Self {
            deg: norm_deg(deg),
            rest,
            reversed,
        }
    }

    /// `rest` in radians: what a sine or a cosine of `deg` is corrected
    /// with, to first order. The second order is below `1e-31`.
    fn rest_rad(&self) -> f64 {
        self.rest * RAD_PER_DEG
    }

    /// Whether the direction in which the ray points lies strictly between
    /// the angles `low` and `high`, the two limits of the load region,
    /// both from -90 to 90 degrees (architecture 12.1: a ray on a limit is
    /// not between them).
    ///
    /// As entered the ray points at `deg + rest`, and `deg` is the double
    /// nearest to that angle. Rounding keeps the order of two numbers and
    /// a limit is a double, so `deg` beyond a limit or on it is all an
    /// angle beyond the limit or on it can give: the two doubles are
    /// compared as they are. An angle that rounds onto a limit is read as
    /// on it.
    ///
    /// Reversed, the ray points half a turn from there. For a direction
    /// between -90 and 90 degrees that half turn is exact (`deg` is then
    /// at least 90 degrees from the +R axis), and for every other
    /// direction its rounding stays on the far side of both limits. The
    /// rest of the angle is no longer below the last place of the
    /// direction, so the ray must be clear of a limit by more than the
    /// rest (twice the rest is asked for, which covers the rounding of the
    /// two differences below). Without a turn of the characteristic the
    /// rest is 0 and the comparison is exact.
    ///
    /// Every case errs to the side on which the load region does not
    /// block.
    pub(super) fn strictly_between(&self, low: f64, high: f64) -> bool {
        let (pointing, clear_by) = if !self.reversed {
            (self.deg, 0.0)
        } else if self.deg > 0.0 {
            (self.deg - 180.0, 2.0 * self.rest.abs())
        } else {
            (self.deg + 180.0, 2.0 * self.rest.abs())
        };
        pointing - low > clear_by && high - pointing > clear_by
    }
}

/// A ray from the origin.
#[derive(Debug, Clone, Copy)]
pub(super) struct Ray {
    /// Unit vector along the ray.
    pub u: Point,
    /// The angle of the ray, when the ray was given by its angle.
    pub angle: Option<RayAngle>,
}

impl Ray {
    /// The ray on which a characteristic is tested that is turned by
    /// `turn_deg` degrees counter-clockwise in the plane of the test and,
    /// for `reversed`, by half a turn more, when the limit lies at
    /// `theta_deg` degrees in that plane (architecture 12.1, 11.2 and
    /// 12.2): the ray at `theta_deg - turn_deg` on the characteristic as
    /// entered, and the opposite ray for `reversed`. Both angles must be
    /// finite.
    ///
    /// The unit vector is that of the double `deg`, turned by the rest of
    /// the difference to first order and negated for `reversed`. Without
    /// a turn the rest is 0 and the vector is that of `theta_deg`; the
    /// opposite vector has the same digits.
    pub(super) fn of(theta_deg: f64, turn_deg: f64, reversed: bool) -> Self {
        let angle = RayAngle::of(theta_deg, turn_deg, reversed);
        let (sin, cos) = sin_cos_deg(angle.deg);
        let more = angle.rest_rad();
        let (sin, cos) = (sin + cos * more, cos - sin * more);
        let u = if reversed {
            // Adding zero turns a negative zero into a positive one.
            Point::new(-cos + 0.0, -sin + 0.0)
        } else {
            Point::new(cos + 0.0, sin + 0.0)
        };
        Self {
            u,
            angle: Some(angle),
        }
    }

    /// The ray along the vector `v`, which must not be zero.
    pub(super) fn along(v: Point) -> Self {
        Self {
            u: v.scaled(1.0 / v.norm()),
            angle: None,
        }
    }

    /// `(sin, cos)` of the angle from the ray to `axis`. For a ray given by
    /// its angle they are taken of the difference of the two angles, so
    /// that the reach of a mho through the origin is
    /// `reach x cos(MTA - theta)` as architecture 12.2 writes it. The rest
    /// of a turn is taken off to first order, and the opposite ray has
    /// both with the other sign: `MTA - theta + 180` degrees.
    pub(super) fn angle_to(&self, axis: &Axis) -> (f64, f64) {
        match self.angle {
            Some(angle) => {
                let (sin, cos) = sin_cos_deg(axis.deg - angle.deg);
                let more = angle.rest_rad();
                let (sin, cos) = (sin - cos * more, cos + sin * more);
                if angle.reversed {
                    (-sin + 0.0, -cos + 0.0)
                } else {
                    (sin, cos)
                }
            }
            None => (self.u.cross(axis.e), self.u.dot(axis.e)),
        }
    }
}

// ---------------------------------------------------------------------------
// Sets of intervals
// ---------------------------------------------------------------------------

/// Sorts spans and merges those that overlap or share an end point.
pub(super) fn normalise(mut spans: Vec<Span>) -> Vec<Span> {
    spans.retain(|s| s.0 <= s.1);
    spans.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut out: Vec<Span> = Vec::with_capacity(spans.len());
    for s in spans {
        match out.last_mut() {
            Some(last) if s.0 <= last.1 => {
                if s.1 > last.1 {
                    last.1 = s.1;
                }
            }
            _ => out.push(s),
        }
    }
    out
}

/// Union of two sets of spans.
pub(super) fn union(a: &[Span], b: &[Span]) -> Vec<Span> {
    let mut all = Vec::with_capacity(a.len() + b.len());
    all.extend_from_slice(a);
    all.extend_from_slice(b);
    normalise(all)
}

/// Intersection of two normalised sets of spans. A common end point gives a
/// span of zero length (the two closed sets touch there).
pub(super) fn intersect(a: &[Span], b: &[Span]) -> Vec<Span> {
    let mut out = Vec::new();
    for sa in a {
        for sb in b {
            let lo = sa.0.max(sb.0);
            let hi = sa.1.min(sb.1);
            if lo <= hi {
                out.push((lo, hi));
            }
        }
    }
    normalise(out)
}

/// The part of a ray in a region, twice: as it is computed, and with every
/// crossing moved outward by the bound on its rounding (architecture 12.2,
/// "What double precision cannot tell").
///
/// `spans` is what the kernel reports. `outer` holds the set that exact
/// arithmetic on the entered values would give: every end of a span lies
/// in it together with the distances its rounding can have come from. The
/// comparison with a limit reads `outer`, so that the rounding of a
/// crossing cannot make a reach pass.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct OnRay {
    /// As computed, sorted and apart from each other.
    pub spans: Vec<Span>,
    /// With every end moved outward by its bound, sorted and apart from
    /// each other. Every span of `spans` lies in one of these.
    pub outer: Vec<Span>,
}

impl OnRay {
    /// Spans whose ends all have the same bound `rounding`.
    pub(super) fn padded(spans: Vec<Span>, rounding: f64) -> Self {
        let outer = spans
            .iter()
            .map(|s| ((s.0 - rounding).max(0.0), s.1 + rounding))
            .collect();
        Self {
            spans,
            outer: normalise(outer),
        }
    }

    /// The part from the origin up to the distance `end`, which is known
    /// to within `rounding`.
    pub(super) fn up_to(&self, end: f64, rounding: f64) -> Self {
        Self {
            spans: intersect(&self.spans, &[(0.0, end)]),
            outer: intersect(&self.outer, &[(0.0, end + rounding)]),
        }
    }
}

/// The part of the span `[lo, hi]` at `rho >= 0`.
fn forward_part(lo: f64, hi: f64) -> Option<Span> {
    if hi < 0.0 {
        None
    } else {
        // Adding zero turns a negative zero into a positive one.
        Some((lo.max(0.0) + 0.0, hi + 0.0))
    }
}

// ---------------------------------------------------------------------------
// Disc
// ---------------------------------------------------------------------------

/// A disc written as `F(P) = a |P|^2 + b . P + c <= 0` with `a > 0`, where
/// `b = along e + across w` for the unit vector `e` of an axis and `w`, the
/// same vector turned by -90 degrees.
///
/// Centre `-b / (2a)`, radius `g / (2a)` with `g = sqrt(|b|^2 - 4 a c)`.
/// The form stays well conditioned when the circle is very large (lens with
/// a comparator angle near 0 or 180 degrees), where centre and radius are
/// not.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Disc {
    pub a: f64,
    pub along: f64,
    pub across: f64,
    pub c: f64,
    /// `sqrt(|b|^2 - 4 a c)`, given by the caller, who knows it without
    /// cancellation (it is the length of the chord `Z_R Z_F` for every
    /// shape of architecture 12.1).
    pub g: f64,
    /// `b` as a vector.
    pub b: Point,
}

impl Disc {
    /// The disc on the axis with unit vector `e`. `a` and `g` are greater
    /// than zero and every coefficient is finite: the caller forms them
    /// from settings inside the ranges of architecture 19.3.
    pub(super) fn new(a: f64, along: f64, across: f64, c: f64, g: f64, e: Point) -> Self {
        let w = Point::new(e.x, -e.r);
        Self {
            a,
            along,
            across,
            c,
            g,
            b: e.scaled(along).plus(w.scaled(across)),
        }
    }

    pub(super) fn center(&self) -> Point {
        self.b.scaled(-0.5 / self.a)
    }

    pub(super) fn radius(&self) -> f64 {
        0.5 * self.g / self.a
    }

    /// In the disc or on its circle.
    pub(super) fn holds(&self, p: Point) -> bool {
        self.a * p.dot(p) + self.b.dot(p) + self.c <= 0.0
    }

    /// The part of a ray in the closed disc; `sin_d` and `cos_d` are the
    /// sine and cosine of the angle from the ray to the axis of the disc.
    pub(super) fn on_ray(&self, sin_d: f64, cos_d: f64) -> Option<Span> {
        // F(rho u) = a rho^2 + b rho + c along the unit vector u.
        let a = self.a;
        let b = self.along * cos_d + self.across * sin_d;
        let c = self.c;
        let discriminant = if c <= 0.0 {
            // The origin is inside the circle or on it: b^2 - 4ac is a sum
            // of non-negative terms and has no cancellation. With c = 0
            // (circle through the origin) the roots are exactly 0 and
            // -b / a.
            b * b - 4.0 * a * c
        } else {
            // The origin is outside: the ray can pass the circle. With
            // k = |u x b| = 2a x (distance of the centre from the line of
            // the ray), b^2 - 4ac = g^2 - k^2, which is formed without
            // cancellation as (g - k)(g + k).
            let k = (self.along * sin_d - self.across * cos_d).abs();
            // `g - k` is known to within `rounding`. It is taken at the
            // upper end of what it can be: a ray that passes the circle by
            // more than that does not meet it; every other ray meets it,
            // and next to a tangent, where `g - k` is all rounding, the
            // far crossing is not nearer than the one of exact arithmetic.
            // Away from a tangent this moves a crossing by a few units in
            // the last place of its distance from the origin; next to one,
            // where double precision does not hold it better, by up to
            // `1e-7` of the larger of the radius and the distance of the
            // centre.
            let rounding = TANGENT_ROUNDING * (self.along.abs() + self.across.abs());
            let most = self.g - k + rounding;
            if most < 0.0 {
                return None;
            }
            most * (self.g + k)
        };
        // Roots without cancellation: q carries the larger magnitude.
        let q = -0.5 * (b + discriminant.sqrt().copysign(b));
        let (r1, r2) = if q == 0.0 { (0.0, 0.0) } else { (q / a, c / q) };
        forward_part(r1.min(r2), r1.max(r2))
    }
}

// ---------------------------------------------------------------------------
// Strip
// ---------------------------------------------------------------------------

/// The strip `|n . P| <= half` between two parallel lines at the same
/// distance on either side of the origin; `n` is a unit normal, `half > 0`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Strip {
    /// Inclination of the two lines, degrees from the +R axis: from 1 to
    /// 90 (architecture 19.3).
    pub deg: f64,
    pub n: Point,
    pub half: f64,
}

impl Strip {
    /// Between the lines inclined at `deg` degrees at the distance `half`
    /// from the origin.
    pub(super) fn inclined(deg: f64, half: f64) -> Self {
        let e = unit(deg);
        Self {
            deg,
            n: Point::new(e.x, -e.r),
            half,
        }
    }

    /// The sine of the angle between the ray and the two lines, never
    /// negative.
    ///
    /// For a ray given by its angle it is taken of the difference of the
    /// two angles, like the cosine of a mho ([`Ray::angle_to`]). The
    /// distance at which the ray runs into a line is `half` divided by
    /// this sine; formed from the two unit vectors, `n . u`, the sine of a
    /// ray next to the direction of the lines is all rounding and the
    /// distance with it. A line has no direction, so the ray is first
    /// turned by half a turn where that brings it within 90 degrees of
    /// the line. Where the ray is next to the direction of the line the
    /// half turn and the difference are both exact (the angle of the line
    /// is from 1 to 90 degrees, that of the ray above -180 and at most
    /// 180); elsewhere they are right to half a unit in the last place of
    /// an angle of at least 26 degrees. The sine is right to a few units
    /// in its own last place either way.
    fn sine_to(&self, ray: &Ray) -> f64 {
        let Some(angle) = ray.angle else {
            return self.n.dot(ray.u).abs();
        };
        let theta = angle.deg;
        let turned = self.deg - theta;
        let toward = if turned > 90.0 {
            theta + 180.0
        } else if turned < -90.0 {
            theta - 180.0
        } else {
            theta
        };
        sin_cos_deg((self.deg - toward) - angle.rest).0.abs()
    }

    /// The part of a ray in the strip: from the origin to the line the ray
    /// runs into, without end for a ray parallel to the lines.
    pub(super) fn on_ray(&self, ray: &Ray) -> Span {
        let p = self.sine_to(ray);
        if p == 0.0 {
            (0.0, f64::INFINITY)
        } else {
            (0.0, self.half / p)
        }
    }
}

// ---------------------------------------------------------------------------
// Polygon
// ---------------------------------------------------------------------------

/// The edges of a closed polygon: each corner with the next, the last with
/// the first.
pub(super) fn edges(pts: &[Point]) -> impl Iterator<Item = (Point, Point)> + '_ {
    pts.iter().copied().zip(pts.iter().copied().cycle().skip(1))
}

/// Twice the signed area of a polygon (positive counter-clockwise).
pub(super) fn twice_area(pts: &[Point]) -> f64 {
    edges(pts).map(|(a, b)| a.cross(b)).sum()
}

/// Inside the polygon: a line from the point toward +R crosses the edges an
/// odd number of times. The edges of an accepted polygon do not touch, so
/// every convention for "inside" gives the same.
pub(super) fn polygon_inside(pts: &[Point], p: Point) -> bool {
    let mut inside = false;
    for (a, b) in edges(pts) {
        if (a.x > p.x) != (b.x > p.x) && p.r < a.r + (p.x - a.x) * (b.r - a.r) / (b.x - a.x) {
            inside = !inside;
        }
    }
    inside
}

/// Whether double precision cannot tell the point `p` from a point of the
/// line of the ray along the unit vector `u` ([`CORNER_ROUNDING`]).
fn on_line_within_rounding(u: Point, p: Point) -> bool {
    let (first, second) = (u.r * p.x, u.x * p.r);
    (first - second).abs() <= CORNER_ROUNDING * (first.abs() + second.abs())
}

/// A point at which a ray meets an edge of a polygon: its distance from the
/// origin as computed, and the bound on the rounding of that distance
/// toward the origin (`down`) and away from it (`up`).
#[derive(Debug, Clone, Copy, PartialEq)]
struct Cut {
    at: f64,
    down: f64,
    up: f64,
}

/// Where the ray along the unit vector `u` meets the edges of a polygon:
/// the single meeting points, and the parts of the ray along which an edge
/// lies.
///
/// `rounding` is the bound on the rounding of a distance along a ray that
/// meets a boundary at a right angle (`Characteristic::reach_rounding`).
/// The crossing with an edge is `(a x b) / (u x (b - a))`, and its divisor
/// is the length of the edge times the sine of the angle between ray and
/// edge: the rounding of the sine and cosine of the ray, some `1e-16`, is
/// that much of the divisor divided by this sine. The bound of a crossing
/// is therefore `rounding` divided by the sine of the angle between the
/// ray and the edge, and never more than the distance to the end of the
/// edge, beyond which no crossing with this edge lies (the ends
/// themselves are right to `rounding`). A corner that cannot be told from
/// a point of the line has the same bound for each of its two edges: the
/// exact ray may cross the edge that far from the corner.
fn polygon_meets(pts: &[Point], u: Point, rounding: f64) -> (Vec<Cut>, Vec<Span>) {
    let mut cuts: Vec<Cut> = Vec::new();
    let mut along: Vec<Span> = Vec::new();
    for (a, b) in edges(pts) {
        // Signed distances of the two ends from the line of the ray, and
        // their positions along it.
        let (sa, sb) = (u.cross(a), u.cross(b));
        let (ta, tb) = (u.dot(a), u.dot(b));
        // `rounding` over the sine of the angle between ray and edge:
        // `|sb - sa|` is the length of the edge times that sine. Without
        // end where the two are equal, and not below `rounding` itself.
        let across = (sb - sa).abs();
        let slant = if across > 0.0 {
            (rounding * (b.minus(a).norm() / across)).max(rounding)
        } else {
            f64::INFINITY
        };
        let (near, far) = (ta.min(tb), ta.max(tb));
        let cut = |at: f64| Cut {
            at,
            down: slant.min((at - near).max(0.0) + rounding),
            up: slant.min((far - at).max(0.0) + rounding),
        };
        // A corner that cannot be told from a point of the line is met, and
        // an edge between two such corners lies on the ray. This only adds
        // to what the ray meets: the crossings below are found as if the
        // bound did not exist.
        match (on_line_within_rounding(u, a), on_line_within_rounding(u, b)) {
            (true, true) => {
                if let Some(span) = forward_part(near, far) {
                    along.push(span);
                }
            }
            (true, false) => cuts.push(cut(ta)),
            (false, true) => cuts.push(cut(tb)),
            (false, false) => {}
        }
        if sa != 0.0 && sb != 0.0 && (sa > 0.0) != (sb > 0.0) {
            // Each end weighted by the distance of the other from the
            // line. Written so, an end far out does not blur a crossing
            // next to the origin.
            cuts.push(cut((ta * sb - tb * sa) / (sb - sa)));
        }
    }
    (cuts, along)
}

/// The pieces of the ray inside the polygon and on none of its edges. The
/// ray is cut where it meets an edge; a piece between two cuts lies wholly
/// inside or wholly outside, which its middle decides.
fn polygon_pieces(pts: &[Point], u: Point, cuts: &[f64], along: &[Span]) -> Vec<Span> {
    let mut at = vec![0.0];
    at.extend_from_slice(cuts);
    at.sort_by(f64::total_cmp);
    let mut pieces = Vec::new();
    for pair in at.windows(2) {
        if let [lo, hi] = *pair {
            let middle = 0.5 * (lo + hi);
            let on_an_edge = along.iter().any(|s| s.0 <= middle && middle <= s.1);
            if lo < hi && !on_an_edge && polygon_inside(pts, u.scaled(middle)) {
                pieces.push((lo, hi));
            }
        }
    }
    pieces
}

/// The part of the ray along the unit vector `u` in the closed polygon:
/// inside it or on one of its edges, the points where the ray only meets
/// an edge included. `rounding` as for [`polygon_meets`].
///
/// The outer set holds every piece, every meeting point with its bound on
/// either side, and every edge along the ray: a piece ends in two meeting
/// points and is so moved outward with them. A meeting point computed
/// just behind the origin belongs to it as far as its bound reaches in
/// front of the origin.
pub(super) fn polygon_on_ray(pts: &[Point], u: Point, rounding: f64) -> OnRay {
    let (cuts, along) = polygon_meets(pts, u, rounding);
    // Adding zero turns a negative zero into a positive one.
    let met: Vec<f64> = (cuts.iter().filter(|cut| cut.at >= 0.0))
        .map(|cut| cut.at + 0.0)
        .collect();
    let mut spans = polygon_pieces(pts, u, &met, &along);
    let mut outer = spans.clone();
    spans.extend(met.iter().map(|t| (*t, *t)));
    spans.extend(along.iter().copied());
    outer.extend(
        (cuts.iter().filter(|cut| cut.at + cut.up >= 0.0))
            .map(|cut| ((cut.at - cut.down).max(0.0), cut.at + cut.up)),
    );
    outer.extend(
        along
            .iter()
            .map(|s| ((s.0 - rounding).max(0.0), s.1 + rounding)),
    );
    OnRay {
        spans: normalise(spans),
        outer: normalise(outer),
    }
}
