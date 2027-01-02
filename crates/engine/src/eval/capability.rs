//! Option 5b: the fastest characteristic of an element against the
//! capability of the asynchronous resources behind it. Rules, section 14
//! (`docs/architecture.md`).
//!
//! The time curve, the tolerances, the capability curves and the test
//! itself belong to the curves kernel (`calc::curves`). This layer gives
//! it the pickup in primary amperes, the resources in service in each
//! configuration and the reactive devices behind the element, and turns
//! every refusal into a missing input, an invalid input or the state
//! `notAvailable` (14.4).

use crate::calc::curves::{
    option_5b_test, resolve_capability, summed_capability, FastestCharacteristic,
    ResolvedCapability, ResourceBehind,
};
use crate::configurations::{margin_quantity, quantity};
use crate::model::{
    CapabilitySum, Component, ElementFunction, OvercurrentKind, ProtectionElement, TimeCurve,
};
use crate::result::{CharacteristicOutcome, Unit};

use super::comparison::{Ask, Compared, Point, Verdict, Work};
use super::equipment::{device_mvar, resource_power};
use super::fields::{take, Lack};
use super::options::step;

/// Where the rules of the test are written.
const REFERENCE: &str = "Design rules, section 14.4";

/// The time curve of an element and, for an overcurrent element, its
/// kind (14.1: an instantaneous element without a curve operates in
/// 0 s; a 51V-R and a 51V-C are time elements).
pub(super) fn curve_of(element: &ProtectionElement) -> (Option<&TimeCurve>, Option<OvercurrentKind>) {
    match &element.function {
        ElementFunction::Overcurrent(function) => (function.curve.as_ref(), Some(function.kind)),
        ElementFunction::VoltageRestrained(function) => (function.curve.as_ref(), None),
        ElementFunction::VoltageControlled(function) => (function.curve.as_ref(), None),
        ElementFunction::Distance(_) => (None, None),
    }
}

/// The asynchronous resources among the units in service of a
/// calculation, by position.
fn resources_of(ask: &Ask, point: &Point) -> Vec<usize> {
    (point.in_service.iter().copied())
        .filter(|unit| {
            matches!(
                ask.net.node(*unit).map(|node| &node.component),
                Some(Component::AsyncResource(_))
            )
        })
        .collect()
}

/// 14.4: no asynchronous resource behind the element is in service in
/// this calculation, so there is no capability to test against.
pub(super) fn none_in_service(ask: &Ask, point: &Point) -> bool {
    resources_of(ask, point).is_empty()
}

