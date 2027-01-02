//! Equipment: generating units with their values, the roles of the
//! transformers and the connectivity pass. Rules, section 4 and section
//! 5.4, item 2 (`docs/architecture.md`).

use crate::calc::compare::is_below;
use crate::catalog::{DiagnosticCode, FieldScope, FieldSpec};
use crate::configurations::quantity;
use crate::model::{Component, TransformerRole};
use crate::result::{Diagnostic, InputRef, RefTarget, Severity, Unit};

use super::fields::{entered, kind_of, raise, take, Field, Lack};
use super::location::node_ref;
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

// ---------------------------------------------------------------------------
// The values of a generating unit and of a reactive device (section 4.1)
// ---------------------------------------------------------------------------

/// A numeric field of a node under its field rule (architecture 19.3).
pub(crate) fn node_value(
    net: &Net,
    specs: &[FieldSpec],
    position: usize,
    path: &str,
    value: Option<f64>,
    raised: &mut Vec<Diagnostic>,
) -> Result<f64, Lack> {
    let label = net.label(position);
    let kind = net
        .node(position)
        .map_or("", |node| kind_of(&node.component));
    entered(
        specs,
        &Field {
            at: node_ref(net, position, path),
            scope: FieldScope::Node,
            kind,
            owner: &label,
        },
        value,
        raised,
    )
}

/// The Real Power basis `MW_b` of a synchronous unit (architecture 4.1,
/// item 2): `electedMw` when it is entered, otherwise `grossMwReported`.
/// The reported capability is read in both cases: an elected value is the
/// basis only when it is held against the reported one. An elected value
/// below the reported one is `elected-below-reported` (Error, scope rule 2
/// of section 18): the basis is not usable, and neither value is put in
/// its place.
pub(crate) fn real_power_basis(
    net: &Net,
    specs: &[FieldSpec],
    unit: usize,
    raised: &mut Vec<Diagnostic>,
) -> Result<f64, Lack> {
    let Some(Component::SyncGenerator(generator)) = net.node(unit).map(|node| &node.component)
    else {
        return Err(Lack::invalid(format!(
            "{} is no synchronous unit.",
            net.label(unit)
        )));
    };
    let mut lack = Lack::default();
    let mut read = |path: &str, value: Option<f64>, raised: &mut Vec<Diagnostic>| {
        take(node_value(net, specs, unit, path, value, raised), &mut lack)
    };
    let reported = read(
        "component.grossMwReported",
        generator.gross_mw_reported,
        raised,
    );
    let elected = match generator.elected_mw {
        Some(elected) => read("component.electedMw", Some(elected), raised).map(Some),
        None => Some(None),
    };
    let (Some(reported), Some(elected)) = (reported, elected) else {
        return Err(lack);
    };
    let Some(elected) = elected else {
        return Ok(reported);
    };
    if is_below(elected, reported) {
        let name = net.label(unit);
        raise(
            raised,
            Diagnostic {
                severity: Severity::Error,
                code: DiagnosticCode::ElectedBelowReported,
                message: format!(
                    "The elected capability of {name}, {}, is lower than its reported gross capability, {}. The standard asks for 100 % of the capability reported to the Transmission Planner: enter an elected value that is not below it, or none.",
                    quantity(elected, Unit::Mw).text,
                    quantity(reported, Unit::Mw).text
                ),
                at: Some(node_ref(net, unit, "component.electedMw")),
                related: vec![node_ref(net, unit, "component.grossMwReported")],
            },
        );
        return Err(Lack::invalid(format!(
            "The elected capability of {name} is lower than its reported gross capability."
        )));
    }
    Ok(elected)
}

/// The nameplate of a synchronous unit as `MW_n` is formed from it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Nameplate {
    pub mva: f64,
    pub pf: f64,
    /// `MW_n = nameplateMva x ratedPf`.
    pub mw: f64,
}

/// The nameplate Real Power `MW_n = nameplateMva x ratedPf` of a
/// synchronous unit (architecture 4.1, item 2), with the two values it is
/// formed from for the step that shows it (9.4, "The steps shown").
pub(crate) fn nameplate_mw(
    net: &Net,
    specs: &[FieldSpec],
    unit: usize,
    raised: &mut Vec<Diagnostic>,
) -> Result<Nameplate, Lack> {
    let Some(Component::SyncGenerator(generator)) = net.node(unit).map(|node| &node.component)
    else {
        return Err(Lack::invalid(format!(
            "{} is no synchronous unit.",
            net.label(unit)
        )));
    };
    let mut lack = Lack::default();
    let mva = take(
        node_value(
            net,
            specs,
            unit,
            "component.nameplateMva",
            generator.nameplate_mva,
            raised,
        ),
        &mut lack,
    );
    let pf = take(
        node_value(
            net,
            specs,
            unit,
            "component.ratedPf",
            generator.rated_pf,
            raised,
        ),
        &mut lack,
    );
    match (mva, pf) {
        (Some(mva), Some(pf)) => Ok(Nameplate {
            mva,
            pf,
            mw: mva * pf,
        }),
        _ => Err(lack),
    }
}

