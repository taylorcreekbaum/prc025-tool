//! The test along a ray (architecture 12.2), the comparison with a limit
//! (architecture 10.2), the largest reach at the maximum torque angle
//! (architecture 12.2), the bound on the reach setting (architecture 10.2)
//! and the comparison with the plain circle (architecture 12.3).

use super::build::{characteristic, Round, Shape, REACH_RANGE};
use super::geom::{intersect, polygon_on_ray, union, Axis, OnRay, Ray, Span};
use super::{
    Argument, ArgumentProblem, Characteristic, DistanceError, LimitComparison, LimitOnRay, RayTest,
    TestRay,
};
use crate::calc::compare::{compare, is_above, is_at_least, is_below, Requirement};
use crate::model::DistanceSettings;

/// Most decimals of a bound: one step is then the smallest reach of
/// architecture 19.3 (0.000001), and the largest reach (1 000 000) is
/// `10^12` steps, so that every count of steps and every power of ten is an
/// exact double. Architecture 17.4 asks for 5 at most.
const MAX_DECIMALS: u32 = 6;

/// Smallest and largest value of a limit magnitude and of the factor of
/// [`characteristic`]. They are no fields and have no range of their own
/// in the catalogue: they are formed from ratios, bases, voltages and
/// ratings, every one of which has a hard range (architecture 19.3, item
/// 11). A factor formed from values inside those ranges lies between
/// `1e-44` and `5e42` (the test
/// `the_factor_of_values_in_range_is_an_argument_the_kernel_accepts`
/// holds this), so no entry in range gives a factor outside this range.
/// A limit is formed along the path, with the ratio of every transformer
/// on it, and no range of a field bounds it for every plant: a limit
/// outside this range is refused as [`ArgumentProblem::NotRepresentable`]
/// and the option is `invalidInputs` (architecture 19.3, item 11). With
/// this range and the ranges of architecture 19.3 no product the kernel
/// forms leaves double precision, a length to the fourth power
/// included.
pub const MAGNITUDE_RANGE: (f64, f64) = (1.0e-50, 1.0e50);

/// Smallest and largest clip radius. Three times the largest limit and
/// three times the largest distance of a shape from the origin lie inside
/// it: a reach of 1 000 000 with the largest factor under sides inclined
/// by 1 degree gives `6e57`, the smallest reach with the smallest factor
/// `1e-56`.
const CLIP_RANGE: (f64, f64) = (1.0e-150, 1.0e150);

/// Bound on the rounding of a distance along a ray, as a multiple of the
/// largest distance from the origin of what the shape is drawn from
/// ([`Characteristic::reach_rounding`]): a point of the shape as set
/// (`Characteristic::extent`) and, for a lens, a point of the two circles
/// it is cut from, which reach farther than the lens.
///
/// A crossing of the ray with the outline is formed from the coordinates
/// of the shape, and its error is a few units in the last place of those
/// coordinates, not of the crossing: each entered number and its
/// conversion to primary ohms are right to half a unit of their own last
/// place, the difference of two angles to half a unit of up to 270
/// degrees, and the products and differences they enter add as much
/// again. Where the reach is of the size of the shape this is a relative
/// error of some `1e-15` and nothing; where the reach is far smaller than
/// the shape (a thin polygon through the origin, a lens with a comparator
/// angle next to 1 degree, a ray almost at a right angle to the maximum
/// torque angle of a mho) it exceeds the one part in `10^12` of
/// architecture 10.2 and can fall on either side of a limit.
///
/// The comparison with a limit is therefore made on the set of distances
/// with every crossing moved outward by this bound (`geom::OnRay`,
/// architecture 12.2). The bound is that of a crossing with a circle, with
/// a line of a quadrilateral, with a blinder and with the front of the
/// load region: each is formed from the angle of the ray and one angle or
/// length of the settings, and is right to a few units in its own last
/// place or in that of the shape. The crossing with an edge of a polygon
/// is formed from two corners and the direction of the ray. The distance
/// of each corner from the line of the ray is right to some 3 units in
/// the last place of the corner, and the crossing moves along the ray by
/// such an error divided by the tangent of the angle between ray and
/// edge: there the bound is divided by the sine of that angle, up to the
/// end of the edge (`geom::polygon_on_ray`).
///
/// The plain bound holds for a circle also where an end of its diameter
/// lies next to the origin and the ray leaves the circle there: that
/// crossing moves with the square root of the rounding of the end, and
/// each end is formed from the entered numbers and converted once, right
/// to a unit in its own last place (`build`, architecture 12.1). It holds
/// for a line of a quadrilateral, a blinder and the front of the load
/// region in every orientation, because the angle of the ray is held
/// without rounding (`geom::RayAngle`).
///
/// Compared with exact arithmetic on the entered values (100-digit
/// decimals; @@RAYS@@ million rays as entered, reversed, turned by the angle
/// of delta CTs and both, on shapes of ordinary proportions and on shapes
/// built to put a crossing where double precision is weakest), the most
/// by which a computed reach was short of the exact one was @@LENS@@ units in
/// the last place of that distance for the circles of a lens, @@MHO@@ for a
/// mho, @@QUAD@@ for the lines of a quadrilateral, @@BLINDER@@ for blinders, @@LOAD@@ for
/// the front of the load region and @@EDGE@@ such units divided by that sine
/// for the edges of polygons: below 4 units, and 16 are taken. For a
/// shape of ordinary proportions this adds some `4e-15` of the reach to
/// it.
pub(super) const REACH_ROUNDING: f64 = 16.0 * f64::EPSILON;

