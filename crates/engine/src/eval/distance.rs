//! Distance elements: the characteristic test. Rules, section 12
//! (`docs/architecture.md`).
//!
//! The characteristic is built and tested by the distance kernel
//! (`calc::distance`) in primary ohms. This layer gives it the settings
//! as entered with the factor of section 11.2, the ray of every limit
//! with its orientation and the turn of a delta CT conversion, and turns
//! every refusal of the kernel into a missing input, an invalid input or
//! a diagnostic. It subtracts no angle (12.2).

use crate::calc::compare::Requirement;
use crate::calc::distance::{
    characteristic, reach_bound, Characteristic, DistanceError, InvalidReason, LimitComparison,
    LimitOnRay, TestRay,
};
use crate::catalog::DiagnosticCode;
use crate::configurations::{quantity, rounded};
use crate::model::{Direction, DistanceSettings};
use crate::result::{
    CharacteristicOrientation, CharacteristicOutcome, MissingKind, ReachInterval, Severity, Unit,
};

use super::comparison::{held_against, margin_step, Compared, Point, Verdict, Work};
use super::fields::{missing_input, Lack};
use super::location::element_ref;
use super::options::step;
use super::settings::{at_relay, EnteredUnit};

/// Where the rules of the test are written.
const REFERENCE: &str = "Design rules, section 12.2";

/// 12.2, "The angle of the load is itself a rounded number": how far on
/// either side of the computed angle the test is repeated, degrees.
pub(super) const ANGLE_ROUNDING_DEG: f64 = 1e-12;

/// The rays of one test (12.2): the ray at the angle of the limit and
/// the two rays `ANGLE_ROUNDING_DEG` on either side of it, in one
/// orientation and with the turn of a delta CT conversion. The first is
/// the ray at the angle itself.
pub(super) fn rays(theta_deg: f64, reversed: bool, turn_deg: f64) -> [TestRay; 3] {
    let ray = |theta_deg: f64| TestRay {
        theta_deg,
        reversed,
        turn_deg,
    };
    [
        ray(theta_deg),
        ray(theta_deg - ANGLE_ROUNDING_DEG),
        ray(theta_deg + ANGLE_ROUNDING_DEG),
    ]
}

/// Why a setting cannot be used, as text.
fn reason_text(reason: InvalidReason) -> String {
    match reason {
        InvalidReason::NotFinite => "is not a finite number".to_string(),
        InvalidReason::OutOfRange {
            min,
            min_inclusive,
            max,
            max_inclusive,
        } => {
            let low = min.map(|min| {
                format!(
                    "{} {min}",
                    if min_inclusive {
                        "at least"
                    } else {
                        "greater than"
                    }
                )
            });
            let high = max.map(|max| {
                format!(
                    "{} {max}",
                    if max_inclusive {
                        "at most"
                    } else {
                        "less than"
                    }
                )
            });
            let bounds: Vec<String> = low.into_iter().chain(high).collect();
            format!(
                "is outside what the characteristic can be built from (it must be {})",
                bounds.join(" and ")
            )
        }
        InvalidReason::PolygonTooFewPoints { entered } => {
            format!("holds {entered} point(s); a polygon needs at least three")
        }
        InvalidReason::PolygonEdgesCross {
            first_edge,
            second_edge,
        } => format!(
            "has edges that cross: the edge from point {} and the edge from point {}",
            first_edge + 1,
            second_edge + 1
        ),
        InvalidReason::PolygonHasNoArea => "encloses no area".to_string(),
        InvalidReason::PolygonEdgesTouch {
            first_edge,
            second_edge,
        } => format!(
            "has edges that touch without crossing: the edge from point {} and the edge from point {}",
            first_edge + 1,
            second_edge + 1
        ),
    }
}

