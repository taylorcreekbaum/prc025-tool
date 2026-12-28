//! Relay location and the cut: rules, section 5 (`docs/architecture.md`).
//!
//! [`locate`] reads one protective element: its current inputs and their
//! CTs (5.1), the cut (5.2), the two sides (5.3), the units behind, the
//! generator zone and the part behind (5.4), the path to the grid (5.5) and
//! the voltage input (5.7). The class and the application are decided from
//! these facts by `super::application` (section 6).

use crate::basis_record::name_or_id;
use crate::calc::ratio::ratios_equal;
use crate::catalog::DiagnosticCode;
use crate::model::{
    Component, CtConnection, ElementFunction, InputConfig, Node, ParallelExportPaths,
    ProtectionElement, Relay, TransformerRole, VtConnection,
};
use crate::result::{
    DeviceKind, Diagnostic, InputRef, InputUse, MissingInput, MissingKind, RefTarget, Severity,
    SplitOutcome,
};

use super::equipment::{high_voltage_port, is_unit, role_of, winding_ports, Equipment};
use super::network::{BranchKind, Net, Port, Walk};

/// A device that carries protective elements: a relay, or a breaker with a
/// trip unit.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Device<'a> {
    /// Position of the relay or breaker in `Project.nodes`.
    pub position: usize,
    pub node: &'a Node,
    pub kind: DeviceKind,
    /// The relay, for a relay.
    pub relay: Option<&'a Relay>,
}

/// The neutral-side CTs of the project and the CTs that a neutral lead
/// makes invalid (architecture 5.2, items 2 and 4).
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct NeutralLeads {
    /// Each neutral-side CT with its unit, both by position.
    pub cts: Vec<(usize, usize)>,
    /// The CTs of a neutral chain that holds something other than port `n`
    /// and primary terminals of CTs: each raises `ct-not-in-series`.
    pub invalid: Vec<usize>,
}

impl NeutralLeads {
    /// The unit whose neutral-side CT this is.
    pub(crate) fn unit_of(&self, ct: usize) -> Option<usize> {
        (self.cts.iter())
            .find(|(own, _)| *own == ct)
            .map(|(_, unit)| *unit)
    }
}

/// The neutral chains of the generating units (architecture 5.2, items 2
/// and 4): the electrical node of port `n` of a unit with every node
/// reached from it through the primaries of CTs alone.
pub(crate) fn neutral_leads(net: &Net, equipment: &Equipment) -> NeutralLeads {
    let mut leads = NeutralLeads::default();
    let through_cts = Walk {
        cts_only: true,
        ..Walk::default()
    };
    for unit in &equipment.units {
        let Some(start) = net.node_at(*unit, Port::N) else {
            continue;
        };
        let chain = net.reach(&[start], &through_cts);
        let in_chain = |node: usize| chain.get(node).copied().unwrap_or(false);
        let mut cts: Vec<usize> = Vec::new();
        let mut cts_alone = true;
        for (position, port, node) in net.all_terminals() {
            if !in_chain(node) {
                continue;
            }
            let is_ct = matches!(
                net.node(position).map(|node| &node.component),
                Some(Component::Ct(_))
            );
            if is_ct {
                if !cts.contains(&position) {
                    cts.push(position);
                }
            } else if !(position == *unit && port == Port::N) {
                cts_alone = false;
            }
        }
        for ct in cts {
            if cts_alone {
                if leads.unit_of(ct).is_none() {
                    leads.cts.push((ct, *unit));
                }
            } else if !leads.invalid.contains(&ct) {
                leads.invalid.push(ct);
            }
        }
    }
    leads
}

