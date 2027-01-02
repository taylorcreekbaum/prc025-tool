//! Distance characteristics and the test along the load-angle ray: section 12 of `docs/architecture.md`.
//!
//! # What the kernel does
//!
//! - [`characteristic`] builds the operating region of a phase distance
//!   element from [`DistanceSettings`](crate::model::DistanceSettings) as
//!   entered and the factor that converts its lengths to the ohms of the
//!   test (architecture 12.1 and 12.2): the shape, then the blinders, then
//!   load encroachment. A setting that is not entered and a setting that
//!   cannot be used come back as a [`DistanceError`] that names the field,
//!   never as a guess.
//! - [`Characteristic::ray_test`] gives the set of distances along a ray
//!   from the origin at which the element operates, from the crossings of
//!   the ray with every boundary (architecture 12.2, steps 1 and 2).
//! - [`Characteristic::compare_with_limit`] makes the comparison of
//!   architecture 12.2 step 3 by the rule of architecture 10.2.
//! - [`Characteristic::max_reach_at_mta`] is `Limit.maxReachAtMta` of
//!   architecture 12.2, the formula for the circle alone over the rays of
//!   the orientations that are tested, and [`reach_bound`] the search of
//!   architecture 10.2 for `Limit.inSettingUnit`, with the whole
//!   characteristic.
//! - [`Characteristic::is_reshaped`] is the comparison of architecture 12.3.
//! - [`Characteristic::operates_for_export_when_reversed`] answers the
//!   question of architecture 12.1 for an element directional toward the
//!   generating units.
//! - [`Characteristic::plot`], [`limit_arc`], [`limit_point`] and
//!   [`load_ray`] give the geometry of the R-X plot (architecture 17.5).
//!
//! # Conventions
//!
//! - **Units.** The settings are read in the unit in which they are
//!   entered and every value is held against its hard range as entered
//!   (architecture 19.3, item 10). [`characteristic`] then multiplies every
//!   length by the one factor the caller gives: the conversion of
//!   architecture 11.2 to primary ohms, the plane in which architecture
//!   12.2 makes the test. From there on every length of the characteristic,
//!   every limit and every result is in those ohms. The `unit` field of the
//!   settings is not read.
//! - **Plane.** `R` is the horizontal axis, `X` the vertical axis, angles
//!   are in degrees counter-clockwise from the +R axis. The characteristic
//!   is built in the element's own forward direction, as entered.
//! - **Orientation.** The kernel does not turn the characteristic. The test
//!   of the characteristic turned in the plane of the test (by half a turn
//!   for the *reversed* orientation of architecture 12.1, by the angle of
//!   delta CTs of architecture 11.2) is the test of the characteristic as
//!   entered along the ray turned back. The caller states the angle of the
//!   limit, the orientation and the angle of the delta CTs ([`TestRay`])
//!   and the kernel forms that ray, with nothing of its angle rounded
//!   away: the opposite ray is taken with the opposite unit vector, and
//!   what the difference of two angles is more than the nearest double is
//!   kept beside it (architecture 12.2, "The angle of that ray is not
//!   rounded"). A caller that formed `theta - 180` itself would round the
//!   angle by up to `3e-14` degree, and the distance to a blinder or to
//!   a side of a quadrilateral next to the direction of the ray moves by
//!   that rounding over the angle between the two. Plot geometry is
//!   turned with [`CharacteristicPlot::turned`].
//! - **Boundaries.** The operating region holds its boundary (architecture
//!   12.1): the element operates on the outline of its shape and on its
//!   blinders, and the load region holds none of its own boundary, neither
//!   its near boundary (`|Z| = reach`, `R = resistiveReach`) nor its angle
//!   limits. `rho_max` is therefore the distance of the farthest boundary
//!   point on the ray, the intervals are given with their end points, and a
//!   ray that only touches the region (along an edge, through a corner,
//!   tangent to a circle, on an angle limit of the load region) reaches the
//!   point of contact. Of the two sides of every boundary this is the one
//!   with the larger reach, so that no boundary can make a setting pass.
//!   [`Characteristic::operates_for_export_when_reversed`] asks for a point
//!   of the same closed region, so that no boundary takes an element out of
//!   the study either.
//! - **No tolerance.** The one rule about nearly equal numbers is that of
//!   architecture 10.2 (a margin smaller than `1e-10` % is 0 and the option
//!   is not met); it is applied in one function, `calc::compare`, which
//!   every comparison of the kernel calls. Every other decision is taken on
//!   the numbers as they are computed in double precision, with the
//!   exceptions of the next point. The outline of a region that blinders or
//!   load encroachment cut is put together at a resolution of a billionth
//!   of the size of the shape ([`Characteristic::plot`]); no test reads an
//!   outline.
//! - **What double precision cannot tell** (architecture 12.2). Five
//!   questions are answered by the last binary place of a computed number,
//!   and one of the two answers lets an element pass: whether the points of
//!   a polygon enclose an area (and, decided in the same way, whether a
//!   corner lies on another edge), whether a ray meets a corner of a
//!   polygon, whether a ray meets a circle it does not start in,
//!   whether a reach whose rounding is more than the one part in `10^12`
//!   of architecture 10.2 lies below a limit, and whether the ray of a
//!   characteristic turned by the angle of delta CTs lies on an angle
//!   limit of the load region. Each is answered with the
//!   bound on the rounding error of the number it reads. Within the bound
//!   the answer is the one that cannot make a setting pass: the polygon is
//!   refused ([`InvalidReason::PolygonHasNoArea`],
//!   [`InvalidReason::PolygonEdgesTouch`]), the ray meets the corner, the
//!   ray meets the circle, the reach is compared at the upper end of
//!   its rounding ([`Characteristic::compare_with_limit`]), and the ray
//!   is on the limit, where the load region does not block
//!   (`geom::RayAngle`). For the comparison the
//!   part of the ray on which the element operates is kept twice: as it is
//!   computed, which is what the kernel reports, and with every crossing
//!   moved outward by the bound on its rounding. The bound is 16 units in
//!   the last place of the largest distance from the origin of what the
//!   shape is drawn from; for the crossing with an edge of a polygon it is
//!   divided by the sine of the angle between the ray and the edge, and it
//!   ends at the end of the edge. The largest distance of that outer set
//!   is compared with the limit, so that a part of the ray which blinders
//!   or the load region cut off by rounding alone still counts. Beyond the
//!   bound a ray that passes a corner or a circle does not meet it. The
//!   part of a ray in such a circle is taken as long as the bound allows,
//!   because next to a tangent its length is held to half the digits of a
//!   double only. Two intervals of a ray that the rounding of their ends
//!   cannot tell apart are one. The bounds on a ray only add points of
//!   contact or move a crossing outward, so the reach is never smaller
//!   with them than without. They are bounds on the arithmetic of the
//!   kernel and not tolerances on a result.
//! - **Same result on every platform.** Sines and cosines are those of
//!   `calc::math`, which the whole engine shares, taken at an angle that
//!   the module `trig` has reduced in degrees. No function of the
//!   platform's mathematical library is called; additions,
//!   multiplications, divisions and square roots are the same everywhere
//!   (architecture 2 and 9.4).
//! - **Accuracy.** A crossing of the ray with the outline is formed from
//!   the coordinates of the shape, and it is right to a few units in the
//!   last place of those coordinates: of the largest distance of the shape
//!   from the origin and, for a lens, of its two circles, which are 29
//!   times the length of the lens at a comparator angle of 1 degree. For a
//!   reach of the size of the shape that is a relative error of some
//!   `1e-15`. A reach far smaller than the shape (a thin polygon through
//!   the origin, a lens with a comparator angle next to 1 degree, a ray
//!   almost at a right angle to the maximum torque angle of a mho) keeps
//!   fewer digits of its own, and the comparison with a limit is made at
//!   the upper end of that rounding (the point before). Two cases are
//!   worse by their nature, because the crossing depends on the last place
//!   of the angle itself. A ray that is nearly tangent to a circle it does
//!   not start in: the far crossing is not nearer than the exact one and
//!   at most `1e-7` of the larger of the radius and the distance of the
//!   centre farther. A ray that meets an edge of a polygon at a small
//!   angle `phi`: the error of the crossing is a few units in the last
//!   place of the shape divided by `sin(phi)`, which is why the bound of
//!   the point before is divided by that sine. The sides of a
//!   quadrilateral and the blinders are lines at an entered angle: the
//!   sine of the angle between such a line and the ray is taken of the
//!   difference of the two angles, and the crossing keeps its digits
//!   however near the ray is to the line, in every orientation, because
//!   the angle of the ray is held without rounding (the point
//!   "Orientation"). A ray from inside a circle, as for every mho that
//!   contains the origin, is in none of these cases; where the end `Z_F`
//!   of its diameter lies next to the origin, the crossing next to the
//!   origin keeps its digits because `Z_F` is formed from the sum of the
//!   two entered numbers (`build`, architecture 12.1).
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