/// What a refusal of the distance kernel means for an option (12.1 and
/// 19.3): a setting that is not entered is a missing input at its path,
/// never read as 0; a setting that cannot be used is `value-out-of-range`
/// (Error) at its field and the option is `invalidInputs`.
fn kernel_lack(work: &mut Work, error: &DistanceError) -> Lack {
    let ask = work.ask;
    let mut lack = Lack::default();
    match error {
        DistanceError::Settings(problems) => {
            for field in &problems.missing {
                let path = field.path();
                lack.add(&Lack::missing(missing_input(
                    element_ref(ask.device, ask.element, &path),
                    MissingKind::Value,
                    "a setting of the distance element",
                    &work.name,
                    format!(
                        "Element {}: {path} is not entered; its characteristic cannot be built without it.",
                        work.name
                    ),
                )));
            }
            for setting in &problems.invalid {
                let path = setting.field.path();
                let text = format!(
                    "Element {}: {path} {}.",
                    work.name,
                    reason_text(setting.reason)
                );
                work.diagnostic(
                    Severity::Error,
                    DiagnosticCode::ValueOutOfRange,
                    format!("{text} It is not used, and no other value is put in its place."),
                    element_ref(ask.device, ask.element, &path),
                );
                lack.add(&Lack::invalid(text));
            }
        }
        DistanceError::Argument { .. } => {
            lack.add(&work.invalid(&format!("the characteristic test cannot be made ({error}).")));
        }
    }
    lack
}

/// The test of one limit in one orientation, on its three rays.
struct Tested {
    orientation: CharacteristicOrientation,
    /// The comparison on the ray at the angle of the limit.
    at_theta: LimitComparison,
    /// The largest reach compared of the three rays.
    reach_compared: f64,
    /// The ray at the angle of the limit.
    ray: TestRay,
    rays: [TestRay; 3],
}

/// The comparison on the ray at the angle of the limit, and the largest
/// reach compared of the three rays of the test (12.2): the angle of the
/// limit is itself a rounded number, and next to a blinder or a side its
/// last place moves the reach by more than the comparison allows for.
pub(crate) fn on_three_rays(
    built: &Characteristic,
    theta: f64,
    limit: f64,
    reversed: bool,
    turn: f64,
) -> Result<(LimitComparison, f64), DistanceError> {
    let [at_angle, below, above] = rays(theta, reversed, turn);
    let at_theta = built.compare_with_limit(at_angle, limit)?;
    let mut reach_compared = at_theta.reach_compared;
    for ray in [below, above] {
        let comparison = built.compare_with_limit(ray, limit)?;
        if comparison.reach_compared > reach_compared {
            reach_compared = comparison.reach_compared;
        }
    }
    Ok((at_theta, reach_compared))
}

fn tested(
    work: &mut Work,
    built: &Characteristic,
    theta: f64,
    limit: f64,
    reversed: bool,
    turn: f64,
) -> Result<Tested, Lack> {
    let rays = rays(theta, reversed, turn);
    let [ray, _, _] = rays;
    let (at_theta, reach_compared) = on_three_rays(built, theta, limit, reversed, turn)
        .map_err(|error| kernel_lack(work, &error))?;
    Ok(Tested {
        orientation: if reversed {
            CharacteristicOrientation::Reversed
        } else {
            CharacteristicOrientation::AsEntered
        },
        at_theta,
        reach_compared,
        ray,
        rays,
    })
}

