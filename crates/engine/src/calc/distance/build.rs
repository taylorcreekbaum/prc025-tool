//! Building the operating region from the settings (architecture 12.1) and
//! checking every setting on the way (architecture 10.1, 19.3).

use super::geom::{edges, twice_area, unit, Axis, Disc, Ray, Strip};
use super::trig::sin_cos_deg;
use super::{
    Argument, ArgumentProblem, Characteristic, Coordinate, DistanceError, DistanceField,
    InvalidReason, InvalidSetting, Point, SettingsProblems,
};
use crate::model::{
    BlinderMeasure, DistanceSettings, DistanceShape, ImpedancePoint, LoadEncroachment, OffsetForm,
};

/// The shape as set, as the regions the tests work on.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Shape {
    /// `mho` and `lens`: discs whose circles pass through `Z_R` and `Z_F`.
    Round {
        kind: Round,
        /// One disc for a circle, two for a lens or tomato.
        discs: Vec<Disc>,
        /// The line at `MTA`.
        axis: Axis,
        /// Signed position of `Z_F` along the axis.
        zf: f64,
        /// Signed position of `Z_R` along the axis.
        zr: f64,
    },
    /// `quadrilateral`: `-offset <= X <= reach`, between the two sides.
    Quadrilateral {
        reach: f64,
        offset: f64,
        sides: Strip,
        /// Corners counter-clockwise from the lower right one.
        corners: [Point; 4],
        /// Horizontal run of the sides per unit of height: `cot(MTA)`.
        cot: f64,
    },
    /// `polygon`: the points as entered.
    Polygon(Vec<Point>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Round {
    /// Shape `mho`.
    Mho,
    /// Shape `lens` with a comparator angle of at most 90 degrees: inside
    /// every disc.
    Lens,
    /// Shape `lens` with a comparator angle above 90 degrees: inside any
    /// disc.
    Tomato,
}

impl Shape {
    /// Forward reach as architecture 12.3 and 17.5 use the term: the signed
    /// position of `Z_F` for `mho` and `lens`, the forward reactive reach of
    /// a `quadrilateral`. A `polygon` has none.
    pub(super) fn forward_reach(&self) -> Option<f64> {
        match self {
            Shape::Round { zf, .. } => Some(*zf),
            Shape::Quadrilateral { reach, .. } => Some(*reach),
            Shape::Polygon(_) => None,
        }
    }
}

/// The near boundary of the load region.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Front {
    /// `impedanceArc`: `|Z| > reach`.
    Arc(f64),
    /// `resistiveReach`: `R > resistiveReach`.
    Line(f64),
}

/// The load region of architecture 12.1: beyond the front, between the two
/// angle limits, the limits included.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct LoadRegion {
    pub front: Front,
    /// Upper angle limit, degrees: above 0, below 90.
    pub positive_deg: f64,
    /// Lower angle limit, degrees: not above 0.
    pub negative_deg: f64,
    /// Unit vector at the upper limit.
    pub up: Point,
    /// Unit vector at the lower limit. `arg(Z)` is never below -180
    /// degrees, so a lower limit beyond that is drawn at -180.
    pub down: Point,
}

impl LoadRegion {
    fn new(front: Front, positive_deg: f64, negative_deg: f64) -> Self {
        Self {
            front,
            positive_deg,
            negative_deg,
            up: unit(positive_deg),
            down: unit(negative_deg.max(-180.0)),
        }
    }

