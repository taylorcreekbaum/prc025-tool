//! Building the operating region from the settings (architecture 12.1) and
//! checking every setting on the way (architecture 10.1, 19.3).

use super::geom::{edges, twice_area, unit, Axis, Disc, Ray, Strip};
use super::ray::checked_magnitude;
use super::trig::sin_cos_deg;
use super::{
    Argument, Characteristic, Coordinate, DistanceError, DistanceField, InvalidReason,
    InvalidSetting, Point, SettingsProblems,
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

/// The near boundary of the load region.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Front {
    /// `impedanceArc`: `|Z| > reach`.
    Arc(f64),
    /// `resistiveReach`: `R > resistiveReach`.
    Line(f64),
}

/// The load region of architecture 12.1: beyond the front and between the
/// two angle limits. No point of its boundary belongs to it: the element
/// operates on the near boundary and on both angle limits.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct LoadRegion {
    pub front: Front,
    /// Upper angle limit, degrees: above 0, at most 90.
    pub positive_deg: f64,
    /// Lower angle limit, degrees: from -90 to 0.
    pub negative_deg: f64,
    /// Unit vector at the upper limit.
    pub up: Point,
    /// Unit vector at the lower limit.
    pub down: Point,
}

impl LoadRegion {
    fn new(front: Front, positive_deg: f64, negative_deg: f64) -> Self {
        Self {
            front,
            positive_deg,
            negative_deg,
            up: unit(positive_deg),
            down: unit(negative_deg),
        }
    }