/// What section 5 finds for one element. Positions are positions in
/// `Project.nodes`; nodes are electrical nodes of the [`Net`].
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Location {
    /// The current inputs in the order the element names them, with their
    /// CTs (5.1); for a trip unit one entry, the breaker.
    pub current_inputs: Vec<InputUse>,
    /// The voltage input with its VT (5.7), where the element names one or
    /// needs one.
    pub voltage_input: Option<InputUse>,
    /// The inputs of the relay that the element reads, by their positions
    /// in `Relay.inputs`: its current inputs, then its voltage input.
    pub inputs_read: Vec<usize>,
    /// The VTs wired to its voltage input, by position.
    pub vts: Vec<usize>,
    /// The devices of the cut (5.2), in file order: the CTs of the inputs,
    /// or the breaker of a trip unit. Listed also where the cut could not
    /// be made.
    pub cut: Vec<usize>,
    /// True when the cut is made: every input is resolved and has a CT, the
    /// CTs are in series and lie in one voltage level.
    pub cut_made: bool,
    /// The units whose neutral-side CTs are devices of the cut.
    pub neutral_units: Vec<usize>,
    /// True when every device of the cut is a neutral-side CT.
    pub neutral_only: bool,
    /// `T`: the electrical nodes the removed branches touched, in file
    /// order.
    pub t_nodes: Vec<usize>,
    pub split: Option<SplitOutcome>,
    /// Outcome `neitherSideReachesGrid`: a node of `T` reaches a grid symbol
    /// with the UATs joined, the cut in place (row 1 of section 6).
    pub reaches_grid_with_uats: bool,
    /// Outcome `bothSidesReachGrid`: every node of `T` reaches a grid symbol,
    /// the cut in place, without passing a GSU: the element is on one of
    /// several export paths (5.3, case 1).
    pub on_export_path: bool,
    /// Case 1 under the option `allConnectedGeneration`: the element is
    /// evaluated without a split.
    pub evaluated_without_split: bool,
    /// One mark for every electrical node: *behind*. Empty where the
    /// element has no *behind*.
    pub behind: Vec<bool>,
    /// True where the element has a *behind*: the outcome `split`, or an
    /// element evaluated without a split.
    pub has_behind: bool,
    /// The grid-side nodes of the cut, in file order.
    pub grid_side: Vec<usize>,
    /// The nodes of `T` that lie in *behind*.
    pub unit_side: Vec<usize>,
    /// The relay location node (5.3).
    pub location: Option<usize>,
    /// The grid symbols reached from the grid-side nodes.
    pub grids: Vec<usize>,
    /// `B`: the units behind (5.4, item 4), in file order.
    pub units_behind: Vec<usize>,
    /// `Z`: the units of the generator zone of the relay location node
    /// (5.4, item 5), in file order.
    pub zone_units: Vec<usize>,
    /// One mark for every electrical node: the generator zone of the relay
    /// location node.
    pub zone: Vec<bool>,
    /// The relay location node reaches a grid symbol, the cut in place,
    /// without passing a transformer of role `gsu`.
    pub reaches_grid_without_gsu: bool,
    /// The UATs of the element (5.4, item 6): the transformers of role
    /// `uat` whose high-voltage terminal is in a node of *behind*.
    pub uats: Vec<usize>,
    /// "The unit alone" (5.4, item 6).
    pub unit_alone: bool,
    /// "More than the UAT" (5.4, item 6): the loads, reactive devices and
    /// transformers with a winding in the part behind other than the
    /// high-voltage winding of a UAT, in file order.
    pub beside_uat: Vec<usize>,
    /// The reactive devices in the part behind (5.6, item 1).
    pub reactive_devices: Vec<usize>,
    /// The least number of transformers of role `gsu` between a unit of `B`
    /// and the cut, within *behind*, for every unit of `B` (5.5, further
    /// rules 2 and 3). `None` for a unit that does not reach the cut there.
    pub gsus_to_cut: Vec<Option<usize>>,
    /// The least number of transformers of role `gsu` between the relay
    /// location node and a grid symbol, the cut in place.
    pub gsus_to_grid: Option<usize>,
    /// The branches of the path to the grid (5.5), from the relay location
    /// node, each as its position in `Net::branches` with the node it is
    /// entered from and the node it leads to.
    pub path: Vec<(usize, usize, usize)>,
    /// The breakers drawn open on the boundary of *behind* (5.4, item 3).
    pub open_on_boundary: Vec<usize>,
    /// The CTs of the inputs whose installed or programmed ratios differ
    /// (5.1, item 4): the reason `summed-inputs-different-ratio`.
    pub ratios_differ: Option<Vec<usize>>,
    /// The Errors on the element's own record and the Infos of this
    /// section, in the order raised.
    pub diagnostics: Vec<Diagnostic>,
    pub missing: Vec<MissingInput>,
}

impl Location {
    /// Whether an electrical node is in *behind*.
    pub(crate) fn is_behind(&self, node: usize) -> bool {
        self.behind.get(node).copied().unwrap_or(false)
    }

    /// "`B` equals `Z`" (5.4, item 5): every unit of `Z` is in `B`.
    pub(crate) fn behind_equals_zone(&self) -> bool {
        (self.zone_units.iter()).all(|unit| self.units_behind.contains(unit))
    }
}

/// A reference to a field of an element (architecture 19.2).
pub(crate) fn element_ref(device: &Device, element: &ProtectionElement, path: &str) -> InputRef {
    InputRef {
        target: RefTarget::Element,
        node_id: Some(device.node.id.clone()),
        element_id: Some(element.id.clone()),
        edge_id: None,
        path: path.to_string(),
    }
}

/// A reference to a field of a node (architecture 19.2).
fn node_ref(net: &Net, position: usize, path: &str) -> InputRef {
    InputRef {
        target: RefTarget::Node,
        node_id: Some(net.id(position)),
        path: path.to_string(),
        ..InputRef::default()
    }
}

fn error(code: DiagnosticCode, message: String, at: InputRef, related: Vec<InputRef>) -> Diagnostic {
    Diagnostic {
        severity: Severity::Error,
        code,
        message,
        at: Some(at),
        related,
    }
}

/// True for an element that needs a VT on its voltage input (5.7, item 1).
pub(crate) fn uses_voltage(element: &ProtectionElement) -> bool {
    !matches!(element.function, ElementFunction::Overcurrent(_))
}

/// A number as the user entered it: its shortest decimal form.
fn entered(value: Option<f64>) -> String {
    value.map_or_else(|| "?".to_string(), |value| value.to_string())
}

/// A ratio `primary / secondary`, where both are entered and the ratio is a
/// positive number.
fn ratio(primary: Option<f64>, secondary: Option<f64>) -> Option<f64> {
    match (primary, secondary) {
        (Some(primary), Some(secondary)) if primary > 0.0 && secondary > 0.0 => {
            Some(primary / secondary)
        }
        _ => None,
    }
}

