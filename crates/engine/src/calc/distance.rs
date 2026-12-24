//! Distance characteristics and the test along the load-angle ray: section 12 of `docs/architecture.md`.
//!
//! # What the kernel does
//!
//! - [`characteristic`] builds the operating region of a phase distance
//!   element from [`DistanceSettings`](crate::model::DistanceSettings)
//!   (architecture 12.1): the shape, then the blinders, then load
//!   encroachment. A setting that is not entered and a setting that cannot
//!   be used come back as a [`DistanceError`] that names the field, never
//!   as a guess.
//! - [`Characteristic::ray_test`] gives the set of distances along a ray
//!   from the origin at which the element operates, from the crossings of
//!   the ray with every boundary (architecture 12.2, steps 1 and 2).
//! - [`Characteristic::compare_with_limit`] makes the comparison of
//!   architecture 12.2 step 3 by the rule of architecture 10.2.
//! - [`Characteristic::max_reach_at_mta`] is the formula at the end of
//!   architecture 12.2 and [`reach_bound`] the search of architecture 10.2
//!   for `Limit.inSettingUnit`.
//! - [`Characteristic::is_reshaped`] is the comparison of architecture 12.3.
//! - [`Characteristic::operates_for_export_when_reversed`] answers the
//!   question of architecture 12.1 for an element directional toward the
//!   generating units.
//! - [`Characteristic::plot`], [`limit_arc`], [`limit_point`] and
//!   [`load_ray`] give the geometry of the R-X plot (architecture 17.5).
//!
//! # Conventions
//!
//! - **Units.** The kernel has no unit of its own: every length of one call
//!   is in the same ohms, and so is every result. The caller converts the
//!   entered settings first (architecture 11.2); [`scaled_settings`]
//!   multiplies every length of a `DistanceSettings` by one factor for that
//!   purpose. The `unit` field of the settings is not read.
//! - **Plane.** `R` is the horizontal axis, `X` the vertical axis, angles
//!   are in degrees counter-clockwise from the +R axis. The characteristic
//!   is built in the element's own forward direction, as entered.
//! - **Orientation.** The kernel does not turn the characteristic. The test
//!   of the characteristic turned by an angle `a` (180 degrees for the
//!   *reversed* orientation of architecture 12.1) is the test of the
//!   characteristic as entered along the ray at `theta - a`. Plot geometry
//!   is turned with [`CharacteristicPlot::transformed`].
//! - **Boundaries.** Architecture 12.1 writes the shape and the blinders
//!   with "inside" and "between" and architecture 12.2 takes "the largest
//!   value" of the distances on the ray, which the open region does not
//!   have; the formula `reach x cos(MTA - theta)` of the same section is the
//!   distance of the boundary. The kernel reads it so: `rho_max` is the
//!   distance of the farthest boundary point, the intervals are given with
//!   their end points, and a ray that only touches the shape or the
//!   blinders (along an edge, through a corner, tangent to a circle) reaches
//!   the point of contact. Of the readings the rules allow this one gives
//!   the largest reach, so it cannot make a setting pass. The load region is
//!   removed as it is written: its angle limits belong to it, its near
//!   boundary (`|Z| = reach`, `R = resistiveReach`) does not.
//!   [`Characteristic::operates_for_export_when_reversed`] asks for a point
//!   of the region as it is written, so that an element whose
//!   characteristic only touches the tested quarter of the plane is not
//!   kept in the study by its boundary.
//! - **No tolerance.** The one rule about nearly equal numbers is that of
//!   architecture 10.2 (a margin smaller than `1e-10` % is 0 and the option
//!   is not met); it is applied in one function, which every comparison of
//!   the kernel calls. Every other decision is taken on the numbers as they
//!   are computed in double precision, with the three exceptions of the
//!   next point. The outline of a region that blinders or load encroachment
//!   cut is put together at a resolution of a billionth of the size of the
//!   shape ([`Characteristic::plot`]); no test reads an outline.
//! - **What double precision cannot tell.** Three questions are answered by
//!   the last binary place of a computed number, and one of the two answers
//!   lets an element pass: whether the points of a polygon enclose an area,
//!   whether a ray meets a corner of a polygon, and whether a ray touches a
//!   circle it does not start in. Each is answered with the bound on the
//!   rounding error of the number it reads, some `1e-15` of the size of
//!   that number. Within the bound the answer is the one that cannot make a
//!   setting pass: the polygon is refused
//!   ([`InvalidReason::PolygonHasNoArea`]), the ray meets the corner, the
//!   ray touches the circle. Beyond the bound a ray that passes a corner or
//!   a circle does not touch it. The two bounds on a ray only add points of
//!   contact; no distance that is found without them is moved, so the reach
//!   is never smaller with them than without. They are bounds on the
//!   arithmetic of the kernel and not tolerances on a result.
//! - **Same result on every platform.** Sines and cosines are those of
//!   `calc::math`, which the whole engine shares, taken at an angle that
//!   the module `trig` has reduced in degrees. No function of the
//!   platform's mathematical library is called; additions,
//!   multiplications, divisions and square roots are the same everywhere
//!   (architecture 2 and 9.4).
//! - **Accuracy.** A distance along the ray is right to a few units in the
//!   last place of double precision (a relative error of some `1e-15`),
//!   also for a lens or tomato whose comparator angle is next to 0 or 180
//!   degrees. Two cases are worse by their nature, because the crossing
//!   depends on the last place of the angle itself. A ray that is nearly
//!   tangent to a circle it does not start in: with the radius `r` and half
//!   the distance between the two crossings `h`, their error is at most
//!   `5e-16 r^2 / h`, and never more than `3e-8 r`. A ray that meets an
//!   edge of a polygon or a side of a quadrilateral at a small angle `phi`:
//!   the error of the crossing is some `1e-15 d / sin(phi)`, with `d` the
//!   distance of the edge from the origin. A ray from inside a circle, as
//!   for every mho that contains the origin, is in neither case.
//! - **Totality.** No function panics. An argument that cannot be used
//!   gives [`DistanceError::Argument`]; no result holds a NaN or an
//!   infinity. Nothing is rounded.

