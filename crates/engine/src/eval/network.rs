//! Electrical nodes, terminals, branches, the signal wiring and the validity
//! of the diagram: rules, section 3 (`docs/architecture.md`).
//!
//! [`Net`] is built once for a project and holds the diagram as numbers: the
//! terminals in file order, the electrical node of each, the branches and
//! the signal wires. Every search of sections 4 to 8 is one call of
//! [`Net::reach`] with the rule of that search written as a [`Walk`].
//!
//! Two nodes with one id (`duplicate-id`, section 18): an edge names the
//! first of them in file order. The second keeps its terminals and is
//! joined to nothing.

use std::collections::BTreeMap;

use crate::basis_record::name_or_id;
use crate::catalog::DiagnosticCode;
use crate::model::{Component, EdgeKind, InputConfig, Node, PortRef, Project, TransformerRole};
use crate::result::{Diagnostic, InputRef, NodeRef, RefTarget, Severity};

/// A power port of a component, in the order of the component table of
/// architecture 3.1 (the order that file order uses, architecture 5.3).
/// Every port of a bus is the one terminal `Bus`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Port {
    Bus,
    T,
    N,
    A,
    B,
    Hv,
    Lv,
    W1,
    W2,
    W3,
    P,
}

impl Port {
    /// The name of the port in the file. A bus has no port names of its own.
    pub(crate) fn name(self) -> &'static str {
        match self {
            Port::Bus => "",
            Port::T => "t",
            Port::N => "n",
            Port::A => "a",
            Port::B => "b",
            Port::Hv => "hv",
            Port::Lv => "lv",
            Port::W1 => "w1",
            Port::W2 => "w2",
            Port::W3 => "w3",
            Port::P => "p",
        }
    }
}

/// The power ports of a component (architecture 3.1, items 1 to 5): each is
/// a terminal.
fn power_ports(component: &Component) -> &'static [Port] {
    match component {
        Component::Bus(_) => &[Port::Bus],
        Component::Grid(_) | Component::ReactiveDevice(_) | Component::Load(_) => &[Port::T],
        Component::SyncGenerator(_) | Component::AsyncResource(_) => &[Port::T, Port::N],
        Component::Transformer2W(_) => &[Port::Hv, Port::Lv],
        Component::Transformer3W(_) => &[Port::W1, Port::W2, Port::W3],
        Component::Line(_) | Component::Breaker(_) | Component::Ct(_) => &[Port::A, Port::B],
        Component::Vt(_) => &[Port::P],
        Component::Relay(_) => &[],
    }
}

/// The power port that a name stands for at a component. Every name is a
/// port of a bus (architecture 3.1, item 2).
fn power_port(component: &Component, name: &str) -> Option<Port> {
    if matches!(component, Component::Bus(_)) {
        return Some(Port::Bus);
    }
    (power_ports(component).iter().copied()).find(|port| port.name() == name)
}

/// A signal port (architecture 3.2, item 1): the secondary `s` of a CT or of
/// a VT, or an input of a relay, named by its id, with its position in
/// `Relay.inputs`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SignalPort {
    CtSecondary,
    VtSecondary,
    CurrentInput(usize),
    VoltageInput(usize),
}

/// The signal port that a name stands for at a component. Of two inputs of
/// a relay with one id the first is meant.
fn signal_port(component: &Component, name: &str) -> Option<SignalPort> {
    match component {
        Component::Ct(_) if name == "s" => Some(SignalPort::CtSecondary),
        Component::Vt(_) if name == "s" => Some(SignalPort::VtSecondary),
        Component::Relay(relay) => {
            let position = relay.inputs.iter().position(|input| input.id == name)?;
            match relay.inputs.get(position).map(|input| &input.config) {
                Some(InputConfig::Current(_)) => Some(SignalPort::CurrentInput(position)),
                Some(InputConfig::Voltage(_)) => Some(SignalPort::VoltageInput(position)),
                None => None,
            }
        }
        _ => None,
    }
}

/// What a branch is (architecture 3.1, item 3).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum BranchKind {
    Line,
    /// `open`: drawn open (`normallyOpen`), conducts nothing.
    Breaker {
        open: bool,
    },
    Ct,
    /// A two-winding or three-winding transformer with its role as entered.
    Transformer {
        role: Option<TransformerRole>,
    },
}

/// A branch: the component that forms it and the electrical nodes of its
/// ports, in the order of the ports (two, or three for a three-winding
/// transformer).
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Branch {
    /// Position of the component in `Project.nodes`.
    pub node: usize,
    pub kind: BranchKind,
    pub ends: Vec<usize>,
}

