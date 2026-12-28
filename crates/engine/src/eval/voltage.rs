//! Voltage basis: rules, section 8 (`docs/architecture.md`).
//!
//! In the order of the section: the nominal voltage and its source (8.1),
//! the ratio chain (8.2) with the taps in service (8.3), the impedance of
//! the GSU (8.4), the transformers and units of the calculation and the
//! calculated voltage of a two-winding (8.5) and of a three-winding GSU
//! (8.6), and the simulated voltage and Reactive Power (8.7). The voltage
//! of every option (8.8) is put together from these by `super::options`.
//!
//! Every function gives a number or a [`Lack`]: what is not entered, what
//! cannot be used, or why the arrangement gives no voltage. A refusal of a
//! kernel becomes the diagnostic and the availability the rules name, and
//! never a number.

use crate::basis_record::name_or_id;
use crate::calc::compare::{is_above, is_at_least};
use crate::calc::complex::Complex;
use crate::calc::ratio::ratios_all_equal;
use crate::calc::xfmr::{
    low_side_voltage_exact, per_unit_power, three_winding_impedance, three_winding_voltages,
    transformer_impedance, ImpedanceError, ImpedanceField, StarBranch, ThreeWindingImpedance,
    TransformerImpedance, WindingPair, HIGH_SIDE_VOLTAGE_PU,
};
use crate::catalog::{DiagnosticCode, FieldScope, FieldSpec};
use crate::configurations::{quantity, ElementConfiguration, Generated};
use crate::model::{
    Component, DetcEntry, Ltc, ProtectionElement, SimulationLocation, SimulationResult,
    TransformerRole, WindingPort,
};
use crate::result::{
    Diagnostic, ImpedanceUsed, InputRef, LocationClass, MissingKind, NominalSource, Severity, Unit,
    VoltageMethod,
};

use super::equipment::{is_unit, node_value};
use super::fields::{entered, missing_input, out_of_range, raise, take, Field, Lack};
use super::location::{element_ref, gsu_high_side_reached, node_ref, Device, Location, LEVEL};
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
fn low_voltage_ports(net: &Net, found: &Location, transformer: usize) -> Vec<Port> {
    let Some(component) = net.node(transformer).map(|node| &node.component) else {
        return Vec::new();
    };
    match component {
        Component::Transformer2W(_) => vec![Port::Lv],
        Component::Transformer3W(_) => {
            let leaves_at = (found.path.iter())
                .find(|(branch, _, _)| {
                    net.branches.get(*branch).map(|branch| branch.node) == Some(transformer)
                })
                .map(|(_, _, to)| *to)
                .or_else(|| net.node_at(transformer, Port::W1));
            [Port::W1, Port::W2, Port::W3]
                .into_iter()
                .filter(|port| {
                    let node = net.node_at(transformer, *port);
                    node.is_some() && node != leaves_at
                })
                .collect()
        }
        _ => Vec::new(),
    }
}