    /// `negativeAngleDeg <= arg(Z) <= positiveAngleDeg` for a point other
    /// than the origin, decided by the side of the two limits on which the
    /// point lies.
    pub(super) fn between_limits(&self, p: Point) -> bool {
        // Not wider than a half plane: `positive - negative <= 180`,
        // written so that nothing is rounded. With the upper limit between
        // 0 and 90 degrees the two sides can be close only for a lower
        // limit from -180 to -90 degrees, and there the sum is exact. The
        // difference of the two limits is not: it is 180 for regions a
        // little wider than a half plane too, whose limits would then lie
        // outside them.
        if self.positive_deg <= 180.0 + self.negative_deg {
            // Exactly a half plane wide, the two vectors are opposite to
            // the last place and both branches give the same half plane.
            self.down.cross(p) >= 0.0 && p.cross(self.up) >= 0.0
        } else {
            // Wider than a half plane: everything but the points strictly
            // between the upper limit and the lower one, going round
            // counter-clockwise. Without a lower limit (at or below -180
            // degrees) the negative R axis, where arg(Z) is +180 degrees,
            // is beyond the upper limit too.
            let before_lower = if self.negative_deg <= -180.0 {
                p.cross(self.down) >= 0.0
            } else {
                p.cross(self.down) > 0.0
            };
            !(self.up.cross(p) > 0.0 && before_lower)
        }
    }

    /// Beyond the near boundary.
    pub(super) fn beyond_front(&self, p: Point) -> bool {
        match self.front {
            Front::Arc(reach) => p.dot(p) > reach * reach,
            Front::Line(resistive_reach) => p.r > resistive_reach,
        }
    }

    /// The distance from which the ray lies in the load region, when its
    /// angle is between the limits. The point at that distance itself is
    /// not in the load region.
    pub(super) fn blocks_from(&self, ray: &Ray) -> Option<f64> {
        let between = match ray.theta {
            Some(theta) => self.negative_deg <= theta && theta <= self.positive_deg,
            None => self.between_limits(ray.u),
        };
        if !between {
            return None;
        }
        Some(match self.front {
            Front::Arc(reach) => reach,
            // R > resistiveReach along the ray: rho cos(theta) >
            // resistiveReach. cos(theta) > 0 because the limits lie within
            // 90 degrees of the +R axis.
            Front::Line(resistive_reach) => resistive_reach / ray.u.r,
        })
    }
}

/// Hard range of a field (architecture 19.3, `catalog().fields`).
#[derive(Clone, Copy)]
struct Range {
    min: Option<f64>,
    min_inclusive: bool,
    max: Option<f64>,
    max_inclusive: bool,
}

impl Range {
    const fn new(
        min: Option<f64>,
        min_inclusive: bool,
        max: Option<f64>,
        max_inclusive: bool,
    ) -> Self {
        Self {
            min,
            min_inclusive,
            max,
            max_inclusive,
        }
    }

    fn holds(&self, v: f64) -> bool {
        self.min
            .is_none_or(|m| v > m || (self.min_inclusive && v == m))
            && self
                .max
                .is_none_or(|m| v < m || (self.max_inclusive && v == m))
    }
}

/// Greater than 0: every reach.
const ABOVE_ZERO: Range = Range::new(Some(0.0), false, None, false);
/// Not negative: `offset` where it is a reach behind the origin (rule
/// between fields, architecture 19.3).
const NOT_NEGATIVE: Range = Range::new(Some(0.0), true, None, false);
/// No range: `offset` in the form `diameterAndOffset`, polygon coordinates.
const ANY: Range = Range::new(None, false, None, false);
/// `mtaDeg`, `blinders.angleDeg`: greater than 0, at most 90.
const ANGLE_TO_90: Range = Range::new(Some(0.0), false, Some(90.0), true);
/// Positive angle limits of the load region: greater than 0, less than 90.
const ANGLE_BELOW_90: Range = Range::new(Some(0.0), false, Some(90.0), false);
/// `comparatorAngleDeg`: greater than 0, less than 180.
const COMPARATOR_ANGLE: Range = Range::new(Some(0.0), false, Some(180.0), false);
/// `loadEncroachment.negativeAngleDeg`: not above 0.
const NOT_POSITIVE: Range = Range::new(None, false, Some(0.0), true);

/// Smallest and largest magnitude of a length other than zero that the
/// kernel works with, ohms. Inside this range the products of two lengths
/// and the sums of such products stay normal numbers of double precision;
/// outside it they overflow or lose digits, and a circle or an area formed
/// from them would silently be another one.
pub(super) const LENGTH_RANGE: (f64, f64) = (1.0e-150, 1.0e150);