fn connection_text(connection: Option<CtConnection>) -> &'static str {
    match connection {
        Some(CtConnection::Wye) => " wye",
        Some(CtConnection::Delta) => " delta",
        None => "",
    }
}

/// The section 5 facts of one element (architecture 5.1 to 5.7).
pub(crate) fn locate(
    net: &Net,
    leads: &NeutralLeads,
    device: &Device,
    element: &ProtectionElement,
) -> Location {
    let mut found = Location::default();
    let resolved = match device.relay {
        Some(relay) => current_inputs(net, device, relay, element, &mut found),
        None => {
            // 5.1, item 5: the breaker of a trip unit plays the role of the
            // CT; there is no input and no wiring.
            found.cut = vec![device.position];
            found.current_inputs = vec![InputUse {
                sources: vec![net.node_ref(device.position)],
                reference: true,
                ..InputUse::default()
            }];
            true
        }
    };
    let in_series = cts_in_series(net, leads, device, element, &mut found);
    let one_level = resolved && in_series && one_voltage_level(net, leads, device, element, &mut found);
    found.cut_made = resolved && in_series && one_level && !found.cut.is_empty();
    if found.cut_made {
        make_cut(net, leads, &mut found);
        two_sides(net, &mut found);
        part_behind(net, &mut found);
        paths(net, &mut found);
    }
    if let Some(relay) = device.relay {
        voltage_input(net, device, relay, element, &mut found);
    }
    found
}

/// 5.1, items 1 to 4: the current inputs of a relay element and their CTs.
/// True when every input is resolved and has a CT.
fn current_inputs(
    net: &Net,
    device: &Device,
    relay: &Relay,
    element: &ProtectionElement,
    found: &mut Location,
) -> bool {
    let is_current = |position: usize| {
        matches!(
            relay.inputs.get(position).map(|input| &input.config),
            Some(InputConfig::Current(_))
        )
    };
    // Item 1: the inputs named, or the only current input of the relay.
    let mut inputs: Vec<usize> = Vec::new();
    let mut resolved = true;
    if element.current_inputs.is_empty() {
        let own: Vec<usize> = (0..relay.inputs.len()).filter(|p| is_current(*p)).collect();
        match own.as_slice() {
            [only] => inputs.push(*only),
            _ => {
                resolved = false;
                found.missing.push(MissingInput {
                    at: element_ref(device, element, "currentInputs"),
                    kind: MissingKind::Choice,
                    expects: "the current input of the relay that the element measures".to_string(),
                    node_name: device.node.name.clone(),
                    description: format!(
                        "Current input of element {}",
                        name_or_id(&element.label, &element.id)
                    ),
                    needed_by: Vec::new(),
                    required: true,
                });
            }
        }
    }
    for (place, id) in element.current_inputs.iter().enumerate() {
        let position = (relay.inputs.iter()).position(|input| input.id == *id);
        let twice = (element.current_inputs.iter().take(place)).any(|earlier| earlier == id);
        match position.filter(|position| is_current(*position) && !twice) {
            Some(position) => inputs.push(position),
            None => {
                resolved = false;
                let why = if twice {
                    "names it twice"
                } else if position.is_some() {
                    "names it as a current input, and it is a voltage input"
                } else {
                    "names it, and the relay has no such input"
                };
                found.diagnostics.push(error(
                    DiagnosticCode::RelayInputUnknown,
                    format!(
                        "Element {} of {}: input \"{id}\": the element {why}.",
                        name_or_id(&element.label, &element.id),
                        name_or_id(&device.node.name, &device.node.id)
                    ),
                    element_ref(device, element, &format!("currentInputs[{place}]")),
                    Vec::new(),
                ));
            }
        }
    }

    found.inputs_read = inputs.clone();

    // Items 2 and 3: the CTs of every input.
    let mut connections: Vec<CtConnection> = Vec::new();
    let mut installed: Vec<Option<f64>> = Vec::new();
    let mut programmed: Vec<Option<f64>> = Vec::new();
    for (place, input) in inputs.iter().enumerate() {
        let Some(relay_input) = relay.inputs.get(*input) else {
            continue;
        };
        let InputConfig::Current(config) = &relay_input.config else {
            continue;
        };
        let cts = net.sources(device.position, *input);
        let data: Vec<&crate::model::Ct> = (cts.iter())
            .filter_map(|ct| match net.node(*ct).map(|node| &node.component) {
                Some(Component::Ct(ct)) => Some(ct),
                _ => None,
            })
            .collect();
        if cts.is_empty() {
            resolved = false;
            found.missing.push(MissingInput {
                at: node_ref(net, device.position, &format!("component.inputs[{input}]")),
                kind: MissingKind::Connection,
                expects: "a CT wired to this input".to_string(),
                node_name: device.node.name.clone(),
                description: format!(
                    "CT on current input {}",
                    name_or_id(&relay_input.label, &relay_input.id)
                ),
                needed_by: Vec::new(),
                required: true,
            });
        }
        let first = data.first();
        let same = |a: Option<f64>, b: Option<f64>| match (a, b) {
            (Some(a), Some(b)) => a == b,
            _ => true,
        };
        let differ = data.iter().any(|ct| {
            first.is_some_and(|first| {
                !same(first.primary_a, ct.primary_a)
                    || !same(first.secondary_a, ct.secondary_a)
                    || (first.connection.is_some()
                        && ct.connection.is_some()
                        && first.connection != ct.connection)
            })
        });
        if differ {
            found.diagnostics.push(error(
                DiagnosticCode::SummedCtRatioMismatch,
                format!(
                    "The CTs wired to current input {} of {} differ in primary rating, secondary rating or connection: {}. CTs paralleled on one input have one ratio and one connection.",
                    name_or_id(&relay_input.label, &relay_input.id),
                    name_or_id(&device.node.name, &device.node.id),
                    net.labels(&cts)
                ),
                node_ref(net, device.position, &format!("component.inputs[{input}]")),
                cts.iter().map(|ct| net.input_ref(*ct)).collect(),
            ));
        }
        for ct in &data {
            if let Some(connection) = ct.connection {
                if !connections.contains(&connection) {
                    connections.push(connection);
                }
            }
        }
        let installed_ratio = first.and_then(|ct| ratio(ct.primary_a, ct.secondary_a));
        let programmed_ratio = ratio(config.ct_primary_a, config.ct_secondary_a);
        installed.push(installed_ratio);
        programmed.push(programmed_ratio);
        found.current_inputs.push(InputUse {
            input_id: relay_input.id.clone(),
            input_label: relay_input.label.clone(),
            sources: cts.iter().map(|ct| net.node_ref(*ct)).collect(),
            installed_ratio: first.map_or_else(String::new, |ct| {
                format!(
                    "{}:{}{}",
                    entered(ct.primary_a),
                    entered(ct.secondary_a),
                    connection_text(ct.connection)
                )
            }),
            programmed_ratio: format!(
                "{}:{}{}",
                entered(config.ct_primary_a),
                entered(config.ct_secondary_a),
                connection_text(config.ct_connection)
            ),
            // Architecture 11.3, item 1: the two ratios differ.
            mismatch: match (installed_ratio, programmed_ratio) {
                (Some(installed), Some(programmed)) => !ratios_equal(installed, programmed),
                _ => false,
            },
            reference: place == 0,
        });
        for ct in cts {
            if !found.cut.contains(&ct) {
                found.cut.push(ct);
            }
        }
    }
    found.cut.sort_unstable();

    // Item 4: several inputs are summed by the relay.
    if inputs.len() > 1 {
        if connections.len() > 1 {
            found.diagnostics.push(error(
                DiagnosticCode::SummedCtRatioMismatch,
                format!(
                    "The CTs of the current inputs that element {} sums differ in connection: {}.",
                    name_or_id(&element.label, &element.id),
                    net.labels(&found.cut)
                ),
                element_ref(device, element, "currentInputs"),
                found.cut.iter().map(|ct| net.input_ref(*ct)).collect(),
            ));
        }
        let differ = |ratios: &[Option<f64>]| {
            let known: Vec<f64> = ratios.iter().flatten().copied().collect();
            known.len() == ratios.len()
                && (known.iter()).any(|a| known.iter().any(|b| !ratios_equal(*a, *b)))
        };
        if differ(&installed) || differ(&programmed) {
            found.ratios_differ = Some(found.cut.clone());
        }
    }
    resolved
}

