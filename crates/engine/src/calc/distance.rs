//! Distance characteristics and the test along the load-angle ray: section 12 of `docs/architecture.md`.
//!
//! # What the kernel does
//!
//! - [`characteristic`] builds the operating region of a phase distance
//!   element from [`DistanceSettings`](crate::model::DistanceSettings)
//!   (architecture 12.1): the shape (mho
//!   in both offset forms, lens or tomato by comparator angle,
//!   quadrilateral, polygon), then the blinders, then load encroachment.
//!   Settings that are not entered and settings that cannot be used come
//!   back as a typed [`DistanceError`], never as a guess.
//! - [`Characteristic::ray_test`] gives the exact set of distances along a
//!   ray from the origin for which the element operates, from the crossings
//!   of the ray with every boundary (architecture 12.2, steps 1 and 2).
//! - [`Characteristic::compare_with_limit`] makes the comparison of
//!   architecture 12.2 step 3 with the margin of architecture 10.2.
//! - [`Characteristic::max_reach_at_mta`] is the formula at the end of
//!   architecture 12.2.
//! - [`Characteristic::reshaped_comparison`] is the comparison of
//!   architecture 12.3.
//! - [`Characteristic::operates_in_sector`] answers the question of
//!   architecture 12.1 for an element directional toward the generating
//!   units (any operating point at positive R and non-negative X).
//! - [`Characteristic::plot`], [`limit_arc`] and [`load_ray`] give the
//!   geometry of the R-X plot (architecture 17.5).
//!
//! # Conventions
//!
//! - **Units.** Every length is in relay ohms (secondary ohms at the relay
//!   terminals). The caller converts the entered settings first
//!   (architecture 11.2); [`scaled_settings`] multiplies every length of a
//!   `DistanceSettings` by one factor for that purpose. The `unit` field
//!   of the settings is not read here.
//! - **Plane.** `R` is the horizontal axis, `X` the vertical axis, angles
//!   are in degrees counter-clockwise from the +R axis. The characteristic
//!   is built in the element's own forward direction, as entered.
//! - **Orientation.** The kernel does not turn the characteristic. A test
//!   with the characteristic turned by an angle `a` (180 degrees for the
//!   *reversed* orientation of architecture 12.1, `angleDeg` of a delta CT
//!   conversion of architecture 11.2) is the test of the characteristic as
//!   entered along the ray at `theta - a`; distances along the ray are the
//!   same. Plot geometry is turned with [`CharacteristicPlot::transformed`].
//! - **Boundaries.** RULE-GAP (architecture 12.1, 12.2): the rules define
//!   the operating region with strict inequalities ("inside", "between")
//!   and the load region with `<=` on its angles, and do not say how a ray
//!   that only touches a boundary, runs along an edge or lies exactly on an
//!   angle limit of the load region is to be read. A relay does not have a
//!   defined behaviour on a boundary, and reading such a ray as "does not
//!   operate" lets an arbitrarily small change of the load angle turn a
//!   pass into a fail. The kernel therefore tests the *closure* of the
//!   operating region: a point on the boundary counts as operating. A ray
//!   along an edge operates along that edge, a ray tangent to an arc or
//!   through a corner reaches the point of contact
//!   ([`RayTest::touch_points`]), and a ray exactly on an angle limit of
//!   the load region is not blocked by load encroachment. This reading can
//!   only enlarge the reach along the ray; it cannot make a setting pass.
//! - **Tolerances.** Coincidence is decided within `1e-12` of the largest
//!   extent of the shape for lengths and within `1e-9` degree for the angle
//!   limits of the load region. Gaps and intervals shorter than the length
//!   tolerance are closed and reported as touch points respectively.
//! - **Totality.** No function panics. Arguments that are not finite or out
//!   of range give [`DistanceError::Argument`]; no result holds a NaN or an
//!   infinity. Impedances are accepted from [`MIN_OHMS`] to [`MAX_OHMS`].
//!
//! Intermediate values are never rounded.

mod build;
mod geom;
mod outline;
mod ray;

#[cfg(test)]
mod tests;

pub use build::{characteristic, scaled_settings};
pub use outline::{limit_arc, limit_point, load_ray, plot_clip_radius};

/// Largest impedance magnitude the kernel evaluates, ohms. Applies to every
/// length of the settings, to polygon coordinates, to limits and to points.
pub const MAX_OHMS: f64 = 1.0e9;