/// The electrical nodes of the low-voltage terminals of a GSU.
fn low_voltage_nodes(net: &Net, found: &Location, transformer: usize) -> Vec<usize> {
    (low_voltage_ports(net, found, transformer).into_iter())
        .filter_map(|port| net.node_at(transformer, port))
        .collect()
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

// ---------------------------------------------------------------------------
// Nominal voltage (8.1)
// ---------------------------------------------------------------------------

/// A nominal voltage with its source (architecture 8.1).
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Nominal {
    pub kv: f64,
    pub source: NominalSource,
    /// Position of the bus, the line or the grid symbol that states it.
    pub at: usize,
}

/// The sources of a nominal voltage at one electrical node in the order of
/// architecture 8.1: the buses, the lines, the grid symbols, each kind in
/// file order, with `nominalKv` as entered.
fn sources_at(net: &Net, node: usize) -> Vec<(usize, NominalSource, Option<f64>)> {
    let mut sources: Vec<(usize, NominalSource, Option<f64>)> = Vec::new();
    for kind in [NominalSource::Bus, NominalSource::Line, NominalSource::Grid] {
        for (position, _) in net.terminals_in(node) {
            if sources.iter().any(|(other, _, _)| *other == position) {
                continue;
            }
            let stated = match (kind, net.node(position).map(|node| &node.component)) {
                (NominalSource::Bus, Some(Component::Bus(bus))) => Some(bus.nominal_kv),
                (NominalSource::Line, Some(Component::Line(line))) => Some(line.nominal_kv),
                (NominalSource::Grid, Some(Component::Grid(grid))) => Some(grid.nominal_kv),
                _ => None,
            };
            if let Some(value) = stated {
                sources.push((position, kind, value));
            }
        }
    }
    sources
}

/// The rated voltage of whatever has a terminal at a port: a winding of a
/// transformer, or a generating unit.
fn rated_at(component: &Component, port: Port) -> Option<f64> {
    match (component, port) {
        (Component::Transformer2W(transformer), Port::Hv) => transformer.hv_kv,
        (Component::Transformer2W(transformer), Port::Lv) => transformer.lv_kv,
        (Component::Transformer3W(transformer), Port::W1) => transformer.w1.rated_kv,
        (Component::Transformer3W(transformer), Port::W2) => transformer.w2.rated_kv,
        (Component::Transformer3W(transformer), Port::W3) => transformer.w3.rated_kv,
        (Component::SyncGenerator(unit), Port::T) => unit.rated_kv,
        (Component::AsyncResource(unit), Port::T) => unit.rated_kv,
        _ => None,
    }
}

/// The part of the rated voltage by which a nominal voltage may differ
/// from it before `voltage-level-inconsistent` is raised (architecture
/// 8.1): 10 %.
const LEVEL_TOLERANCE: f64 = 0.10;

/// `voltage-level-inconsistent` (architecture 8.1): the nominal voltage of
/// the source that gives the nominal voltage of the element, a bus, a line
/// or a grid symbol, differs by more than 10 % from the rated voltage of a
/// transformer winding or of a generating unit in its voltage level
/// (section 3.1, item 6). The level and not the electrical node of the
/// source is searched: a CT or a breaker between it and the winding is a
/// branch, and ends the node.
fn level_inconsistent(
    net: &Net,
    source: usize,
    node: usize,
    kv: f64,
    raised: &mut Vec<Diagnostic>,
) {
    let level = net.reach(&[node], &LEVEL);
    let mut differing: Vec<usize> = Vec::new();
    for (other, _) in level.iter().enumerate().filter(|(_, within)| **within) {
        for (position, port) in net.terminals_in(other) {
            let rated = net
                .node(position)
                .and_then(|node| rated_at(&node.component, port));
            let differs = rated.is_some_and(|rated| {
                rated.is_finite() && rated > 0.0 && (kv - rated).abs() > LEVEL_TOLERANCE * rated
            });
            if differs && !differing.contains(&position) {
                differing.push(position);
            }
        }
    }
    differing.sort_unstable();
    if differing.is_empty() {
        return;
    }
    raise(
        raised,
        Diagnostic {
            severity: Severity::Warning,
            code: DiagnosticCode::VoltageLevelInconsistent,
            message: format!(
                "The nominal voltage of {}, {}, differs by more than 10 % from the rated voltage of {}, at the same voltage level. Check the nominal voltage entered there and the rated voltages.",
                net.label(source),
                quantity(kv, Unit::Kv).text,
                net.labels(&differing)
            ),
            at: Some(node_ref(net, source, "component.nominalKv")),
            related: (differing.iter())
                .map(|position| net.input_ref(*position))
                .collect(),
        },
    );
}

/// The nominal voltage (architecture 8.1): the first that is entered of a
/// bus, a line and a grid symbol at `start`, then the same node by node
/// along `onward`, the rest of the path to the grid, as long as it stays in
/// the voltage level. `start` is `N_hs` for a generator-side element and
/// the relay location node at the interconnection. None entered: a missing
/// input at the source that this order reads first, the first bus of the
/// first of these nodes that holds a bus, a line or a grid symbol or,
/// where it holds no bus, its first line or grid symbol; where none of
/// the nodes holds one, at `anchor` (the GSU or the element) for a bus
/// that is not drawn. Two sources at the node that differ raise
/// `nominal-voltage-conflict`.
pub(crate) fn nominal_voltage(
    net: &Net,
    specs: &[FieldSpec],
    start: usize,
    onward: &[(usize, usize, usize)],
    anchor: (&InputRef, &str),
    raised: &mut Vec<Diagnostic>,
) -> Result<Nominal, Lack> {
    let mut nodes = vec![start];
    for (branch, _, to) in onward {
        match net.branches.get(*branch).map(|branch| branch.kind) {
            Some(BranchKind::Transformer { .. }) | None => break,
            Some(_) => nodes.push(*to),
        }
    }
    for node in &nodes {
        let sources = sources_at(net, *node);
        let Some((position, kind, value)) = (sources.iter())
            .find(|(_, _, value)| value.is_some())
            .copied()
        else {
            continue;
        };
        let kv = node_value(net, specs, position, "component.nominalKv", value, raised)?;
        let others: Vec<usize> = (sources.iter())
            .filter(|(other, _, stated)| {
                *other != position && stated.is_some_and(|stated| stated != kv)
            })
            .map(|(other, _, _)| *other)
            .collect();
        if !others.is_empty() {
            raise(
                raised,
                Diagnostic {
                    severity: Severity::Warning,
                    code: DiagnosticCode::NominalVoltageConflict,
                    message: format!(
                        "{} and {} are at one electrical node and state different nominal voltages. {} is used: a bus comes before a line, a line before a grid symbol, and of two of one kind the first in the file.",
                        net.label(position),
                        net.labels(&others),
                        quantity(kv, Unit::Kv).text
                    ),
                    at: Some(node_ref(net, position, "component.nominalKv")),
                    related: (others.iter())
                        .map(|other| node_ref(net, *other, "component.nominalKv"))
                        .collect(),
                },
            );
        }
        level_inconsistent(net, position, *node, kv, raised);
        return Ok(Nominal {
            kv,
            source: kind,
            at: position,
        });
    }
    let (anchor, place) = anchor;
    // The source the order above reads first: a bus before a line before
    // a grid symbol, at the first of the nodes that holds one of them.
    let first = (nodes.iter()).find_map(|node| sources_at(net, *node).first().copied());
    let input = match first {
        Some((position, _, _)) => missing_input(
            node_ref(net, position, "component.nominalKv"),
            MissingKind::Value,
            "Nominal voltage, kV",
            &net.label(position),
            format!(
                "The nominal voltage of {} is not entered. It gives the system nominal voltage {place}.",
                net.label(position)
            ),
        ),
        None => missing_input(
            anchor.clone(),
            MissingKind::Component,
            "A bus with its nominal voltage",
            "",
            format!("No bus, line or grid symbol with a nominal voltage is found {place}. Draw a bus there and enter its nominal voltage."),
        ),
    };
    Err(Lack::missing(input))
}

// ---------------------------------------------------------------------------
// Taps and in-service ratios (8.2, 8.3)
// ---------------------------------------------------------------------------

/// The port of the diagram that a winding named in the model stands for.
fn port_of(winding: WindingPort) -> Port {
    match winding {
        WindingPort::Hv => Port::Hv,
        WindingPort::Lv => Port::Lv,
        WindingPort::W1 => Port::W1,
        WindingPort::W2 => Port::W2,
        WindingPort::W3 => Port::W3,
    }
}

/// The winding of the model at a port of the diagram.
fn winding_of(port: Port) -> Option<WindingPort> {
    match port {
        Port::Hv => Some(WindingPort::Hv),
        Port::Lv => Some(WindingPort::Lv),
        Port::W1 => Some(WindingPort::W1),
        Port::W2 => Some(WindingPort::W2),
        Port::W3 => Some(WindingPort::W3),
        _ => None,
    }
}

/// The field path of the rated voltage of a winding (architecture 19.2).
fn rated_path(port: Port) -> &'static str {
    match port {
        Port::Hv => "component.hvKv",
        Port::Lv => "component.lvKv",
        Port::W1 => "component.w1.ratedKv",
        Port::W2 => "component.w2.ratedKv",
        _ => "component.w3.ratedKv",
    }
}

/// The tap changers of a transformer as entered.
fn taps_of(component: &Component) -> Option<(&Option<DetcEntry>, &Option<Ltc>)> {
    match component {
        Component::Transformer2W(transformer) => Some((&transformer.detc, &transformer.ltc)),
        Component::Transformer3W(transformer) => Some((&transformer.detc, &transformer.ltc)),
        _ => None,
    }
}

/// An in-service ratio `N_i` (architecture 8.2) with the two voltages it
/// is formed from and how each was read (8.3).
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Ratio {
    pub relay_kv: f64,
    pub grid_kv: f64,
    /// `relay_kv / grid_kv`.
    pub value: f64,
    /// How the two voltages were read, for a reader.
    pub basis: String,
}