/// 5.2, items 3 and 4: `ct-not-in-series` for every CT of the element that
/// has a primary terminal that is not connected or both primary terminals
/// in one electrical node, or that hangs on a neutral lead with something
/// other than CTs. True when every CT is in series.
fn cts_in_series(
    net: &Net,
    leads: &NeutralLeads,
    device: &Device,
    element: &ProtectionElement,
    found: &mut Location,
) -> bool {
    if device.relay.is_none() {
        return true;
    }
    let mut in_series = true;
    for ct in found.cut.clone() {
        let (a, b) = (net.node_at(ct, Port::A), net.node_at(ct, Port::B));
        let open_ends = [a, b]
            .iter()
            .filter(|node| node.is_none_or(|node| net.size(node) < 2))
            .count();
        let neutral = leads.unit_of(ct).is_some();
        let why = if leads.invalid.contains(&ct) {
            Some("hangs on the neutral lead of a generating unit together with something other than CTs")
        } else if a == b {
            Some("has both primary terminals on one electrical node")
        } else if open_ends > usize::from(neutral) {
            Some("has a primary terminal that is not connected")
        } else {
            None
        };
        if let Some(why) = why {
            in_series = false;
            found.diagnostics.push(error(
                DiagnosticCode::CtNotInSeries,
                format!(
                    "CT {} of element {} {why}. It measures the current of no part of the plant.",
                    net.label(ct),
                    name_or_id(&element.label, &element.id)
                ),
                net.input_ref(ct),
                Vec::new(),
            ));
        }
    }
    in_series
}

/// The electrical node a device of the cut counts at for the voltage level
/// (5.1, item 6): a neutral-side CT at the node of port `t` of its unit.
fn level_node(net: &Net, leads: &NeutralLeads, device: usize) -> Option<usize> {
    match leads.unit_of(device) {
        Some(unit) => net.node_at(unit, Port::T),
        None => net.node_at(device, Port::A),
    }
}