/// Smallest positive impedance magnitude the kernel evaluates, ohms.
/// Applies to every length that must be greater than zero and to limits.
pub const MIN_OHMS: f64 = 1.0e-9;

/// Smallest comparator angle of a lens the kernel evaluates, degrees; the
/// largest is `180 - MIN_COMPARATOR_ANGLE_DEG`. Outside this range the
/// arcs of the lens cannot be told from straight lines in double precision.
pub const MIN_COMPARATOR_ANGLE_DEG: f64 = 1.0e-6;

/// Smallest inclination to the R axis of the sides of a quadrilateral
/// (`function.mtaDeg`) and of blinders (`function.blinders.angleDeg`) the
/// kernel evaluates, degrees. Below it the sides cannot be told from the
/// reactance lines in double precision: a ray could run along both pairs
/// of lines at once and the region would have no end along it.
pub const MIN_LINE_ANGLE_DEG: f64 = 1.0e-6;

/// Angular step of circles and arcs in plot geometry, degrees
/// (architecture 17.5: 73 points for a full circle).
pub const ARC_STEP_DEG: f64 = 5.0;

/// Start and end angle of the arc that shows a limit in the R-X plot,
/// degrees (architecture 17.5).
pub const LIMIT_ARC_DEG: (f64, f64) = (-30.0, 120.0);

/// Relative length tolerance: two lengths closer than this fraction of the
/// extent of the shape are the same length.
const REL_TOL: f64 = 1.0e-12;

/// Tolerance on the angle limits of the load region, degrees.
const ANGLE_TOL_DEG: f64 = 1.0e-9;

// ---------------------------------------------------------------------------
// Points
// ---------------------------------------------------------------------------

/// A point of the R-X plane, relay ohms unless a function says otherwise
/// (architecture 12.1).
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

/// A setting of a distance element, with its path in the grammar of
/// architecture 19.1 relative to the protective element.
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

impl DistanceField {
    /// Field path of architecture 19.1, relative to the protective element
    /// (target `element`), for `MissingInput.at` and `Diagnostic.at`.
    pub fn path(self) -> &'static str {
        match self {
            Self::Reach => "function.reach",
            Self::Offset => "function.offset",
            Self::ResistiveReach => "function.resistiveReach",
            Self::MtaDeg => "function.mtaDeg",
            Self::ComparatorAngleDeg => "function.comparatorAngleDeg",
            Self::Polygon => "function.polygon",
            Self::BlindersResistiveReach => "function.blinders.resistiveReach",
            Self::BlindersAngleDeg => "function.blinders.angleDeg",
            Self::LoadEncroachmentReach => "function.loadEncroachment.reach",
            Self::LoadEncroachmentPositiveAngleDeg => "function.loadEncroachment.positiveAngleDeg",
            Self::LoadEncroachmentNegativeAngleDeg => "function.loadEncroachment.negativeAngleDeg",
            Self::LoadEncroachmentResistiveReach => "function.loadEncroachment.resistiveReach",
            Self::LoadEncroachmentAngleDeg => "function.loadEncroachment.angleDeg",
        }
    }

    /// True for the fields that hold a length in the unit of the element
    /// (architecture 11.2); false for angles.
    pub fn is_length(self) -> bool {
        matches!(
            self,
            Self::Reach
                | Self::Offset
                | Self::ResistiveReach
                | Self::Polygon
                | Self::BlindersResistiveReach
                | Self::LoadEncroachmentReach
                | Self::LoadEncroachmentResistiveReach
        )
    }
}