/// Checks an angle argument.
pub(super) fn checked_angle(deg: f64, argument: Argument) -> Result<f64, DistanceError> {
    if deg.is_finite() {
        Ok(deg)
    } else {
        Err(DistanceError::Argument {
            argument,
            problem: ArgumentProblem::NotFinite,
        })
    }
}

/// The ray of a test in the plane of the characteristic as entered
/// (architecture 12.2, "The plane of the test"), formed from what the
/// caller states: the angle of the limit, the orientation and the turn of
/// the characteristic.
///
/// Errors: [`Argument::ThetaDeg`] when the angle of the limit is not
/// finite, [`Argument::RotationDeg`] when the turn is not.
fn checked_ray(ray: TestRay) -> Result<Ray, DistanceError> {
    let theta = checked_angle(ray.theta_deg, Argument::ThetaDeg)?;
    let turn = checked_angle(ray.turn_deg, Argument::RotationDeg)?;
    Ok(Ray::of(theta, turn, ray.reversed))
}

/// Checks a magnitude or a factor that must be greater than zero.
pub(super) fn checked_magnitude(value: f64, argument: Argument) -> Result<f64, DistanceError> {
    let range = match argument {
        Argument::ClipRadius => CLIP_RANGE,
        _ => MAGNITUDE_RANGE,
    };
    let problem = if !value.is_finite() {
        ArgumentProblem::NotFinite
    } else if value <= 0.0 {
        ArgumentProblem::NotPositive
    } else if !(range.0..=range.1).contains(&value) {
        ArgumentProblem::NotRepresentable
    } else {
        return Ok(value);
    };
    Err(DistanceError::Argument { argument, problem })
}

/// What the comparison of architecture 10.2 (`calc::compare`) refuses is an
/// error about the limit here: every reach the kernel compares is a finite
/// number of its own making.
impl From<crate::calc::compare::CompareError> for DistanceError {
    fn from(error: crate::calc::compare::CompareError) -> Self {
        use crate::calc::compare::CompareError;
        let problem = match error {
            CompareError::LimitNotFinite => ArgumentProblem::NotFinite,
            CompareError::LimitNotPositive { .. } => ArgumentProblem::NotPositive,
            CompareError::ValueNotFinite | CompareError::MarginNotRepresentable => {
                ArgumentProblem::NotRepresentable
            }
        };
        DistanceError::Argument {
            argument: Argument::Limit,
            problem,
        }
    }
}

impl Characteristic {
    /// The part of the ray in the shape as set, its boundary included: as
    /// computed, and with every crossing moved outward by the bound on its
    /// rounding.
    fn shape_on_ray(&self, ray: &Ray) -> OnRay {
        let rounding = self.reach_rounding();
        match &self.shape {
            Shape::Round {
                kind, discs, axis, ..
            } => {
                let (sin_d, cos_d) = ray.angle_to(axis);
                let mut spans: Option<Vec<Span>> = None;
                for disc in discs {
                    let one: Vec<Span> = disc.on_ray(sin_d, cos_d).into_iter().collect();
                    spans = Some(match spans {
                        None => one,
                        Some(so_far) if *kind == Round::Tomato => union(&so_far, &one),
                        Some(so_far) => intersect(&so_far, &one),
                    });
                }
                OnRay::padded(spans.unwrap_or_default(), rounding)
            }
            Shape::Quadrilateral {
                reach,
                offset,
                sides,
                ..
            } => {
                // -offset <= rho sin(theta) <= reach.
                let rise = ray.u.x;
                let band = if rise > 0.0 {
                    (0.0, reach / rise)
                } else if rise < 0.0 {
                    (0.0, offset / -rise)
                } else {
                    (0.0, f64::INFINITY)
                };
                OnRay::padded(intersect(&[band], &[sides.on_ray(ray)]), rounding)
            }
            Shape::Polygon(pts) => polygon_on_ray(pts, ray.u, rounding),
        }
    }