/// The criterion of an asynchronous resource (architecture 4.1, item 3).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct ResourcePower {
    /// `MVA_n = unitMva x unitCount`.
    pub nameplate_mva: f64,
    /// `MVA_b = max(MVA_n, reportedMva)`.
    pub mva: f64,
    pub power_factor: f64,
    /// `MVA_b x pf`.
    pub p_mw: f64,
    /// `MVA_b x sin(acos(pf))`, formed as `MVA_b x sqrt(1 - pf^2)`: the
    /// same number by operations that every platform rounds alike
    /// (architecture 9.4, numerical policy).
    pub q_mvar: f64,
}

/// The MVA basis and the criterion of an asynchronous resource
/// (architecture 4.1, item 3): `MVA_n = unitMva x unitCount`,
/// `MVA_b = max(MVA_n, reportedMva)`, at the rated power factor. A
/// reported value below the aggregate nameplate is
/// `reported-below-nameplate` (Info); the nameplate is used. `unitCount`
/// has no default.
pub(crate) fn resource_power(
    net: &Net,
    specs: &[FieldSpec],
    unit: usize,
    raised: &mut Vec<Diagnostic>,
) -> Result<ResourcePower, Lack> {
    let Some(Component::AsyncResource(resource)) = net.node(unit).map(|node| &node.component)
    else {
        return Err(Lack::invalid(format!(
            "{} is no asynchronous resource.",
            net.label(unit)
        )));
    };
    let mut lack = Lack::default();
    let mut read = |path: &str, value: Option<f64>, raised: &mut Vec<Diagnostic>| {
        take(node_value(net, specs, unit, path, value, raised), &mut lack)
    };
    let unit_mva = read("component.unitMva", resource.unit_mva, raised);
    let count = read(
        "component.unitCount",
        resource.unit_count.map(f64::from),
        raised,
    );
    let pf = read("component.ratedPf", resource.rated_pf, raised);
    let reported = match resource.reported_mva {
        Some(reported) => read("component.reportedMva", Some(reported), raised).map(Some),
        None => Some(None),
    };
    let (Some(unit_mva), Some(count), Some(pf), Some(reported)) = (unit_mva, count, pf, reported)
    else {
        return Err(lack);
    };
    let nameplate = unit_mva * count;
    let mva = match reported {
        Some(reported) if is_below(reported, nameplate) => {
            raise(
                raised,
                Diagnostic {
                    severity: Severity::Info,
                    code: DiagnosticCode::ReportedBelowNameplate,
                    message: format!(
                        "The reported capability of {}, {}, is lower than its aggregate nameplate, {}. The nameplate is used.",
                        net.label(unit),
                        quantity(reported, Unit::Mva).text,
                        quantity(nameplate, Unit::Mva).text
                    ),
                    at: Some(node_ref(net, unit, "component.reportedMva")),
                    related: Vec::new(),
                },
            );
            nameplate
        }
        Some(reported) => reported.max(nameplate),
        None => nameplate,
    };
    if !mva.is_finite() {
        return Err(Lack::invalid(format!(
            "The aggregate nameplate of {} cannot be represented.",
            net.label(unit)
        )));
    }
    Ok(ResourcePower {
        nameplate_mva: nameplate,
        mva,
        power_factor: pf,
        p_mw: mva * pf,
        q_mvar: mva * (1.0 - pf * pf).max(0.0).sqrt(),
    })
}

/// The rated Reactive Power of a reactive device (architecture 4.1, item
/// 6), a synchronous condenser like every other kind.
pub(crate) fn device_mvar(
    net: &Net,
    specs: &[FieldSpec],
    device: usize,
    raised: &mut Vec<Diagnostic>,
) -> Result<f64, Lack> {
    let Some(Component::ReactiveDevice(reactive)) = net.node(device).map(|node| &node.component)
    else {
        return Err(Lack::invalid(format!(
            "{} is no reactive device.",
            net.label(device)
        )));
    };
    node_value(
        net,
        specs,
        device,
        "component.ratedMvar",
        reactive.rated_mvar,
        raised,
    )
}