/// Why an entered setting cannot be used (architecture 10.1,
/// `invalidInputs`; architecture 19.3).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum InvalidReason {
    /// The value is NaN or infinite.
    NotFinite,
    /// The value is outside the range the rules allow. Bounds in the unit
    /// of the field (ohms or degrees); `None` is no bound on that side.
    OutOfRange {
        min: Option<f64>,
        min_inclusive: bool,
        max: Option<f64>,
        max_inclusive: bool,
    },
    /// The value is allowed by the rules but its magnitude is outside the
    /// range the kernel evaluates ([`MIN_OHMS`] to [`MAX_OHMS`] for
    /// lengths, [`MIN_COMPARATOR_ANGLE_DEG`] from either end for the
    /// comparator angle, [`MIN_LINE_ANGLE_DEG`] for the inclination of the
    /// sides of a quadrilateral and of blinders), or it leaves the
    /// characteristic without a usable size in double precision.
    OutOfSupportedRange,
    /// Polygon: fewer than three different corners (`distinct` after
    /// repeated consecutive corners are dropped).
    PolygonTooFewPoints { distinct: usize },
    /// Polygon: the corner at `index` (from 0) has a coordinate that is not
    /// finite or exceeds [`MAX_OHMS`].
    PolygonPointInvalid { index: usize },
    /// Polygon: the edges that start at the corners `first_edge` and
    /// `second_edge` (from 0, after repeated consecutive corners are
    /// dropped) cross, touch or overlap.
    PolygonEdgesCross {
        first_edge: usize,
        second_edge: usize,
    },
    /// Polygon: the corners enclose no area.
    PolygonHasNoArea,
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
    /// Limit magnitude, relay ohms.
    Limit,
    /// A coordinate of a point, ohms.
    Point,
    /// Radius at which open-ended plot lines are clipped, ohms.
    ClipRadius,
    /// Start or end angle of a sector, degrees.
    Sector,
    /// Scale factor of a conversion.
    Factor,
    /// Rotation angle, degrees.
    RotationDeg,
    /// Forward reach, ohms.
    ForwardReach,
}

/// Why an argument cannot be used.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArgumentProblem {
    /// NaN or infinite.
    NotFinite,
    /// Must be greater than zero.
    NotPositive,
    /// Finite and of the right sign, but outside the range the kernel
    /// evaluates ([`MIN_OHMS`] to [`MAX_OHMS`] for impedances), or the
    /// result would not be finite.
    OutOfSupportedRange,
    /// Sector: the end angle must be greater than the start angle by at
    /// most 360 degrees.
    EmptySector,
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

/// Whether the comparator angle makes a circle, a lens or a tomato
/// (architecture 12.1, shape `lens`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LensKind {
    /// Comparator angle of exactly 90 degrees.
    Circle,
    /// Comparator angle below 90 degrees: the intersection of two discs.
    Lens,
    /// Comparator angle above 90 degrees: the union of two discs.
    Tomato,
}

/// The shape as set, with the derived values a report prints
/// (architecture 12.1). Lengths in relay ohms, angles in degrees.
#[derive(Debug, Clone, PartialEq)]
pub enum ShapeGeometry {
    /// Shape `mho`: inside the circle on the diameter from `Z_R` to `Z_F`.
    Mho {
        mta_deg: f64,
        /// Signed position of `Z_F` along the line at `mta_deg`:
        /// `reach` (`forwardReachAndReverseOffset`) or `offset + reach`
        /// (`diameterAndOffset`).
        forward_reach: f64,
        /// Signed position of `Z_R` along the same line, counted positive
        /// behind the origin: `offset` (`forwardReachAndReverseOffset`) or
        /// `-offset` (`diameterAndOffset`). Negative when the circle does
        /// not reach back to the origin.
        reverse_reach: f64,
        center: Point,
        radius: f64,
        /// True when the origin is inside the circle or on it
        /// (`reverse_reach >= 0` and `forward_reach >= 0`).
        contains_origin: bool,
    },
    /// Shape `lens`: the points `Z` with
    /// `|arg((Z_F - Z) / (Z - Z_R))| < comparator_angle_deg`.
    Lens {
        mta_deg: f64,
        /// As for [`ShapeGeometry::Mho`].
        forward_reach: f64,
        /// As for [`ShapeGeometry::Mho`].
        reverse_reach: f64,
        comparator_angle_deg: f64,
        kind: LensKind,
        /// Centres of the two circles whose arcs bound the shape. Both pass
        /// through `Z_R` and `Z_F`; they coincide at 90 degrees.
        arc_centers: [Point; 2],
        /// Radius of both circles: `|Z_F - Z_R| / (2 sin(comparator angle))`.
        arc_radius: f64,
    },
    /// Shape `quadrilateral`: between the lines `X = reactive_reach` and
    /// `X = -reverse_reactive_reach` and between the two lines inclined at
    /// `mta_deg` through `(+resistive_reach, 0)` and `(-resistive_reach, 0)`.
    Quadrilateral {
        mta_deg: f64,
        reactive_reach: f64,
        reverse_reactive_reach: f64,
        resistive_reach: f64,
        /// Corners counter-clockwise from the lower right one.
        corners: [Point; 4],
    },
    /// Shape `polygon`: inside the polygon. Corners as entered, without
    /// repeated consecutive corners.
    Polygon { corners: Vec<Point> },
}