mod build;
mod geom;
mod outline;
mod ray;
mod trig;

#[cfg(test)]
mod tests;

pub use build::{characteristic, scaled_settings};
pub use outline::{limit_arc, limit_point, load_ray};
pub use ray::reach_bound;

// ---------------------------------------------------------------------------
// Points
// ---------------------------------------------------------------------------

/// A point of the R-X plane, in the ohms of the call (architecture 12.1).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Point {
    /// Resistance, ohms.
    pub r: f64,
    /// Reactance, ohms.
    pub x: f64,
}

// ---------------------------------------------------------------------------
// Errors
// ---------------------------------------------------------------------------

/// A setting of a distance element (architecture 19.3, `catalog().fields`
/// of kind `distance`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DistanceField {
    /// `function.reach`
    Reach,
    /// `function.offset`
    Offset,
    /// `function.resistiveReach`
    ResistiveReach,
    /// `function.mtaDeg`
    MtaDeg,
    /// `function.comparatorAngleDeg`
    ComparatorAngleDeg,
    /// `function.polygon`
    Polygon,
    /// `function.polygon[index].r` or `function.polygon[index].x`, `index`
    /// counted from 0
    PolygonPoint {
        index: usize,
        coordinate: Coordinate,
    },
    /// `function.blinders.resistiveReach`
    BlindersResistiveReach,
    /// `function.blinders.angleDeg`
    BlindersAngleDeg,
    /// `function.loadEncroachment.reach`
    LoadEncroachmentReach,
    /// `function.loadEncroachment.positiveAngleDeg`
    LoadEncroachmentPositiveAngleDeg,
    /// `function.loadEncroachment.negativeAngleDeg`
    LoadEncroachmentNegativeAngleDeg,
    /// `function.loadEncroachment.resistiveReach`
    LoadEncroachmentResistiveReach,
    /// `function.loadEncroachment.angleDeg`
    LoadEncroachmentAngleDeg,
}

/// A coordinate of a polygon point.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Coordinate {
    /// Resistance, `r`.
    R,
    /// Reactance, `x`.
    X,
}

impl DistanceField {
    /// Field path of architecture 19.1, relative to the protective element
    /// (target `element`), for `MissingInput.at` and `Diagnostic.at`.
    pub fn path(self) -> String {
        let fixed = match self {
            Self::Reach => "function.reach",
            Self::Offset => "function.offset",
            Self::ResistiveReach => "function.resistiveReach",
            Self::MtaDeg => "function.mtaDeg",
            Self::ComparatorAngleDeg => "function.comparatorAngleDeg",
            Self::Polygon => "function.polygon",
            Self::PolygonPoint {
                index,
                coordinate: Coordinate::R,
            } => return format!("function.polygon[{index}].r"),
            Self::PolygonPoint {
                index,
                coordinate: Coordinate::X,
            } => return format!("function.polygon[{index}].x"),
            Self::BlindersResistiveReach => "function.blinders.resistiveReach",
            Self::BlindersAngleDeg => "function.blinders.angleDeg",
            Self::LoadEncroachmentReach => "function.loadEncroachment.reach",
            Self::LoadEncroachmentPositiveAngleDeg => "function.loadEncroachment.positiveAngleDeg",
            Self::LoadEncroachmentNegativeAngleDeg => "function.loadEncroachment.negativeAngleDeg",
            Self::LoadEncroachmentResistiveReach => "function.loadEncroachment.resistiveReach",
            Self::LoadEncroachmentAngleDeg => "function.loadEncroachment.angleDeg",
        };
        fixed.to_owned()
    }
}

