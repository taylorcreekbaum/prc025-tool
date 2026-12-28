//! Equipment as far as the location of a relay needs it: generating units,
//! the roles of the transformers and the connectivity pass. Rules, section 4
//! and section 5.4, item 2 (`docs/architecture.md`).

use crate::catalog::DiagnosticCode;
use crate::model::{Component, TransformerRole};
use crate::result::{Diagnostic, InputRef, RefTarget, Severity};

use super::network::{BranchKind, Net, Port, Walk};

/// True for a generating unit (architecture 4.1, item 1): a `syncGenerator`
/// or an `asyncResource` symbol, and nothing else.
pub(crate) fn is_unit(component: &Component) -> bool {
    matches!(
        component,
        Component::SyncGenerator(_) | Component::AsyncResource(_)
    )
}

/// The role of a transformer as entered; `None` for a component that is no
/// transformer, `Some(None)` for a transformer without a role.
pub(crate) fn role_of(component: &Component) -> Option<Option<TransformerRole>> {
    match component {
        Component::Transformer2W(transformer) => Some(transformer.role),
        Component::Transformer3W(transformer) => Some(transformer.role),
        _ => None,
    }
}

/// The high-voltage port of a transformer (architecture 4.2, "Port names
/// and rated voltages"): `hv` or `w1`, by the name alone.
pub(crate) fn high_voltage_port(component: &Component) -> Option<Port> {
    match component {
        Component::Transformer2W(_) => Some(Port::Hv),
        Component::Transformer3W(_) => Some(Port::W1),
        _ => None,
    }
}

/// The power ports of a transformer, in their order.
pub(crate) fn winding_ports(component: &Component) -> &'static [Port] {
    match component {
        Component::Transformer2W(_) => &[Port::Hv, Port::Lv],
        Component::Transformer3W(_) => &[Port::W1, Port::W2, Port::W3],
        _ => &[],
    }
}

/// A generating unit that the connectivity pass does not place
/// (architecture 5.4, item 2).
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Unplaced {
    /// Position of the unit in `Project.nodes`.
    pub unit: usize,
    /// For a unit that reaches a grid symbol only with the UATs joined: the
    /// transformers of role `uat` with a terminal in the part of the study
    /// network the unit is in. For a unit that reaches none: the breakers
    /// drawn open with exactly one terminal in the part, with the UATs
    /// joined, that the unit is in. Each in file order.
    pub related: Vec<usize>,
}

/// What section 4 finds in a project, once, before any element is located.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Equipment {
    /// The generating units, by position, in file order (4.1, item 1).
    pub units: Vec<usize>,
    /// The units that reach a grid symbol only with the UATs joined (4.1,
    /// item 4): the reason `generation-behind-uat`.
    pub behind_uat: Vec<Unplaced>,
    /// The units that reach no grid symbol (4.1, item 5):
    /// `generating-unit-not-connected`.
    pub not_connected: Vec<Unplaced>,
    /// The transformers without a role (4.2), in file order.
    pub role_missing: Vec<usize>,
    /// The transformers whose rated voltages contradict their port names
    /// (4.2), in file order.
    pub winding_order: Vec<usize>,
    /// `transformer-role-suspect` (4.2), one for each transformer and
    /// cause, in file order. A Warning on the transformer: it concerns no
    /// element.
    pub role_suspect: Vec<Diagnostic>,
}

/// The equipment of a project (architecture 4.1, 4.2 and 5.4, item 2).
pub(crate) fn survey(net: &Net) -> Equipment {
    let units: Vec<usize> = (net.project.nodes.iter().enumerate())
        .filter(|(_, node)| is_unit(&node.component))
        .map(|(position, _)| position)
        .collect();
    let (behind_uat, not_connected) = connectivity_pass(net, &units);
    let mut role_missing = Vec::new();
    let mut winding_order = Vec::new();
    for (position, node) in net.project.nodes.iter().enumerate() {
        if role_of(&node.component) == Some(None) {
            role_missing.push(position);
        }
        if contradicts_port_names(&node.component) {
            winding_order.push(position);
        }
    }
    Equipment {
        role_suspect: role_suspect(net, &units),
        units,
        behind_uat,
        not_connected,
        role_missing,
        winding_order,
    }
}