/// The in-service ratio of a transformer between two of its windings
/// (architecture 8.2 and 8.3): the in-service voltage of the winding at
/// `relay_port` over that of the winding at `grid_port`.
///
/// 8.3: a winding is at its rated voltage unless a tap changer acts on it
/// (item 1). `detc` not stated: the ratio is not formed, a missing input
/// at `component.detc`, listed beside the end of an on-load range that the
/// ratio reads; `fitted`: `inServiceKv` on its winding (item 2).
/// An on-load tap changer: the end of its range that gives the lowest
/// ratio, `minKv` on the relay-side winding and `maxKv` on the grid-side
/// winding (item 3); where both act on one winding the on-load range is
/// used, with `detc-and-ltc-same-winding` (item 4). A tap changer on a
/// port the transformer does not have is `tap-winding-invalid`; a range
/// with `minKv` above `maxKv` is `value-out-of-range` at
/// `component.ltc.minKv` (section 19.3).
pub(crate) fn in_service_ratio(
    net: &Net,
    specs: &[FieldSpec],
    transformer: usize,
    relay_port: Port,
    grid_port: Port,
    raised: &mut Vec<Diagnostic>,
) -> Result<Ratio, Lack> {
    let name = net.label(transformer);
    let component = net.node(transformer).map(|node| &node.component);
    let Some((detc, ltc)) = component.and_then(taps_of) else {
        return Err(Lack::invalid(format!("{name} is no transformer.")));
    };
    let ports = component.map_or(&[][..], super::equipment::winding_ports);

    // A tap changer on a port the transformer does not have.
    let mut lack = Lack::default();
    let mut wrong_port = |what: &str, path: &str, winding: WindingPort| {
        if ports.contains(&port_of(winding)) {
            return;
        }
        raise(
            raised,
            Diagnostic {
                severity: Severity::Error,
                code: DiagnosticCode::TapWindingInvalid,
                message: format!(
                    "The {what} of {name} is entered on the winding {}, which this transformer does not have. Select one of its own windings.",
                    port_of(winding).name()
                ),
                at: Some(node_ref(net, transformer, path)),
                related: Vec::new(),
            },
        );
        lack.add(&Lack::invalid(format!(
            "The {what} of {name} names a winding the transformer does not have."
        )));
    };
    if let Some(DetcEntry::Fitted(fitted)) = detc {
        wrong_port(
            "de-energised tap changer",
            "component.detc.winding",
            fitted.winding,
        );
    }
    if let Some(ltc) = ltc {
        wrong_port("on-load tap changer", "component.ltc.winding", ltc.winding);
    }
    if !lack.is_empty() {
        return Err(lack);
    }

    let fitted_on = |port: Port| match detc {
        Some(DetcEntry::Fitted(fitted)) if port_of(fitted.winding) == port => Some(fitted),
        _ => None,
    };
    let ltc_on = |port: Port| ltc.as_ref().filter(|ltc| port_of(ltc.winding) == port);

    // The range of an on-load tap changer that is used.
    if let Some(ltc) = ltc {
        let acts = port_of(ltc.winding) == relay_port || port_of(ltc.winding) == grid_port;
        if let (true, Some(min), Some(max)) = (acts, ltc.min_kv, ltc.max_kv) {
            if is_above(min, max) {
                let at = node_ref(net, transformer, "component.ltc.minKv");
                let what = format!("The lowest tap voltage of the on-load tap changer of {name}");
                let range = format!("not above its highest tap voltage, {max} kV");
                raise(raised, out_of_range(&at, &what, min, &range));
                return Err(Lack::invalid(format!(
                    "{what} is above its highest tap voltage."
                )));
            }
        }
    }

    let mut basis: Vec<String> = Vec::new();
    let mut side = |port: Port, relay_side: bool, raised: &mut Vec<Diagnostic>| {
        let which = if relay_side {
            "relay side"
        } else {
            "grid side"
        };
        if let Some(ltc) = ltc_on(port) {
            if fitted_on(port).is_some() {
                raise(
                    raised,
                    Diagnostic {
                        severity: Severity::Info,
                        code: DiagnosticCode::DetcAndLtcSameWinding,
                        message: format!(
                            "{name}: a de-energised and an on-load tap changer act on the winding {}. The range of the on-load tap changer is used; enter it with the de-energised tap changer in its position in service.",
                            port.name()
                        ),
                        at: Some(node_ref(net, transformer, "component.ltc")),
                        related: vec![node_ref(net, transformer, "component.detc")],
                    },
                );
            }
            let (path, value, end) = if relay_side {
                ("component.ltc.minKv", ltc.min_kv, "lowest")
            } else {
                ("component.ltc.maxKv", ltc.max_kv, "highest")
            };
            let kv = node_value(net, specs, transformer, path, value, raised)?;
            basis.push(format!(
                "{which}: {end} tap of the on-load tap changer, {}",
                quantity(kv, Unit::Kv).text
            ));
            return Ok(kv);
        }
        // The end of an on-load range is needed whatever is stated for
        // the de-energised tap changer, and is asked for beside it
        // (architecture 8.3, items 2 and 4; 10.1, item 1).
        if detc.is_none() {
            return Err(Lack::missing(missing_input(
                node_ref(net, transformer, "component.detc"),
                MissingKind::Choice,
                "Fitted, with the tap voltage in service, or not fitted",
                &name,
                format!("Whether {name} has a de-energised tap changer is not stated. Its ratio in service is not formed until it is."),
            )));
        }
        if let Some(fitted) = fitted_on(port) {
            let kv = node_value(
                net,
                specs,
                transformer,
                "component.detc.inServiceKv",
                fitted.in_service_kv,
                raised,
            )?;
            basis.push(format!(
                "{which}: de-energised tap in service, {}",
                quantity(kv, Unit::Kv).text
            ));
            return Ok(kv);
        }
        let rated = component.and_then(|component| rated_at(component, port));
        let kv = node_value(net, specs, transformer, rated_path(port), rated, raised)?;
        basis.push(format!(
            "{which}: rated voltage, {}",
            quantity(kv, Unit::Kv).text
        ));
        Ok(kv)
    };
    let mut lack = Lack::default();
    let relay_kv = take(side(relay_port, true, raised), &mut lack);
    let grid_kv = take(side(grid_port, false, raised), &mut lack);
    let (Some(relay_kv), Some(grid_kv)) = (relay_kv, grid_kv) else {
        return Err(lack);
    };
    let value = relay_kv / grid_kv;
    if !(value.is_finite() && value > 0.0) {
        return Err(Lack::invalid(format!(
            "The ratio in service of {name} cannot be represented."
        )));
    }
    Ok(Ratio {
        relay_kv,
        grid_kv,
        value,
        basis: basis.join("; "),
    })
}