/// A signal edge that joins the secondary of a CT to a current input, or
/// the secondary of a VT to a voltage input (architecture 3.2, item 1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Wire {
    /// Position of the CT or VT in `Project.nodes`.
    pub source: usize,
    /// Position of the relay.
    pub relay: usize,
    /// Position of the input in `Relay.inputs`.
    pub input: usize,
}

/// A defect of the drawing found while the network was built (architecture
/// 3.3): one for an edge, or one for a voltage input with a second VT.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Defect {
    pub diagnostic: Diagnostic,
    /// Positions of the existing nodes the defect is at: the ends of the
    /// edge that exist, or the relay of the input.
    pub nodes: Vec<usize>,
    /// Where the defect is at an input of a relay: the relay and the
    /// position of the input.
    pub input: Option<(usize, usize)>,
    /// Whether the defect is of the wiring (architecture 3.3): a second VT
    /// on an input, or an edge with an end that exists whose every such
    /// end is a signal port or a relay. Every other edge could have joined
    /// equipment of the primary network.
    pub wiring: bool,
}

/// The rule of one search on the network (architecture 3.1, item 7, and
/// 5.4, item 1). The default is the study network as drawn: breakers drawn
/// open and transformers of role `uat` conduct nothing.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Walk<'w> {
    /// *With the UATs joined*: the windings of every transformer of role
    /// `uat` conduct.
    pub uats_joined: bool,
    /// Positions in `Project.nodes` of the devices removed: the cut
    /// (architecture 5.2), or any other component whose branch is taken out.
    pub removed: &'w [usize],
    /// No transformer of role `gsu` is passed.
    pub stop_at_gsu: bool,
    /// No transformer is passed: the search stays in one voltage level
    /// (architecture 3.1, item 6).
    pub no_transformer: bool,
    /// No line is passed (architecture 8.7).
    pub no_line: bool,
    /// A node that holds a grid symbol is not entered and nothing is reached
    /// through it (architecture 5.3, "the cut does not split").
    pub stop_at_grid: bool,
    /// Where set: only electrical nodes marked here are entered.
    pub within: Option<&'w [bool]>,
    /// A breaker drawn open is passed as well: the search reads the
    /// drawing and not the switching state (the voltage level, architecture
    /// 3.1, item 6).
    pub open_breakers_joined: bool,
    /// Only the primaries of CTs are passed (the neutral chain,
    /// architecture 5.2, item 2).
    pub cts_only: bool,
}

/// The diagram of a project as terminals, electrical nodes and branches
/// (architecture 3.1) with its signal wiring (3.2) and its defects (3.3).
#[derive(Debug)]
pub(crate) struct Net<'a> {
    pub project: &'a Project,
    /// Position of the first node with each id.
    positions: BTreeMap<&'a str, usize>,
    /// The terminals in file order: position of the node, then the order of
    /// its ports.
    terminals: Vec<(usize, Port)>,
    /// For every position in `Project.nodes`: the index of its first
    /// terminal.
    first_terminal: Vec<usize>,
    /// The electrical node of every terminal. Electrical nodes are numbered
    /// in file order: by their first terminal (architecture 5.3).
    node_of: Vec<usize>,
    /// The number of electrical nodes.
    pub node_count: usize,
    /// The branches, in the file order of their components.
    pub branches: Vec<Branch>,
    /// For every electrical node: the branches with an end in it.
    adjacent: Vec<Vec<usize>>,
    /// For every electrical node: whether it holds a grid symbol.
    grid: Vec<bool>,
    /// For every electrical node: the number of its terminals.
    sizes: Vec<usize>,
    /// The valid signal wires, in the order of the edges.
    pub wires: Vec<Wire>,
    /// The defects of the drawing, in the order of the edges, then of the
    /// inputs.
    pub defects: Vec<Defect>,
}

/// One end of an edge as the diagram resolves it.
enum End {
    /// The node or the port does not exist: what is named, and the node
    /// where it exists and only the port does not.
    Dangling(String, Option<usize>),
    /// A terminal, by its index.
    Power(usize, usize),
    /// A signal port of the node at this position.
    Signal(usize, SignalPort),
}