/// True when a length can be used in the products the kernel forms.
pub(super) fn representable(length: f64) -> bool {
    length == 0.0 || (LENGTH_RANGE.0..=LENGTH_RANGE.1).contains(&length.abs())
}

#[derive(Default)]
struct Problems {
    missing: Vec<DistanceField>,
    invalid: Vec<InvalidSetting>,
}

impl Problems {
    fn invalid(&mut self, field: DistanceField, reason: InvalidReason) {
        self.invalid.push(InvalidSetting { field, reason });
    }

    /// The value when it is entered and usable; otherwise the problem is
    /// recorded and `None` returned.
    fn value(
        &mut self,
        value: Option<f64>,
        field: DistanceField,
        range: Range,
        is_length: bool,
    ) -> Option<f64> {
        let Some(v) = value else {
            self.missing.push(field);
            return None;
        };
        let reason = if !v.is_finite() {
            InvalidReason::NotFinite
        } else if !range.holds(v) {
            InvalidReason::OutOfRange {
                min: range.min,
                min_inclusive: range.min_inclusive,
                max: range.max,
                max_inclusive: range.max_inclusive,
            }
        } else if is_length && !representable(v) {
            InvalidReason::NotRepresentable
        } else {
            return Some(v);
        };
        self.invalid(field, reason);
        None
    }

    fn length(&mut self, value: Option<f64>, field: DistanceField, range: Range) -> Option<f64> {
        self.value(value, field, range, true)
    }

    fn angle(&mut self, value: Option<f64>, field: DistanceField, range: Range) -> Option<f64> {
        self.value(value, field, range, false)
    }

    fn is_empty(&self) -> bool {
        self.missing.is_empty() && self.invalid.is_empty()
    }

    /// The error that lists every problem, in the order of the fields.
    fn into_error(mut self) -> DistanceError {
        self.missing.sort();
        self.missing.dedup();
        self.invalid.sort_by_key(|i| i.field);
        DistanceError::Settings(SettingsProblems {
            missing: self.missing,
            invalid: self.invalid,
        })
    }
}

/// Builds the operating region of a distance element (architecture 12.1).
///
/// `settings` holds every length in the same ohms (the caller converts,
/// architecture 11.2; [`scaled_settings`]); its `unit` field is not read.
/// Angles are in degrees from the +R axis. The region is built in the
/// element's own forward direction.
///
/// What is read, by shape, with the ranges of architecture 19.3:
///
/// | Shape | Required | Range |
/// | --- | --- | --- |
/// | `mho` | `reach`, `offset`, `mtaDeg` | `reach > 0`; `offset >= 0` in the form `forwardReachAndReverseOffset`, any sign in the form `diameterAndOffset`; `0 < mtaDeg <= 90` |
/// | `lens` | the same and `comparatorAngleDeg` | `0 < comparatorAngleDeg < 180` |
/// | `quadrilateral` | `reach`, `offset`, `resistiveReach`, `mtaDeg` | `reach > 0`, `offset >= 0`, `resistiveReach > 0`, `0 < mtaDeg <= 90` |
/// | `polygon` | `polygon` | at least three points, no edge crossing another |
/// | blinders, when present | `resistiveReach`, `angleDeg` | `resistiveReach > 0`, `0 < angleDeg <= 90` |
/// | `impedanceArc`, when present | `reach`, `positiveAngleDeg`, `negativeAngleDeg` | `reach > 0`, `0 < positiveAngleDeg < 90`, `negativeAngleDeg <= 0` |
/// | `resistiveReach`, when present | `resistiveReach`, `angleDeg` | `resistiveReach > 0`, `0 < angleDeg < 90` |
///
/// An `offset` that is not entered is a missing input and is never read as
/// 0 (architecture 12.1). An empty `polygon` is a missing input. Settings
/// the shape does not use are not read and not checked.
///
/// Readings where the rules are silent:
///
/// - Every value in these ranges is evaluated. A value is refused as
///   [`InvalidReason::NotRepresentable`] only when the characteristic
///   cannot be formed with it in double precision.
/// - `arg(Z)` is measured in (-180, 180]. A `negativeAngleDeg` of -180 or
///   below therefore sets no lower limit.
/// - Polygon: a point entered again right after itself, the first point
///   entered again at the end included, is read once. Edges cross when
///   each has its ends strictly on either side of the other. A polygon
///   whose points enclose no area is refused
///   ([`InvalidReason::PolygonHasNoArea`]): nothing would lie inside it,
///   and an element that cannot operate would pass every option. The area
///   counts as none when double precision cannot tell it from zero, so
///   that points entered on one line with decimal numbers are refused
///   whether or not they are on one line as doubles. A
///   polygon with two edges that touch or lie on each other without
///   crossing is refused too ([`InvalidReason::PolygonEdgesTouch`]): what
///   is inside it depends on a convention the rules do not give (a loop
///   entered twice is empty by one and full by the other), and the kernel
///   does not choose one. Neighbouring edges meet in their corner.
///
/// Errors: [`DistanceError::Settings`] with every setting that is not
/// entered and every setting that cannot be used.
pub fn characteristic(settings: &DistanceSettings) -> Result<Characteristic, DistanceError> {
    let mut problems = Problems::default();
    let shape = match settings.shape {
        DistanceShape::Mho => round(settings, false, &mut problems),
        DistanceShape::Lens => round(settings, true, &mut problems),
        DistanceShape::Quadrilateral => quadrilateral(settings, &mut problems),
        DistanceShape::Polygon => polygon(&settings.polygon, &mut problems),
    };
    let blinders = blinders(settings, &mut problems);
    let load = load_region(settings, &mut problems);
    match (shape, blinders, load) {
        (Some((shape, extent)), Some(blinders), Some(load)) if problems.is_empty() => {
            Ok(Characteristic {
                shape,
                blinders,
                load,
                extent,
            })
        }
        // A part is absent exactly when a problem was recorded for it.
        _ => Err(problems.into_error()),
    }
}