/// 5.1, item 6: all CTs of an element lie in one voltage level; otherwise
/// `summed-cts-different-voltage-level`.
fn one_voltage_level(
    net: &Net,
    leads: &NeutralLeads,
    device: &Device,
    element: &ProtectionElement,
    found: &mut Location,
) -> bool {
    let nodes: Vec<usize> = (found.cut.iter())
        .filter_map(|ct| level_node(net, leads, *ct))
        .collect();
    let Some(first) = nodes.first() else {
        return true;
    };
    let level = net.reach(&[*first], &LEVEL);
    let one = (nodes.iter()).all(|node| level.get(*node).copied().unwrap_or(false));
    if !one {
        found.diagnostics.push(error(
            DiagnosticCode::SummedCtsDifferentVoltageLevel,
            format!(
                "The CTs of element {} lie in different voltage levels: {}. A transformer lies between them, and their sum is not the current of any Element.",
                name_or_id(&element.label, &element.id),
                net.labels(&found.cut)
            ),
            element_ref(device, element, "currentInputs"),
            found.cut.iter().map(|ct| net.input_ref(*ct)).collect(),
        ));
    }
    one
}

/// The search of a voltage level (3.1, item 6): every branch but a
/// transformer is passed, a breaker drawn open included, because the level
/// is read from the drawing and not from the switching state.
const LEVEL: Walk<'static> = Walk {
    uats_joined: false,
    removed: &[],
    stop_at_gsu: false,
    no_transformer: true,
    no_line: false,
    stop_at_grid: false,
    within: None,
    open_breakers_joined: true,
    cts_only: false,
};

/// 5.2, item 1, and 5.3: the devices removed and `T`, the electrical nodes
/// their branches touched; for a neutral-side CT the node of port `t` of
/// its unit.
fn make_cut(net: &Net, leads: &NeutralLeads, found: &mut Location) {
    let mut t_nodes: Vec<usize> = Vec::new();
    let mut neutral_units: Vec<usize> = Vec::new();
    for device in &found.cut {
        match leads.unit_of(*device) {
            Some(unit) => {
                if !neutral_units.contains(&unit) {
                    neutral_units.push(unit);
                }
                t_nodes.extend(net.node_at(unit, Port::T));
            }
            None => {
                t_nodes.extend(net.node_at(*device, Port::A));
                t_nodes.extend(net.node_at(*device, Port::B));
            }
        }
    }
    t_nodes.sort_unstable();
    t_nodes.dedup();
    neutral_units.sort_unstable();
    found.neutral_only = !found.cut.is_empty()
        && (found.cut.iter()).all(|device| leads.unit_of(*device).is_some());
    found.t_nodes = t_nodes;
    found.neutral_units = neutral_units;
}

/// 5.3: the outcome of the cut, *behind*, the grid-side nodes and the relay
/// location node; 5.4, items 4 and 5: `B` and `Z`.
fn two_sides(net: &Net, found: &mut Location) {
    let cut = found.cut.clone();
    let in_place = Walk {
        removed: &cut,
        ..Walk::default()
    };
    let grids = net.grid_nodes();
    let grid_part = net.reach(&grids, &in_place);
    let in_grid_part = |node: &usize| grid_part.get(*node).copied().unwrap_or(false);
    let grid_side: Vec<usize> = found.t_nodes.iter().copied().filter(in_grid_part).collect();
    let away: Vec<usize> = (found.t_nodes.iter().copied())
        .filter(|node| !in_grid_part(node))
        .collect();
    // A neutral-side CT leaves its unit as a part of its own, without a
    // grid symbol.
    let parts_away = away.len() + found.neutral_units.len();
    let outcome = if !grid_side.is_empty() && parts_away > 0 {
        SplitOutcome::Split
    } else if !grid_side.is_empty() {
        SplitOutcome::BothSidesReachGrid
    } else {
        SplitOutcome::NeitherSideReachesGrid
    };
    found.split = Some(outcome);
    match outcome {
        SplitOutcome::Split => {
            found.behind = net.reach(&away, &in_place);
            found.has_behind = true;
            found.unit_side = away;
            found.location = grid_side.first().copied();
            found.grid_side = grid_side;
        }
        SplitOutcome::BothSidesReachGrid => {
            // "The cut does not split", case 1: on one of several export
            // paths.
            let without_gsu = net.reach(
                &grids,
                &Walk {
                    removed: &cut,
                    stop_at_gsu: true,
                    ..Walk::default()
                },
            );
            found.on_export_path = (found.t_nodes.iter())
                .all(|node| without_gsu.get(*node).copied().unwrap_or(false));
            let all_connected = net.project.study.parallel_export_paths
                != Some(ParallelExportPaths::NotEvaluated);
            found.evaluated_without_split = found.on_export_path && all_connected;
            if found.evaluated_without_split {
                let starts: Vec<usize> = (found.t_nodes.iter().copied())
                    .filter(|node| !net.holds_grid(*node))
                    .collect();
                found.behind = net.reach(
                    &starts,
                    &Walk {
                        removed: &cut,
                        stop_at_grid: true,
                        ..Walk::default()
                    },
                );
                found.has_behind = true;
                found.unit_side = starts;
                found.location = found.t_nodes.first().copied();
            }
            found.grid_side = grid_side;
        }
        SplitOutcome::NeitherSideReachesGrid => {
            let with_uats = net.reach(
                &grids,
                &Walk {
                    removed: &cut,
                    uats_joined: true,
                    ..Walk::default()
                },
            );
            found.reaches_grid_with_uats = (found.t_nodes.iter())
                .any(|node| with_uats.get(*node).copied().unwrap_or(false));
        }
    }

    // The grid symbols reached from the grid-side nodes.
    let reached = net.reach(&found.grid_side, &in_place);
    for (position, node) in net.project.nodes.iter().enumerate() {
        if matches!(node.component, Component::Grid(_))
            && net
                .node_at(position, Port::T)
                .is_some_and(|node| reached.get(node).copied().unwrap_or(false))
        {
            found.grids.push(position);
        }
    }

    // 5.4, item 4: the units behind.
    if found.has_behind {
        for (position, node) in net.project.nodes.iter().enumerate() {
            if !is_unit(&node.component) {
                continue;
            }
            let behind = net
                .node_at(position, Port::T)
                .is_some_and(|node| found.is_behind(node));
            if behind || found.neutral_units.contains(&position) {
                found.units_behind.push(position);
            }
        }
    }

    // 5.4, item 5: the generator zone of the relay location node, the cut
    // not made.
    if let Some(location) = found.location {
        found.zone = net.reach(
            &[location],
            &Walk {
                stop_at_gsu: true,
                ..Walk::default()
            },
        );
        for (position, node) in net.project.nodes.iter().enumerate() {
            if is_unit(&node.component)
                && net
                    .node_at(position, Port::T)
                    .is_some_and(|node| found.zone.get(node).copied().unwrap_or(false))
            {
                found.zone_units.push(position);
            }
        }
        let without_gsu = net.reach(
            &[location],
            &Walk {
                removed: &cut,
                stop_at_gsu: true,
                ..Walk::default()
            },
        );
        found.reaches_grid_without_gsu = (grids.iter())
            .any(|grid| without_gsu.get(*grid).copied().unwrap_or(false));
    }
}