/// What the in-service ratios of the transformers of `G` say (architecture
/// 8.5, "Several transformers in `G`", and section 6, rule 5).
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Parallel {
    /// `G` holds no transformer or one: nothing is compared.
    One,
    /// All ratios are equal by the comparison of section 11.3, item 1: the
    /// smallest of them is the ratio of the GSU in every chain.
    Equal { smallest: Ratio },
    /// Not all equal: the reason `parallel-gsu`.
    Different,
    /// A ratio cannot be formed: every option lacks what it lacks.
    NotFormed(Lack),
}

/// The in-service ratios of all low-voltage terminals of all transformers
/// of `G`, compared (architecture 8.5): each the in-service voltage of
/// that winding over the in-service voltage of the high-voltage winding of
/// the same transformer. The comparison is that of `calc::ratio`, made on
/// the largest and the smallest, so that it does not depend on file order.
pub(crate) fn parallel_ratios(
    net: &Net,
    specs: &[FieldSpec],
    found: &Location,
    gsus: &[usize],
    raised: &mut Vec<Diagnostic>,
) -> Parallel {
    if gsus.len() < 2 {
        return Parallel::One;
    }
    let mut lack = Lack::default();
    let mut ratios: Vec<Ratio> = Vec::new();
    for transformer in gsus {
        let high = net
            .node(*transformer)
            .and_then(|node| super::equipment::high_voltage_port(&node.component));
        let Some(high) = high else {
            continue;
        };
        for port in low_voltage_ports(net, found, *transformer) {
            if port == high {
                continue;
            }
            let ratio = in_service_ratio(net, specs, *transformer, port, high, raised);
            ratios.extend(take(ratio, &mut lack));
        }
    }
    if !lack.is_empty() {
        return Parallel::NotFormed(lack);
    }
    let values: Vec<f64> = ratios.iter().map(|ratio| ratio.value).collect();
    if !ratios_all_equal(&values) {
        return Parallel::Different;
    }
    // The first of the smallest, in file order.
    let smallest = (ratios.into_iter()).reduce(|least, ratio| {
        if ratio.value < least.value {
            ratio
        } else {
            least
        }
    });
    match smallest {
        Some(smallest) => Parallel::Equal { smallest },
        None => Parallel::One,
    }
}

/// One transformer of the ratio chain.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ChainStep {
    pub transformer: usize,
    pub relay_port: Port,
    pub grid_port: Port,
    pub ratio: Result<Ratio, Lack>,
}

/// The ratio chain of a generator-side element (architecture 8.2): the
/// transformers on the path from the relay location node to `N_hs`, the
/// GSU last, each with its in-service ratio.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Chain {
    pub steps: Vec<ChainStep>,
    /// `N_hs`: the electrical node of the high-voltage terminal of the GSU
    /// on the path (architecture 8.1).
    pub high_side: usize,
    /// The rest of the path to the grid, from `N_hs` on.
    pub onward: Vec<(usize, usize, usize)>,
}

/// The ratio chain along the path to the grid (architecture 8.2). `None`
/// where the path passes no transformer of role `gsu`.
pub(crate) fn ratio_chain(
    net: &Net,
    specs: &[FieldSpec],
    found: &Location,
    raised: &mut Vec<Diagnostic>,
) -> Option<Chain> {
    let mut steps: Vec<ChainStep> = Vec::new();
    for (index, (branch, from, to)) in found.path.iter().enumerate() {
        let Some(branch) = net.branches.get(*branch) else {
            continue;
        };
        let BranchKind::Transformer { role } = branch.kind else {
            continue;
        };
        let ports = (net.node(branch.node)).map_or(&[][..], |node| {
            super::equipment::winding_ports(&node.component)
        });
        let port_at = |node: usize| {
            (ports.iter())
                .copied()
                .find(|port| net.node_at(branch.node, *port) == Some(node))
        };
        let ratio = match (port_at(*from), port_at(*to)) {
            (Some(relay_port), Some(grid_port)) => {
                let ratio =
                    in_service_ratio(net, specs, branch.node, relay_port, grid_port, raised);
                Some((relay_port, grid_port, ratio))
            }
            _ => None,
        };
        let (relay_port, grid_port, ratio) = ratio?;
        steps.push(ChainStep {
            transformer: branch.node,
            relay_port,
            grid_port,
            ratio,
        });
        if role == Some(TransformerRole::Gsu) {
            return Some(Chain {
                steps,
                high_side: *to,
                onward: found.path.get(index + 1..).unwrap_or_default().to_vec(),
            });
        }
    }
    None
}

/// The product of the ratios of a chain (architecture 8.2). Where several
/// GSU transformers with equal ratios serve the zone, the ratio of the GSU
/// is the smallest of them (8.5).
///
/// With the product comes its text for the steps (architecture 9.4, "The
/// steps shown"): every ratio as its two voltages in service, so that the
/// product can be followed by hand; a ratio printed with the four
/// decimals of a number without unit could not.
pub(crate) fn chain_product(
    chain: &Chain,
    smallest_of_parallel: Option<&Ratio>,
) -> Result<(f64, String), Lack> {
    let mut lack = Lack::default();
    let mut product = 1.0;
    let mut texts: Vec<String> = Vec::new();
    let last = chain.steps.len().saturating_sub(1);
    for (index, step) in chain.steps.iter().enumerate() {
        let used = match (&step.ratio, smallest_of_parallel) {
            (Ok(_), Some(smallest)) if index == last => smallest,
            (Ok(ratio), _) => ratio,
            (Err(other), _) => {
                lack.add(other);
                continue;
            }
        };
        product *= used.value;
        texts.push(format!(
            "({} / {})",
            quantity(used.relay_kv, Unit::Kv).text,
            quantity(used.grid_kv, Unit::Kv).text
        ));
    }
    if !lack.is_empty() {
        return Err(lack);
    }
    if !(product.is_finite() && product > 0.0) {
        return Err(Lack::invalid(
            "The product of the ratios in service cannot be represented.".to_string(),
        ));
    }
    Ok((product, texts.join(" x ")))
}

// ---------------------------------------------------------------------------
// Transformer impedance (8.4)
// ---------------------------------------------------------------------------

/// The impedance of a GSU as the calculated voltage uses it.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum GsuImpedance {
    Two(TransformerImpedance),
    Three(Box<ThreeWindingImpedance>),
}

/// A field of an impedance in the words of a message.
fn impedance_field(field: ImpedanceField) -> &'static str {
    match field {
        ImpedanceField::BaseMva => "its MVA base",
        ImpedanceField::RPercent => "the resistance in percent",
        ImpedanceField::XPercent => "the reactance in percent",
        ImpedanceField::ZPercent => "the impedance in percent",
        ImpedanceField::XOverR => "the ratio X/R",
        ImpedanceField::Resistance => "the selection between the typical X/R and a pure reactance",
        ImpedanceField::CoolingClass => "the cooling class of its MVA base",
    }
}

