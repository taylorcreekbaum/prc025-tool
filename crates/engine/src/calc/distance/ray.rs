//! The test along a ray (architecture 12.2), the limit comparison
//! (architecture 10.2), the largest reach at the maximum torque angle
//! (architecture 12.2) and the comparison with the plain circle
//! (architecture 12.3).

use super::build::Shape;
use super::geom::{intersect, norm_deg, polygon_inside_or_on, polygon_on_ray, union, unit, Span};
use super::{
    Argument, ArgumentProblem, Characteristic, DistanceError, LimitComparison, LoadRegionGeometry,
    MaxReachAtMta, PlainMho, Point, RayTest, ReshapedComparison, ShapeGeometry, ANGLE_TOL_DEG,
    MAX_OHMS, MIN_OHMS,
};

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
    } else if !(MIN_OHMS..=MAX_OHMS).contains(&value) {
        ArgumentProblem::OutOfSupportedRange
    } else {
        return Ok(value);
    };
    Err(DistanceError::Argument { argument, problem })
}

/// Spans cleaned for a result: values within `tol` of zero become zero,
/// gaps of at most `tol` are closed, and what is left is split into
/// intervals longer than `tol` and touch points away from the origin.
fn clean(spans: &[Span], tol: f64) -> (Vec<[f64; 2]>, Vec<f64>) {
    let snap = |v: f64| if v.abs() <= tol { 0.0 } else { v };
    let mut merged: Vec<Span> = Vec::with_capacity(spans.len());
    for &(lo, hi) in spans {
        let (lo, hi) = (snap(lo), snap(hi));
        match merged.last_mut() {
            Some(last) if lo - last.1 <= tol => {
                if hi > last.1 {
                    last.1 = hi;
                }
            }
            _ => merged.push((lo, hi)),
        }
    }
    let mut intervals = Vec::new();
    let mut touch_points = Vec::new();
    for (lo, hi) in merged {
        if hi - lo > tol {
            intervals.push([lo, hi]);
        } else if hi > 0.0 {
            touch_points.push(hi);
        }
    }
    (intervals, touch_points)
}

impl Characteristic {
    /// The part of the ray in the closure of the shape as set.
    fn shape_spans(&self, u: Point, tol: f64) -> Vec<Span> {
        match &self.shape {
            Shape::Discs { discs, all } => {
                let mut spans: Option<Vec<Span>> = None;
                for disc in discs {
                    let one: Vec<Span> = disc.on_ray(u, tol).into_iter().collect();
                    spans = Some(match spans {
                        None => one,
                        Some(so_far) if *all => intersect(&so_far, &one),
                        Some(so_far) => union(&so_far, &one),
                    });
                }
                spans.unwrap_or_default()
            }
            Shape::Strips { reactance, sides } => {
                match (reactance.on_ray(u, tol), sides.on_ray(u, tol)) {
                    (Some(a), Some(b)) => intersect(&[a], &[b]),
                    _ => Vec::new(),
                }
            }
            Shape::Polygon(pts) => polygon_on_ray(pts, u, tol),
        }
    }

    /// Distance from which the ray at `theta` (degrees, in (-180, 180]) is
    /// strictly inside the angle limits of the load region, where the
    /// element is blocked from that distance outward.
    fn load_region_from(&self, theta: f64, u: Point) -> Option<f64> {
        match self.load? {
            LoadRegionGeometry::ImpedanceArc {
                reach,
                positive_angle_deg,
                negative_angle_deg,
            } => (theta > negative_angle_deg + ANGLE_TOL_DEG
                && theta < positive_angle_deg - ANGLE_TOL_DEG)
                .then_some(reach),
            // R > resistive_reach along the ray: rho cos(theta) >
            // resistive_reach. cos(theta) > 0 because |theta| < angle < 90.
            LoadRegionGeometry::ResistiveReach {
                resistive_reach,
                angle_deg,
            } => (theta.abs() < angle_deg - ANGLE_TOL_DEG).then(|| resistive_reach / u.r),
        }
    }