/// 5.4, items 3 and 6: the part behind with its three tests, the reactive
/// devices in it, and the breakers drawn open on its boundary.
fn part_behind(net: &Net, found: &mut Location) {
    if !found.has_behind {
        return;
    }
    let mut units = found.neutral_units.len();
    let mut other = 0usize;
    for (position, port, node) in net.all_terminals() {
        if !found.is_behind(node) {
            continue;
        }
        let Some(component) = net.node(position).map(|node| &node.component) else {
            continue;
        };
        match component {
            Component::SyncGenerator(_) | Component::AsyncResource(_) => {
                if port == Port::T && !found.neutral_units.contains(&position) {
                    units += 1;
                }
            }
            Component::Load(_) => {
                other += 1;
                push_once(&mut found.beside_uat, position);
            }
            Component::ReactiveDevice(_) => {
                other += 1;
                push_once(&mut found.beside_uat, position);
                push_once(&mut found.reactive_devices, position);
            }
            Component::Transformer2W(_) | Component::Transformer3W(_) => {
                other += 1;
                let high = high_voltage_port(component) == Some(port);
                let uat = role_of(component) == Some(Some(TransformerRole::Uat));
                if uat && high {
                    push_once(&mut found.uats, position);
                } else {
                    push_once(&mut found.beside_uat, position);
                }
            }
            _ => {}
        }
    }
    found.beside_uat.sort_unstable();
    found.unit_alone = units == 1 && other == 0;

    // Item 3: a device drawn open on the boundary of the element.
    for branch in &net.branches {
        if branch.kind == (BranchKind::Breaker { open: true })
            && !found.cut.contains(&branch.node)
            && (branch.ends.iter())
                .filter(|end| found.is_behind(**end))
                .count()
                == 1
            && branch.ends.len() == 2
        {
            found.open_on_boundary.push(branch.node);
        }
    }

    // 5.5, further rules 2 and 3: the transformers of role `gsu` between
    // every unit of `B` and the cut, within *behind*.
    let levels = gsu_levels(net, &found.unit_side, &found.cut, Some(&found.behind));
    found.gsus_to_cut = (found.units_behind.iter())
        .map(|unit| {
            if found.neutral_units.contains(unit) {
                return Some(0);
            }
            let node = net.node_at(*unit, Port::T)?;
            levels.get(node).copied().flatten()
        })
        .collect();
}

fn push_once(list: &mut Vec<usize>, position: usize) {
    if !list.contains(&position) {
        list.push(position);
    }
}