/// The connectivity pass (architecture 5.4, item 2): the units that reach a
/// grid symbol only with the UATs joined, and those that reach none. It is
/// made once for the project and evaluates no second state.
fn connectivity_pass(net: &Net, units: &[usize]) -> (Vec<Unplaced>, Vec<Unplaced>) {
    let grids = net.grid_nodes();
    let study = net.reach(&grids, &Walk::default());
    let joined_walk = Walk {
        uats_joined: true,
        ..Walk::default()
    };
    let with_uats = net.reach(&grids, &joined_walk);
    let marked = |marks: &[bool], node: usize| marks.get(node).copied().unwrap_or(false);
    let mut behind_uat = Vec::new();
    let mut not_connected = Vec::new();
    for unit in units {
        let Some(node) = net.node_at(*unit, Port::T) else {
            continue;
        };
        if marked(&study, node) {
            continue;
        }
        if marked(&with_uats, node) {
            // The transformers of role `uat` with a terminal in the part of
            // the study network the unit is in.
            let part = net.reach(&[node], &Walk::default());
            let related = (net.branches.iter())
                .filter(|branch| {
                    branch.kind
                        == BranchKind::Transformer {
                            role: Some(TransformerRole::Uat),
                        }
                        && branch.ends.iter().any(|end| marked(&part, *end))
                })
                .map(|branch| branch.node)
                .collect();
            behind_uat.push(Unplaced {
                unit: *unit,
                related,
            });
        } else {
            // The breakers drawn open with exactly one terminal in the part,
            // with the UATs joined, that the unit is in.
            let part = net.reach(&[node], &joined_walk);
            let related = (net.branches.iter())
                .filter(|branch| {
                    branch.kind == BranchKind::Breaker { open: true }
                        && (branch.ends.iter())
                            .filter(|end| marked(&part, **end))
                            .count()
                            == 1
                })
                .map(|branch| branch.node)
                .collect();
            not_connected.push(Unplaced {
                unit: *unit,
                related,
            });
        }
    }
    (behind_uat, not_connected)
}

/// `generating-unit-not-connected` for one unit (architecture 4.1, item 5).
/// It concerns every enabled element of the project.
pub(crate) fn unit_not_connected(net: &Net, unplaced: &Unplaced) -> Diagnostic {
    let unit = net.label(unplaced.unit);
    let cause = if unplaced.related.is_empty() {
        "no connection to a grid symbol is drawn from its terminal".to_string()
    } else {
        format!(
            "drawn open on the boundary of the part it is in: {}",
            net.labels(&unplaced.related)
        )
    };
    Diagnostic {
        severity: Severity::Error,
        code: DiagnosticCode::GeneratingUnitNotConnected,
        message: format!(
            "Generating unit {unit} reaches no grid symbol ({cause}). A unit that is drawn and not connected could belong behind any relay, so no element is evaluated without it. Take a unit out of service with an operating configuration, close the device, or remove the unit."
        ),
        at: Some(net.input_ref(unplaced.unit)),
        related: (unplaced.related.iter())
            .map(|position| net.input_ref(*position))
            .collect(),
    }
}

/// True when the entered rated voltages of a transformer contradict its
/// port names (architecture 4.2): `hvKv` lower than `lvKv`, or `w1.ratedKv`
/// lower than that of `w2` or `w3`. Equal voltages, and voltages that are
/// not entered, contradict nothing.
fn contradicts_port_names(component: &Component) -> bool {
    let lower = |high: Option<f64>, low: Option<f64>| match (high, low) {
        (Some(high), Some(low)) => high < low,
        _ => false,
    };
    match component {
        Component::Transformer2W(transformer) => lower(transformer.hv_kv, transformer.lv_kv),
        Component::Transformer3W(transformer) => {
            lower(transformer.w1.rated_kv, transformer.w2.rated_kv)
                || lower(transformer.w1.rated_kv, transformer.w3.rated_kv)
        }
        _ => false,
    }
}

/// `transformer-role-missing` for one transformer (architecture 4.2).
pub(crate) fn role_missing(net: &Net, transformer: usize) -> Diagnostic {
    Diagnostic {
        severity: Severity::Error,
        code: DiagnosticCode::TransformerRoleMissing,
        message: format!(
            "Transformer {} has no role. The role decides what the network is for every element connected to it, so none of them is located until it is entered.",
            net.label(transformer)
        ),
        at: Some(InputRef {
            target: RefTarget::Node,
            node_id: Some(net.id(transformer)),
            path: "component.role".to_string(),
            ..InputRef::default()
        }),
        related: Vec::new(),
    }
}