/// A distance element against the limits of an impedance option (12.1
/// and 12.2): the characteristic through the kernel, the test along the
/// load ray in every orientation that `direction` asks for, the largest
/// reach at `MTA` and the bound on `reach`.
pub(super) fn compare(
    work: &mut Work,
    function: &DistanceSettings,
    points: &[Point],
) -> Result<Compared, Lack> {
    let scale = match work.settings.impedance.clone() {
        Some(scale) => scale,
        None => Err(work.invalid("the conversion of its settings is not formed.")),
    };
    let (scale, unit) = match scale {
        Ok(scale) => scale,
        Err(mut lack) => {
            // Every setting that the characteristic lacks is named with
            // the ratios: the shape is examined in the unit of the
            // settings.
            if let Err(error) = characteristic(function, 1.0) {
                lack.add(&kernel_lack(work, &error));
            }
            return Err(lack);
        }
    };
    let factor = scale.factor();
    let built = characteristic(function, factor).map_err(|error| kernel_lack(work, &error))?;
    let turn = work.settings.turn_deg;
    let orientations: &[bool] = match work.ask.element.direction {
        Direction::TowardTransmission | Direction::TowardAuxiliaryLoad => &[false],
        Direction::TowardGeneration => &[true],
        Direction::NonDirectional => &[false, true],
    };
    if work.ask.element.direction == Direction::TowardGeneration
        && turn == 0.0
        && !built.operates_for_export_when_reversed()
    {
        work.no_export_when_reversed = true;
    }
    if orientations.len() > 1 {
        work.both_orientations = true;
    }

    let mut compared = Compared {
        setting: "reach",
        ..Compared::default()
    };
    let mut every_ray: Vec<LimitOnRay> = Vec::new();
    for point in points {
        let (Some(limit), Some(theta)) = (point.limit(), point.theta()) else {
            return Err(work.invalid("the limit of the option is not formed."));
        };
        // 12.1: the orientation with the larger reach decides, the
        // orientation as entered where the two are equal.
        let mut deciding: Option<Tested> = None;
        let mut own_rays: Vec<LimitOnRay> = Vec::new();
        for reversed in orientations {
            let tested = tested(work, &built, theta, limit, *reversed, turn)?;
            own_rays.extend(tested.rays.iter().map(|ray| LimitOnRay { ray: *ray, limit }));
            let larger = deciding
                .as_ref()
                .is_none_or(|other| tested.reach_compared > other.reach_compared);
            if larger {
                deciding = Some(tested);
            }
        }
        let Some(deciding) = deciding else {
            return Err(work.invalid("the characteristic test cannot be made."));
        };
        let (met, margin) =
            held_against(work, Requirement::Below, deciding.reach_compared, limit)?;
        let reach = deciding.at_theta.ray.reach;
        let to_relay = |primary: f64| quantity(primary / scale.to_primary, Unit::OhmSecondary);
        let reach_text = quantity(reach, Unit::OhmPrimary);
        let compared_text = quantity(deciding.reach_compared, Unit::OhmPrimary);
        let orientation_text = match deciding.orientation {
            CharacteristicOrientation::AsEntered => "as entered",
            CharacteristicOrientation::Reversed => "reversed",
        };
        let mut reach_step = step(
            "rho_max",
            "Largest impedance on the load ray at which the element operates, primary",
            "rho_max = the largest distance of the operating region along the ray at theta",
            format!(
                "characteristic {orientation_text}, ray at {} deg",
                rounded(theta, 2)
            ),
            reach,
            Unit::OhmPrimary,
            REFERENCE,
        );
        reach_step.angle_deg = Some(theta);
        if reach_text.text != compared_text.text {
            reach_step.result = format!(
                "{}; compared at the upper end of its rounding, {}",
                reach_text.text, compared_text.text
            );
        }
        let limit_text = quantity(limit, Unit::OhmPrimary);
        let text = if met {
            format!(
                "Along the load ray the element reaches {}, below the limit of {}.",
                compared_text.text, limit_text.text
            )
        } else {
            format!(
                "Along the load ray the element reaches {}, which is not below the limit of {}.",
                compared_text.text, limit_text.text
            )
        };
        let max_reach = built
            .max_reach_at_mta(&own_rays)
            .map_err(|error| kernel_lack(work, &error))?;
        let reshaped = built
            .is_reshaped(deciding.ray, limit)
            .map_err(|error| kernel_lack(work, &error))?;
        compared.verdicts.push(Verdict {
            met,
            margin,
            steps: vec![
                reach_step,
                margin_step(
                    "margin",
                    "100 x (|Z_lim| - rho_max) / |Z_lim|",
                    &compared_text,
                    &limit_text,
                    margin,
                    met,
                ),
            ],
            secondary: at_relay(limit, &scale, Unit::OhmSecondary),
            max_reach_at_mta: max_reach.map(to_relay),
            characteristic: Some(CharacteristicOutcome {
                operating_intervals: (deciding.at_theta.ray.intervals.iter())
                    .map(|[from, to]| ReachInterval {
                        from: to_relay(*from),
                        to: to_relay(*to),
                    })
                    .collect(),
                reach_at_load_angle: Some(to_relay(reach)),
                orientation: Some(deciding.orientation),
                clearance_percent: None,
                limiting_time_s: None,
                limiting_current: None,
                capability_arithmetic: None,
                capability_vector: None,
                text,
            }),
            reshaped,
            ..Verdict::default()
        });
        every_ray.extend(own_rays);
    }

    // 10.2: the largest `reach` that meets every limit, with the whole
    // characteristic, for a mho whose circle contains the origin.
    let entered_unit = EnteredUnit::Impedance(unit);
    let decimals = entered_unit.decimals(function.reach.unwrap_or(0.0));
    let bound = reach_bound(function, factor, decimals as u32, &every_ray)
        .map_err(|error| kernel_lack(work, &error))?;
    if let Some(bound) = bound {
        compared.in_setting_unit =
            format!("{} {}", rounded(bound, decimals), entered_unit.text());
    }
    Ok(compared)
}