/// The blinders as built (architecture 12.1, step 1): two lines inclined
/// at `angle_deg`, symmetrical about the origin. Relay ohms.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BlinderGeometry {
    pub angle_deg: f64,
    /// Where the right-hand blinder crosses the R axis (`+r` of the rule);
    /// the left-hand one crosses at the negative of it.
    pub r_axis_intercept: f64,
    /// Perpendicular distance of each blinder from the origin:
    /// `r_axis_intercept x sin(angle_deg)`.
    pub perpendicular_distance: f64,
}

/// The load region as built (architecture 12.1, step 2). Relay ohms and
/// degrees.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum LoadRegionGeometry {
    /// `impedanceArc`: `|Z| > reach` and
    /// `negative_angle_deg <= arg(Z) <= positive_angle_deg`.
    ImpedanceArc {
        reach: f64,
        positive_angle_deg: f64,
        negative_angle_deg: f64,
    },
    /// `resistiveReach`: `R > resistive_reach` and `|arg(Z)| <= angle_deg`.
    ResistiveReach { resistive_reach: f64, angle_deg: f64 },
}

/// The operating region of a distance element in relay ohms, in the
/// element's own forward direction (architecture 12.1): the shape as set,
/// reduced to the part between the blinders, with the load region removed.
///
/// Built by [`characteristic`]; every value in it has been checked.
#[derive(Debug, Clone, PartialEq)]
pub struct Characteristic {
    shape: build::Shape,
    blinders: Option<build::BlinderPair>,
    load: Option<LoadRegionGeometry>,
    /// Largest distance of a point of the shape as set from the origin,
    /// ohms; the reference of the length tolerance.
    extent: f64,
    geometry: ShapeGeometry,
}

impl Characteristic {
    /// The shape as set with its derived values (architecture 12.1).
    pub fn shape(&self) -> &ShapeGeometry {
        &self.geometry
    }

    /// The blinders, when the element has them (architecture 12.1 step 1).
    pub fn blinders(&self) -> Option<BlinderGeometry> {
        self.blinders.map(|b| b.geometry)
    }

    /// The load region, when the element has load encroachment
    /// (architecture 12.1 step 2).
    pub fn load_region(&self) -> Option<LoadRegionGeometry> {
        self.load
    }

    /// Largest distance from the origin of a point of the shape as set
    /// (before blinders and load encroachment), relay ohms. No operating
    /// point lies farther out.
    pub fn extent(&self) -> f64 {
        self.extent
    }

    /// Forward reach of the shape, relay ohms, as architecture 12.3 and
    /// 17.5 use the term: the signed position of `Z_F` along the maximum
    /// torque angle for `mho` and `lens`, the forward reactive reach for
    /// `quadrilateral`. `None` for `polygon`, which has none.
    pub fn forward_reach(&self) -> Option<f64> {
        match &self.geometry {
            ShapeGeometry::Mho { forward_reach, .. }
            | ShapeGeometry::Lens { forward_reach, .. } => Some(*forward_reach),
            ShapeGeometry::Quadrilateral { reactive_reach, .. } => Some(*reactive_reach),
            ShapeGeometry::Polygon { .. } => None,
        }
    }

    /// True when the element has blinders or load encroachment, that is,
    /// when the operating region is not the shape as set.
    pub fn is_cut(&self) -> bool {
        self.blinders.is_some() || self.load.is_some()
    }

    /// Length tolerance of this characteristic, ohms.
    fn tol(&self) -> f64 {
        REL_TOL * self.extent
    }
}

// ---------------------------------------------------------------------------
// Results of the test
// ---------------------------------------------------------------------------

/// The test along one ray (architecture 12.2, steps 1 and 2). Distances in
/// relay ohms from the origin.
#[derive(Debug, Clone, PartialEq)]
pub struct RayTest {
    /// Angle of the ray as given, degrees.
    pub theta_deg: f64,
    /// Intervals `[from, to]` of the ray inside the shape as set, before
    /// blinders and load encroachment; sorted, disjoint, each of positive
    /// length.
    pub shape_intervals: Vec<[f64; 2]>,
    /// Distance at which the ray leaves the strip between the blinders.
    /// `None` without blinders and for a ray parallel to them.
    pub blinder_exit: Option<f64>,
    /// Distance from which the ray lies in the load region and the element
    /// is blocked. `None` without load encroachment, for a ray outside the
    /// angle limits of the load region and for a ray exactly on one of them
    /// (see the module documentation, "Boundaries").
    pub load_region_from: Option<f64>,
    /// `O` of architecture 12.2 (`operatingIntervals`): the intervals
    /// `[from, to]` of the ray on which the element operates; sorted,
    /// disjoint, each of positive length. End points belong to the
    /// intervals (closure of the operating region).
    pub intervals: Vec<[f64; 2]>,
    /// Distances greater than zero at which the ray touches the operating
    /// region without entering it (tangent to an arc, through a corner),
    /// ascending. They are part of `O`.
    pub touch_points: Vec<f64>,
    /// `rho_max` of architecture 12.2 (`reachAtLoadAngle`): the largest
    /// distance in `intervals` and `touch_points`, 0 when both are empty.
    pub reach: f64,
}

