//! Plane geometry of the distance kernel: points, sets of intervals on a ray
//! and the crossings of a ray with the primitive regions of architecture
//! 12.1 (disc, strip, polygon).
//!
//! Everything here is private to the kernel. Lengths are in relay ohms,
//! angles in radians unless a name ends in `_deg`.

use super::Point;

/// A closed interval `[lo, hi]` of distances along a ray, `lo <= hi`. `hi`
/// may be `f64::INFINITY` inside the kernel; no such value leaves it.
pub(super) type Span = (f64, f64);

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
        self.r.hypot(self.x)
    }

    /// The vector turned by +90 degrees (counter-clockwise).
    pub(super) fn left(self) -> Point {
        Point::new(-self.x, self.r)
    }

    pub(super) fn is_finite(self) -> bool {
        self.r.is_finite() && self.x.is_finite()
    }

    /// Angle from the +R axis in degrees, in (-180, 180]. 0 for the origin.
    pub(super) fn arg_deg(self) -> f64 {
        if self.r == 0.0 && self.x == 0.0 {
            0.0
        } else {
            norm_deg(self.x.atan2(self.r).to_degrees())
        }
    }
}

/// An angle in degrees brought into (-180, 180]. Exact: the remainder and
/// the one addition or subtraction of 360 are exact in binary floating
/// point. The argument must be finite.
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

/// Unit vector at `deg` degrees from the +R axis. The four axis directions
/// are exact, so that a characteristic at 90 degrees has no spurious
/// resistive component of the order of 1e-16.
pub(super) fn unit(deg: f64) -> Point {
    let d = norm_deg(deg);
    if d == 0.0 {
        Point::new(1.0, 0.0)
    } else if d == 90.0 {
        Point::new(0.0, 1.0)
    } else if d == 180.0 {
        Point::new(-1.0, 0.0)
    } else if d == -90.0 {
        Point::new(0.0, -1.0)
    } else {
        let a = d.to_radians();
        Point::new(a.cos(), a.sin())
    }
}

// ---------------------------------------------------------------------------
// Sets of intervals
// ---------------------------------------------------------------------------

/// Sorts spans and merges those that overlap or touch.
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

/// The part of a span at `rho >= 0`; a span that ends within `tol` behind
/// the origin touches it.
fn forward_part(lo: f64, hi: f64, tol: f64) -> Option<Span> {
    if hi < -tol {
        None
    } else {
        Some((lo.max(0.0), hi.max(0.0)))
    }
}

// ---------------------------------------------------------------------------
// Disc
// ---------------------------------------------------------------------------

/// A disc written as `F(P) = a |P|^2 + b . P + c < 0` with `a > 0`.
///
/// Centre `-b / (2a)`, radius `g / (2a)` with `g = sqrt(|b|^2 - 4 a c)`.
/// The form stays well conditioned when the circle is very large (lens with
/// a comparator angle near 0 or 180 degrees), where centre and radius are
/// not.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Disc {
    pub a: f64,
    pub b: Point,
    pub c: f64,
    /// `sqrt(|b|^2 - 4 a c)`: the length of the gradient of `F` on the
    /// circle, so that `F(P) / g` is the distance of a nearby point `P` from
    /// the circle. Given by the caller, who knows it without cancellation
    /// (it is the length of the chord `Z_R Z_F` for every shape of
    /// architecture 12.1).
    pub g: f64,
}

impl Disc {
    /// Builds the disc; `None` when a coefficient is not finite or `a` or
    /// `g` is not greater than zero.
    pub(super) fn new(a: f64, b: Point, c: f64, g: f64) -> Option<Self> {
        let ok = a > 0.0 && a.is_finite() && b.is_finite() && c.is_finite() && g > 0.0 && g.is_finite();
        ok.then_some(Self { a, b, c, g })
    }

    pub(super) fn value(&self, p: Point) -> f64 {
        self.a * p.dot(p) + self.b.dot(p) + self.c
    }

    pub(super) fn center(&self) -> Point {
        self.b.scaled(-0.5 / self.a)
    }

    pub(super) fn radius(&self) -> f64 {
        0.5 * self.g / self.a
    }

    /// Strictly inside, as the rule is written.
    pub(super) fn inside(&self, p: Point) -> bool {
        self.value(p) < 0.0
    }

    /// Inside or within `tol` of the circle.
    pub(super) fn inside_or_on(&self, p: Point, tol: f64) -> bool {
        self.value(p) <= tol * self.g
    }

    /// The part of the ray `rho u`, `rho >= 0`, in the closed disc. A ray
    /// that passes the circle within `tol` touches it at one point.
    pub(super) fn on_ray(&self, u: Point, tol: f64) -> Option<Span> {
        // F(rho u) = a rho^2 + b rho + c with u a unit vector.
        let a = self.a;
        let b = self.b.dot(u);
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
            let k = u.cross(self.b).abs();
            if k > self.g {
                // The line misses the circle by (k - g) / (2a).
                return if k - self.g <= 2.0 * a * tol {
                    let rho = -b / (2.0 * a);
                    forward_part(rho, rho, tol)
                } else {
                    None
                };
            }
            (self.g - k) * (self.g + k)
        };
        // Roots without cancellation: q carries the larger magnitude.
        let q = -0.5 * (b + discriminant.sqrt().copysign(b));
        let (r1, r2) = if q == 0.0 {
            (0.0, 0.0)
        } else {
            (q / a, c / q)
        };
        forward_part(r1.min(r2), r1.max(r2), tol)
    }
}

