//! Voltage basis: rules, section 8 (`docs/architecture.md`). This module
//! holds what the location of an element needs of it: the transformers and
//! the units of the calculation (8.5) and the place of a simulation (8.7).
//! The nominal voltage, the ratio chain, the taps and the calculated
//! voltage itself are added here by the layer of the limits.

use crate::model::{Component, SimulationLocation, TransformerRole};
use crate::result::LocationClass;

use super::equipment::is_unit;
use super::location::{gsu_high_side_reached, Location};
use super::network::{BranchKind, Net, Port, Walk};

/// The transformers and the units of the calculation of one element
/// (architecture 8.5).
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct CalculationZone {
    /// One mark for every electrical node: the calculation zone.
    pub zone: Vec<bool>,
    /// `G`: the transformers of role `gsu` with a low-voltage terminal in
    /// the calculation zone, by position, in file order.
    pub gsus: Vec<usize>,
    /// The units of the calculation: the generating units in the
    /// calculation zone, in file order.
    pub units: Vec<usize>,
}

/// The low-voltage terminals of a GSU (architecture 8.5): `lv` of a
/// two-winding transformer; of a three-winding transformer the windings
/// other than the one on the path to the grid. Where the transformer is on
/// the path to the grid of the element, that winding is the one through
/// which the path leaves it; otherwise it is `w1`, the high-voltage side
/// by the port names (architecture 4.2).
fn low_voltage_nodes(net: &Net, found: &Location, transformer: usize) -> Vec<usize> {
    let Some(component) = net.node(transformer).map(|node| &node.component) else {
        return Vec::new();
    };
    match component {
        Component::Transformer2W(_) => net.node_at(transformer, Port::Lv).into_iter().collect(),
        Component::Transformer3W(_) => {
            let leaves_at = (found.path.iter())
                .find(|(branch, _, _)| {
                    net.branches.get(*branch).map(|branch| branch.node) == Some(transformer)
                })
                .map(|(_, _, to)| *to)
                .or_else(|| net.node_at(transformer, Port::W1));
            [Port::W1, Port::W2, Port::W3]
                .iter()
                .filter_map(|port| net.node_at(transformer, *port))
                .filter(|node| Some(*node) != leaves_at)
                .collect()
        }
        _ => Vec::new(),
    }
}

/// The set `G` and the calculation zone, found together (architecture 8.5,
/// items 1 and 2).
pub(crate) fn calculation_zone(net: &Net, found: &Location) -> CalculationZone {
    let mut calculation = CalculationZone {
        zone: found.zone.clone(),
        ..CalculationZone::default()
    };
    if found.location.is_none() {
        return calculation;
    }
    let in_zone = |zone: &[bool], node: usize| zone.get(node).copied().unwrap_or(false);
    let zone_walk = Walk {
        stop_at_gsu: true,
        ..Walk::default()
    };
    // Every pass adds at least one transformer, or is the last.
    for _ in 0..=net.branches.len() {
        let mut added = false;
        for branch in &net.branches {
            let gsu = branch.kind
                == BranchKind::Transformer {
                    role: Some(TransformerRole::Gsu),
                };
            if !gsu || calculation.gsus.contains(&branch.node) {
                continue;
            }
            let low = low_voltage_nodes(net, found, branch.node);
            if !low.iter().any(|node| in_zone(&calculation.zone, *node)) {
                continue;
            }
            calculation.gsus.push(branch.node);
            added = true;
            let further = net.reach(&low, &zone_walk);
            for (mark, more) in calculation.zone.iter_mut().zip(&further) {
                *mark = *mark || *more;
            }
        }
        if !added {
            break;
        }
    }
    calculation.gsus.sort_unstable();
    for (position, node) in net.project.nodes.iter().enumerate() {
        if is_unit(&node.component)
            && net
                .node_at(position, Port::T)
                .is_some_and(|node| in_zone(&calculation.zone, node))
        {
            calculation.units.push(position);
        }
    }
    calculation
}

/// The place a simulation result must have to be used by an element
/// (architecture 8.7, "Place of the relay"). It follows the class of the
/// location: `generatorBus` on the generator side; at the interconnection
/// `gsuHighSide` when the high-voltage terminal of a GSU is reached from
/// the cut without passing through a line, `remoteEndOfLine` otherwise. No
/// other class has an option with a simulated voltage, and an element
/// without a *behind* has no place that could be checked.
pub(crate) fn simulation_location(
    net: &Net,
    found: &Location,
    class: Option<LocationClass>,
) -> Option<SimulationLocation> {
    if !found.has_behind {
        return None;
    }
    match class {
        Some(LocationClass::GeneratorSide) => Some(SimulationLocation::GeneratorBus),
        Some(LocationClass::Interconnection) => Some(if gsu_high_side_reached(net, found) {
            SimulationLocation::GsuHighSide
        } else {
            SimulationLocation::RemoteEndOfLine
        }),
        _ => None,
    }
}