    /// The part of the ray on which the element operates: in the shape,
    /// between the blinders, not in the load region. As computed, and with
    /// every crossing moved outward by the bound on its rounding
    /// ([`REACH_ROUNDING`]).
    pub(super) fn on_ray(&self, ray: &Ray) -> OnRay {
        let rounding = self.reach_rounding();
        let mut met = self.shape_on_ray(ray);
        if let Some(strip) = &self.blinders {
            met = met.up_to(strip.on_ray(ray).1, rounding);
        }
        if let Some(from) = self.load.as_ref().and_then(|load| load.blocks_from(ray)) {
            met = met.up_to(from, rounding);
        }
        met
    }

    /// The part of the ray on which the element operates, as computed.
    pub(super) fn spans(&self, ray: &Ray) -> Vec<Span> {
        self.on_ray(ray).spans
    }

    /// The test of [`Characteristic::ray_test`] and, for the comparison
    /// with a limit, the same set with every crossing moved outward by the
    /// bound on its rounding.
    fn tested(&self, ray: TestRay) -> Result<(RayTest, Vec<Span>), DistanceError> {
        let met = self.on_ray(&checked_ray(ray)?);
        // Two intervals that cannot be told apart within the rounding of
        // their ends are one (architecture 12.2): a ray through a corner
        // of a polygon finds the corner and, a few units in the last place
        // beside it, the crossing of the edge that ends there. They are
        // the intervals that lie in one span of the outer set.
        let within = |span: &Span| (met.outer.iter()).position(|o| o.0 <= span.0 && span.1 <= o.1);
        let mut intervals: Vec<[f64; 2]> = Vec::with_capacity(met.spans.len());
        let mut last_within = None;
        for span in met.spans.iter().filter(|s| s.1 > 0.0) {
            let this_within = within(span);
            match intervals.last_mut() {
                Some(last) if this_within.is_some() && this_within == last_within => {
                    last[1] = last[1].max(span.1);
                }
                _ => intervals.push([span.0, span.1]),
            }
            last_within = this_within;
        }
        let reach = intervals.last().map_or(0.0, |last| last[1]);
        Ok((RayTest { intervals, reach }, met.outer))
    }

    /// The test of architecture 12.2, steps 1 and 2, along the ray `ray`:
    /// the set `O` of distances from the origin at which the element
    /// operates, and its largest value `rho_max`.
    ///
    /// `O` is computed from the crossings of the ray with each boundary:
    /// the roots of a quadratic for every circle, a quotient for every
    /// straight line, the angle limits and the reach of the load region.
    /// Nothing is sampled and nothing is compared with a tolerance.
    ///
    /// `ray` states the angle of the limit in the plane of the test, the
    /// orientation of architecture 12.1 and the angle by which delta CTs
    /// turn the characteristic (architecture 11.2). The test is made on the
    /// characteristic as entered along the ray turned back, which the
    /// kernel forms itself and holds without rounding its angle
    /// (`geom::RayAngle`; architecture 12.2, "The plane of the test"): a
    /// caller passes the angle of the limit as it has it and subtracts
    /// nothing.
    ///
    /// The operating region holds its boundary (architecture 12.1): the
    /// intervals are given with their end points, and a ray that only
    /// touches the region has an interval of one point. The origin alone
    /// is no interval: a characteristic that the ray leaves at the origin
    /// has `rho_max` = 0 and no interval. Two intervals that the rounding
    /// of their ends cannot tell apart are given as one (architecture
    /// 12.2).
    ///
    /// Every distance is a finite number: each shape that
    /// [`characteristic`] accepts is bounded, with corners, centres and
    /// radii that double precision holds.
    ///
    /// Errors: [`Argument::ThetaDeg`] when the angle of the limit is not
    /// finite, [`Argument::RotationDeg`] when the turn is not.
    pub fn ray_test(&self, ray: TestRay) -> Result<RayTest, DistanceError> {
        Ok(self.tested(ray)?.0)
    }

