//! The test along a ray (architecture 12.2), the comparison with a limit
//! (architecture 10.2), the largest reach at the maximum torque angle
//! (architecture 12.2), the bound on the reach setting (architecture 10.2)
//! and the comparison with the plain circle (architecture 12.3).

use super::build::{characteristic, representable, scaled_settings, Round, Shape};
use super::geom::{intersect, polygon_on_ray, union, Axis, Ray, Span};
use super::{
    Argument, ArgumentProblem, Characteristic, DistanceError, LimitComparison, LimitOnRay, RayTest,
};
use crate::model::DistanceSettings;

/// A margin whose magnitude is smaller than this, in percent, is 0: the
/// setting equals its limit (architecture 10.2).
const EQUAL_BELOW_PERCENT: f64 = 1.0e-10;

/// Most decimals of a bound: with more, a power of ten or a count of steps
/// would no longer be an exact double.
const MAX_DECIMALS: u32 = 15;

/// Largest count of steps the search of [`reach_bound`] goes to.
const MAX_STEPS: u64 = 1_000_000_000_000_000;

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

/// Checks an impedance magnitude that must be greater than zero.
pub(super) fn checked_magnitude(value: f64, argument: Argument) -> Result<f64, DistanceError> {
    let problem = if !value.is_finite() {
        ArgumentProblem::NotFinite
    } else if value <= 0.0 {
        ArgumentProblem::NotPositive
    } else if !representable(value) {
        ArgumentProblem::NotRepresentable
    } else {
        return Ok(value);
    };
    Err(DistanceError::Argument { argument, problem })
}

/// The margin of architecture 10.2 for a reach that must be less than a
/// limit, percent: `100 x (limit - reach) / limit`, and exactly 0 when its
/// magnitude is smaller than `1e-10`. The reach meets the limit when the
/// margin is greater than 0.
///
/// This is the one place of the kernel where a reach and a limit are
/// compared; no other tolerance is applied anywhere.
///
/// Errors: [`Argument::Limit`] when the margin is not a finite number.
pub(super) fn margin_percent(limit: f64, reach: f64) -> Result<f64, DistanceError> {
    let margin = 100.0 * (limit - reach) / limit;
    if !margin.is_finite() {
        Err(DistanceError::Argument {
            argument: Argument::Limit,
            problem: ArgumentProblem::NotRepresentable,
        })
    } else if margin.abs() < EQUAL_BELOW_PERCENT {
        Ok(0.0)
    } else {
        Ok(margin)
    }
}