/// Why an entered setting cannot be used (architecture 10.1,
/// `invalidInputs`; architecture 19.3).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum InvalidReason {
    /// The value is NaN or infinite.
    NotFinite,
    /// The value is outside the hard range of its field or breaks the rule
    /// between fields on the sign of `offset` (architecture 19.3). Bounds in
    /// the unit of the field; `None` is no bound on that side.
    OutOfRange {
        min: Option<f64>,
        min_inclusive: bool,
        max: Option<f64>,
        max_inclusive: bool,
    },
    /// The rules allow the value, but the characteristic cannot be formed
    /// with it in double precision: a length other than zero whose
    /// magnitude is outside `1e-150` to `1e150` ohms (the product of two
    /// such lengths leaves the range of double precision), or a value
    /// derived from the field (a centre, a radius, a width, a corner) that
    /// is not finite or has no size.
    NotRepresentable,
    /// Polygon: fewer than three points are entered (architecture 19.3).
    PolygonTooFewPoints { entered: usize },
    /// Polygon: the edges that start at the points `first_edge` and
    /// `second_edge` (counted from 0, the last edge closes the polygon)
    /// cross each other (architecture 19.3).
    PolygonEdgesCross {
        first_edge: usize,
        second_edge: usize,
    },
    /// Polygon: the points enclose no area, so that no point of the plane
    /// lies inside. An area that double precision cannot tell from zero is
    /// none: points entered on one line with decimal numbers.
    PolygonHasNoArea,
    /// Polygon: the edges that start at the points `first_edge` and
    /// `second_edge` touch or lie on each other without crossing (a corner
    /// on another edge, an edge that runs back along the one before it, a
    /// loop entered twice). Architecture 12.1 does not say what is inside
    /// such a polygon.
    PolygonEdgesTouch {
        first_edge: usize,
        second_edge: usize,
    },
}

/// An entered setting that cannot be used.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct InvalidSetting {
    pub field: DistanceField,
    pub reason: InvalidReason,
}

/// The settings from which a characteristic could not be built: those not
/// entered (`missing`, architecture 10.1 `missingInputs`) and those entered
/// but unusable (`invalid`, architecture 10.1 `invalidInputs`). At least
/// one list is not empty. Both lists are in the order of the fields of
/// [`DistanceField`].
#[derive(Debug, Clone, PartialEq)]
pub struct SettingsProblems {
    pub missing: Vec<DistanceField>,
    pub invalid: Vec<InvalidSetting>,
}

/// An argument of a kernel function.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Argument {
    /// Angle of the ray, degrees.
    ThetaDeg,
    /// Limit magnitude, ohms.
    Limit,
    /// Radius at which lines without an end are clipped, ohms.
    ClipRadius,
    /// Factor of a conversion.
    Factor,
    /// Rotation angle, degrees.
    RotationDeg,
    /// Number of decimals of a bound.
    Decimals,
}

/// Why an argument cannot be used.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArgumentProblem {
    /// NaN or infinite.
    NotFinite,
    /// Must be greater than zero.
    NotPositive,
    /// The result for this argument is not a finite number in double
    /// precision, a magnitude is outside `1e-150` to `1e150` ohms, or a
    /// factor would make a length zero or take it out of that range.
    NotRepresentable,
    /// Clip radius of a load ray: not greater than the limit at which the
    /// ray starts.
    NotBeyondLimit,
}

/// Error of the distance kernel.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum DistanceError {
    /// The characteristic cannot be built from the settings.
    #[error("the distance characteristic cannot be built: {} setting(s) not entered, {} setting(s) not usable", .0.missing.len(), .0.invalid.len())]
    Settings(SettingsProblems),
    /// An argument of a function cannot be used.
    #[error("argument {argument:?} cannot be used: {problem:?}")]
    Argument {
        argument: Argument,
        problem: ArgumentProblem,
    },
}