/// A shape with the largest distance of its points from the origin.
type BuiltShape = (Shape, f64);

/// `mho` and `lens` (architecture 12.1).
fn round(settings: &DistanceSettings, lens: bool, problems: &mut Problems) -> Option<BuiltShape> {
    let reach = problems.length(settings.reach, DistanceField::Reach, ABOVE_ZERO);
    let offset_range = match settings.offset_form {
        OffsetForm::ForwardReachAndReverseOffset => NOT_NEGATIVE,
        OffsetForm::DiameterAndOffset => ANY,
    };
    let offset = problems.length(settings.offset, DistanceField::Offset, offset_range);
    let mta = problems.angle(settings.mta_deg, DistanceField::MtaDeg, ANGLE_TO_90);
    let comparator = if lens {
        problems.angle(
            settings.comparator_angle_deg,
            DistanceField::ComparatorAngleDeg,
            COMPARATOR_ANGLE,
        )
    } else {
        Some(90.0)
    };
    let (reach, offset, mta_deg, comparator_deg) = (reach?, offset?, mta?, comparator?);

    // Signed positions of Z_R and Z_F along the line at MTA, and the length
    // of the diameter between them. The length is taken from the entered
    // values without a detour through a difference, so that it is exact
    // when the diameter itself is entered.
    let (zr, zf, chord) = match settings.offset_form {
        OffsetForm::ForwardReachAndReverseOffset => (-offset, reach, reach + offset),
        OffsetForm::DiameterAndOffset => (offset, offset + reach, reach),
    };
    let axis = Axis::at(mta_deg);
    let sum = zf + zr;
    // Q(P) = (P - Z_F) . (P - Z_R) = |P|^2 - (zf + zr) (e . P) + zf zr is
    // negative inside the circle on the diameter Z_R Z_F. The product zf zr
    // is exactly 0 for a characteristic through the origin.
    //
    // Lens and tomato: with a = Z_F - P and b = P - Z_R,
    // tan(arg(a / b)) = (b x a) / (b . a), b . a = -Q(P) and
    // b x a = P x (Z_F - Z_R) = chord (P . w), w = (e.x, -e.r). The boundary
    // |arg| = alpha is the pair of circles
    //   F+-(P) = sin(alpha) Q(P) +- cos(alpha) chord (P . w) = 0,
    // the region is F+ < 0 and F- < 0 below 90 degrees (lens) and
    // F+ < 0 or F- < 0 above (tomato). |b|^2 - 4ac = chord^2 for both
    // circles at every comparator angle.
    let (sin_a, cos_a) = sin_cos_deg(comparator_deg);
    let (along, across, c) = (-sum * sin_a, cos_a * chord, sin_a * zf * zr);
    // A product that should not be zero and is, or that has lost digits
    // below the smallest normal number, would silently move the circle.
    let kept = |product: f64, factors: [f64; 2]| product.is_normal() || factors.contains(&0.0);
    let formed = kept(along, [sum, sin_a]) && kept(across, [cos_a, chord]) && kept(c, [zf, zr]);
    let disc = |sign: f64| Disc::new(sin_a, along, sign * across, c, chord, axis.e);
    let discs: Option<Vec<Disc>> = if !formed {
        None
    } else if cos_a == 0.0 {
        disc(1.0).map(|d| vec![d])
    } else {
        disc(1.0)
            .zip(disc(-1.0))
            .map(|(plus, minus)| vec![plus, minus])
    };
    let kind = if !lens {
        Round::Mho
    } else if comparator_deg <= 90.0 {
        Round::Lens
    } else {
        Round::Tomato
    };
    // The circle on the diameter reaches max(|zf|, |zr|) from the origin and
    // contains the lens; the two circles of a tomato reach farther.
    let extent = discs.as_ref().map(|discs| match kind {
        Round::Tomato => discs
            .iter()
            .map(|d| d.center().norm() + d.radius())
            .fold(0.0, f64::max),
        Round::Mho | Round::Lens => zf.abs().max(zr.abs()),
    });
    match (discs, extent) {
        (Some(discs), Some(extent)) if extent.is_finite() && extent > 0.0 => Some((
            Shape::Round {
                kind,
                discs,
                axis,
                zf,
                zr,
            },
            extent,
        )),
        _ => {
            let field = if lens {
                DistanceField::ComparatorAngleDeg
            } else {
                DistanceField::Reach
            };
            problems.invalid(field, InvalidReason::NotRepresentable);
            None
        }
    }
}