    /// The bound on the rounding of a distance along a ray
    /// ([`REACH_ROUNDING`]), in the ohms of the characteristic: 16 units in
    /// the last place of the largest distance from the origin of what the
    /// shape is drawn from. That is the extent of the shape as set; for a
    /// lens it is the farthest point of its two circles, whose centres and
    /// radii a crossing is formed from and which are 29 times the length
    /// of the lens at a comparator angle of 1 degree. For the crossing
    /// with an edge of a polygon it is divided by the sine of the angle
    /// between ray and edge (`geom::polygon_on_ray`).
    pub(super) fn reach_rounding(&self) -> f64 {
        let drawn_from = match &self.shape {
            Shape::Round {
                kind: Round::Lens,
                discs,
                ..
            } => discs
                .iter()
                .map(|disc| disc.center().norm() + disc.radius())
                .fold(self.extent, f64::max),
            _ => self.extent,
        };
        REACH_ROUNDING * drawn_from
    }

    /// The comparison of architecture 12.2 step 3 for the limit `limit`
    /// (`|Z_lim|`, in the ohms of the characteristic) on the ray `ray` (as
    /// for [`Characteristic::ray_test`]), by the rule of architecture 10.2:
    ///
    /// ```text
    /// rho_upper      = the largest distance of the set `O` with every
    ///                  crossing moved outward by the bound on its rounding:
    ///                  16 units in the last place of the largest distance
    ///                  from the origin of the shape as set (for a lens: of
    ///                  the two circles it is cut from), divided for an edge
    ///                  of a polygon by the sine of the angle between ray
    ///                  and edge, up to the end of the edge
    /// margin_percent = 100 x (|Z_lim| - rho_upper) / |Z_lim|,
    ///                  0 when smaller than 1e-10 in magnitude
    /// met            = margin_percent > 0
    /// ```
    ///
    /// A reach equal to the limit, or within one part in `10^12` of it, is
    /// not met. The comparison is that of `calc::compare`, which the whole
    /// engine shares, for a value that must be below its limit; this is
    /// the one place of the kernel where a reach and a limit are compared,
    /// and no other tolerance is applied anywhere.
    ///
    /// The reach is compared at the upper end of the rounding of a
    /// distance along the ray ([`REACH_ROUNDING`], architecture 12.2,
    /// "What double precision cannot tell"), also where the ray meets
    /// nothing and `rho_max` is 0: the rounding of the coordinates of the
    /// shape cannot make a reach pass that exact arithmetic on the entered
    /// values would not. `rho_upper` is never less than `rho_max` with the
    /// plain bound added; it is returned as `reach_compared`. `ray.reach`
    /// stays the distance as computed.
    ///
    /// Errors: [`Argument::ThetaDeg`] and [`Argument::RotationDeg`] as for
    /// [`Characteristic::ray_test`]; [`Argument::Limit`] when the limit is
    /// not finite, not greater than zero or outside `1e-50` to `1e50` ohms.
    pub fn compare_with_limit(
        &self,
        ray: TestRay,
        limit: f64,
    ) -> Result<LimitComparison, DistanceError> {
        let limit = checked_magnitude(limit, Argument::Limit)?;
        let (ray, outer) = self.tested(ray)?;
        let farthest = outer.last().map_or(0.0, |span| span.1);
        let upper = farthest.max(ray.reach + self.reach_rounding());
        let outcome = compare(Requirement::Below, upper, limit)?;
        // from <= limit <= to, with "equal" as architecture 10.2 has it and
        // each end taken as far out as its rounding allows.
        let operates_at_limit =
            (outer.iter()).any(|(from, to)| !is_above(*from, limit) && is_at_least(*to, limit));
        Ok(LimitComparison {
            ray,
            reach_compared: upper,
            margin_percent: outcome.margin_percent,
            met: outcome.met,
            operates_at_limit,
        })
    }

    /// The axis and the reverse reach `o` of a `mho` that contains the
    /// origin, for which architecture 12.2 reports `Limit.maxReachAtMta`
    /// and architecture 10.2 `Limit.inSettingUnit`. A circle through the
    /// origin contains it, also when its other end lies behind the origin
    /// (`Z_F` = 0).
    fn mho_around_origin(&self) -> Option<(&Axis, f64)> {
        match &self.shape {
            Shape::Round {
                kind: Round::Mho,
                axis,
                zf,
                zr,
                ..
            } if *zr <= 0.0 && *zf >= 0.0 => Some((axis, -zr + 0.0)),
            _ => None,
        }
    }