pub use build::characteristic;
pub use outline::{limit_arc, limit_point, load_ray};
pub use ray::{reach_bound, MAGNITUDE_RANGE};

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
    /// The value as entered is outside the hard range of its field or
    /// breaks the rule between fields on the sign of `offset`
    /// (architecture 19.3, items 10 and 4). Bounds in the unit of the
    /// field; `None` is no bound on that side.
    OutOfRange {
        min: Option<f64>,
        min_inclusive: bool,
        max: Option<f64>,
        max_inclusive: bool,
    },
    /// Polygon: fewer than three points are entered (architecture 19.3).
    PolygonTooFewPoints { entered: usize },
    /// Polygon: the edges that start at the points `first_edge` and
    /// `second_edge` (counted from 0, the last edge closes the polygon)
    /// cross each other (architecture 19.3).
    PolygonEdgesCross {
        first_edge: usize,
        second_edge: usize,
    },
    /// Polygon: the points enclose no area (architecture 19.3). An area
    /// that double precision cannot tell from zero is none: points entered
    /// on one line with decimal numbers.
    PolygonHasNoArea,
    /// Polygon: the edges that start at the points `first_edge` and
    /// `second_edge` touch or lie on each other without crossing (a corner
    /// on another edge, an edge that runs back along the one before it, a
    /// loop entered twice; architecture 19.3). What is inside such a
    /// polygon depends on a convention, and none is applied.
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
    /// Factor from the unit of the settings to primary ohms.
    Factor,
    /// Rotation angle, degrees: of a plot, or the turn of the
    /// characteristic in a [`TestRay`].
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
    /// A limit magnitude or a factor is outside `1e-50` to `1e50`
    /// ([`MAGNITUDE_RANGE`]), a clip radius is outside `1e-150` to
    /// `1e150`, or a number of decimals is above 6.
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
    /// The reach the comparison was made with (architecture 12.2, "What
    /// double precision cannot tell"): the largest distance of the set
    /// `O` with every crossing moved outward by the bound on its
    /// rounding. Never less than `ray.reach`; for a shape of ordinary
    /// proportions some `1e-15` of the reach more.
    pub reach_compared: f64,
    /// `100 x (|Z_lim| - rho) / |Z_lim|` with `rho` = `reach_compared`,
    /// percent; exactly 0 when its magnitude is smaller than `1e-10` (the
    /// reach equals the limit).
    pub margin_percent: f64,
    /// True when the margin is greater than 0: the reach is below
    /// `|Z_lim|`, and not equal to it.
    pub met: bool,
    /// Whether the element operates at the limit point itself
    /// (`RxLoadPoint.operates`, architecture 17.5): the limit lies in an
    /// interval of the set the comparison is made on, an end that equals
    /// the limit by the rule of architecture 10.2 included. Never true
    /// when `met`.
    pub operates_at_limit: bool,
}