// ---------------------------------------------------------------------------
// Strip
// ---------------------------------------------------------------------------

/// The strip `lo < n . P < hi` between two parallel lines, `n` a unit
/// normal and `lo < hi`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Strip {
    pub n: Point,
    pub lo: f64,
    pub hi: f64,
}

/// A ray whose direction makes less than this sine with the lines of a
/// strip is treated as parallel to them. Its crossing would lie more than
/// 1e14 strip widths away, beyond every characteristic.
const PARALLEL_SINE: f64 = 1.0e-14;

impl Strip {
    pub(super) fn inside(&self, p: Point) -> bool {
        let s = self.n.dot(p);
        self.lo < s && s < self.hi
    }

    pub(super) fn inside_or_on(&self, p: Point, tol: f64) -> bool {
        let s = self.n.dot(p);
        self.lo - tol <= s && s <= self.hi + tol
    }

    /// The part of the ray `rho u`, `rho >= 0`, in the closed strip.
    pub(super) fn on_ray(&self, u: Point, tol: f64) -> Option<Span> {
        let a = self.n.dot(u);
        if a.abs() < PARALLEL_SINE {
            // The ray runs along the strip: all of it or none of it.
            return if self.lo <= tol && self.hi >= -tol {
                Some((0.0, f64::INFINITY))
            } else {
                None
            };
        }
        let (t1, t2) = (self.lo / a, self.hi / a);
        forward_part(t1.min(t2), t1.max(t2), tol)
    }
}

// ---------------------------------------------------------------------------
// Polygon
// ---------------------------------------------------------------------------

/// Edges of a closed polygon as pairs of consecutive corners.
pub(super) fn edges(pts: &[Point]) -> impl Iterator<Item = (Point, Point)> + '_ {
    pts.iter()
        .copied()
        .zip(pts.iter().copied().cycle().skip(1))
}

/// Distance of `p` from the segment `a`-`b`.
pub(super) fn distance_to_segment(p: Point, a: Point, b: Point) -> f64 {
    let d = b.minus(a);
    let len2 = d.dot(d);
    if len2 == 0.0 {
        return p.minus(a).norm();
    }
    let t = (p.minus(a).dot(d) / len2).clamp(0.0, 1.0);
    p.minus(a.plus(d.scaled(t))).norm()
}

/// Strictly inside a simple polygon by the even-odd rule. Points on the
/// boundary may fall on either side.
pub(super) fn polygon_inside(pts: &[Point], p: Point) -> bool {
    let mut inside = false;
    for (a, b) in edges(pts) {
        if (a.x > p.x) != (b.x > p.x) {
            let r_cross = a.r + (p.x - a.x) * (b.r - a.r) / (b.x - a.x);
            if r_cross > p.r {
                inside = !inside;
            }
        }
    }
    inside
}

/// Inside the polygon or within `tol` of its boundary.
pub(super) fn polygon_inside_or_on(pts: &[Point], p: Point, tol: f64) -> bool {
    edges(pts).any(|(a, b)| distance_to_segment(p, a, b) <= tol) || polygon_inside(pts, p)
}

/// The part of the ray `rho u`, `rho >= 0`, in the closed polygon.
///
/// The crossings of the ray's line with the edges are counted twice: once
/// with every corner that lies on the line (within `tol`) taken as left of
/// it, once as right of it. Each count is the exact even-odd answer for the
/// line moved an infinitesimal distance to one side; the union of the two
/// is the set of points of the line that are inside the polygon or on its
/// boundary. A ray along an edge therefore operates along that edge, and a
/// ray through a corner that only touches the polygon gives a span of zero
/// length there.
pub(super) fn polygon_on_ray(pts: &[Point], u: Point, tol: f64) -> Vec<Span> {
    // Signed distance from the line (positive to the left of `u`) and
    // position along it, for every corner.
    let located: Vec<(f64, f64)> = pts
        .iter()
        .map(|p| {
            let s = u.cross(*p);
            (if s.abs() <= tol { 0.0 } else { s }, u.dot(*p))
        })
        .collect();
    let mut all: Vec<Span> = Vec::new();
    for on_line_is_left in [true, false] {
        let left = |s: f64| s > 0.0 || (s == 0.0 && on_line_is_left);
        let mut crossings: Vec<f64> = Vec::new();
        let pairs = located
            .iter()
            .copied()
            .zip(located.iter().copied().cycle().skip(1));
        for ((s1, t1), (s2, t2)) in pairs {
            if left(s1) != left(s2) {
                let t = if s1 == 0.0 {
                    t1
                } else if s2 == 0.0 {
                    t2
                } else {
                    t1 + (t2 - t1) * s1 / (s1 - s2)
                };
                crossings.push(t);
            }
        }
        crossings.sort_by(|a, b| a.total_cmp(b));
        for pair in crossings.chunks_exact(2) {
            if let [lo, hi] = pair {
                if let Some(span) = forward_part(*lo, *hi, tol) {
                    all.push(span);
                }
            }
        }
    }
    normalise(all)
}

/// Twice the signed area of a polygon (positive counter-clockwise).
pub(super) fn twice_area(pts: &[Point]) -> f64 {
    edges(pts).map(|(a, b)| a.cross(b)).sum()
}