/// `transformer-winding-order` for one transformer (architecture 4.2).
pub(crate) fn winding_order(net: &Net, transformer: usize) -> Diagnostic {
    let three = matches!(
        net.node(transformer).map(|node| &node.component),
        Some(Component::Transformer3W(_))
    );
    let (ports, path) = if three {
        (
            "winding w1 does not have the highest rated voltage",
            "component.w1.ratedKv",
        )
    } else {
        (
            "the rated voltage of port hv is lower than that of port lv",
            "component.hvKv",
        )
    };
    Diagnostic {
        severity: Severity::Error,
        code: DiagnosticCode::TransformerWindingOrder,
        message: format!(
            "Transformer {}: {ports}. The high-voltage side is taken from the port names; the elements that depend on the transformer are not evaluated until the voltages agree with the ports.",
            net.label(transformer)
        ),
        at: Some(InputRef {
            target: RefTarget::Node,
            node_id: Some(net.id(transformer)),
            path: path.to_string(),
            ..InputRef::default()
        }),
        related: Vec::new(),
    }
}

/// `transformer-role-suspect` (architecture 4.2, "Checks"): a generating
/// unit behind a transformer of role `other`; a `collector` transformer on
/// the system side of a GSU; a `gsu` whose high-voltage winding does not
/// lead to a grid.
///
/// *Behind a transformer* is read as for a cut (architecture 5.3): with the
/// branch of the transformer removed from the study network, the parts
/// without a grid symbol that hold one of its terminals, where another of
/// its terminals lies in a part with a grid symbol. A `gsu` whose
/// high-voltage winding does not lead to a grid is one whose port `hv` or
/// `w1` lies in such a part while another of its windings reaches a grid
/// symbol.
fn role_suspect(net: &Net, units: &[usize]) -> Vec<Diagnostic> {
    let grids = net.grid_nodes();
    let marked = |marks: &[bool], node: usize| marks.get(node).copied().unwrap_or(false);
    let mut raised = Vec::new();
    for branch in &net.branches {
        let BranchKind::Transformer { role: Some(role) } = branch.kind else {
            continue;
        };
        if !matches!(
            role,
            TransformerRole::Other | TransformerRole::Collector | TransformerRole::Gsu
        ) {
            continue;
        }
        let removed = [branch.node];
        let walk = Walk {
            removed: &removed,
            ..Walk::default()
        };
        let toward_grid = net.reach(&grids, &walk);
        let away: Vec<usize> = (branch.ends.iter().copied())
            .filter(|end| !marked(&toward_grid, *end))
            .collect();
        let splits = !away.is_empty() && away.len() < branch.ends.len();
        let behind = if splits {
            net.reach(&away, &walk)
        } else {
            Vec::new()
        };
        let cause = match role {
            TransformerRole::Other => {
                let unit = (units.iter()).find(|unit| {
                    net.node_at(**unit, Port::T)
                        .is_some_and(|node| marked(&behind, node))
                });
                unit.map(|unit| {
                    format!(
                        "generating unit {} is behind it, and a transformer of role other supplies load only. Where the unit exports through it, its role is collector or GSU",
                        net.label(*unit)
                    )
                })
            }
            TransformerRole::Collector => {
                let gsu = net.branches.iter().find(|other| {
                    other.node != branch.node
                        && other.kind
                            == BranchKind::Transformer {
                                role: Some(TransformerRole::Gsu),
                            }
                        && other.ends.iter().any(|end| marked(&behind, *end))
                });
                gsu.map(|gsu| {
                    format!(
                        "it lies on the system side of GSU {}, and a collector transformer lies on the generator side. On the system side of the GSU its role is interconnection",
                        net.label(gsu.node)
                    )
                })
            }
            _ => {
                let high = (net.node(branch.node))
                    .and_then(|node| high_voltage_port(&node.component))
                    .and_then(|port| net.node_at(branch.node, port));
                let leads = high.is_some_and(|node| marked(&toward_grid, node));
                // Another of its windings leads to a grid symbol: the
                // transformer is drawn the wrong way round. A transformer
                // that no winding connects to a grid symbol has no
                // position its role could contradict.
                (!leads && away.len() < branch.ends.len()).then(|| {
                    "its high-voltage winding does not lead to a grid symbol. The high-voltage side of a GSU is its port hv or w1".to_string()
                })
            }
        };
        if let Some(cause) = cause {
            raised.push(Diagnostic {
                severity: Severity::Warning,
                code: DiagnosticCode::TransformerRoleSuspect,
                message: format!(
                    "The role of transformer {} contradicts its position: {cause}.",
                    net.label(branch.node)
                ),
                at: Some(InputRef {
                    target: RefTarget::Node,
                    node_id: Some(net.id(branch.node)),
                    path: "component.role".to_string(),
                    ..InputRef::default()
                }),
                related: Vec::new(),
            });
        }
    }
    raised
}