/// What an entry of an impedance lacks (architecture 8.4 and 19.3, item
/// 8): every field of the kernel's refusal at its path below `prefix`. A
/// field that is not entered is a missing input; a value outside its hard
/// range is `value-out-of-range` and gives no impedance.
fn impedance_lack(
    net: &Net,
    transformer: usize,
    prefix: &str,
    error: &ImpedanceError,
    raised: &mut Vec<Diagnostic>,
) -> Lack {
    let name = net.label(transformer);
    // The impedance in words: of a three-winding transformer, between
    // which two windings.
    let whose = match prefix {
        "component.z12" => format!("The impedance of {name} between the windings w1 and w2"),
        "component.z13" => format!("The impedance of {name} between the windings w1 and w3"),
        "component.z23" => format!("The impedance of {name} between the windings w2 and w3"),
        _ => format!("The impedance of {name}"),
    };
    let mut lack = Lack::default();
    for field in &error.missing {
        let path = format!("{prefix}.{}", field.path());
        lack.add(&Lack::missing(missing_input(
            node_ref(net, transformer, &path),
            field.missing_kind(),
            field.expects(),
            &name,
            format!(
                "{whose} is not complete: {} is not entered.",
                impedance_field(*field)
            ),
        )));
    }
    for invalid in &error.invalid {
        let path = format!("{prefix}.{}", invalid.field.path());
        let at = node_ref(net, transformer, &path);
        let what = format!("{whose}, {}", impedance_field(invalid.field));
        let (value, range) = match invalid.problem {
            crate::calc::xfmr::FieldProblem::OutOfRange { value, range } => (
                value,
                format!(
                    "{} {} and at most {}",
                    if range.min_inclusive {
                        "at least"
                    } else {
                        "above"
                    },
                    range.min,
                    range.max
                ),
            ),
            crate::calc::xfmr::FieldProblem::NotFinite => (f64::NAN, "a finite number".to_string()),
        };
        raise(raised, out_of_range(&at, &what, value, &range));
        lack.add(&Lack::invalid(format!(
            "{what} is outside its range ({range})."
        )));
    }
    lack
}

/// `typical-xr-out-of-range` (architecture 8.4, item 3).
fn typical_out_of_range(
    net: &Net,
    transformer: usize,
    prefix: &str,
    impedance: &TransformerImpedance,
    raised: &mut Vec<Diagnostic>,
) {
    if !impedance.out_of_range() {
        return;
    }
    let lookup = impedance.lookup_mva().unwrap_or(f64::NAN);
    raise(
        raised,
        Diagnostic {
            severity: Severity::Warning,
            code: DiagnosticCode::TypicalXrOutOfRange,
            message: format!(
                "{}: the typical X/R is read at {}, outside the 2.5 to 500 MVA of the curve. The value at the end of the curve is held{}. Enter the resistance, or select pure reactance, where this does not fit the transformer.",
                net.label(transformer),
                quantity(lookup, Unit::Mva).text,
                impedance
                    .x_over_r
                    .map_or_else(String::new, |x_over_r| format!(
                        ", X/R {}",
                        quantity(x_over_r, Unit::Dimensionless).text
                    ))
            ),
            at: Some(node_ref(net, transformer, &format!("{prefix}.baseMva"))),
            related: Vec::new(),
        },
    );
}

/// The impedance of a GSU for the calculated voltage (architecture 8.4):
/// that of a two-winding transformer, or the three pair impedances of a
/// three-winding transformer with their star equivalent (8.6, items 1 and
/// 2), as the kernel `calc::xfmr` forms them.
pub(crate) fn gsu_impedance(
    net: &Net,
    transformer: usize,
    raised: &mut Vec<Diagnostic>,
) -> Result<GsuImpedance, Lack> {
    match net.node(transformer).map(|node| &node.component) {
        Some(Component::Transformer2W(two)) => match transformer_impedance(&two.impedance) {
            Ok(impedance) => {
                typical_out_of_range(net, transformer, "component.impedance", &impedance, raised);
                Ok(GsuImpedance::Two(impedance))
            }
            Err(error) => Err(impedance_lack(
                net,
                transformer,
                "component.impedance",
                &error,
                raised,
            )),
        },
        Some(Component::Transformer3W(three)) => {
            match three_winding_impedance(&three.z12, &three.z13, &three.z23) {
                Ok(impedance) => {
                    for pair in WindingPair::ALL {
                        let prefix = format!("component.{}", pair.key());
                        let entered = &impedance.pair(pair).entered;
                        typical_out_of_range(net, transformer, &prefix, entered, raised);
                    }
                    Ok(GsuImpedance::Three(Box::new(impedance)))
                }
                Err(errors) => {
                    let mut lack = Lack::default();
                    for pair in WindingPair::ALL {
                        if let Some(error) = errors.of(pair) {
                            let prefix = format!("component.{}", pair.key());
                            lack.add(&impedance_lack(net, transformer, &prefix, error, raised));
                        }
                    }
                    Err(lack)
                }
            }
        }
        _ => Err(Lack::invalid(format!(
            "{} is no transformer.",
            net.label(transformer)
        ))),
    }
}

/// `ImpedanceUsed` of one entry (architecture 8.4 and 17.1): the base, R
/// and X in per unit on it, the X/R, its source, and for the typical curve
/// the MVA it was read at and whether the end value was held.
pub(crate) fn impedance_used(pair: &str, impedance: &TransformerImpedance) -> ImpedanceUsed {
    let source = match impedance.source {
        crate::result::ImpedanceSource::EnteredRAndX => "R and X as entered",
        crate::result::ImpedanceSource::EnteredZAndXOverR => "Z and X/R as entered",
        crate::result::ImpedanceSource::TypicalXOverR => "Z as entered, typical X/R of the curve",
        crate::result::ImpedanceSource::PureReactance => "Z as entered, taken as a pure reactance",
    };
    let r_pu = quantity(impedance.r_pu, Unit::PerUnit);
    let x_pu = quantity(impedance.x_pu, Unit::PerUnit);
    let base_mva = quantity(impedance.base_mva, Unit::Mva);
    let lookup_mva = (impedance.lookup_mva()).map(|lookup| quantity(lookup, Unit::Mva));
    let x_over_r = (impedance.x_over_r).map(|x_over_r| quantity(x_over_r, Unit::Dimensionless));
    let mut text = format!(
        "R = {}, X = {} on {} ({source}",
        r_pu.text, x_pu.text, base_mva.text
    );
    if let (Some(lookup), Some(x_over_r)) = (&lookup_mva, &x_over_r) {
        text.push_str(&format!(": X/R {} read at {}", x_over_r.text, lookup.text));
        if impedance.out_of_range() {
            text.push_str(", the end of the curve");
        }
    }
    text.push(')');
    ImpedanceUsed {
        pair: pair.to_string(),
        base_mva,
        r_pu,
        x_pu,
        x_over_r,
        source: impedance.source,
        lookup_mva,
        out_of_range: impedance.out_of_range(),
        text,
    }
}