    /// The test of architecture 12.2, steps 1 and 2, along the ray at
    /// `theta_deg` degrees from the +R axis: the set `O` of distances from
    /// the origin, in relay ohms, at which the element operates, and its
    /// largest value `rho_max`.
    ///
    /// `O` is computed from the crossings of the ray with each boundary:
    /// the roots of a quadratic for every circle, the quotient of two
    /// scalar products for every straight line, the angle limits and the
    /// reach of the load region. Nothing is sampled. The ray is in the
    /// plane of the characteristic as entered: for the reversed orientation
    /// of architecture 12.1 pass `theta_deg + 180`.
    ///
    /// Boundary points count as operating (module documentation,
    /// "Boundaries").
    ///
    /// Errors: [`Argument::ThetaDeg`] when `theta_deg` is not finite.
    pub fn ray_test(&self, theta_deg: f64) -> Result<RayTest, DistanceError> {
        let theta = norm_deg(checked_angle(theta_deg, Argument::ThetaDeg)?);
        let u = unit(theta);
        let tol = self.tol();

        let shape = self.shape_spans(u, tol);
        let mut spans = shape.clone();
        let mut blinder_exit = None;
        if let Some(pair) = &self.blinders {
            match pair.strip.on_ray(u, tol) {
                Some((lo, hi)) => {
                    spans = intersect(&spans, &[(lo, hi)]);
                    if hi.is_finite() {
                        blinder_exit = Some(hi);
                    }
                }
                None => spans.clear(),
            }
        }
        let load_region_from = self.load_region_from(theta, u);
        if let Some(from) = load_region_from {
            spans = intersect(&spans, &[(0.0, from)]);
        }

        let (shape_intervals, _) = clean(&shape, tol);
        let (intervals, touch_points) = clean(&spans, tol);
        let reach = intervals
            .iter()
            .map(|i| i[1])
            .chain(touch_points.iter().copied())
            .fold(0.0, f64::max);

        let finite = |list: &[[f64; 2]]| list.iter().all(|i| i[0].is_finite() && i[1].is_finite());
        let all_finite = finite(&shape_intervals)
            && finite(&intervals)
            && touch_points.iter().all(|t| t.is_finite())
            && blinder_exit.is_none_or(f64::is_finite)
            && load_region_from.is_none_or(f64::is_finite);
        if !all_finite {
            // Every shape is bounded, so this is not reached; it keeps the
            // promise that no result holds an infinity.
            return Err(DistanceError::Argument {
                argument: Argument::ThetaDeg,
                problem: ArgumentProblem::OutOfSupportedRange,
            });
        }
        Ok(RayTest {
            theta_deg,
            shape_intervals,
            blinder_exit,
            load_region_from,
            intervals,
            touch_points,
            reach,
        })
    }

    /// The comparison of architecture 12.2 step 3 for the limit `limit`
    /// (`|Z_lim|` in relay ohms, converted by the caller through the
    /// installed ratios) at the angle `theta_deg` (degrees), with the
    /// margin of architecture 10.2:
    ///
    /// ```text
    /// met            = rho_max < |Z_lim|          (strict)
    /// margin_percent = 100 x (|Z_lim| - rho_max) / |Z_lim|
    /// ```
    ///
    /// Errors: [`Argument::ThetaDeg`] when the angle is not finite;
    /// [`Argument::Limit`] when the limit is not finite, not greater than
    /// zero or outside [`MIN_OHMS`] to [`MAX_OHMS`].
    pub fn compare_with_limit(
        &self,
        theta_deg: f64,
        limit: f64,
    ) -> Result<LimitComparison, DistanceError> {
        let limit = checked_magnitude(limit, Argument::Limit)?;
        let ray = self.ray_test(theta_deg)?;
        let met = ray.reach < limit;
        let margin_percent = 100.0 * (limit - ray.reach) / limit;
        let operates_at_limit = ray.intervals.iter().any(|i| i[0] <= limit && limit <= i[1])
            || ray.touch_points.contains(&limit);
        if !margin_percent.is_finite() {
            return Err(DistanceError::Argument {
                argument: Argument::Limit,
                problem: ArgumentProblem::OutOfSupportedRange,
            });
        }
        Ok(LimitComparison {
            limit,
            ray,
            met,
            margin_percent,
            operates_at_limit,
        })
    }