impl<'a> Net<'a> {
    /// The network of a project (architecture 3.1 to 3.3).
    pub(crate) fn new(project: &'a Project) -> Net<'a> {
        let mut positions: BTreeMap<&'a str, usize> = BTreeMap::new();
        let mut terminals = Vec::new();
        let mut first_terminal = Vec::with_capacity(project.nodes.len());
        for (position, node) in project.nodes.iter().enumerate() {
            positions.entry(node.id.as_str()).or_insert(position);
            first_terminal.push(terminals.len());
            for port in power_ports(&node.component) {
                terminals.push((position, *port));
            }
        }
        let mut net = Net {
            project,
            positions,
            terminals,
            first_terminal,
            node_of: Vec::new(),
            node_count: 0,
            branches: Vec::new(),
            adjacent: Vec::new(),
            grid: Vec::new(),
            sizes: Vec::new(),
            wires: Vec::new(),
            defects: Vec::new(),
        };
        let mut joined = Joined::new(net.terminals.len());
        net.read_edges(&mut joined);
        net.second_vts();
        net.number_nodes(&mut joined);
        net.form_branches();
        net
    }

    /// The node at a position of `Project.nodes`.
    pub(crate) fn node(&self, position: usize) -> Option<&'a Node> {
        self.project.nodes.get(position)
    }

    /// The position of the first node with this id.
    pub(crate) fn position(&self, id: &str) -> Option<usize> {
        self.positions.get(id).copied()
    }

    /// Id and name of the node at a position, for a result.
    pub(crate) fn node_ref(&self, position: usize) -> NodeRef {
        self.node(position)
            .map_or_else(NodeRef::default, |node| NodeRef {
                id: node.id.clone(),
                name: node.name.clone(),
            })
    }

    /// The id of the node at a position; empty for no node.
    pub(crate) fn id(&self, position: usize) -> String {
        self.node(position)
            .map_or_else(String::new, |node| node.id.clone())
    }

    /// The name of the node at a position for a message: its name, or its
    /// id where no name is entered.
    pub(crate) fn label(&self, position: usize) -> String {
        self.node(position).map_or_else(String::new, |node| {
            name_or_id(&node.name, &node.id).to_string()
        })
    }

    /// The names of several nodes for a message, joined by commas.
    pub(crate) fn labels(&self, positions: &[usize]) -> String {
        let names: Vec<String> = positions.iter().map(|p| self.label(*p)).collect();
        names.join(", ")
    }

    /// The index of the terminal of a port of a node.
    fn terminal(&self, position: usize, port: Port) -> Option<usize> {
        let node = self.node(position)?;
        let offset = (power_ports(&node.component).iter()).position(|own| *own == port)?;
        Some(self.first_terminal.get(position)? + offset)
    }

    /// The electrical node of a port of a node (architecture 3.1, item 2).
    pub(crate) fn node_at(&self, position: usize, port: Port) -> Option<usize> {
        let terminal = self.terminal(position, port)?;
        self.node_of.get(terminal).copied()
    }

    /// The terminals of an electrical node, each as the position of its
    /// component and its port, in file order.
    pub(crate) fn terminals_in(&self, node: usize) -> Vec<(usize, Port)> {
        (self.terminals.iter().zip(&self.node_of))
            .filter(|(_, of)| **of == node)
            .map(|(terminal, _)| *terminal)
            .collect()
    }