/// For every electrical node the least number of transformers of role `gsu`
/// that are passed to reach it from one of `starts`, the cut in place;
/// `None` for a node that is not reached. `within` keeps the search inside
/// marked nodes.
fn gsu_levels(
    net: &Net,
    starts: &[usize],
    cut: &[usize],
    within: Option<&[bool]>,
) -> Vec<Option<usize>> {
    let mut levels: Vec<Option<usize>> = vec![None; net.node_count];
    let mut frontier: Vec<usize> = starts.to_vec();
    let walk = Walk {
        removed: cut,
        stop_at_gsu: true,
        within,
        ..Walk::default()
    };
    // One pass for every transformer of role `gsu` at most, and one more.
    let passes = net.branches.len() + 1;
    for level in 0..passes {
        let reached = net.reach(&frontier, &walk);
        let mut next: Vec<usize> = Vec::new();
        let mut any = false;
        for (node, mark) in reached.iter().enumerate() {
            if !*mark {
                continue;
            }
            if let Some(slot) = levels.get_mut(node) {
                if slot.is_none() {
                    *slot = Some(level);
                    any = true;
                }
            }
        }
        if !any {
            break;
        }
        for branch in &net.branches {
            let gsu = branch.kind
                == BranchKind::Transformer {
                    role: Some(TransformerRole::Gsu),
                };
            if !gsu || cut.contains(&branch.node) {
                continue;
            }
            let touched = (branch.ends.iter())
                .any(|end| levels.get(*end).copied().flatten() == Some(level));
            if !touched {
                continue;
            }
            for end in &branch.ends {
                let inside = within.is_none_or(|w| w.get(*end).copied().unwrap_or(false));
                if inside && levels.get(*end).copied().flatten().is_none() {
                    next.push(*end);
                }
            }
        }
        if next.is_empty() {
            break;
        }
        frontier = next;
    }
    levels
}

/// 5.5: the path to the grid, the one with the fewest branches from the
/// relay location node to a grid symbol on the study network with the cut
/// in place; among equals the one whose nodes come first in file order.
/// Also the least number of GSUs between the relay location node and a
/// grid symbol (further rule 3).
fn paths(net: &Net, found: &mut Location) {
    let Some(location) = found.location else {
        return;
    };
    let cut = found.cut.clone();
    let in_place = Walk {
        removed: &cut,
        ..Walk::default()
    };
    let levels = gsu_levels(net, &[location], &cut, None);
    found.gsus_to_grid = (net.grid_nodes().iter())
        .filter_map(|grid| levels.get(*grid).copied().flatten())
        .min();

    // The distance of every node from a grid symbol, in branches.
    let mut distance: Vec<Option<usize>> = vec![None; net.node_count];
    let mut queue: Vec<usize> = Vec::new();
    for grid in net.grid_nodes() {
        if let Some(slot) = distance.get_mut(grid) {
            *slot = Some(0);
            queue.push(grid);
        }
    }
    let mut next = 0;
    while let Some(node) = queue.get(next).copied() {
        next += 1;
        let here = distance.get(node).copied().flatten().unwrap_or(0);
        for index in net.branches_at(node) {
            let Some(branch) = net.branches.get(*index) else {
                continue;
            };
            if !net.conducts(branch, &in_place) {
                continue;
            }
            for end in &branch.ends {
                if let Some(slot) = distance.get_mut(*end) {
                    if slot.is_none() {
                        *slot = Some(here + 1);
                        queue.push(*end);
                    }
                }
            }
        }
    }
    // From the relay location node, each step to the first node in file
    // order that is one branch nearer to a grid symbol.
    let mut node = location;
    let Some(mut left) = distance.get(node).copied().flatten() else {
        return;
    };
    while left > 0 {
        let mut step: Option<(usize, usize)> = None;
        for index in net.branches_at(node) {
            let Some(branch) = net.branches.get(*index) else {
                continue;
            };
            if !net.conducts(branch, &in_place) {
                continue;
            }
            for end in &branch.ends {
                let nearer = distance.get(*end).copied().flatten() == Some(left - 1);
                let better = step.is_none_or(|(_, to)| *end < to);
                if nearer && better {
                    step = Some((*index, *end));
                }
            }
        }
        let Some((branch, to)) = step else {
            return;
        };
        found.path.push((branch, node, to));
        node = to;
        left -= 1;
    }
}