    /// `Limit.maxReachAtMta` of architecture 12.2 for the limit `limit`
    /// (`z = |Z_lim|`, relay ohms) at the angle `theta_deg` (degrees), for
    /// a `mho` that contains the origin:
    ///
    /// ```text
    /// max forward reach at MTA = z x (z + o cos d) / (z cos d + o)
    /// ```
    ///
    /// with `d = MTA - theta` and `o` the reverse reach (0 through the
    /// origin, where the formula is the standard's `z / cos(MTA - theta)`).
    /// It is the forward reach at which the circle on the diameter from
    /// `Z_R` (kept as set) to `Z_F` passes through the limit point:
    /// `(Z_lim - Z_F) . (Z_lim - Z_R) = 0`.
    ///
    /// RULE-GAP (architecture 12.2): the formula has no finite positive
    /// value when `z cos d + o <= 0` or `z + o cos d <= 0`, and the rule
    /// does not say what is reported then. The kernel reports which of the
    /// two cases applies ([`MaxReachAtMta::AnyReach`],
    /// [`MaxReachAtMta::NoReach`]) instead of a number. The rule is also
    /// silent on blinders and load encroachment: the value is that of the
    /// circle alone.
    ///
    /// Errors: as [`Characteristic::compare_with_limit`].
    pub fn max_reach_at_mta(
        &self,
        theta_deg: f64,
        limit: f64,
    ) -> Result<MaxReachAtMta, DistanceError> {
        let z = checked_magnitude(limit, Argument::Limit)?;
        let theta = checked_angle(theta_deg, Argument::ThetaDeg)?;
        let ShapeGeometry::Mho {
            mta_deg,
            reverse_reach,
            contains_origin: true,
            ..
        } = self.geometry
        else {
            return Ok(MaxReachAtMta::NotReported);
        };
        let delta_deg = norm_deg(mta_deg - norm_deg(theta));
        let cos_d = unit(delta_deg).r;
        let o = reverse_reach;
        let denominator = z * cos_d + o;
        let numerator = z + o * cos_d;
        if denominator < 0.0 || (denominator == 0.0 && numerator > 0.0) {
            return Ok(MaxReachAtMta::AnyReach);
        }
        if numerator <= 0.0 {
            // Includes the limit point exactly at Z_R (both terms zero),
            // which lies on every circle.
            return Ok(MaxReachAtMta::NoReach);
        }
        let reach = z * numerator / denominator;
        if !reach.is_finite() {
            // The limit point lies so close to the line through Z_R that
            // the reach exceeds the range of double precision.
            return Ok(MaxReachAtMta::AnyReach);
        }
        Ok(MaxReachAtMta::Reach {
            reach,
            reverse_reach: o,
            delta_deg,
        })
    }

    /// The comparison of architecture 12.3 for the limit `limit` (relay
    /// ohms) at the angle `theta_deg` (degrees): whether a mho circle
    /// through the origin with the same forward reach and angle, without
    /// blinders and load encroachment, would meet the limit. Its reach
    /// along the ray is `max(0, forward reach x cos(MTA - theta))`.
    ///
    /// RULE-GAP (architecture 12.3): "the same forward reach" is not
    /// defined when `Z_F` lies behind the origin (form `diameterAndOffset`
    /// with `offset + reach <= 0`). The circle on the diameter from the
    /// origin to `Z_F` is used in every case, which is the formula above
    /// with a negative forward reach.
    ///
    /// Errors: as [`Characteristic::compare_with_limit`].
    pub fn reshaped_comparison(
        &self,
        theta_deg: f64,
        limit: f64,
    ) -> Result<ReshapedComparison, DistanceError> {
        let limit = checked_magnitude(limit, Argument::Limit)?;
        let theta = checked_angle(theta_deg, Argument::ThetaDeg)?;
        let (mta_deg, forward_reach) = match self.geometry {
            ShapeGeometry::Mho {
                mta_deg,
                forward_reach,
                ..
            }
            | ShapeGeometry::Lens {
                mta_deg,
                forward_reach,
                ..
            } => (mta_deg, forward_reach),
            ShapeGeometry::Quadrilateral { .. } | ShapeGeometry::Polygon { .. } => {
                return Ok(ReshapedComparison {
                    plain_mho: None,
                    reshaped: true,
                });
            }
        };
        let cos_d = unit(mta_deg - norm_deg(theta)).r;
        let reach_at_load_angle = (forward_reach * cos_d).max(0.0);
        let met = reach_at_load_angle < limit;
        let margin_percent = 100.0 * (limit - reach_at_load_angle) / limit;
        if !margin_percent.is_finite() {
            return Err(DistanceError::Argument {
                argument: Argument::Limit,
                problem: ArgumentProblem::OutOfSupportedRange,
            });
        }
        Ok(ReshapedComparison {
            plain_mho: Some(PlainMho {
                forward_reach,
                mta_deg,
                reach_at_load_angle,
                met,
                margin_percent,
            }),
            reshaped: !met,
        })
    }