/// Option 5b (14.4): in every configuration the fastest characteristic
/// of the element (14.2) against the summed capability of the resources
/// in service and the reactive devices behind the element (14.3), with
/// the sum in effect and with the other sum of the choice
/// `capability-sum`.
pub(super) fn compare(work: &mut Work, points: &[Point]) -> Result<Compared, Lack> {
    let ask = work.ask;
    let element = ask.element;

    // 14.4: a configuration without an asynchronous resource in service
    // makes the option `notAvailable`, whatever else is missing.
    let without: Vec<String> = (points.iter())
        .filter(|point| none_in_service(&ask, point))
        .map(|point| {
            if point.detail.configuration_id.is_empty() {
                "its one calculation".to_string()
            } else {
                format!("configuration {}", point.detail.configuration_id)
            }
        })
        .collect();
    if !without.is_empty() {
        return Err(Lack::not_available(format!(
            "Element {}: no asynchronous resource behind the element is in service in {}. Option 5b has no capability to test against there.",
            work.name,
            without.join(", ")
        )));
    }

    let mut lack = Lack::default();
    let pickup = match work.settings.pickup.clone() {
        Some(pickup) => take(pickup, &mut lack),
        None => {
            lack.add(&work.invalid("it has no pickup to test."));
            None
        }
    };
    // The fastest characteristic (14.2). Without a pickup it is examined
    // on a pickup of 1, so that every entry it lacks is named at once.
    let (curve, kind) = curve_of(element);
    let fastest = match FastestCharacteristic::new(
        curve,
        kind,
        pickup.map_or(1.0, |pickup| pickup.primary()),
        element.pickup_tolerance.as_ref(),
        element.time_tolerance.as_ref(),
    ) {
        Ok(fastest) => Some(fastest),
        Err(error) => {
            let other = work.curve_lack(&error, None);
            lack.add(&other);
            None
        }
    };

    // The capability of every resource that is in service in a
    // configuration (14.3), each read once.
    let mut wanted: Vec<usize> = Vec::new();
    for point in points {
        for unit in resources_of(&ask, point) {
            if !wanted.contains(&unit) {
                wanted.push(unit);
            }
        }
    }
    let mut read: Vec<(usize, f64, f64, ResolvedCapability)> = Vec::new();
    for unit in wanted {
        let power = take(
            resource_power(ask.net, ask.specs, unit, &mut work.raised),
            &mut lack,
        );
        let curve = match ask.net.node(unit).map(|node| &node.component) {
            Some(Component::AsyncResource(resource)) => resource.capability_curve.as_ref(),
            _ => None,
        };
        let capability = match resolve_capability(curve) {
            Ok(capability) => Some(capability),
            Err(error) => {
                let other = work.curve_lack(&error, Some(unit));
                lack.add(&other);
                None
            }
        };
        if let (Some(power), Some(capability)) = (power, capability) {
            read.push((unit, power.mva, power.power_factor, capability));
        }
    }
    let mut reactive: Vec<f64> = Vec::new();
    for device in ask.reactive_devices {
        let mvar = take(
            device_mvar(ask.net, ask.specs, *device, &mut work.raised),
            &mut lack,
        );
        reactive.extend(mvar);
    }
    let (Some(_), Some(fastest)) = (pickup, fastest) else {
        return Err(lack);
    };
    if !lack.is_empty() {
        return Err(lack);
    }

    let sum = (ask.net.project.study.capability_sum)
        .unwrap_or(CapabilitySum::VectorAtRatedPowerFactor);
    let mut compared = Compared {
        setting: "pickup",
        statement: Some(
            "The element must not be able to operate within any time up to 900 s at the current that the resources behind it can deliver for that time."
                .to_string(),
        ),
        ..Compared::default()
    };
    for point in points {
        let Some(voltage) = point.voltage_kv() else {
            return Err(work.invalid("the voltage of Option 5b is not formed."));
        };
        let resources: Vec<ResourceBehind> = (resources_of(&ask, point).iter())
            .filter_map(|unit| read.iter().find(|entry| entry.0 == *unit))
            .map(|(_, mva, power_factor, capability)| ResourceBehind {
                mva_basis: *mva,
                rated_pf: *power_factor,
                capability,
            })
            .collect();
        let summed = summed_capability(voltage, &resources, &reactive)
            .map_err(|error| work.curve_lack(&error, None))?;
        let test = option_5b_test(&fastest, &summed, sum)
            .map_err(|error| work.curve_lack(&error, None))?;
        let tested = test.in_effect;
        if let Some(multiple) = tested.curve_too_short_multiple {
            if work.too_short.is_none_or(|other| multiple > other) {
                work.too_short = Some(multiple);
            }
        }
        let time = quantity(tested.limiting_time_s, Unit::Second);
        let capability = quantity(tested.limiting_capability, Unit::APrimary);
        let clearance = margin_quantity(tested.clearance_percent);
        let bound_text = match tested.operating_bound {
            Some(bound) => format!(
                "the element cannot operate within that time below {}",
                quantity(bound, Unit::APrimary).text
            ),
            None => "the element cannot operate within that time at any current".to_string(),
        };
        let text = format!(
            "Smallest clearance {} at {}: the resources can deliver {} for that time, and {bound_text}.",
            clearance.text, time.text, capability.text
        );
        let mut clearance_step = step(
            "clearance",
            if tested.met {
                "Smallest clearance of the fastest characteristic above the capability: the option is met"
            } else {
                "Smallest clearance of the fastest characteristic above the capability: the option is not met"
            },
            "100 x (min over tau of I_op(tau) / I_cap(just before tau) - 1)",
            format!(
                "at {}: I_cap = {}; {bound_text}",
                time.text, capability.text
            ),
            tested.clearance_percent,
            Unit::Percent,
            REFERENCE,
        );
        clearance_step.result = clearance.text.clone();
        clearance_step.basis = vec!["assumption:strict-comparison".to_string()];
        compared.verdicts.push(Verdict {
            met: tested.met,
            margin: tested.clearance_percent,
            steps: vec![clearance_step],
            characteristic: Some(CharacteristicOutcome {
                operating_intervals: Vec::new(),
                reach_at_load_angle: None,
                orientation: None,
                clearance_percent: Some(clearance),
                limiting_time_s: Some(time),
                limiting_current: Some(capability),
                capability_arithmetic: Some(quantity(
                    test.capability_at_limiting_time.arithmetic,
                    Unit::APrimary,
                )),
                capability_vector: Some(quantity(
                    test.capability_at_limiting_time.vector,
                    Unit::APrimary,
                )),
                text,
            }),
            other_reading: Some(test.other.met),
            ..Verdict::default()
        });
    }
    Ok(compared)
}