impl Characteristic {
    /// The part of the ray in the shape as set, its boundary included.
    pub(super) fn shape_spans(&self, ray: &Ray) -> Vec<Span> {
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
                spans.unwrap_or_default()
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
                intersect(&[band], &[sides.on_ray(ray.u)])
            }
            Shape::Polygon(pts) => polygon_on_ray(pts, ray.u),
        }
    }

    /// The part of the ray on which the element operates: in the shape,
    /// between the blinders, not in the load region.
    pub(super) fn spans(&self, ray: &Ray) -> Vec<Span> {
        let mut spans = self.shape_spans(ray);
        if let Some(strip) = &self.blinders {
            spans = intersect(&spans, &[strip.on_ray(ray.u)]);
        }
        if let Some(from) = self.load.as_ref().and_then(|load| load.blocks_from(ray)) {
            spans = intersect(&spans, &[(0.0, from)]);
        }
        spans
    }

    /// The test of architecture 12.2, steps 1 and 2, along the ray at
    /// `theta_deg` degrees from the +R axis: the set `O` of distances from
    /// the origin at which the element operates, and its largest value
    /// `rho_max`.
    ///
    /// `O` is computed from the crossings of the ray with each boundary:
    /// the roots of a quadratic for every circle, a quotient for every
    /// straight line, the angle limits and the reach of the load region.
    /// Nothing is sampled and nothing is compared with a tolerance. The ray
    /// is in the plane of the characteristic as entered: for the reversed
    /// orientation of architecture 12.1 pass `theta_deg - 180`.
    ///
    /// Boundary points of the shape and of the blinders count (module
    /// documentation, "Boundaries"). The origin alone is no interval: a
    /// characteristic that the ray leaves at the origin has `rho_max` = 0
    /// and no interval.
    ///
    /// Errors: [`Argument::ThetaDeg`] when `theta_deg` is not finite, or
    /// when a distance along the ray is not a finite number.
    pub fn ray_test(&self, theta_deg: f64) -> Result<RayTest, DistanceError> {
        let theta = checked_angle(theta_deg, Argument::ThetaDeg)?;
        let spans = self.spans(&Ray::at(theta));
        if spans.iter().any(|s| !s.1.is_finite()) {
            // Every shape is bounded; only a circle too large for double
            // precision gets here.
            return Err(DistanceError::Argument {
                argument: Argument::ThetaDeg,
                problem: ArgumentProblem::NotRepresentable,
            });
        }
        let intervals: Vec<[f64; 2]> = spans
            .iter()
            .filter(|s| s.1 > 0.0)
            .map(|s| [s.0, s.1])
            .collect();
        let reach = intervals.last().map_or(0.0, |last| last[1]);
        Ok(RayTest { intervals, reach })
    }

    /// The comparison of architecture 12.2 step 3 for the limit `limit`
    /// (`|Z_lim|`, in the ohms of the characteristic) at the angle
    /// `theta_deg` (degrees), by the rule of architecture 10.2:
    ///
    /// ```text
    /// margin_percent = 100 x (|Z_lim| - rho_max) / |Z_lim|,
    ///                  0 when smaller than 1e-10 in magnitude
    /// met            = margin_percent > 0
    /// ```
    ///
    /// A reach equal to the limit, or within one part in `10^12` of it, is
    /// not met.
    ///
    /// Errors: [`Argument::ThetaDeg`] as for [`Characteristic::ray_test`];
    /// [`Argument::Limit`] when the limit is not finite, not greater than
    /// zero or outside `1e-150` to `1e150` ohms, or the margin is not a
    /// finite number.
    pub fn compare_with_limit(
        &self,
        theta_deg: f64,
        limit: f64,
    ) -> Result<LimitComparison, DistanceError> {
        let limit = checked_magnitude(limit, Argument::Limit)?;
        let ray = self.ray_test(theta_deg)?;
        let margin = margin_percent(limit, ray.reach)?;
        // from <= limit <= to, with "equal" as architecture 10.2 has it.
        let mut operates_at_limit = false;
        for [from, to] in &ray.intervals {
            if margin_percent(limit, *from)? >= 0.0 && margin_percent(limit, *to)? <= 0.0 {
                operates_at_limit = true;
            }
        }
        Ok(LimitComparison {
            ray,
            margin_percent: margin,
            met: margin > 0.0,
            operates_at_limit,
        })
    }

    /// The axis and the reverse reach `o` of a `mho` that contains the
    /// origin (on its circle included), for which architecture 12.2 reports
    /// `Limit.maxReachAtMta` and architecture 10.2 `Limit.inSettingUnit`.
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

    /// `Limit.maxReachAtMta` of architecture 12.2 for the limit `limit`
    /// (`z = |Z_lim|`) at the angle `theta_deg` (degrees), for a `mho` that
    /// contains the origin:
    ///
    /// ```text
    /// max forward reach at MTA = z x (z + o cos d) / (z cos d + o)
    /// ```
    ///
    /// with `d = MTA - theta` and `o` the reverse reach (0 through the
    /// origin). It is the forward reach at which the circle on the diameter
    /// from `Z_R` (kept as set) to `Z_F` passes through the limit point.
    /// Blinders and load encroachment are not part of the formula.
    ///
    /// `None`: the shape is not `mho`, the circle does not contain the
    /// origin, or the formula has no value that is finite and greater than
    /// zero (`z cos d + o <= 0`: no forward reach takes the circle to the
    /// limit point; `z + o cos d <= 0`: the reverse reach alone reaches
    /// it). The rule does not say what is reported in the last case; the
    /// comparison of [`Characteristic::compare_with_limit`] decides the
    /// option either way.
    ///
    /// Errors: [`Argument::ThetaDeg`] when the angle is not finite;
    /// [`Argument::Limit`] when the limit is not finite, not greater than
    /// zero or outside `1e-150` to `1e150` ohms.
    pub fn max_reach_at_mta(
        &self,
        theta_deg: f64,
        limit: f64,
    ) -> Result<Option<f64>, DistanceError> {
        let z = checked_magnitude(limit, Argument::Limit)?;
        let theta = checked_angle(theta_deg, Argument::ThetaDeg)?;
        let Some((axis, o)) = self.mho_around_origin() else {
            return Ok(None);
        };
        let (_, cos_d) = Ray::at(theta).angle_to(axis);
        let numerator = z + o * cos_d;
        let denominator = z * cos_d + o;
        if !(numerator > 0.0 && denominator > 0.0) {
            return Ok(None);
        }
        let reach = z * numerator / denominator;
        Ok(reach.is_finite().then_some(reach))
    }

    /// The question of architecture 12.3 for the limit `limit` at the angle
    /// `theta_deg` (degrees): true when the shape is `quadrilateral` or
    /// `polygon`, or when a mho circle through the origin with the same
    /// forward reach and angle, without blinders and load encroachment,
    /// would not meet the limit. Its reach along the ray is
    /// `forward reach x cos(MTA - theta)`, not below 0, and it is compared
    /// by the rule of architecture 10.2. `characteristic-reshaped` is
    /// raised when this is true for the governing option and that option
    /// is met.
    ///
    /// The forward reach is the position of `Z_F`. Where `Z_F` lies behind
    /// the origin (form `diameterAndOffset` with `offset + reach <= 0`) the
    /// plain circle does not reach along any ray within 90 degrees of the
    /// maximum torque angle; the rule does not define "the same forward
    /// reach" for that case.
    ///
    /// Errors: as [`Characteristic::max_reach_at_mta`], and
    /// [`Argument::Limit`] when the margin is not a finite number.
    pub fn is_reshaped(&self, theta_deg: f64, limit: f64) -> Result<bool, DistanceError> {
        let limit = checked_magnitude(limit, Argument::Limit)?;
        let theta = checked_angle(theta_deg, Argument::ThetaDeg)?;
        match &self.shape {
            Shape::Quadrilateral { .. } | Shape::Polygon(_) => Ok(true),
            Shape::Round { axis, zf, .. } => {
                let (_, cos_d) = Ray::at(theta).angle_to(axis);
                let plain_reach = (zf * cos_d).max(0.0) + 0.0;
                Ok(margin_percent(limit, plain_reach)? <= 0.0)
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
///   ohms of the limits (architecture 11.2; as for [`scaled_settings`]).
/// - `decimals`: the decimals of architecture 17.4 for the unit of the
///   setting (3 for `secondaryOhms`, 4 for `primaryOhms`, 5 for `perUnit`,
///   2 for `percent`).
/// - `limits`: the limit of the option in every configuration evaluated
///   for it, each with the angle of its ray in the plane of the
///   characteristic as entered. An element tested in both orientations
///   (architecture 12.1, `nonDirectional`) gives two entries per
///   configuration.
///
/// The result is in the unit of the settings: a whole number of steps of
/// `10^-decimals`, as the double nearest to it. A reach equal to it meets
/// every limit; one step more does not.
///
/// `None`, as architecture 10.2 has it, for every characteristic that is
/// not a `mho` containing the origin. Also `None` when no single number is
/// the requirement: `limits` is empty, the smallest step already fails
/// (the reverse reach alone reaches a limit), or every reach up to
/// `10^15` steps meets the limits (blinders, load encroachment or the
/// direction of the ray keep the element from reaching them).
///
/// Errors: those of [`scaled_settings`] and [`characteristic`] for the
/// element as entered; [`Argument::ThetaDeg`] and [`Argument::Limit`] for
/// an entry of `limits` that cannot be used; [`Argument::Decimals`] when
/// `decimals` is above 15.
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
    let entered = characteristic(&scaled_settings(settings, factor)?)?;
    for entry in limits {
        checked_angle(entry.theta_deg, Argument::ThetaDeg)?;
        checked_magnitude(entry.limit, Argument::Limit)?;
    }
    if entered.mho_around_origin().is_none() || limits.is_empty() {
        return Ok(None);
    }
    // 10^decimals by multiplication: exact, and the same on every platform.
    let steps_per_unit = (0..decimals).fold(1.0, |power, _| power * 10.0);
    // Whether a reach of `steps` steps meets every limit; `None` when the
    // comparison cannot be made for it.
    let meets = |steps: u64| -> Option<bool> {
        let mut candidate = settings.clone();
        candidate.reach = Some(steps as f64 / steps_per_unit);
        let built = characteristic(&scaled_settings(&candidate, factor).ok()?).ok()?;
        for entry in limits {
            if !built
                .compare_with_limit(entry.theta_deg, entry.limit)
                .ok()?
                .met
            {
                return Some(false);
            }
        }
        Some(true)
    };
    // The circles for a larger reach contain those for a smaller one, so
    // the reaches that meet the limits are those up to one value. Double
    // the count of steps until one fails, then halve the gap.
    let mut met = 0;
    let mut failed = 1;
    loop {
        let Some(ok) = meets(failed) else {
            return Ok(None);
        };
        if !ok {
            break;
        }
        met = failed;
        if failed > MAX_STEPS / 2 {
            return Ok(None);
        }
        failed *= 2;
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