    /// Whether the element operates at the point `point` (relay ohms, in
    /// the plane of the characteristic as entered): inside the shape,
    /// between the blinders and not in the load region (architecture
    /// 12.1). Points on a boundary, within the length tolerance, count as
    /// operating (module documentation, "Boundaries"), so that the answer
    /// agrees with [`Characteristic::ray_test`] along the ray through the
    /// point.
    ///
    /// Errors: [`Argument::Point`] when a coordinate is not finite.
    pub fn contains(&self, point: Point) -> Result<bool, DistanceError> {
        if !point.is_finite() {
            return Err(DistanceError::Argument {
                argument: Argument::Point,
                problem: ArgumentProblem::NotFinite,
            });
        }
        let tol = self.tol();
        // No point of the shape lies farther out than its extent; this also
        // keeps squares of very large coordinates out of the tests below.
        if point.norm() > self.extent + tol {
            return Ok(false);
        }
        let in_shape = match &self.shape {
            Shape::Discs { discs, all } => {
                if *all {
                    discs.iter().all(|d| d.inside_or_on(point, tol))
                } else {
                    discs.iter().any(|d| d.inside_or_on(point, tol))
                }
            }
            Shape::Strips { reactance, sides } => {
                reactance.inside_or_on(point, tol) && sides.inside_or_on(point, tol)
            }
            Shape::Polygon(pts) => polygon_inside_or_on(pts, point, tol),
        };
        let between_blinders = self
            .blinders
            .is_none_or(|pair| pair.strip.inside_or_on(point, tol));
        Ok(in_shape && between_blinders && !self.strictly_in_load_region(point, tol))
    }

    /// Inside the load region and farther than the tolerances from its
    /// boundary.
    fn strictly_in_load_region(&self, point: Point, tol: f64) -> bool {
        let arg = point.arg_deg();
        match self.load {
            None => false,
            Some(LoadRegionGeometry::ImpedanceArc {
                reach,
                positive_angle_deg,
                negative_angle_deg,
            }) => {
                point.norm() > reach + tol
                    && arg > negative_angle_deg + ANGLE_TOL_DEG
                    && arg < positive_angle_deg - ANGLE_TOL_DEG
            }
            Some(LoadRegionGeometry::ResistiveReach {
                resistive_reach,
                angle_deg,
            }) => point.r > resistive_reach + tol && arg.abs() < angle_deg - ANGLE_TOL_DEG,
        }
    }

    /// Membership exactly as architecture 12.1 writes it, with strict
    /// inequalities for the shape and the blinders and the closed angle
    /// range of the load region, without tolerance. Used where points are
    /// tested away from every boundary (outline of the region).
    pub(super) fn inside_as_written(&self, p: Point) -> bool {
        self.inside_shape_as_written(p)
            && self.blinders.is_none_or(|pair| pair.strip.inside(p))
            && !self.in_load_region_as_written(p)
    }

    /// The shape as set alone, with strict inequalities.
    pub(super) fn inside_shape_as_written(&self, p: Point) -> bool {
        match &self.shape {
            Shape::Discs { discs, all } => {
                if *all {
                    discs.iter().all(|d| d.inside(p))
                } else {
                    discs.iter().any(|d| d.inside(p))
                }
            }
            Shape::Strips { reactance, sides } => reactance.inside(p) && sides.inside(p),
            Shape::Polygon(pts) => super::geom::polygon_inside(pts, p),
        }
    }

    fn in_load_region_as_written(&self, p: Point) -> bool {
        let arg = p.arg_deg();
        match self.load {
            None => false,
            Some(LoadRegionGeometry::ImpedanceArc {
                reach,
                positive_angle_deg,
                negative_angle_deg,
            }) => p.norm() > reach && negative_angle_deg <= arg && arg <= positive_angle_deg,
            Some(LoadRegionGeometry::ResistiveReach {
                resistive_reach,
                angle_deg,
            }) => p.r > resistive_reach && arg.abs() <= angle_deg,
        }
    }
}