    /// Every terminal with its electrical node, in file order.
    pub(crate) fn all_terminals(&self) -> impl Iterator<Item = (usize, Port, usize)> + '_ {
        (self.terminals.iter().zip(&self.node_of))
            .map(|((position, port), node)| (*position, *port, *node))
    }

    /// Whether an electrical node holds a grid symbol.
    pub(crate) fn holds_grid(&self, node: usize) -> bool {
        self.grid.get(node).copied().unwrap_or(false)
    }

    /// The number of terminals of an electrical node. A terminal that no
    /// power edge joins to another is a node of one terminal: it is not
    /// connected.
    pub(crate) fn size(&self, node: usize) -> usize {
        self.sizes.get(node).copied().unwrap_or(0)
    }

    /// Whether the project has a grid symbol at all.
    pub(crate) fn has_grid(&self) -> bool {
        (self.project.nodes.iter()).any(|node| matches!(node.component, Component::Grid(_)))
    }

    /// The branch that the component at a position forms.
    pub(crate) fn branch_of(&self, position: usize) -> Option<&Branch> {
        self.branches.iter().find(|branch| branch.node == position)
    }

    /// Whether a branch conducts under the rule of a search (architecture
    /// 3.1, items 3 and 7).
    pub(crate) fn conducts(&self, branch: &Branch, walk: &Walk) -> bool {
        if walk.removed.contains(&branch.node) {
            return false;
        }
        if walk.cts_only {
            return branch.kind == BranchKind::Ct;
        }
        match branch.kind {
            BranchKind::Line => !walk.no_line,
            BranchKind::Ct => true,
            BranchKind::Breaker { open } => !open || walk.open_breakers_joined,
            BranchKind::Transformer { role } => {
                !walk.no_transformer
                    && !(walk.stop_at_gsu && role == Some(TransformerRole::Gsu))
                    && (role != Some(TransformerRole::Uat) || walk.uats_joined)
            }
        }
    }

    /// Whether a search may enter an electrical node.
    fn enters(&self, node: usize, walk: &Walk) -> bool {
        !(walk.stop_at_grid && self.holds_grid(node))
            && walk
                .within
                .is_none_or(|within| within.get(node).copied().unwrap_or(false))
    }

    /// The electrical nodes connected to one of `starts` under the rule of
    /// `walk`: one mark for every electrical node. A start that the rule
    /// does not enter is left out.
    pub(crate) fn reach(&self, starts: &[usize], walk: &Walk) -> Vec<bool> {
        let mut reached = vec![false; self.node_count];
        let mut queue: Vec<usize> = Vec::new();
        for start in starts {
            if self.enters(*start, walk) {
                if let Some(mark) = reached.get_mut(*start) {
                    if !*mark {
                        *mark = true;
                        queue.push(*start);
                    }
                }
            }
        }
        let mut next = 0;
        while let Some(node) = queue.get(next).copied() {
            next += 1;
            for index in self.adjacent.get(node).map_or(&[][..], Vec::as_slice) {
                let Some(branch) = self.branches.get(*index) else {
                    continue;
                };
                if !self.conducts(branch, walk) {
                    continue;
                }
                for end in &branch.ends {
                    if !self.enters(*end, walk) {
                        continue;
                    }
                    if let Some(mark) = reached.get_mut(*end) {
                        if !*mark {
                            *mark = true;
                            queue.push(*end);
                        }
                    }
                }
            }
        }
        reached
    }

    /// The electrical nodes that hold a grid symbol, in file order.
    pub(crate) fn grid_nodes(&self) -> Vec<usize> {
        (0..self.node_count)
            .filter(|node| self.holds_grid(*node))
            .collect()
    }

    /// The branches with an end in an electrical node.
    pub(crate) fn branches_at(&self, node: usize) -> &[usize] {
        self.adjacent.get(node).map_or(&[][..], Vec::as_slice)
    }

    /// One end of an edge (architecture 3.3, row 1): the terminal or the
    /// signal port it names, or what does not exist.
    fn end(&self, end: &PortRef) -> End {
        let missing = || format!("node \"{}\", which does not exist", end.node);
        let Some(position) = self.position(&end.node) else {
            return End::Dangling(missing(), None);
        };
        let Some(node) = self.node(position) else {
            return End::Dangling(missing(), None);
        };
        if let Some(port) = power_port(&node.component, &end.port) {
            if let Some(terminal) = self.terminal(position, port) {
                return End::Power(position, terminal);
            }
        }
        if let Some(port) = signal_port(&node.component, &end.port) {
            return End::Signal(position, port);
        }
        End::Dangling(
            format!(
                "port \"{}\", which {} does not have",
                end.port,
                name_or_id(&node.name, &node.id)
            ),
            Some(position),
        )
    }

    /// Reads the edges in file order: joins the terminals of the power
    /// edges, keeps the signal wires, and raises at most one edge
    /// diagnostic for an edge, the first of the table of architecture 3.3
    /// that applies.
    fn read_edges(&mut self, joined: &mut Joined) {
        let project = self.project;
        for edge in &project.edges {
            let (from, to) = (self.end(&edge.from), self.end(&edge.to));
            let at = Some(InputRef {
                target: RefTarget::Edge,
                edge_id: Some(edge.id.clone()),
                ..InputRef::default()
            });
            let position_of = |end: &End| match end {
                End::Dangling(_, position) => *position,
                End::Power(position, _) | End::Signal(position, _) => Some(*position),
            };
            let nodes: Vec<usize> = [&from, &to].into_iter().filter_map(position_of).collect();
            let input_of = |end: &End| match end {
                End::Signal(
                    position,
                    SignalPort::CurrentInput(input) | SignalPort::VoltageInput(input),
                ) => Some((*position, *input)),
                _ => None,
            };
            let input = input_of(&from).or_else(|| input_of(&to));
            let of_wiring = |end: &End| match end {
                End::Signal(..) => Some(true),
                End::Power(..) => Some(false),
                End::Dangling(_, position) => position.map(|position| {
                    matches!(
                        self.node(position).map(|node| &node.component),
                        Some(Component::Relay(_))
                    )
                }),
            };
            let ends: Vec<bool> = [&from, &to].into_iter().filter_map(of_wiring).collect();
            let wiring = !ends.is_empty() && ends.iter().all(|end| *end);
            let mut defect = |code: DiagnosticCode, message: String| {
                self.defects.push(Defect {
                    diagnostic: Diagnostic {
                        severity: Severity::Error,
                        code,
                        message,
                        at: at.clone(),
                        related: Vec::new(),
                    },
                    nodes: nodes.clone(),
                    input,
                    wiring,
                });
            };
            match (&from, &to) {
                (End::Dangling(what, _), _) | (_, End::Dangling(what, _)) => defect(
                    DiagnosticCode::EdgeDangling,
                    format!("Edge \"{}\" names {what}. It joins nothing.", edge.id),
                ),
                (End::Power(_, a), End::Power(_, b)) if edge.kind == EdgeKind::Power => {
                    joined.join(*a, *b);
                }
                (End::Signal(source, a), End::Signal(relay, b))
                | (End::Signal(relay, b), End::Signal(source, a))
                    if edge.kind == EdgeKind::Signal
                        && matches!(
                            (a, b),
                            (SignalPort::CtSecondary, SignalPort::CurrentInput(_))
                                | (SignalPort::VtSecondary, SignalPort::VoltageInput(_))
                        ) =>
                {
                    if let SignalPort::CurrentInput(input) | SignalPort::VoltageInput(input) = b {
                        self.wires.push(Wire {
                            source: *source,
                            relay: *relay,
                            input: *input,
                        });
                    }
                }
                (End::Signal(..), End::Signal(..)) if edge.kind == EdgeKind::Signal => defect(
                    DiagnosticCode::SignalWiringInvalid,
                    format!(
                        "Signal edge \"{}\" does not join the secondary of a CT to a current input or the secondary of a VT to a voltage input of a relay. It is not read.",
                        edge.id
                    ),
                ),
                _ => defect(
                    DiagnosticCode::EdgeKindMismatch,
                    format!(
                        "Edge \"{}\" is a {} edge and does not join two {} ports. It joins nothing.",
                        edge.id,
                        if edge.kind == EdgeKind::Power { "power" } else { "signal" },
                        if edge.kind == EdgeKind::Power { "power" } else { "signal" },
                    ),
                ),
            }
        }
    }

    /// `signal-wiring-invalid` on a voltage input with a second VT
    /// (architecture 3.2, item 2, and 3.3): a defect of the input, raised
    /// once for it.
    fn second_vts(&mut self) {
        let mut inputs: Vec<(usize, usize)> = Vec::new();
        for wire in &self.wires {
            let voltage = matches!(
                self.node(wire.source).map(|node| &node.component),
                Some(Component::Vt(_))
            );
            if voltage && !inputs.contains(&(wire.relay, wire.input)) {
                inputs.push((wire.relay, wire.input));
            }
        }
        for (relay, input) in inputs {
            let sources = self.sources(relay, input);
            if sources.len() < 2 {
                continue;
            }
            let label = match self.node(relay).map(|node| &node.component) {
                Some(Component::Relay(component)) => (component.inputs.get(input))
                    .map_or_else(String::new, |i| name_or_id(&i.label, &i.id).to_string()),
                _ => String::new(),
            };
            self.defects.push(Defect {
                diagnostic: Diagnostic {
                    severity: Severity::Error,
                    code: DiagnosticCode::SignalWiringInvalid,
                    message: format!(
                        "More than one VT is wired to voltage input {label} of {}: {}. A voltage input takes one VT.",
                        self.label(relay),
                        self.labels(&sources)
                    ),
                    at: Some(InputRef {
                        target: RefTarget::Node,
                        node_id: Some(self.id(relay)),
                        path: format!("component.inputs[{input}]"),
                        ..InputRef::default()
                    }),
                    related: sources.iter().map(|vt| self.input_ref(*vt)).collect(),
                },
                nodes: vec![relay],
                input: Some((relay, input)),
                wiring: true,
            });
        }
    }

    /// The CTs or VTs wired to an input of a relay, each once, in file
    /// order (architecture 3.2, item 2).
    pub(crate) fn sources(&self, relay: usize, input: usize) -> Vec<usize> {
        let mut sources: Vec<usize> = (self.wires.iter())
            .filter(|wire| wire.relay == relay && wire.input == input)
            .map(|wire| wire.source)
            .collect();
        sources.sort_unstable();
        sources.dedup();
        sources
    }

    /// A reference to a node as a whole (architecture 19.2).
    pub(crate) fn input_ref(&self, position: usize) -> InputRef {
        InputRef {
            target: RefTarget::Node,
            node_id: Some(self.id(position)),
            ..InputRef::default()
        }
    }

    /// Numbers the electrical nodes in file order (architecture 5.3): the
    /// order of their first terminal.
    fn number_nodes(&mut self, joined: &mut Joined) {
        let mut number_of_root: BTreeMap<usize, usize> = BTreeMap::new();
        let mut node_of = Vec::with_capacity(self.terminals.len());
        for terminal in 0..self.terminals.len() {
            let root = joined.root(terminal);
            let next = number_of_root.len();
            node_of.push(*number_of_root.entry(root).or_insert(next));
        }
        self.node_count = number_of_root.len();
        self.node_of = node_of;
        let mut grid = vec![false; self.node_count];
        let mut sizes = vec![0usize; self.node_count];
        for (_, _, node) in self.all_terminals() {
            if let Some(size) = sizes.get_mut(node) {
                *size += 1;
            }
        }
        self.sizes = sizes;
        for (position, port, node) in self.all_terminals() {
            let is_grid = matches!(
                self.node(position).map(|node| &node.component),
                Some(Component::Grid(_))
            );
            if is_grid && port == Port::T {
                if let Some(mark) = grid.get_mut(node) {
                    *mark = true;
                }
            }
        }
        self.grid = grid;
    }

    /// The branches of the components (architecture 3.1, item 3), in file
    /// order.
    fn form_branches(&mut self) {
        let mut branches = Vec::new();
        for (position, node) in self.project.nodes.iter().enumerate() {
            let (kind, ports): (BranchKind, &[Port]) = match &node.component {
                Component::Line(_) => (BranchKind::Line, &[Port::A, Port::B]),
                Component::Ct(_) => (BranchKind::Ct, &[Port::A, Port::B]),
                Component::Breaker(breaker) => (
                    BranchKind::Breaker {
                        open: breaker.normally_open,
                    },
                    &[Port::A, Port::B],
                ),
                Component::Transformer2W(transformer) => (
                    BranchKind::Transformer {
                        role: transformer.role,
                    },
                    &[Port::Hv, Port::Lv],
                ),
                Component::Transformer3W(transformer) => (
                    BranchKind::Transformer {
                        role: transformer.role,
                    },
                    &[Port::W1, Port::W2, Port::W3],
                ),
                _ => continue,
            };
            let ends: Vec<usize> = (ports.iter())
                .filter_map(|port| self.node_at(position, *port))
                .collect();
            branches.push(Branch {
                node: position,
                kind,
                ends,
            });
        }
        let mut adjacent = vec![Vec::new(); self.node_count];
        for (index, branch) in branches.iter().enumerate() {
            for end in &branch.ends {
                if let Some(list) = adjacent.get_mut(*end) {
                    if !list.contains(&index) {
                        list.push(index);
                    }
                }
            }
        }
        self.branches = branches;
        self.adjacent = adjacent;
    }
}

/// The terminals joined by power edges (architecture 3.1, item 2): sets of
/// terminals, each known by one of its members.
struct Joined {
    parent: Vec<usize>,
}

impl Joined {
    fn new(count: usize) -> Joined {
        Joined {
            parent: (0..count).collect(),
        }
    }

    /// The member that stands for the set of a terminal.
    fn root(&mut self, terminal: usize) -> usize {
        let mut root = terminal;
        // A chain of parents is never longer than the number of terminals.
        for _ in 0..self.parent.len() {
            match self.parent.get(root).copied() {
                Some(parent) if parent != root => root = parent,
                _ => break,
            }
        }
        let mut at = terminal;
        for _ in 0..self.parent.len() {
            match self.parent.get_mut(at) {
                Some(parent) if *parent != root => at = std::mem::replace(parent, root),
                _ => break,
            }
        }
        root
    }

    fn join(&mut self, a: usize, b: usize) {
        let (a, b) = (self.root(a), self.root(b));
        // The earlier terminal stands for the set.
        let (low, high) = if a <= b { (a, b) } else { (b, a) };
        if let Some(parent) = self.parent.get_mut(high) {
            *parent = low;
        }
    }
}