/// `quadrilateral` (architecture 12.1).
fn quadrilateral(settings: &DistanceSettings, problems: &mut Problems) -> Option<BuiltShape> {
    let reach = problems.length(settings.reach, DistanceField::Reach, ABOVE_ZERO);
    let offset = problems.length(settings.offset, DistanceField::Offset, NOT_NEGATIVE);
    let resistive = problems.length(
        settings.resistive_reach,
        DistanceField::ResistiveReach,
        ABOVE_ZERO,
    );
    let mta = problems.angle(settings.mta_deg, DistanceField::MtaDeg, ANGLE_TO_90);
    let (reach, offset, resistive, mta_deg) = (reach?, offset?, resistive?, mta?);
    // A line inclined at MTA through (r, 0) lies at the distance
    // r sin(MTA) from the origin; at the height X it is at
    // R = r + X cot(MTA).
    let (sin_m, cos_m) = sin_cos_deg(mta_deg);
    let half_width = resistive * sin_m;
    let cot = cos_m / sin_m;
    let corners = [
        Point::new(resistive - offset * cot, -offset),
        Point::new(resistive + reach * cot, reach),
        Point::new(-resistive + reach * cot, reach),
        Point::new(-resistive - offset * cot, -offset),
    ];
    let extent = corners.iter().map(|c| c.norm()).fold(0.0, f64::max);
    if !(half_width.is_normal() && extent.is_finite()) {
        // The sides are too flat to give a width or corners in double
        // precision.
        problems.invalid(DistanceField::MtaDeg, InvalidReason::NotRepresentable);
        return None;
    }
    Some((
        Shape::Quadrilateral {
            reach,
            offset,
            sides: Strip::inclined(mta_deg, half_width),
            corners,
            cot,
        },
        extent,
    ))
}