    /// `Limit.maxReachAtMta` of architecture 12.2 for a `mho` that contains
    /// the origin: the largest forward reach for which the circle alone,
    /// without blinders and load encroachment, would meet every limit of
    /// `limits`. Every forward reach below the value meets them; the value
    /// itself does not. On one ray, with `z = |Z_lim|`, `o` the reverse
    /// reach (0 through the origin) and `d` the angle between the line at
    /// the maximum torque angle and the ray:
    ///
    /// ```text
    /// max forward reach at MTA = z x (z + o cos d) / (z cos d + o)
    /// ```
    ///
    /// It is the forward reach at which the circle on the diameter from
    /// `Z_R` (kept as set) to `Z_F` passes through the limit point.
    ///
    /// - `limits`: the limit with the ray of its test, one entry for each
    ///   orientation that is tested (architecture 12.1): as entered,
    ///   reversed, both for an element without a stated direction.
    ///
    /// The three cases of architecture 12.2 on a ray:
    /// 1. `z + o cos d > 0` and `z cos d + o > 0`: the value of the formula.
    /// 2. `z + o cos d > 0` and `z cos d + o <= 0`: every forward reach
    ///    meets the limit on this ray, which sets no bound.
    /// 3. Otherwise the reverse reach alone reaches the limit: no forward
    ///    reach meets it.
    ///
    /// The result is the smallest value of the rays. `None`, as
    /// architecture 12.2 has it: the shape is not `mho`, the circle does
    /// not contain the origin, `limits` is empty, case 3 holds on a ray, or
    /// no ray sets a bound. A value beyond double precision (a reverse
    /// reach next to the smallest double under a ray at 90 degrees from the
    /// maximum torque angle) sets no bound either. The comparison of
    /// [`Characteristic::compare_with_limit`] decides the option in every
    /// case.
    ///
    /// Errors: [`Argument::ThetaDeg`] and [`Argument::RotationDeg`] when
    /// an angle of a ray is not finite; [`Argument::Limit`] when a limit
    /// is not finite, not greater than zero or outside `1e-50` to `1e50`
    /// ohms.
    pub fn max_reach_at_mta(&self, limits: &[LimitOnRay]) -> Result<Option<f64>, DistanceError> {
        let mut rays = Vec::with_capacity(limits.len());
        for entry in limits {
            let z = checked_magnitude(entry.limit, Argument::Limit)?;
            rays.push((z, checked_ray(entry.ray)?));
        }
        let Some((axis, o)) = self.mho_around_origin() else {
            return Ok(None);
        };
        let mut smallest: Option<f64> = None;
        for (z, ray) in rays {
            let (_, cos_d) = ray.angle_to(axis);
            let numerator = z + o * cos_d;
            let denominator = z * cos_d + o;
            if numerator <= 0.0 {
                return Ok(None);
            }
            if denominator <= 0.0 {
                continue;
            }
            let reach = z * numerator / denominator;
            if reach.is_finite() {
                smallest = Some(smallest.map_or(reach, |least| least.min(reach)));
            }
        }
        Ok(smallest)
    }

    /// The question of architecture 12.3 for the limit `limit` on the ray
    /// `ray` (as for [`Characteristic::ray_test`]): true when the shape is
    /// `quadrilateral` or `polygon`, or when the plain circle, the circle
    /// whose diameter runs from the origin to `Z_F`, would not meet the
    /// limit. Its reach along the ray is `zf x cos(MTA - theta)` where
    /// that is greater than 0 and 0 otherwise, `zf` being the signed
    /// position of `Z_F` on the line at the maximum torque angle, the one
    /// the characteristic itself is drawn from (architecture 12.1), and
    /// `theta` the angle of the ray on the characteristic as entered; it
    /// is compared by the rule of architecture 10.2.
    /// `characteristic-reshaped` is raised when this is true for the
    /// governing option and that option is met.
    ///
    /// Errors: [`Argument::ThetaDeg`] and [`Argument::RotationDeg`] when
    /// an angle of the ray is not finite; [`Argument::Limit`] when the
    /// limit is not finite, not greater than zero or outside `1e-50` to
    /// `1e50` ohms.
    pub fn is_reshaped(&self, ray: TestRay, limit: f64) -> Result<bool, DistanceError> {
        let limit = checked_magnitude(limit, Argument::Limit)?;
        let ray = checked_ray(ray)?;
        match &self.shape {
            Shape::Quadrilateral { .. } | Shape::Polygon(_) => Ok(true),
            Shape::Round { axis, zf, .. } => {
                let (_, cos_d) = ray.angle_to(axis);
                // At the upper end of its rounding, like the reach of the
                // element itself.
                let plain_reach = (zf * cos_d).max(0.0) + REACH_ROUNDING * zf.abs();
                Ok(!is_below(plain_reach, limit))
            }
        }
    }
}