/// The pair of windings between two ports of a three-winding transformer.
fn pair_of(one: Port, other: Port) -> Option<WindingPair> {
    match (one.min(other), one.max(other)) {
        (Port::W1, Port::W2) => Some(WindingPair::W1W2),
        (Port::W1, Port::W3) => Some(WindingPair::W1W3),
        (Port::W2, Port::W3) => Some(WindingPair::W2W3),
        _ => None,
    }
}

/// `ImpedanceUsed` of the GSU between the two ports of the path
/// (architecture 17.1): the entry of a two-winding transformer, or of the
/// pair of windings the path passes.
pub(crate) fn impedance_on_path(
    impedance: &GsuImpedance,
    relay_port: Port,
    grid_port: Port,
) -> Option<ImpedanceUsed> {
    match impedance {
        GsuImpedance::Two(two) => Some(impedance_used("hv-lv", two)),
        GsuImpedance::Three(three) => pair_of(relay_port, grid_port)
            .map(|pair| impedance_used(pair.label(), &three.pair(pair).entered)),
    }
}

// ---------------------------------------------------------------------------
// Calculated voltage (8.5, 8.6)
// ---------------------------------------------------------------------------

/// A calculated low-voltage-side voltage (architecture 8.5 and 8.6).
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Calculated {
    /// `|V_ls|` (8.5), or `|V_k|` of the winding of the relay (8.6), in per
    /// unit of the nominal voltage referred through the GSU.
    pub v_pu: f64,
    pub method: VoltageMethod,
    /// 0 for the closed form; the passes made for the star equivalent.
    pub iterations: u32,
    /// The whole flow through the transformer, MW and Mvar.
    pub flow: (f64, f64),
    /// The power base of the calculation.
    pub base_mva: f64,
    /// What entered the calculation, for the step `V_ls` (architecture
    /// 9.4, "The steps shown"): the flow, the impedance on its base and
    /// the voltage at the high-voltage terminals.
    pub substitution: String,
}

/// A per-unit impedance as a step prints it.
fn impedance_text(z_pu: Complex) -> String {
    format!(
        "{} + j {}",
        quantity(z_pu.re, Unit::PerUnit).text,
        quantity(z_pu.im, Unit::PerUnit).text
    )
}

/// A flow as a step prints it.
fn flow_text((mw, mvar): (f64, f64)) -> String {
    format!(
        "{} + j {}",
        quantity(mw, Unit::Mw).text,
        quantity(mvar, Unit::Mvar).text
    )
}