/// The ray of a test (architecture 12.2, "The plane of the test"): the
/// angle of the limit in the plane of the test and how the characteristic
/// lies in that plane. The kernel tests the characteristic as entered
/// along the ray turned back, at `theta_deg - turn_deg` and, for
/// `reversed`, in the opposite direction; it forms that ray itself, so
/// that nothing of its angle is rounded away. A caller never subtracts an
/// angle from `theta_deg`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TestRay {
    /// `theta`: the angle of the limit point `Z_lim` in the plane of the
    /// test, degrees counter-clockwise from the +R axis (architecture
    /// 12.2).
    pub theta_deg: f64,
    /// The orientation *reversed* of architecture 12.1: the characteristic
    /// is turned by 180 degrees in the plane of the test. False for the
    /// orientation *as entered*.
    pub reversed: bool,
    /// The angle by which the characteristic is turned counter-clockwise
    /// in the plane of the test, degrees: `deltaCtConversion.angleDeg` for
    /// an element on delta-connected CTs (architecture 11.2), 0 otherwise.
    pub turn_deg: f64,
}

impl TestRay {
    /// The ray at `theta_deg` degrees on a characteristic in the
    /// orientation *as entered*, not turned.
    pub fn as_entered(theta_deg: f64) -> Self {
        Self {
            theta_deg,
            reversed: false,
            turn_deg: 0.0,
        }
    }

    /// The ray at `theta_deg` degrees on a characteristic in the
    /// orientation *reversed*, not turned otherwise.
    pub fn on_reversed(theta_deg: f64) -> Self {
        Self {
            theta_deg,
            reversed: true,
            turn_deg: 0.0,
        }
    }

    /// The same ray on the characteristic turned by `turn_deg` degrees
    /// counter-clockwise (architecture 11.2, delta CTs).
    pub fn turned_by(self, turn_deg: f64) -> Self {
        Self { turn_deg, ..self }
    }
}

/// A limit of an option for [`reach_bound`] and
/// [`Characteristic::max_reach_at_mta`]: its magnitude and the ray of its
/// test.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LimitOnRay {
    /// The ray of the test: the angle of the limit, and the orientation
    /// and the turn of the characteristic (architecture 12.1, 11.2).
    pub ray: TestRay,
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
/// the plane and the ohms of the characteristic, as entered unless turned
/// ([`CharacteristicPlot::turned`]).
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