/// 5.7 and 5.1, item 1: the voltage input of a relay element and its VT.
fn voltage_input(
    net: &Net,
    device: &Device,
    relay: &Relay,
    element: &ProtectionElement,
    found: &mut Location,
) {
    let is_voltage = |position: usize| {
        matches!(
            relay.inputs.get(position).map(|input| &input.config),
            Some(InputConfig::Voltage(_))
        )
    };
    let named = (element.voltage_input.as_deref()).filter(|id| !id.trim().is_empty());
    let needed = uses_voltage(element);
    let input = match named {
        Some(id) => {
            let position = (relay.inputs.iter()).position(|input| input.id == id);
            match position.filter(|position| is_voltage(*position)) {
                Some(position) => Some(position),
                None => {
                    let why = if position.is_some() {
                        "names it as its voltage input, and it is a current input"
                    } else {
                        "names it, and the relay has no such input"
                    };
                    found.diagnostics.push(error(
                        DiagnosticCode::RelayInputUnknown,
                        format!(
                            "Element {} of {}: input \"{id}\": the element {why}.",
                            name_or_id(&element.label, &element.id),
                            name_or_id(&device.node.name, &device.node.id)
                        ),
                        element_ref(device, element, "voltageInput"),
                        Vec::new(),
                    ));
                    None
                }
            }
        }
        None if needed => {
            let own: Vec<usize> = (0..relay.inputs.len()).filter(|p| is_voltage(*p)).collect();
            match own.as_slice() {
                [only] => Some(*only),
                _ => {
                    found.missing.push(MissingInput {
                        at: element_ref(device, element, "voltageInput"),
                        kind: MissingKind::Choice,
                        expects: "the voltage input of the relay that the element measures".to_string(),
                        node_name: device.node.name.clone(),
                        description: format!(
                            "Voltage input of element {}",
                            name_or_id(&element.label, &element.id)
                        ),
                        needed_by: Vec::new(),
                        required: true,
                    });
                    None
                }
            }
        }
        None => None,
    };
    let Some(input) = input else {
        return;
    };
    let Some(relay_input) = relay.inputs.get(input) else {
        return;
    };
    let InputConfig::Voltage(config) = &relay_input.config else {
        return;
    };
    let vts = net.sources(device.position, input);
    found.inputs_read.push(input);
    found.vts = vts.clone();
    let first = (vts.first()).and_then(|vt| match net.node(*vt).map(|node| &node.component) {
        Some(Component::Vt(vt)) => Some(vt),
        _ => None,
    });
    let vt_connection = |connection: VtConnection| match connection {
        VtConnection::Wye => " wye",
        VtConnection::OpenDelta => " open delta",
    };
    let installed = first.and_then(|vt| ratio(vt.ratio_primary, vt.ratio_secondary));
    found.voltage_input = Some(InputUse {
        input_id: relay_input.id.clone(),
        input_label: relay_input.label.clone(),
        sources: vts.iter().map(|vt| net.node_ref(*vt)).collect(),
        installed_ratio: first.map_or_else(String::new, |vt| {
            format!(
                "{}:{}{}",
                entered(vt.ratio_primary),
                entered(vt.ratio_secondary),
                vt_connection(vt.connection)
            )
        }),
        programmed_ratio: format!(
            "{}:1{}",
            entered(config.vt_ratio),
            config.vt_connection.map_or("", vt_connection)
        ),
        mismatch: match (installed, config.vt_ratio) {
            (Some(installed), Some(programmed)) => !ratios_equal(installed, programmed),
            _ => false,
        },
        reference: false,
    });
    if !needed {
        return;
    }
    if vts.is_empty() {
        found.missing.push(MissingInput {
            at: node_ref(net, device.position, &format!("component.inputs[{input}]")),
            kind: MissingKind::Connection,
            expects: "a VT wired to this input".to_string(),
            node_name: device.node.name.clone(),
            description: format!(
                "VT on voltage input {}",
                name_or_id(&relay_input.label, &relay_input.id)
            ),
            needed_by: Vec::new(),
            required: true,
        });
        return;
    }
    // 5.7, item 2: the VT against the relay location node.
    let Some(location) = found.location else {
        return;
    };
    let level = net.reach(&[location], &LEVEL);
    for vt in &vts {
        let primary = net.node_at(*vt, Port::P);
        let in_level = primary.is_some_and(|node| level.get(node).copied().unwrap_or(false));
        if !in_level {
            found.diagnostics.push(error(
                DiagnosticCode::CtVtDifferentVoltageLevel,
                format!(
                    "VT {} of element {} is not in the voltage level of its CTs: a transformer lies between them, or the primary of the VT is not connected.",
                    net.label(*vt),
                    name_or_id(&element.label, &element.id)
                ),
                net.input_ref(*vt),
                found.cut.iter().map(|ct| net.input_ref(*ct)).collect(),
            ));
        } else if !primary.is_some_and(|node| found.t_nodes.contains(&node)) {
            found.diagnostics.push(Diagnostic {
                severity: Severity::Info,
                code: DiagnosticCode::VtOnOtherBus,
                message: format!(
                    "VT {} of element {} is in the voltage level of its CTs and not at one of their terminals: a breaker or a line lies between them.",
                    net.label(*vt),
                    name_or_id(&element.label, &element.id)
                ),
                at: Some(net.input_ref(*vt)),
                related: Vec::new(),
            });
        }
    }
}

/// 8.7, "Reached without passing through a line": true when the
/// high-voltage terminal of a transformer of role `gsu` is reached from the
/// nodes of `T` that lie in *behind*, within *behind*, the cut in place,
/// with the branch of every line removed.
pub(crate) fn gsu_high_side_reached(net: &Net, found: &Location) -> bool {
    if !found.has_behind || found.unit_side.is_empty() {
        return false;
    }
    let near = net.reach(
        &found.unit_side,
        &Walk {
            removed: &found.cut,
            no_line: true,
            within: Some(&found.behind),
            ..Walk::default()
        },
    );
    net.branches.iter().any(|branch| {
        branch.kind
            == BranchKind::Transformer {
                role: Some(TransformerRole::Gsu),
            }
            && (net.node(branch.node))
                .and_then(|node| high_voltage_port(&node.component))
                .and_then(|port| net.node_at(branch.node, port))
                .is_some_and(|node| near.get(node).copied().unwrap_or(false))
    })
}

/// The transformers with a terminal in a marked node, by position.
pub(crate) fn transformers_in(net: &Net, marks: &[bool]) -> Vec<usize> {
    let mut list = Vec::new();
    for (position, node) in net.project.nodes.iter().enumerate() {
        let inside = (winding_ports(&node.component).iter()).any(|port| {
            net.node_at(position, *port)
                .is_some_and(|node| marks.get(node).copied().unwrap_or(false))
        });
        if inside {
            list.push(position);
        }
    }
    list
}