/// `polygon` (architecture 12.1; rule between fields of architecture 19.3).
fn polygon(entered: &[ImpedancePoint], problems: &mut Problems) -> Option<BuiltShape> {
    if entered.is_empty() {
        problems.missing.push(DistanceField::Polygon);
        return None;
    }
    let mut pts: Vec<Point> = Vec::with_capacity(entered.len());
    for (index, p) in entered.iter().enumerate() {
        let field = |coordinate| DistanceField::PolygonPoint { index, coordinate };
        let r = problems.length(Some(p.r), field(Coordinate::R), ANY);
        let x = problems.length(Some(p.x), field(Coordinate::X), ANY);
        if let (Some(r), Some(x)) = (r, x) {
            pts.push(Point::new(r, x));
        }
    }
    if pts.len() < entered.len() {
        return None;
    }
    // A point entered again right after itself, the first point entered
    // again at the end included, adds no edge. Each corner keeps the index
    // under which it was entered, for the error.
    let mut ring: Vec<(usize, Point)> = Vec::with_capacity(pts.len());
    for (index, p) in pts.iter().copied().enumerate() {
        if ring.last().is_none_or(|last| last.1 != p) {
            ring.push((index, p));
        }
    }
    if ring.len() > 1 && ring.first().map(|c| c.1) == ring.last().map(|c| c.1) {
        ring.pop();
    }
    let corners: Vec<Point> = ring.iter().map(|corner| corner.1).collect();
    let entered_index = |pair: (usize, usize)| (ring[pair.0].0, ring[pair.1].0);
    let reason = if pts.len() < 3 {
        Some(InvalidReason::PolygonTooFewPoints { entered: pts.len() })
    } else if let Some(pair) = edges_that(&corners, Meeting::Cross) {
        let (first_edge, second_edge) = entered_index(pair);
        Some(InvalidReason::PolygonEdgesCross {
            first_edge,
            second_edge,
        })
    } else if corners.len() < 3 || encloses_no_area(&corners) {
        Some(InvalidReason::PolygonHasNoArea)
    } else if let Some(pair) = edges_that(&corners, Meeting::Touch) {
        let (first_edge, second_edge) = entered_index(pair);
        Some(InvalidReason::PolygonEdgesTouch {
            first_edge,
            second_edge,
        })
    } else {
        None
    };
    if let Some(reason) = reason {
        problems.invalid(DistanceField::Polygon, reason);
        return None;
    }
    // Greater than zero, because the corners enclose an area.
    let extent = corners.iter().map(|p| p.norm()).fold(0.0, f64::max);
    Some((Shape::Polygon(corners), extent))
}

/// Whether the area the corners enclose cannot be told from zero.
///
/// The corners are entered as decimal numbers, and a double holds each of
/// them only to half a unit in its last place: the points (0.1, 0.3),
/// (0.2, 0.6) and (0.3, 0.9) lie on one line as entered and do not as
/// doubles, where they enclose 7e-18 square ohms. The area is therefore
/// compared with the bound on its own rounding error and not with zero.
/// With `n` corners and `S` the sum of the magnitudes of the `2n` products
/// the area is summed from, the entered numbers, one conversion to other
/// ohms, the products and the sum leave an error of at most `(n + 5)` half
/// units in the last place of `S`; `(n + 1)` whole units are not less for
/// any polygon. This is the error bound of one sum and no tolerance on a
/// result: some `1e-15` of the square of the size of the polygon.
fn encloses_no_area(corners: &[Point]) -> bool {
    let products: f64 = edges(corners)
        .map(|(a, b)| (a.r * b.x).abs() + (a.x * b.r).abs())
        .sum();
    let rounding = (corners.len() + 1) as f64 * f64::EPSILON * products;
    twice_area(corners).abs() <= rounding
}

/// How two edges of a polygon meet.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Meeting {
    /// Not at all, or two neighbouring edges in their common corner only.
    Apart,
    /// In a point or along a piece, without crossing.
    Touch,
    /// Each has its two ends strictly on either side of the line of the
    /// other.
    Cross,
}