/// The comparison of architecture 12.2 step 3 with the margin of
/// architecture 10.2.
#[derive(Debug, Clone, PartialEq)]
pub struct LimitComparison {
    /// `|Z_lim|` as given, relay ohms.
    pub limit: f64,
    /// The test along the ray at the angle of the limit.
    pub ray: RayTest,
    /// True when `rho_max < |Z_lim|`. The comparison is strict: a reach
    /// equal to the limit does not pass (architecture 10.2).
    pub met: bool,
    /// `100 x (|Z_lim| - rho_max) / |Z_lim|`, percent. Positive when met.
    pub margin_percent: f64,
    /// True when the limit point itself lies in `ray.intervals` or is one of
    /// `ray.touch_points`: the element operates at `Z_lim`
    /// (`RxLoadPoint.operates`). Always false when `met`.
    pub operates_at_limit: bool,
}

/// `Limit.maxReachAtMta` (architecture 12.2): the forward reach along the
/// maximum torque angle at which the circle passes through the limit point,
/// the reverse reach kept as set.
///
/// The value belongs to the circle alone: blinders and load encroachment
/// are not taken into account ([`Characteristic::is_cut`] tells whether the
/// element has any).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum MaxReachAtMta {
    /// The element meets the limit when its forward reach is less than
    /// `reach`, relay ohms: `z (z + o cos d) / (z cos d + o)`.
    Reach {
        reach: f64,
        /// `o`: the reverse reach used, relay ohms.
        reverse_reach: f64,
        /// `d = MTA - theta`, degrees, in (-180, 180].
        delta_deg: f64,
    },
    /// Every forward reach meets the limit: `z cos d + o <= 0`, the limit
    /// point lies behind the line through `Z_R` perpendicular to the
    /// maximum torque angle, which no circle on that diameter line reaches.
    AnyReach,
    /// No forward reach meets the limit: the reverse reach alone reaches
    /// the limit point (`z + o cos d <= 0` with `z cos d + o > 0`).
    NoReach,
    /// Not reported: the shape is not `mho`, or the circle does not contain
    /// the origin.
    NotReported,
}

/// The plain circle of architecture 12.3: through the origin, same forward
/// reach and angle, no blinders, no load encroachment.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlainMho {
    /// Forward reach of the element (signed position of `Z_F`), relay ohms.
    pub forward_reach: f64,
    pub mta_deg: f64,
    /// `max(0, forward_reach x cos(MTA - theta))`, relay ohms.
    pub reach_at_load_angle: f64,
    /// True when `reach_at_load_angle < |Z_lim|`.
    pub met: bool,
    /// `100 x (|Z_lim| - reach_at_load_angle) / |Z_lim|`, percent.
    pub margin_percent: f64,
}

/// The comparison of architecture 12.3.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ReshapedComparison {
    /// The plain circle and its test. `None` for the shapes
    /// `quadrilateral` and `polygon`, which are reshaped by definition.
    pub plain_mho: Option<PlainMho>,
    /// True when the shape is `quadrilateral` or `polygon`, or the plain
    /// circle would not meet the limit. `characteristic-reshaped` is raised
    /// when this is true and the governing option is met.
    pub reshaped: bool,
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
/// relay ohms in the element's own forward direction unless transformed.
#[derive(Debug, Clone, PartialEq)]
pub struct CharacteristicPlot {
    /// Outline of the shape as set, before blinders and load encroachment
    /// (`characteristic`). Closed loops.
    pub characteristic: Vec<Polyline>,
    /// Outline of the region in which the element operates, with the edges
    /// cut by blinders and load encroachment (`operatingRegion`). Closed
    /// loops; empty when nothing of the shape remains.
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