/// The calculated voltage at the low-voltage side of the one transformer
/// of `G` for one configuration (architecture 8.5, method, and 8.6).
///
/// `units` holds the units of the calculation that are in service, each
/// with its flow in MW and Mvar (8.5: without margins, no reactive device
/// and no load). A two-winding GSU carries the whole flow, on the base
/// `impedance.baseMva`, and the closed form gives the voltage; a
/// three-winding GSU carries on each winding other than `grid_port` the
/// flow of the units in the generator zone of that winding, on the base
/// `z12.baseMva`, and the iteration on the star equivalent gives the
/// voltage of the winding at `relay_port`.
///
/// A refusal of the kernel is no number: `ExactVoltageError` (the load at
/// or beyond the largest the transformer carries, or a value that cannot
/// be represented) is `voltage-solution-infeasible`, any
/// `StarVoltageError` is `voltage-solution-not-converged`, and the option
/// is `notAvailable`.
pub(crate) fn calculated_voltage(
    net: &Net,
    at: &InputRef,
    gsu: usize,
    (relay_port, grid_port): (Port, Port),
    impedance: &GsuImpedance,
    units: &[(usize, f64, f64)],
    raised: &mut Vec<Diagnostic>,
) -> Result<Calculated, Lack> {
    let name = net.label(gsu);
    let total = units
        .iter()
        .fold((0.0, 0.0), |(p, q), (_, mw, mvar)| (p + mw, q + mvar));
    let infeasible = |raised: &mut Vec<Diagnostic>, detail: String| {
        raise(
            raised,
            Diagnostic {
                severity: Severity::Warning,
                code: DiagnosticCode::VoltageSolutionInfeasible,
                message: format!(
                    "The calculated voltage at {name} has no solution for a flow of {} and {}: {detail} The options with a calculated voltage are not available for that load.",
                    quantity(total.0, Unit::Mw).text,
                    quantity(total.1, Unit::Mvar).text
                ),
                at: Some(at.clone()),
                related: vec![net.input_ref(gsu)],
            },
        );
        Lack::not_available(format!(
            "The voltage equation of {name} gives no voltage for the load of a configuration (voltage-solution-infeasible)."
        ))
    };
    match impedance {
        GsuImpedance::Two(two) => {
            let s_pu = match per_unit_power(total.0, total.1, two.base_mva) {
                Ok(s_pu) => s_pu,
                Err(error) => return Err(infeasible(raised, format!("{error}."))),
            };
            match low_side_voltage_exact(s_pu, two.z_pu()) {
                Ok(voltage) => Ok(Calculated {
                    v_pu: voltage.v_ls_abs_pu,
                    method: VoltageMethod::ExactClosedForm,
                    iterations: 0,
                    flow: total,
                    base_mva: two.base_mva,
                    substitution: format!(
                        "S = {} on {}, Z = {}, V_hs = {}",
                        flow_text(total),
                        quantity(two.base_mva, Unit::Mva).text,
                        impedance_text(two.z_pu()),
                        quantity(HIGH_SIDE_VOLTAGE_PU, Unit::PerUnit).text
                    ),
                }),
                Err(error) => Err(infeasible(raised, format!("{error}."))),
            }
        }
        GsuImpedance::Three(three) => {
            let not_converged = |raised: &mut Vec<Diagnostic>, detail: String| {
                raise(
                    raised,
                    Diagnostic {
                        severity: Severity::Warning,
                        code: DiagnosticCode::VoltageSolutionNotConverged,
                        message: format!(
                            "The voltage calculation for the three-winding transformer {name} reached no result for a flow of {} and {}: {detail} The options with a calculated voltage are not available for that load.",
                            quantity(total.0, Unit::Mw).text,
                            quantity(total.1, Unit::Mvar).text
                        ),
                        at: Some(at.clone()),
                        related: vec![net.input_ref(gsu)],
                    },
                );
                Lack::not_available(format!(
                    "The voltage calculation of {name} reached no result for the load of a configuration (voltage-solution-not-converged)."
                ))
            };
            let other = [Port::W1, Port::W2, Port::W3]
                .into_iter()
                .find(|port| *port != relay_port && *port != grid_port);
            let leg = |port: Port| winding_of(port).and_then(|winding| three.star.leg(winding));
            let (Some(other), Some(z_g), Some(z_a)) = (other, leg(grid_port), leg(relay_port))
            else {
                return Err(Lack::invalid(format!(
                    "The path of the element does not pass two windings of {name}."
                )));
            };
            let Some(z_b) = leg(other) else {
                return Err(Lack::invalid(format!(
                    "The path of the element does not pass two windings of {name}."
                )));
            };
            // The flow of each winding: the units in its generator zone.
            let flow_of = |port: Port| -> (f64, f64) {
                let zone = net.node_at(gsu, port).map(|node| {
                    net.reach(
                        &[node],
                        &Walk {
                            stop_at_gsu: true,
                            ..Walk::default()
                        },
                    )
                });
                units.iter().fold((0.0, 0.0), |(p, q), (unit, mw, mvar)| {
                    let inside = net.node_at(*unit, Port::T).is_some_and(|node| {
                        (zone.as_ref()).is_some_and(|zone| zone.get(node).copied().unwrap_or(false))
                    });
                    if inside {
                        (p + mw, q + mvar)
                    } else {
                        (p, q)
                    }
                })
            };
            let base = three.common_base_mva;
            let branch = |port: Port, z_pu: Complex| {
                let (mw, mvar) = flow_of(port);
                per_unit_power(mw, mvar, base).map(|s_pu| StarBranch { z_pu, s_pu })
            };
            let substitution = |passes: u32| {
                format!(
                    "on {}: Z_{} = {}, Z_{} = {}, Z_{} = {}; S_{} = {}, S_{} = {}; V at {} = {}; {passes} passes",
                    quantity(base, Unit::Mva).text,
                    grid_port.name(),
                    impedance_text(z_g),
                    relay_port.name(),
                    impedance_text(z_a),
                    other.name(),
                    impedance_text(z_b),
                    relay_port.name(),
                    flow_text(flow_of(relay_port)),
                    other.name(),
                    flow_text(flow_of(other)),
                    grid_port.name(),
                    quantity(HIGH_SIDE_VOLTAGE_PU, Unit::PerUnit).text
                )
            };
            let (a, b) = match (branch(relay_port, z_a), branch(other, z_b)) {
                (Ok(a), Ok(b)) => (a, b),
                (Err(error), _) | (_, Err(error)) => {
                    return Err(not_converged(raised, format!("{error}.")))
                }
            };
            match three_winding_voltages(z_g, a, b) {
                Ok(voltages) => {
                    let v_pu = voltages.v_a_pu.abs();
                    if !(v_pu.is_finite() && v_pu > 0.0) {
                        return Err(not_converged(
                            raised,
                            "the voltage cannot be represented.".to_string(),
                        ));
                    }
                    Ok(Calculated {
                        v_pu,
                        method: VoltageMethod::ThreeWindingStar,
                        iterations: voltages.passes,
                        flow: total,
                        base_mva: base,
                        substitution: substitution(voltages.passes),
                    })
                }
                Err(error) => Err(not_converged(raised, format!("{error}."))),
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Simulated voltage and Reactive Power (8.7)
// ---------------------------------------------------------------------------

/// What a simulation result gives an option (architecture 8.7).
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Simulated {
    /// `coincidentKv`: the voltage at the relay location.
    pub kv: f64,
    /// `maxMvar`: the Reactive Power of the synchronous units.
    pub max_mvar: f64,
    pub reference: String,
    /// Where the result is entered, for a reader.
    pub source: String,
}

/// What is asked of a simulation result for one configuration.
#[derive(Debug, Clone, Copy)]
pub(crate) struct SimulationAsk<'a> {
    pub configuration: &'a ElementConfiguration,
    /// The place of the relay (`Derivation.simulationLocation`).
    pub required: SimulationLocation,
    /// Options 1c, 2c, 7c, 8c and 9c: rule 3 may give the result of one
    /// unit.
    pub unit_level: bool,
    /// The synchronous units in effect that are in service.
    pub synchronous: &'a [usize],
    /// The sum of their `MW_c`; `None` while one of them cannot be formed.
    pub sum_mw: Option<f64>,
    /// The relay location node.
    pub location: Option<usize>,
}

fn location_text(location: SimulationLocation) -> &'static str {
    match location {
        SimulationLocation::GeneratorBus => "the generator bus",
        SimulationLocation::GsuHighSide => "the high-voltage side of the GSU",
        SimulationLocation::RemoteEndOfLine => "the remote end of the line",
    }
}

/// The simulation result used for a configuration (architecture 8.7), or
/// what the option lacks.
///
/// The first of: an entry of the element whose `configurationId` is the id
/// of the configuration or of a combination it also stands for; an entry
/// of the element without `configurationId`; for the options of a
/// generating unit, `fieldForcing` of the one synchronous unit in effect in
/// service, when no transformer lies between the relay and the unit. None:
/// a missing input at `simulations` of the element. A member of the entry
/// found that is not entered (a value, the place, the provenance) is a
/// missing input at its own field. An entry whose entered members show
/// that it cannot be used makes the option `invalidInputs` and raises
/// `simulation-not-usable`: another place than that of the relay, a Real
/// Power before field forcing below the sum of `MW_c`, a Reactive Power of
/// 0 with a synchronous unit in service.
pub(crate) fn simulation(
    net: &Net,
    specs: &[FieldSpec],
    device: &Device,
    element: &ProtectionElement,
    ask: &SimulationAsk,
    raised: &mut Vec<Diagnostic>,
) -> Result<Simulated, Lack> {
    let summary = &ask.configuration.summary;
    let stands_for =
        |id: &str| summary.id == id || summary.also_stands_for.iter().any(|other| other.id == id);
    let name = name_or_id(&element.label, &element.id);
    let of_element = (element.simulations.iter().enumerate())
        .find(|(_, entry)| (entry.configuration_id.as_deref()).is_some_and(stands_for))
        .or_else(|| {
            (element.simulations.iter().enumerate())
                .find(|(_, entry)| entry.configuration_id.is_none())
        });
    // Rule 3: the result of the one synchronous unit in service.
    let of_unit = || -> Option<(usize, &SimulationResult)> {
        let [unit] = ask.synchronous else {
            return None;
        };
        if !ask.unit_level {
            return None;
        }
        let Some(Component::SyncGenerator(generator)) = net.node(*unit).map(|n| &n.component)
        else {
            return None;
        };
        let level = net.reach(&[ask.location?], &LEVEL);
        let at_relay = net
            .node_at(*unit, Port::T)
            .is_some_and(|node| level.get(node).copied().unwrap_or(false));
        generator
            .field_forcing
            .as_ref()
            .filter(|_| at_relay)
            .map(|entry| (*unit, entry))
    };
    let (entry, at, prefix, scope, kind, owner, source) = match (of_element, of_unit()) {
        (Some((index, entry)), _) => (
            entry,
            element_ref(device, element, &format!("simulations[{index}]")),
            format!("simulations[{index}]"),
            FieldScope::Element,
            "",
            name.to_string(),
            format!("simulation result {} of element {name}", index + 1),
        ),
        (None, Some((unit, entry))) => (
            entry,
            node_ref(net, unit, "component.fieldForcing"),
            "component.fieldForcing".to_string(),
            FieldScope::Node,
            "syncGenerator",
            net.label(unit),
            format!("field-forcing result of {}", net.label(unit)),
        ),
        (None, None) => {
            return Err(Lack::missing(missing_input(
                element_ref(device, element, "simulations"),
                MissingKind::Value,
                "A simulation result: highest Reactive Power, coincident voltage, place, Real Power before field forcing, reference, date and case",
                name,
                format!(
                    "No simulation result is entered for the configuration \"{}\" of element {name}. Results of single units are not added to one another: with several synchronous units in service the result is entered on the element.",
                    summary.name
                ),
            )));
        }
    };

    // A member that is not entered is a missing input at its own field;
    // what is entered and cannot be used is a problem of the entry.
    let mut lack = Lack::default();
    let mut problems: Vec<String> = Vec::new();
    let member = |key: &str| InputRef {
        path: format!("{prefix}.{key}"),
        ..at.clone()
    };
    let mut number = |key: &str, value: Option<f64>, raised: &mut Vec<Diagnostic>| {
        let field = Field {
            at: member(key),
            scope,
            kind,
            owner: &owner,
        };
        take(entered(specs, &field, value, raised), &mut lack)
    };
    let max_mvar = number("maxMvar", entry.max_mvar, raised);
    let kv = number("coincidentKv", entry.coincident_kv, raised);
    let initial_mw = number("initialMw", entry.initial_mw, raised);
    let mut not_entered = |key: &str, kind: MissingKind, expects: &str, what: &str| {
        lack.add(&Lack::missing(missing_input(
            member(key),
            kind,
            expects,
            &owner,
            format!("The {source} is not complete: {what} is not entered."),
        )));
    };
    match entry.location {
        None => not_entered(
            "location",
            MissingKind::Choice,
            "Where the result was taken: at the generator bus, at the high-voltage side of the GSU or at the remote end of the line",
            "its place",
        ),
        Some(place) if place != ask.required => problems.push(format!(
            "it was taken at {}, and the relay is at {}; a result taken at another place is neither converted nor used",
            location_text(place),
            location_text(ask.required)
        )),
        Some(_) => {}
    }
    for (text, key, expects, what) in [
        (
            &entry.reference,
            "reference",
            "The study or the document that holds the result",
            "its reference",
        ),
        (&entry.date, "date", "Date of the simulation", "its date"),
        (
            &entry.case,
            "case",
            "The case and the configuration that were simulated",
            "the case that was simulated",
        ),
    ] {
        if text.trim().is_empty() {
            not_entered(key, MissingKind::Value, expects, what);
        }
    }
    if let (Some(initial), Some(sum)) = (initial_mw, ask.sum_mw) {
        if !is_at_least(initial, sum) {
            problems.push(format!(
                "its Real Power before field forcing, {}, is below the Real Power of the synchronous units in service in \"{}\", {}",
                quantity(initial, Unit::Mw).text,
                summary.name,
                quantity(sum, Unit::Mw).text
            ));
        }
    }
    if let Some(mvar) = max_mvar {
        if !ask.synchronous.is_empty() && mvar <= 0.0 {
            problems.push(format!(
                "its Reactive Power is 0 while a synchronous unit is in service in \"{}\"",
                summary.name
            ));
        }
    }
    if !problems.is_empty() {
        raise(
            raised,
            Diagnostic {
                severity: Severity::Warning,
                code: DiagnosticCode::SimulationNotUsable,
                message: format!(
                    "The {source} cannot be used: {}. The options with a simulated voltage are not calculated with it.",
                    problems.join("; ")
                ),
                at: Some(at),
                related: Vec::new(),
            },
        );
        lack.add(&Lack::invalid(format!(
            "The {source} is entered and cannot be used (simulation-not-usable)."
        )));
    }
    match (kv, max_mvar, lack.is_empty()) {
        (Some(kv), Some(max_mvar), true) => Ok(Simulated {
            kv,
            max_mvar,
            reference: entry.reference.clone(),
            source,
        }),
        _ => Err(lack),
    }
}

/// The entries of `simulations` whose `configurationId` names no
/// combination that is evaluated for the element (architecture 8.7): each
/// raises `simulation-not-usable`, and the options with a simulated
/// voltage are `invalidInputs` while such an entry stands. `evaluated`
/// holds the ids of the configurations of the element and of the
/// combinations they stand for. The message says whether the id names no
/// generated combination or one that is not evaluated for the element.
pub(crate) fn stray_simulations(
    device: &Device,
    element: &ProtectionElement,
    generated: &Generated,
    evaluated: &[String],
    raised: &mut Vec<Diagnostic>,
) -> Lack {
    let name = name_or_id(&element.label, &element.id);
    let mut lack = Lack::default();
    for (index, entry) in element.simulations.iter().enumerate() {
        let Some(id) = entry.configuration_id.as_deref() else {
            continue;
        };
        if evaluated.iter().any(|known| known == id) {
            continue;
        }
        let which = if generated.combination(id).is_some() {
            "is not evaluated for the element: a state of it is de-selected, or no unit behind the element is in service in it"
        } else {
            "names no operating configuration that is generated for the plant"
        };
        raise(
            raised,
            Diagnostic {
                severity: Severity::Warning,
                code: DiagnosticCode::SimulationNotUsable,
                message: format!(
                    "The simulation result {} of element {name} cannot be used: its configuration \"{id}\" {which}. The options with a simulated voltage are not calculated while it stands.",
                    index + 1
                ),
                at: Some(element_ref(
                    device,
                    element,
                    &format!("simulations[{index}].configurationId"),
                )),
                related: Vec::new(),
            },
        );
        lack.add(&Lack::invalid(format!(
            "The simulation result {} of element {name} names a configuration that is not evaluated (simulation-not-usable).",
            index + 1
        )));
    }
    lack
}