/// The first pair of edges that meet in the way `wanted`, each edge by the
/// position of the corner it starts at. No edge has the length zero.
fn edges_that(corners: &[Point], wanted: Meeting) -> Option<(usize, usize)> {
    let all: Vec<(Point, Point)> = edges(corners).collect();
    for (i, first) in all.iter().copied().enumerate() {
        for (j, second) in all.iter().copied().enumerate().skip(i + 1) {
            let meeting = if j == i + 1 {
                neighbours(first, second)
            } else if i == 0 && j + 1 == all.len() {
                neighbours(second, first)
            } else {
                apart_edges(first, second)
            };
            if meeting == wanted {
                return Some((i, j));
            }
        }
    }
    None
}

/// Two edges of which the second starts where the first ends. They touch
/// beyond that corner only when the second runs back along the first.
fn neighbours(first: (Point, Point), second: (Point, Point)) -> Meeting {
    let along = first.1.minus(first.0);
    let next = second.1.minus(second.0);
    if along.cross(next) == 0.0 && along.dot(next) < 0.0 {
        Meeting::Touch
    } else {
        Meeting::Apart
    }
}

/// Two edges that are not neighbours.
fn apart_edges((a, b): (Point, Point), (c, d): (Point, Point)) -> Meeting {
    let ab = b.minus(a);
    let cd = d.minus(c);
    // Sides of the ends of each edge from the line of the other.
    let (sc, sd) = (ab.cross(c.minus(a)), ab.cross(d.minus(a)));
    let (sa, sb) = (cd.cross(a.minus(c)), cd.cross(b.minus(c)));
    let either_side = |s: f64, t: f64| (s > 0.0 && t < 0.0) || (s < 0.0 && t > 0.0);
    let same_side = |s: f64, t: f64| (s > 0.0 && t > 0.0) || (s < 0.0 && t < 0.0);
    if either_side(sc, sd) && either_side(sa, sb) {
        Meeting::Cross
    } else if [sc, sd, sa, sb] == [0.0; 4] {
        // On one line: they touch when their parts of the line overlap.
        let (tc, td) = (ab.dot(c.minus(a)), ab.dot(d.minus(a)));
        if tc.max(td) >= 0.0 && tc.min(td) <= ab.dot(ab) {
            Meeting::Touch
        } else {
            Meeting::Apart
        }
    } else if same_side(sc, sd) || same_side(sa, sb) {
        Meeting::Apart
    } else {
        Meeting::Touch
    }
}

/// Blinders (architecture 12.1 step 1). Outer `None`: a problem was
/// recorded; inner `None`: the element has no blinders.
fn blinders(settings: &DistanceSettings, problems: &mut Problems) -> Option<Option<Strip>> {
    let Some(b) = &settings.blinders else {
        return Some(None);
    };
    let reach = problems.length(
        b.resistive_reach,
        DistanceField::BlindersResistiveReach,
        ABOVE_ZERO,
    );
    let angle = problems.angle(b.angle_deg, DistanceField::BlindersAngleDeg, ANGLE_TO_90);
    let (reach, angle_deg) = (reach?, angle?);
    // A line that crosses the R axis at r lies at the distance
    // r sin(angle) from the origin. With r = resistiveReach / sin(angle)
    // (perpendicular) that distance is resistiveReach itself.
    let distance = match b.measure {
        BlinderMeasure::RAxisIntercept => reach * sin_cos_deg(angle_deg).0,
        BlinderMeasure::Perpendicular => reach,
    };
    if !distance.is_normal() {
        // The blinders are too flat to stand apart in double precision.
        problems.invalid(
            DistanceField::BlindersAngleDeg,
            InvalidReason::NotRepresentable,
        );
        return None;
    }
    Some(Some(Strip::inclined(angle_deg, distance)))
}