// ---------------------------------------------------------------------------
// The characteristic
// ---------------------------------------------------------------------------

/// The operating region of a distance element, in the element's own forward
/// direction (architecture 12.1): the shape as set, reduced to the part
/// between the blinders, with the load region removed.
///
/// Built by [`characteristic`]; every value in it has been checked.
#[derive(Debug, Clone, PartialEq)]
pub struct Characteristic {
    shape: build::Shape,
    blinders: Option<geom::Strip>,
    load: Option<build::LoadRegion>,
    /// Largest distance of a point of the shape as set from the origin. No
    /// operating point lies farther out.
    extent: f64,
}

// ---------------------------------------------------------------------------
// Results of the test
// ---------------------------------------------------------------------------

/// The test along one ray (architecture 12.2, steps 1 and 2). Distances
/// from the origin, in the ohms of the characteristic.
#[derive(Debug, Clone, PartialEq)]
pub struct RayTest {
    /// `O` of architecture 12.2 (`operatingIntervals`): the intervals
    /// `[from, to]` of the ray on which the element operates, sorted and
    /// apart from each other. An interval with `from == to` is a point at
    /// which the ray touches the region.
    pub intervals: Vec<[f64; 2]>,
    /// `rho_max` of architecture 12.2 (`reachAtLoadAngle`): the end of the
    /// last interval, 0 when there is none.
    pub reach: f64,
}

/// The comparison of architecture 12.2 step 3 by the rule of architecture
/// 10.2.
#[derive(Debug, Clone, PartialEq)]
pub struct LimitComparison {
    /// The test along the ray at the angle of the limit.
    pub ray: RayTest,
    /// `100 x (|Z_lim| - rho_max) / |Z_lim|`, percent; exactly 0 when its
    /// magnitude is smaller than `1e-10` (the reach equals the limit).
    pub margin_percent: f64,
    /// True when the margin is greater than 0: `rho_max < |Z_lim|`, and not
    /// equal to it.
    pub met: bool,
    /// Whether the element operates at the limit point itself
    /// (`RxLoadPoint.operates`, architecture 17.5): the limit lies in an
    /// interval of `ray`, an end that equals the limit by the rule of
    /// architecture 10.2 included. Never true when `met`.
    pub operates_at_limit: bool,
}

/// A limit of an option for [`reach_bound`]: its magnitude and the angle of
/// its ray in the plane of the characteristic as entered.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LimitOnRay {
    /// Angle of the ray, degrees: `theta` for the orientation *as entered*,
    /// `theta - 180` for *reversed* (architecture 12.1).
    pub theta_deg: f64,
    /// `|Z_lim|`, ohms.
    pub limit: f64,
}

// ---------------------------------------------------------------------------
// Plot geometry
// ---------------------------------------------------------------------------

/// A line of the R-X plot (architecture 17.5).
#[derive(Debug, Clone, PartialEq)]
pub struct Polyline {
    pub points: Vec<Point>,
    /// True for a closed loop. The first point is then repeated as the last
    /// point (a full circle has 73 points).
    pub closed: bool,
    /// True when the line continues beyond its end points and was clipped.
    pub open_ended: bool,
}

/// Geometry of one characteristic for the R-X plot (architecture 17.5), in
/// the plane and the ohms of the characteristic unless transformed.
#[derive(Debug, Clone, PartialEq)]
pub struct CharacteristicPlot {
    /// Outline of the shape as set, before blinders and load encroachment
    /// (`characteristic`). One closed loop.
    pub characteristic: Vec<Polyline>,
    /// Outline of the region in which the element operates, with the edges
    /// cut by blinders and load encroachment (`operatingRegion`). Closed
    /// loops; empty when nothing of the shape remains, or only parts
    /// narrower than the resolution of the outline
    /// ([`Characteristic::plot`]).
    pub operating_region: Vec<Polyline>,
    /// The two blinders, clipped (`blinder`). Empty without blinders.
    pub blinders: Vec<Polyline>,
    /// Boundary of the load region, clipped (`loadEncroachment`). Empty
    /// without load encroachment.
    pub load_encroachment: Vec<Polyline>,
    /// The diameter from `Z_R` to `Z_F` for `mho` and `lens`; the line at
    /// the maximum torque angle through the origin between the two
    /// reactance lines for `quadrilateral`; `None` for `polygon`
    /// (`mtaLine`).
    pub mta_line: Option<Polyline>,
}