    /// `negativeAngleDeg < arg(Z) < positiveAngleDeg` for a point other
    /// than the origin, decided by the side of the two limits on which the
    /// point lies. The two limits are at most 180 degrees apart (the
    /// ranges of architecture 19.3), so the points between them are those
    /// counter-clockwise of the lower limit and clockwise of the upper
    /// one. A point on a limit is not between them.
    pub(super) fn between_limits(&self, p: Point) -> bool {
        self.down.cross(p) > 0.0 && p.cross(self.up) > 0.0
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
    /// not in the load region, and a ray at the angle of a limit is not in
    /// it anywhere (architecture 12.1: a boundary counts as operating).
    pub(super) fn blocks_from(&self, ray: &Ray) -> Option<f64> {
        let between = match ray.angle {
            Some(angle) => angle.strictly_between(self.negative_deg, self.positive_deg),
            None => self.between_limits(ray.u),
        };
        if !between {
            return None;
        }
        Some(match self.front {
            Front::Arc(reach) => reach,
            // R > resistiveReach along the ray: rho cos(theta) >
            // resistiveReach. cos(theta) > 0 because the ray lies strictly
            // between limits that are at most 90 degrees from the +R axis.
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

// The hard ranges of architecture 19.3, item 10, as the catalogue has them
// (the test `hard_ranges_agree_with_the_catalogue` holds the two together).
// The lengths are in the unit in which the setting is entered.

/// Smallest and largest reach of architecture 19.3.
pub(super) const REACH_RANGE: (f64, f64) = (1.0e-6, 1.0e6);
/// Every reach: `reach`, `resistiveReach`, the reach of the blinders and
/// the two reaches of the load region.
const REACH: Range = Range::new(Some(REACH_RANGE.0), true, Some(REACH_RANGE.1), true);
/// `offset` in the form `diameterAndOffset`, and the coordinates of a
/// polygon point: either sign.
const SIGNED_LENGTH: Range = Range::new(Some(-1.0e6), true, Some(1.0e6), true);
/// `offset` where it is a reach behind the origin: the same range without
/// its negative part (rule between fields, architecture 19.3, item 4).
const REVERSE_REACH: Range = Range::new(Some(0.0), true, Some(1.0e6), true);
/// `mtaDeg`, `blinders.angleDeg`: from 1 to 90.
const LINE_ANGLE: Range = Range::new(Some(1.0), true, Some(90.0), true);
/// `comparatorAngleDeg`: from 1 to 179.
const COMPARATOR_ANGLE: Range = Range::new(Some(1.0), true, Some(179.0), true);
/// `loadEncroachment.positiveAngleDeg`, `loadEncroachment.angleDeg`:
/// greater than 0, at most 90.
const POSITIVE_LOAD_ANGLE: Range = Range::new(Some(0.0), false, Some(90.0), true);
/// `loadEncroachment.negativeAngleDeg`: from -90 to 0.
const NEGATIVE_LOAD_ANGLE: Range = Range::new(Some(-90.0), true, Some(0.0), true);

/// The problems found while the settings are read, and the factor by which
/// every length is multiplied once it has passed its range.
struct Problems {
    factor: f64,
    missing: Vec<DistanceField>,
    invalid: Vec<InvalidSetting>,
}

impl Problems {
    fn invalid(&mut self, field: DistanceField, reason: InvalidReason) {
        self.invalid.push(InvalidSetting { field, reason });
    }

    /// The value when it is entered and usable; otherwise the problem is
    /// recorded and `None` returned. The value is held against its range
    /// as it is entered.
    fn value(&mut self, value: Option<f64>, field: DistanceField, range: Range) -> Option<f64> {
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
        } else {
            return Some(v);
        };
        self.invalid(field, reason);
        None
    }

    /// A length: checked as entered, then converted to the ohms of the
    /// test.
    fn length(&mut self, value: Option<f64>, field: DistanceField, range: Range) -> Option<f64> {
        self.value(value, field, range).map(|v| v * self.factor)
    }

    fn angle(&mut self, value: Option<f64>, field: DistanceField, range: Range) -> Option<f64> {
        self.value(value, field, range)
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

/// Builds the operating region of a distance element (architecture 12.1)
/// in the ohms in which the test is made.
///
/// - `settings`: the element as entered, every length in the unit of its
///   settings. The `unit` field is not read: the caller gives its meaning
///   as `factor`. Angles are in degrees from the +R axis. The region is
///   built in the element's own forward direction.
/// - `factor`: what a length in the unit of the settings is multiplied by
///   to give the ohms of the test: primary ohms through the conversion of
///   architecture 11.2 (architecture 12.2). Every length is multiplied by
///   it once, before anything is formed from it.
///
/// What is read, by shape, with the hard ranges of architecture 19.3,
/// item 10, and the rules between fields of its item 4. Every value is
/// held against its range as it is entered:
///
/// | Shape | Required | Range |
/// | --- | --- | --- |
/// | `mho` | `reach`, `offset`, `mtaDeg` | `reach` from 0.000001 to 1000000; `offset` from 0 to 1000000 in the form `forwardReachAndReverseOffset`, from -1000000 to 1000000 in the form `diameterAndOffset`; `mtaDeg` from 1 to 90 |
/// | `lens` | the same and `comparatorAngleDeg` | `comparatorAngleDeg` from 1 to 179 |
/// | `quadrilateral` | `reach`, `offset`, `resistiveReach`, `mtaDeg` | `offset` from 0 to 1000000; `resistiveReach` as `reach` |
/// | `polygon` | `polygon` | each coordinate from -1000000 to 1000000; the rule between fields below |
/// | blinders, when present | `resistiveReach`, `angleDeg` | `resistiveReach` as `reach`; `angleDeg` from 1 to 90 |
/// | `impedanceArc`, when present | `reach`, `positiveAngleDeg`, `negativeAngleDeg` | `reach` as above; `positiveAngleDeg` above 0, at most 90; `negativeAngleDeg` from -90 to 0 |
/// | `resistiveReach`, when present | `resistiveReach`, `angleDeg` | `resistiveReach` as `reach`; `angleDeg` above 0, at most 90 |
///
/// An `offset` that is not entered is a missing input and is never read as
/// 0 (architecture 12.1). An empty `polygon` is a missing input. Settings
/// the shape does not use are not read and not checked.
///
/// Every value in these ranges is evaluated: with them and with a factor
/// the kernel accepts, every centre, radius, width and corner is a finite
/// number, every reach with all its digits, and the kernel holds no path
/// of its own for a setting that is in its range and cannot be
/// represented. An offset or a polygon coordinate nearer to 0 than some
/// `1e-250` can lose digits toward 0 in the multiplication by the factor;
/// no point moves by an amount that any comparison can see, and a polygon
/// whose points fall together there is refused.
///
/// Polygon (rule between fields of architecture 19.3, item 4). The rule is
/// decided on the points as they are entered, before the factor is
/// applied, so that the same polygon is accepted or refused whatever the
/// ratios of the plant are. A point entered again right after itself, the
/// first point entered again at the end included, is read once. A polygon
/// is refused when it has fewer than three points, when two of its edges
/// cross (each has its ends strictly on either side of the other), when
/// its points enclose no area ([`InvalidReason::PolygonHasNoArea`]) and
/// when two of its edges touch or lie on each other without crossing
/// ([`InvalidReason::PolygonEdgesTouch`]): what is inside such a polygon
/// depends on a convention the rules do not give (a loop entered twice is
/// empty by one and full by the other). Neighbouring edges meet in their
/// corner. The area counts as none when double precision cannot tell it
/// from zero (architecture 12.2), so that points entered on one line with
/// decimal numbers are refused whether or not they are on one line as
/// doubles. Which side of an edge a corner lies on is decided in the same
/// way: a corner whose triangle with the edge encloses no area by that
/// bound lies on the line of the edge, so that a corner entered on another
/// edge touches it whether or not it does as a double.
///
/// Errors: [`Argument::Factor`] when `factor` is not finite, not greater
/// than zero or outside `1e-50` to `1e50`;
/// [`DistanceError::Settings`] with every setting that is not entered and
/// every setting that cannot be used.
pub fn characteristic(
    settings: &DistanceSettings,
    factor: f64,
) -> Result<Characteristic, DistanceError> {
    let mut problems = Problems {
        factor: checked_magnitude(factor, Argument::Factor)?,
        missing: Vec::new(),
        invalid: Vec::new(),
    };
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
    let reach = problems.value(settings.reach, DistanceField::Reach, REACH);
    let offset_range = match settings.offset_form {
        OffsetForm::ForwardReachAndReverseOffset => REVERSE_REACH,
        OffsetForm::DiameterAndOffset => SIGNED_LENGTH,
    };
    let offset = problems.value(settings.offset, DistanceField::Offset, offset_range);
    let mta = problems.angle(settings.mta_deg, DistanceField::MtaDeg, LINE_ANGLE);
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
    // of the diameter between them, each formed from the values as entered
    // and converted to the ohms of the test once (architecture 12.1). The
    // length is taken without a detour through a difference, so that it is
    // exact when the diameter itself is entered.
    //
    // In the form `diameterAndOffset` Z_F is the sum of the two entered
    // numbers. It is added before the conversion: where the offset nearly
    // cancels the diameter, Z_F lies next to the origin, the sum of the two
    // doubles is exact, and Z_F keeps all its digits. Added after the
    // conversion it would carry the rounding of the two products, a unit in
    // the last place of the diameter, which is any multiple of a Z_F that
    // small; the crossing of a ray that meets the circle next to the origin
    // moves with the square root of that error (architecture 12.2).
    let factor = problems.factor;
    let (zr, zf, chord) = match settings.offset_form {
        OffsetForm::ForwardReachAndReverseOffset => {
            let (reach, offset) = (reach * factor, offset * factor);
            (-offset, reach, reach + offset)
        }
        OffsetForm::DiameterAndOffset => {
            (offset * factor, (offset + reach) * factor, reach * factor)
        }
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
    //
    // With the ranges of architecture 19.3 the chord is greater than zero,
    // sin(alpha) is at least sin(1 degree), and every coefficient, centre
    // and radius below is a finite number.
    let (sin_a, cos_a) = sin_cos_deg(comparator_deg);
    let (along, across, c) = (-sum * sin_a, cos_a * chord, sin_a * zf * zr);
    let disc = |sign: f64| Disc::new(sin_a, along, sign * across, c, chord, axis.e);
    let discs = if cos_a == 0.0 {
        vec![disc(1.0)]
    } else {
        vec![disc(1.0), disc(-1.0)]
    };
    let kind = if !lens {
        Round::Mho
    } else if comparator_deg <= 90.0 {
        Round::Lens
    } else {
        Round::Tomato
    };
    // The circle on the diameter reaches max(|zf|, |zr|) from the origin and
    // contains the lens; the two circles of a tomato reach farther. Not
    // zero: `Z_F` and `Z_R` are a chord apart.
    let extent = match kind {
        Round::Tomato => discs
            .iter()
            .map(|d| d.center().norm() + d.radius())
            .fold(0.0, f64::max),
        Round::Mho | Round::Lens => zf.abs().max(zr.abs()),
    };
    Some((
        Shape::Round {
            kind,
            discs,
            axis,
            zf,
            zr,
        },
        extent,
    ))
}

/// `quadrilateral` (architecture 12.1).
fn quadrilateral(settings: &DistanceSettings, problems: &mut Problems) -> Option<BuiltShape> {
    let reach = problems.length(settings.reach, DistanceField::Reach, REACH);
    let offset = problems.length(settings.offset, DistanceField::Offset, REVERSE_REACH);
    let resistive = problems.length(
        settings.resistive_reach,
        DistanceField::ResistiveReach,
        REACH,
    );
    let mta = problems.angle(settings.mta_deg, DistanceField::MtaDeg, LINE_ANGLE);
    let (reach, offset, resistive, mta_deg) = (reach?, offset?, resistive?, mta?);
    // A line inclined at MTA through (r, 0) lies at the distance
    // r sin(MTA) from the origin; at the height X it is at
    // R = r + X cot(MTA). MTA is at least 1 degree (architecture 19.3), so
    // the sine is at least 0.017 and the cotangent at most 58.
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
    // The points as entered, each coordinate held against its range.
    let mut pts: Vec<Point> = Vec::with_capacity(entered.len());
    for (index, p) in entered.iter().enumerate() {
        let field = |coordinate| DistanceField::PolygonPoint { index, coordinate };
        let r = problems.value(Some(p.r), field(Coordinate::R), SIGNED_LENGTH);
        let x = problems.value(Some(p.x), field(Coordinate::X), SIGNED_LENGTH);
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
    // The rule between fields is decided on the points as entered: the
    // factor, which the ratios of the plant give, has no part in it.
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
    // The corners in the ohms of the test. Coordinates next to the smallest
    // double can fall together in the multiplication; what is left must
    // still be a polygon.
    let mut converted: Vec<Point> = Vec::with_capacity(corners.len());
    for p in corners.iter().map(|p| p.scaled(problems.factor)) {
        if converted.last().is_none_or(|last| *last != p) {
            converted.push(p);
        }
    }
    if converted.len() > 1 && converted.first() == converted.last() {
        converted.pop();
    }
    if converted.len() < 3 || twice_area(&converted) == 0.0 {
        problems.invalid(DistanceField::Polygon, InvalidReason::PolygonHasNoArea);
        return None;
    }
    // Greater than zero, because the corners enclose an area.
    let extent = converted.iter().map(|p| p.norm()).fold(0.0, f64::max);
    Some((Shape::Polygon(converted), extent))
}

/// Whether the area the corners enclose cannot be told from zero.
///
/// The corners are entered as decimal numbers, and a double holds each of
/// them only to half a unit in its last place: the points (0.1, 0.3),
/// (0.2, 0.6) and (0.3, 0.9) lie on one line as entered and do not as
/// doubles, where they enclose 7e-18 square ohms. The area is therefore
/// compared with the bound on its own rounding error and not with zero.
/// With `n` corners and `S` the sum of the magnitudes of the `2n` products
/// the area is summed from, the entered numbers, the products and the sum
/// leave an error of at most `(n + 3)` half units in the last place of
/// `S`; `(n + 1)` whole units are not less for any polygon. This is the
/// error bound of one sum and no tolerance on a result: some `1e-15` of
/// the square of the size of the polygon.
fn encloses_no_area(corners: &[Point]) -> bool {
    let products: f64 = edges(corners)
        .map(|(a, b)| (a.r * b.x).abs() + (a.x * b.r).abs())
        .sum();
    let rounding = (corners.len() + 1) as f64 * f64::EPSILON * products;
    twice_area(corners).abs() <= rounding
}

/// The side of the line from `a` to `b` on which `c` lies: 1 on the left,
/// -1 on the right, 0 when double precision cannot tell `c` from a point
/// of the line. That is decided like the area of a polygon (architecture
/// 12.2): the three points enclose no area by the bound of
/// [`encloses_no_area`]. A corner entered on another edge with decimal
/// numbers, (0.2, 0.6) on the edge from (0, 0) to (0.3, 0.9), is on its
/// line whether or not it is as a double.
fn side(a: Point, b: Point, c: Point) -> i8 {
    let triangle = [a, b, c];
    if encloses_no_area(&triangle) {
        0
    } else if twice_area(&triangle) > 0.0 {
        1
    } else {
        -1
    }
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
    if side(first.0, first.1, second.1) == 0 && along.dot(next) < 0.0 {
        Meeting::Touch
    } else {
        Meeting::Apart
    }
}

/// Two edges that are not neighbours.
fn apart_edges((a, b): (Point, Point), (c, d): (Point, Point)) -> Meeting {
    // Sides of the ends of each edge from the line of the other.
    let (sc, sd) = (side(a, b, c), side(a, b, d));
    let (sa, sb) = (side(c, d, a), side(c, d, b));
    if sc * sd < 0 && sa * sb < 0 {
        return Meeting::Cross;
    }
    // Without crossing, two edges meet only where an end of one lies on
    // the other: on its line and not beyond its ends.
    let on_edge = |(from, to): (Point, Point), on_line: i8, p: Point| {
        let along = to.minus(from);
        let at = along.dot(p.minus(from));
        on_line == 0 && at >= 0.0 && at <= along.dot(along)
    };
    if on_edge((a, b), sc, c)
        || on_edge((a, b), sd, d)
        || on_edge((c, d), sa, a)
        || on_edge((c, d), sb, b)
    {
        Meeting::Touch
    } else {
        Meeting::Apart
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
        REACH,
    );
    let angle = problems.angle(b.angle_deg, DistanceField::BlindersAngleDeg, LINE_ANGLE);
    let (reach, angle_deg) = (reach?, angle?);
    // A line that crosses the R axis at r lies at the distance
    // r sin(angle) from the origin. With r = resistiveReach / sin(angle)
    // (perpendicular) that distance is resistiveReach itself. The angle is
    // at least 1 degree (architecture 19.3): the distance is greater than
    // zero.
    let distance = match b.measure {
        BlinderMeasure::RAxisIntercept => reach * sin_cos_deg(angle_deg).0,
        BlinderMeasure::Perpendicular => reach,
    };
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
            let reach = problems.length(*reach, DistanceField::LoadEncroachmentReach, REACH);
            let positive = problems.angle(
                *positive_angle_deg,
                DistanceField::LoadEncroachmentPositiveAngleDeg,
                POSITIVE_LOAD_ANGLE,
            );
            let negative = problems.angle(
                *negative_angle_deg,
                DistanceField::LoadEncroachmentNegativeAngleDeg,
                NEGATIVE_LOAD_ANGLE,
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
                REACH,
            );
            let angle = problems.angle(
                *angle_deg,
                DistanceField::LoadEncroachmentAngleDeg,
                POSITIVE_LOAD_ANGLE,
            );
            let (reach, angle) = (reach?, angle?);
            Some(Some(LoadRegion::new(Front::Line(reach), angle, -angle)))
        }
    }
}