/// `Limit.inSettingUnit` of architecture 10.2 for a distance element: the
/// largest value of `reach`, at `decimals` decimals, for which every limit
/// of `limits` is met, with the offset, the angles and every other setting
/// as entered. It is found by making the comparison of
/// [`Characteristic::compare_with_limit`] for one value after another;
/// nothing is added to a limit and no step of the relay is assumed.
///
/// - `settings`: the element as entered, in the unit of its settings.
/// - `factor`: what a length in that unit is multiplied by to give the
///   ohms of the limits (as for [`characteristic`]).
/// - `decimals`: the decimals of architecture 17.4 for the unit of the
///   setting (3 for `secondaryOhms`, 4 for `primaryOhms`, 5 for `perUnit`,
///   2 for `percent`).
/// - `limits`: the limit of the option in every configuration evaluated
///   for it, each with the ray of its test. An element tested in both
///   orientations (architecture 12.1, `nonDirectional`) gives two entries
///   per configuration.
///
/// The result is in the unit of the settings: a whole number of steps of
/// `10^-decimals`, as the double nearest to it. A reach equal to it meets
/// every limit; one step more does not.
///
/// `None`, as architecture 10.2 has it, for every characteristic that is
/// not a `mho` containing the origin. Also `None` when no single number is
/// the requirement: `limits` is empty, the smallest step already fails
/// (the reverse reach alone reaches a limit), or every reach up to the
/// largest one of architecture 19.3 meets the limits (blinders, load
/// encroachment or the direction of the ray keep the element from reaching
/// them).
///
/// Errors: those of [`characteristic`] for the element as entered;
/// [`Argument::ThetaDeg`], [`Argument::RotationDeg`] and
/// [`Argument::Limit`] for an entry of `limits` that cannot be used;
/// [`Argument::Decimals`] when `decimals` is above 6.
pub fn reach_bound(
    settings: &DistanceSettings,
    factor: f64,
    decimals: u32,
    limits: &[LimitOnRay],
) -> Result<Option<f64>, DistanceError> {
    if decimals > MAX_DECIMALS {
        return Err(DistanceError::Argument {
            argument: Argument::Decimals,
            problem: ArgumentProblem::NotRepresentable,
        });
    }
    let entered = characteristic(settings, factor)?;
    for entry in limits {
        checked_ray(entry.ray)?;
        checked_magnitude(entry.limit, Argument::Limit)?;
    }
    if entered.mho_around_origin().is_none() || limits.is_empty() {
        return Ok(None);
    }
    // 10^decimals by multiplication: exact, and the same on every platform.
    let steps_per_unit = (0..decimals).fold(1.0, |power, _| power * 10.0);
    // The largest reach of architecture 19.3 as a count of steps.
    let largest = (REACH_RANGE.1 * steps_per_unit) as u64;
    // Whether a reach of `steps` steps meets every limit; `None` when the
    // comparison cannot be made for it.
    let meets = |steps: u64| -> Option<bool> {
        let mut candidate = settings.clone();
        candidate.reach = Some(steps as f64 / steps_per_unit);
        let built = characteristic(&candidate, factor).ok()?;
        for entry in limits {
            if !built.compare_with_limit(entry.ray, entry.limit).ok()?.met {
                return Some(false);
            }
        }
        Some(true)
    };
    // The circles for a larger reach contain those for a smaller one, so
    // the reaches that meet the limits are those up to one value. Double
    // the count of steps until one fails, then halve the gap. The doubling
    // ends at the largest reach of architecture 19.3.
    let mut met = 0;
    let mut failed = 1;
    loop {
        let Some(ok) = meets(failed) else {
            return Ok(None);
        };
        if !ok {
            break;
        }
        if failed == largest {
            return Ok(None);
        }
        met = failed;
        failed = (failed * 2).min(largest);
    }
    while failed - met > 1 {
        let middle = met + (failed - met) / 2;
        let Some(ok) = meets(middle) else {
            return Ok(None);
        };
        if ok {
            met = middle;
        } else {
            failed = middle;
        }
    }
    if met == 0 {
        return Ok(None);
    }
    Ok(Some(met as f64 / steps_per_unit))
}