/// Load encroachment (architecture 12.1 step 2). Outer `None`: a problem
/// was recorded; inner `None`: the element has no load encroachment.
fn load_region(settings: &DistanceSettings, problems: &mut Problems) -> Option<Option<LoadRegion>> {
    match &settings.load_encroachment {
        None => Some(None),
        Some(LoadEncroachment::ImpedanceArc {
            reach,
            positive_angle_deg,
            negative_angle_deg,
        }) => {
            let reach = problems.length(*reach, DistanceField::LoadEncroachmentReach, ABOVE_ZERO);
            let positive = problems.angle(
                *positive_angle_deg,
                DistanceField::LoadEncroachmentPositiveAngleDeg,
                ANGLE_BELOW_90,
            );
            let negative = problems.angle(
                *negative_angle_deg,
                DistanceField::LoadEncroachmentNegativeAngleDeg,
                NOT_POSITIVE,
            );
            Some(Some(LoadRegion::new(
                Front::Arc(reach?),
                positive?,
                negative?,
            )))
        }
        Some(LoadEncroachment::ResistiveReach {
            resistive_reach,
            angle_deg,
        }) => {
            let reach = problems.length(
                *resistive_reach,
                DistanceField::LoadEncroachmentResistiveReach,
                ABOVE_ZERO,
            );
            let angle = problems.angle(
                *angle_deg,
                DistanceField::LoadEncroachmentAngleDeg,
                ANGLE_BELOW_90,
            );
            let (reach, angle) = (reach?, angle?);
            Some(Some(LoadRegion::new(Front::Line(reach), angle, -angle)))
        }
    }
}

/// A copy of `settings` with every length multiplied by `factor`: `reach`,
/// `offset`, `resistive_reach`, the coordinates of `polygon`, the reach of
/// the blinders and the reach of the load region. Angles and choices are
/// copied unchanged, and so is the `unit` field, which the kernel never
/// reads.
///
/// This is the arithmetic of architecture 11.2 for a distance element once
/// the caller has determined the factor from the unit of the setting and
/// the ratios (for example `CTR_p / VTR_p` for `primaryOhms`); the kernel
/// does not know units. Lengths that are not entered stay not entered, and
/// a length that is not a finite number stays as it is, for
/// [`characteristic`] to report at its field.
///
/// Errors: [`DistanceError::Argument`] with [`Argument::Factor`] when
/// `factor` is not finite or not greater than zero, and with
/// [`ArgumentProblem::NotRepresentable`] when the factor takes a length
/// out of what the kernel works with: a length would become infinite, a
/// length other than zero would become zero, or a length that
/// [`characteristic`] accepts would leave `1e-150` to `1e150` ohms. The
/// factor is named then, and not the setting, which was entered in its
/// range. A length that [`characteristic`] refuses as entered is not held
/// against the factor.
pub fn scaled_settings(
    settings: &DistanceSettings,
    factor: f64,
) -> Result<DistanceSettings, DistanceError> {
    let refused = |problem| DistanceError::Argument {
        argument: Argument::Factor,
        problem,
    };
    if !factor.is_finite() {
        return Err(refused(ArgumentProblem::NotFinite));
    }
    if factor <= 0.0 {
        return Err(refused(ArgumentProblem::NotPositive));
    }
    let mut lost = false;
    let mut scale = |v: f64| {
        let scaled = v * factor;
        lost |= v.is_finite()
            && (!scaled.is_finite()
                || (scaled == 0.0 && v != 0.0)
                || (representable(v) && !representable(scaled)));
        scaled
    };
    let mut out = settings.clone();
    out.reach = settings.reach.map(&mut scale);
    out.offset = settings.offset.map(&mut scale);
    out.resistive_reach = settings.resistive_reach.map(&mut scale);
    for p in &mut out.polygon {
        p.r = scale(p.r);
        p.x = scale(p.x);
    }
    if let Some(b) = &mut out.blinders {
        b.resistive_reach = b.resistive_reach.map(&mut scale);
    }
    match &mut out.load_encroachment {
        Some(LoadEncroachment::ImpedanceArc { reach, .. }) => *reach = reach.map(&mut scale),
        Some(LoadEncroachment::ResistiveReach {
            resistive_reach, ..
        }) => *resistive_reach = resistive_reach.map(&mut scale),
        None => {}
    }
    if lost {
        return Err(refused(ArgumentProblem::NotRepresentable));
    }
    Ok(out)
}
