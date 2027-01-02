//! Evaluations for the tests of the report, built through the types of
//! the result contract by small builders: a single synchronous unit with
//! one relay, a multi-unit plant with several operating configurations, an
//! asynchronous plant and a hybrid plant. Together they hold every status
//! and status code, every state of an option, and every structure the
//! report prints.
//!
//! The values are test data and no worked example. Every text that stands
//! in one place of an evaluation is unique: a free text ends in a number
//! in brackets, and every quantity has a number of its own. A test can
//! therefore count how often the report prints each of them. Names of
//! plants, units and persons are invented.

use std::sync::OnceLock;

use prc025_engine::catalog::{
    AssumptionEffect, BasisOrigin, DiagnosticCode, NotSupportedCode, StatusCode,
};
use prc025_engine::model::{
    Application, BasisNote, Component, Confirmation, Direction, ExclusionId, FunctionalEntity,
    Node, OverrideKind, Project, ProjectInfo, ReactiveKind, RestraintEvaluation, RevisionEntry,
    Signatory, SimulationLocation, StatementType, TransformerRole,
};
use prc025_engine::result::*;

/// A project and its evaluation, the plant information confirmed.
pub(crate) struct Case {
    pub(crate) name: &'static str,
    pub(crate) project: Project,
    pub(crate) evaluation: Evaluation,
}

/// The four evaluations of the tests.
pub(crate) fn cases() -> Vec<Case> {
    vec![
        single_synchronous_unit(),
        multi_unit_plant(),
        asynchronous_plant(),
        hybrid_plant(),
    ]
}

fn s(text: &str) -> String {
    text.to_string()
}

fn ids(ids: &[&str]) -> Vec<String> {
    ids.iter().map(|id| s(id)).collect()
}

// ---------------------------------------------------------------------------
// Unique texts and quantities
// ---------------------------------------------------------------------------

/// Hands out the numbers that make every text of an evaluation unique.
pub(crate) struct Sample {
    number: u32,
}

impl Sample {
    fn new() -> Self {
        Sample { number: 1000 }
    }

    fn next(&mut self) -> u32 {
        self.number += 1;
        self.number
    }

    /// A free text that stands in one place.
    fn text(&mut self, what: &str) -> String {
        format!("{what} [{}]", self.next())
    }

    /// A quantity with a value of its own.
    fn q(&mut self, unit: Unit) -> Quantity {
        let number = self.next();
        Quantity {
            value: f64::from(number) + 0.5,
            unit,
            text: format!("{number}.5{}", unit_text(unit)),
        }
    }

    fn some(&mut self, unit: Unit) -> Option<Quantity> {
        Some(self.q(unit))
    }

    /// A margin: positive exactly when the comparison is met.
    fn margin(&mut self, pass: bool) -> Quantity {
        let number = self.next();
        let value = f64::from(number) + 0.5;
        Quantity {
            value: if pass { value } else { -value },
            unit: Unit::Percent,
            text: format!("{}{number}.5 %", if pass { '+' } else { '-' }),
        }
    }
}

fn unit_text(unit: Unit) -> &'static str {
    match unit {
        Unit::Kv => " kV",
        Unit::VSecondaryLineToLine => " V sec L-L",
        Unit::VSecondaryLineToNeutral => " V sec L-N",
        Unit::APrimary => " A",
        Unit::ASecondary => " A sec",
        Unit::OhmPrimary => " ohm pri",
        Unit::OhmSecondary => " ohm sec",
        Unit::Mva => " MVA",
        Unit::Mw => " MW",
        Unit::Mvar => " Mvar",
        Unit::PerUnit => " pu",
        Unit::Percent => " %",
        Unit::Degree => " deg",
        Unit::Second => " s",
        Unit::Dimensionless => "",
    }
}

// ---------------------------------------------------------------------------
// The plant
// ---------------------------------------------------------------------------

/// The equipment of a test plant: what the builders name.
struct Plant {
    /// Every node of the project, id and name.
    nodes: Vec<(&'static str, &'static str)>,
    synchronous: Vec<&'static str>,
    asynchronous: Vec<&'static str>,
    reactive: Vec<&'static str>,
    transformers: Vec<(&'static str, TransformerRole)>,
    /// Id, name and units in service of every configuration of an element.
    configurations: Vec<(&'static str, &'static str, Vec<&'static str>)>,
}

impl Plant {
    fn name(&self, id: &str) -> &'static str {
        (self.nodes.iter())
            .find(|(node, _)| *node == id)
            .map(|(_, name)| *name)
            .unwrap_or_else(|| panic!("the plant has no node {id}"))
    }

    fn node(&self, id: &str) -> NodeRef {
        NodeRef {
            id: s(id),
            name: s(self.name(id)),
        }
    }

    fn nodes(&self, ids: &[&str]) -> Vec<NodeRef> {
        ids.iter().map(|id| self.node(id)).collect()
    }

    fn units(&self) -> Vec<&'static str> {
        (self.synchronous.iter())
            .chain(&self.asynchronous)
            .copied()
            .collect()
    }

    fn generation_type(&self) -> GenerationType {
        match (self.synchronous.is_empty(), self.asynchronous.is_empty()) {
            (false, true) => GenerationType::Synchronous,
            (true, _) => GenerationType::Asynchronous,
            (false, false) => GenerationType::Hybrid,
        }
    }

    fn project(&self) -> Project {
        let mut project = prc025_engine::new_project();
        project.nodes = (self.nodes.iter())
            .map(|(id, name)| Node {
                id: s(id),
                name: s(name),
                x: 0.0,
                y: 0.0,
                rotation: 0,
                size: None,
                notes: String::new(),
                component: Component::Bus(Default::default()),
            })
            .collect();
        project
    }

    fn generation(&self, sample: &mut Sample) -> GenerationBehind {
        GenerationBehind {
            generation_type: self.generation_type(),
            synchronous: (self.synchronous.iter())
                .map(|id| SyncUnitSummary {
                    node_id: s(id),
                    name: s(self.name(id)),
                    nameplate_mva: sample.some(Unit::Mva),
                    rated_pf: sample.some(Unit::Dimensionless),
                    rated_kv: sample.some(Unit::Kv),
                    reported_mw: sample.some(Unit::Mw),
                    elected_mw: sample.some(Unit::Mw),
                    mw_basis: sample.some(Unit::Mw),
                    nameplate_mw: sample.some(Unit::Mw),
                    capability_reference: sample.text("Capability report"),
                    capability_date: sample.text("2025-06-30"),
                    has_simulation: true,
                })
                .collect(),
            asynchronous: (self.asynchronous.iter())
                .map(|id| AsyncUnitSummary {
                    node_id: s(id),
                    name: s(self.name(id)),
                    unit_mva: sample.some(Unit::Mva),
                    unit_count: Some(48),
                    rated_pf: sample.some(Unit::Dimensionless),
                    rated_kv: sample.some(Unit::Kv),
                    nameplate_mva: sample.some(Unit::Mva),
                    reported_mva: sample.some(Unit::Mva),
                    mva_basis: sample.some(Unit::Mva),
                    capability_reference: sample.text("Capability curve"),
                    capability_date: sample.text("2025-07-31"),
                    has_capability_curve: true,
                })
                .collect(),
            reactive_devices: (self.reactive.iter())
                .map(|id| ReactiveSummary {
                    node_id: s(id),
                    name: s(self.name(id)),
                    kind: ReactiveKind::Statcom,
                    rated_mvar: sample.some(Unit::Mvar),
                })
                .collect(),
            reactive_devices_included: !self.reactive.is_empty(),
            sync_mw: (!self.synchronous.is_empty()).then(|| sample.q(Unit::Mw)),
            sync_nameplate_mw: (!self.synchronous.is_empty()).then(|| sample.q(Unit::Mw)),
            async_mva: (!self.asynchronous.is_empty()).then(|| sample.q(Unit::Mva)),
            reactive_device_mvar: (!self.reactive.is_empty()).then(|| sample.q(Unit::Mvar)),
        }
    }
}

/// Nodes every test plant has beside its units.
const COMMON_NODES: [(&str, &str); 6] = [
    ("bus1", "Bus 1"),
    ("ct1", "CT 1"),
    ("ct2", "CT 2"),
    ("vt1", "VT 1"),
    ("gsu1", "GSU 1"),
    ("grid1", "Grid 1"),
];

// ---------------------------------------------------------------------------
// Elements
// ---------------------------------------------------------------------------

/// The status of a status code, as the catalogue gives it.
fn status_of(code: StatusCode) -> Status {
    static TABLE: OnceLock<Vec<(StatusCode, Status)>> = OnceLock::new();
    let table = TABLE.get_or_init(|| {
        (prc025_engine::catalog().status_codes.into_iter())
            .map(|info| (info.code, info.status))
            .collect()
    });
    (table.iter())
        .find(|(known, _)| *known == code)
        .map(|(_, status)| *status)
        .expect("every status code is in the catalogue")
}

/// A relay or a trip unit of the tests: node id, name and kind.
#[derive(Clone, Copy)]
struct Device(&'static str, &'static str, DeviceKind);

/// An element with its status and nothing else: what the engine returns
/// for an element it did not evaluate.
fn bare(
    sample: &mut Sample,
    device: Device,
    id: &str,
    label: &str,
    function: (FunctionCode, &str),
    code: StatusCode,
) -> ElementResult {
    ElementResult {
        device_id: s(device.0),
        device_name: s(device.1),
        device_kind: device.2,
        element_id: s(id),
        element_label: s(label),
        enabled: true,
        function: function.0,
        function_text: s(function.1),
        direction: Direction::NonDirectional,
        setting_group: s("1"),
        status: status_of(code),
        status_code: code,
        status_reason: sample.text("Reason of the status"),
        extends_table1: false,
        not_supported: Vec::new(),
        override_result: None,
        derivation: None,
        application: None,
        generation: None,
        uats: Vec::new(),
        configurations: Vec::new(),
        inputs: Vec::new(),
        settings: Vec::new(),
        options: Vec::new(),
        governing_option: None,
        governing_basis: None,
        options_met: Vec::new(),
        elected_option: None,
        exclusion: None,
        basis: Vec::new(),
        missing: Vec::new(),
        rx_plot: None,
        tcc_plot: None,
        diagnostics: Vec::new(),
    }
}

fn input_use(
    sample: &mut Sample,
    plant: &Plant,
    label: &str,
    source: &str,
    differ: bool,
) -> InputUse {
    InputUse {
        input_id: s("input"),
        input_label: sample.text(label),
        sources: plant.nodes(&[source]),
        installed_ratio: sample.text("Installed ratio"),
        programmed_ratio: sample.text("Programmed ratio"),
        mismatch: differ,
        reference: differ,
    }
}

fn steps(sample: &mut Sample, basis: &[&str]) -> Vec<CalcStep> {
    (0..2)
        .map(|_| CalcStep {
            symbol: s("Z"),
            description: sample.text("What the step gives"),
            formula: sample.text("Formula"),
            substitution: sample.text("Substitution"),
            result: sample.text("Result"),
            value: Some(1.25),
            angle_deg: Some(30.0),
            unit: Some(Unit::OhmSecondary),
            reference: sample.text("Table 1"),
            basis: ids(basis),
        })
        .collect()
}

fn setting(sample: &mut Sample, id: &str, quantity: &str, differ: bool) -> SettingInterpretation {
    SettingInterpretation {
        id: s(id),
        at: InputRef {
            target: RefTarget::Element,
            path: format!("function.{id}"),
            ..InputRef::default()
        },
        role: SettingRole::Tested,
        quantity: s(quantity),
        entered: sample.text("Setting as entered"),
        relay_secondary: sample.some(Unit::ASecondary),
        angle_deg: sample.some(Unit::Degree),
        actual_primary: sample.some(Unit::APrimary),
        programmed_primary: sample.some(Unit::APrimary),
        ct_mismatch: differ,
        vt_mismatch: differ,
        steps: steps(sample, &[]),
    }
}

/// Locates an element: the derivation in full, the application, the
/// generation behind, the configurations, two inputs and two settings.
/// The programmed and the installed ratios of the settings differ.
fn locate(
    sample: &mut Sample,
    plant: &Plant,
    element: &mut ElementResult,
    application: Application,
    class: LocationClass,
) {
    let units = plant.units();
    element.application = Some(application);
    element.derivation = Some(Derivation {
        current_inputs: vec![input_use(sample, plant, "Current input", "ct1", true)],
        voltage_input: Some(input_use(sample, plant, "Voltage input", "vt1", false)),
        cut_device_ids: ids(&["ct1"]),
        split: Some(SplitOutcome::Split),
        behind_node_ids: ids(&units),
        grid_node_ids: ids(&["grid1"]),
        relay_location_node_ids: ids(&["bus1"]),
        location_class: Some(class),
        generation_type: Some(plant.generation_type()),
        zone_unit_ids: ids(&units),
        application_rule: Some(7),
        simulation_location: Some(SimulationLocation::GeneratorBus),
        nominal_kv: sample.some(Unit::Kv),
        nominal_source: Some(plant.node("bus1")),
        path_to_grid: plant.nodes(&["bus1", "gsu1", "grid1"]),
        transformers: (plant.transformers.iter())
            .map(|(id, role)| TransformerOnPath {
                id: s(id),
                name: s(plant.name(id)),
                role: Some(*role),
                relay_side_port: s("lv"),
                grid_side_port: s("hv"),
                relay_side_kv: sample.some(Unit::Kv),
                grid_side_kv: sample.some(Unit::Kv),
                ratio: sample.some(Unit::Dimensionless),
                tap_basis: sample.text("Tap basis"),
                in_ratio_chain: true,
                impedance: Some(ImpedanceUsed {
                    pair: s("hv-lv"),
                    base_mva: sample.q(Unit::Mva),
                    r_pu: sample.q(Unit::PerUnit),
                    x_pu: sample.q(Unit::PerUnit),
                    x_over_r: sample.some(Unit::Dimensionless),
                    source: ImpedanceSource::TypicalXOverR,
                    lookup_mva: sample.some(Unit::Mva),
                    out_of_range: true,
                    text: sample.text("Impedance as used"),
                }),
            })
            .collect(),
        description: sample.text("How the element was located"),
    });
    element.generation = Some(plant.generation(sample));
    element.configurations = (plant.configurations.iter())
        .enumerate()
        .map(|(position, (id, name, in_service))| ConfigurationSummary {
            id: s(id),
            name: s(name),
            in_service: plant.nodes(in_service),
            also_stands_for: if position == 0 {
                vec![ConfigurationRef {
                    id: format!("{id}+other"),
                    name: sample.text("Combination also stood for"),
                }]
            } else {
                Vec::new()
            },
        })
        .collect();
    element.inputs = (0..2)
        .map(|_| InputValue {
            name: sample.text("Input value"),
            symbol: s("S"),
            value: sample.q(Unit::Mva),
            at: Some(InputRef {
                target: RefTarget::Node,
                node_id: Some(s("gsu1")),
                path: s("component.maxMva"),
                ..InputRef::default()
            }),
            source_name: s(plant.name("gsu1")),
            reference: sample.text("Reference of the input"),
        })
        .collect();
    element.settings = vec![
        setting(sample, "pickup", "Pickup", true),
        setting(sample, "angle", "Maximum torque angle", false),
    ];
}

/// An input that is not entered.
fn missing(sample: &mut Sample, plant: &Plant, required: bool, needed_by: &[&str]) -> MissingInput {
    MissingInput {
        at: InputRef {
            target: RefTarget::Node,
            node_id: Some(s("gsu1")),
            path: s("component.impedance.entry.zPercent"),
            ..InputRef::default()
        },
        kind: MissingKind::Value,
        expects: sample.text("What is expected there"),
        node_name: s(plant.name("gsu1")),
        description: sample.text("What is missing"),
        needed_by: ids(needed_by),
        required,
    }
}

fn diagnostic(sample: &mut Sample, severity: Severity, code: DiagnosticCode) -> Diagnostic {
    Diagnostic {
        severity,
        code,
        message: sample.text("Message of the diagnostic"),
        at: Some(InputRef {
            target: RefTarget::Node,
            node_id: Some(s("ct1")),
            path: s("component.ratio"),
            ..InputRef::default()
        }),
        related: Vec::new(),
    }
}

/// The states of an option.
#[derive(Clone, Copy, PartialEq)]
enum State {
    Met,
    NotMet,
    MissingInputs,
    InvalidInputs,
    NotAvailable,
}

fn load(sample: &mut Sample) -> LoadPoint {
    LoadPoint {
        p_mw: sample.q(Unit::Mw),
        q_mvar: sample.q(Unit::Mvar),
        s_mva: sample.q(Unit::Mva),
        angle_deg: sample.q(Unit::Degree),
    }
}

fn restraint(sample: &mut Sample, pass: bool) -> RestraintOutcome {
    RestraintOutcome {
        deciding: RestraintEvaluation::AtFullVoltage,
        full_restraint_kv: sample.some(Unit::Kv),
        restraint_voltage_pu: sample.some(Unit::PerUnit),
        restraint_multiplier: sample.some(Unit::Dimensionless),
        effective_pickup: sample.some(Unit::APrimary),
        pass_at_full_voltage: Some(pass),
        pass_at_calculated_voltage: Some(!pass),
        margin_at_full_voltage: Some(sample.margin(pass)),
        margin_at_calculated_voltage: Some(sample.margin(!pass)),
    }
}

/// An option in one of its states. An available option has an outcome for
/// every configuration of the plant, the first one governing; its voltage,
/// its load, its limit and its margin are those of that outcome, as the
/// contract says.
fn option(
    sample: &mut Sample,
    plant: &Plant,
    id: &str,
    state: State,
    kind: LimitKind,
) -> OptionResult {
    let available = matches!(state, State::Met | State::NotMet);
    let pass = available.then_some(state == State::Met);
    let restrained = id.starts_with("1c");
    let configurations: Vec<ConfigurationOutcome> = if available {
        (plant.configurations.iter())
            .enumerate()
            .map(|(position, (id, name, in_service))| ConfigurationOutcome {
                configuration_id: s(id),
                configuration_name: s(name),
                in_service_behind: ids(in_service),
                in_service_through_transformer: ids(in_service),
                transformer_flows: vec![TransformerFlow {
                    transformer: plant.node("gsu1"),
                    mw: sample.q(Unit::Mw),
                    mvar: sample.q(Unit::Mvar),
                }],
                load: Some(load(sample)),
                voltage_kv: sample.some(Unit::Kv),
                voltage_pu: sample.some(Unit::PerUnit),
                limit: sample.some(Unit::APrimary),
                pass,
                margin_percent: pass.map(|pass| sample.margin(pass)),
                restraint: restrained.then(|| restraint(sample, state == State::Met)),
                governing: position == 0,
                calculated: position != 2,
                note: if position == 2 {
                    sample.text("Why the configuration is not calculated")
                } else {
                    String::new()
                },
            })
            .collect()
    } else {
        Vec::new()
    };
    let governing = configurations.first();
    let bound = if kind == LimitKind::CharacteristicClearance {
        String::new()
    } else {
        sample.text("Bound on the setting")
    };
    OptionResult {
        option: s(id),
        rows: id
            .split('+')
            .map(|row| Table1Row {
                option: s(row),
                application_text: sample.text("Table 1, application"),
                relay_type_text: sample.text("Table 1, relay type"),
                bus_voltage_text: sample.text("Table 1, bus voltage"),
                setting_criteria_text: sample.text("Table 1, pickup setting criteria"),
            })
            .collect(),
        precision_rank: 2,
        availability: match state {
            State::Met | State::NotMet => Availability::Available,
            State::MissingInputs => Availability::MissingInputs,
            State::InvalidInputs => Availability::InvalidInputs,
            State::NotAvailable => Availability::NotAvailable,
        },
        availability_reason: if available {
            String::new()
        } else {
            sample.text("Why the option is not calculated")
        },
        missing: if state == State::MissingInputs {
            vec![missing(sample, plant, false, &[id])]
        } else {
            Vec::new()
        },
        elected: false,
        governing: false,
        entered_criterion: false,
        least_restrictive: false,
        governing_configuration_id: governing.map(|outcome| outcome.configuration_id.clone()),
        voltage: available.then(|| VoltageBasis {
            kind: VoltageKind::CalculatedTwoWinding,
            voltage_kv: governing.and_then(|outcome| outcome.voltage_kv.clone()),
            per_unit: sample.some(Unit::PerUnit),
            nominal_kv: sample.some(Unit::Kv),
            nominal_source: Some(NominalSource::Bus),
            nominal_source_node: Some(plant.node("bus1")),
            ratio_product: sample.some(Unit::Dimensionless),
            ratio_transformer_ids: ids(&["gsu1"]),
            method: Some(VoltageMethod::ExactClosedForm),
            iterations: Some(3),
            simulation_reference: sample.text("Simulation reference"),
            text: sample.text("Voltage basis"),
        }),
        load: governing.and_then(|outcome| outcome.load.clone()),
        steps: if available {
            steps(sample, &["assumption:verdict-by-any-met-option"])
        } else {
            Vec::new()
        },
        limit: available.then(|| Limit {
            kind,
            primary: governing.and_then(|outcome| outcome.limit.clone()),
            secondary: sample.some(Unit::ASecondary),
            in_setting_unit: bound,
            load_angle_deg: sample.some(Unit::Degree),
            max_reach_at_mta: sample.some(Unit::OhmSecondary),
            statement: sample.text("The requirement as a sentence"),
        }),
        compared_setting: available.then(|| s("pickup")),
        pass,
        margin_percent: governing.and_then(|outcome| outcome.margin_percent.clone()),
        restraint: governing.and_then(|outcome| outcome.restraint.clone()),
        characteristic: (kind == LimitKind::CharacteristicClearance
            || kind == LimitKind::MaxImpedance)
            .then(|| CharacteristicOutcome {
                operating_intervals: vec![ReachInterval {
                    from: sample.q(Unit::OhmSecondary),
                    to: sample.q(Unit::OhmSecondary),
                }],
                reach_at_load_angle: sample.some(Unit::OhmSecondary),
                orientation: Some(CharacteristicOrientation::AsEntered),
                clearance_percent: sample.some(Unit::Percent),
                limiting_time_s: sample.some(Unit::Second),
                limiting_current: sample.some(Unit::APrimary),
                capability_arithmetic: sample.some(Unit::APrimary),
                capability_vector: sample.some(Unit::APrimary),
                text: sample.text("Outcome of the characteristic test"),
            })
            .filter(|_| available),
        basis: if available {
            ids(&["assumption:verdict-by-any-met-option"])
        } else {
            Vec::new()
        },
        notes: if available {
            vec![sample.text("Note of the option")]
        } else {
            Vec::new()
        },
        configurations,
    }
}

/// The keys every evaluated element of the tests names.
const COMMON_BASIS: [&str; 4] = [
    "choice:capability-sum",
    "configurations",
    "assumption:verdict-by-any-met-option",
    "input:ratio-source",
];

/// An element the tool evaluated: located, with its options, the verdict
/// formed from them as the rules form it (architecture 10.3), the missing
/// inputs of its options and the entries every element names.
#[allow(clippy::too_many_arguments)]
fn evaluated(
    sample: &mut Sample,
    plant: &Plant,
    device: Device,
    id: &str,
    label: &str,
    function: (FunctionCode, &str),
    code: StatusCode,
    options: &[(&str, State, LimitKind)],
) -> ElementResult {
    let mut element = bare(sample, device, id, label, function, code);
    locate(
        sample,
        plant,
        &mut element,
        Application::GsuSync,
        LocationClass::GeneratorSide,
    );
    element.options = (options.iter())
        .map(|(id, state, kind)| option(sample, plant, id, *state, *kind))
        .collect();
    element.options_met = (element.options.iter())
        .filter(|option| option.pass == Some(true))
        .map(|option| option.option.clone())
        .collect();
    if let Some(first) =
        (element.options.iter_mut()).find(|option| option.availability == Availability::Available)
    {
        first.least_restrictive = true;
    }
    let verdict = matches!(element.status, Status::Compliant | Status::NonCompliant);
    let met = element.status == Status::Compliant;
    if let Some(governing) =
        (element.options.iter_mut()).find(|option| verdict && option.pass == Some(met))
    {
        governing.governing = true;
        element.governing_option = Some(governing.option.clone());
        element.governing_basis = Some(if met {
            GoverningBasis::LargestMargin
        } else {
            GoverningBasis::SmallestShortfall
        });
    }
    element.missing = (element.options.iter())
        .flat_map(|option| option.missing.iter().cloned())
        .collect();
    element.basis = ids(&COMMON_BASIS);
    element
}

fn rx_plot() -> RxPlot {
    RxPlot {
        secondary_per_primary: Some(0.25),
        shapes: vec![RxShape {
            id: s("characteristic"),
            role: RxRole::Characteristic,
            option: None,
            closed: true,
            open_ended: false,
            points: vec![
                RxPoint { r: 0.0, x: 0.0 },
                RxPoint { r: 2.0, x: 6.0 },
                RxPoint { r: -1.0, x: 7.0 },
            ],
        }],
        load_points: vec![RxLoadPoint {
            option: s("1a"),
            configuration_id: s("all"),
            r: 5.0,
            x: 3.0,
            operates: false,
            governing: true,
        }],
    }
}

fn tcc_plot(element: &str) -> TccPlot {
    TccPlot {
        series: vec![TccSeries {
            id: s("nominal"),
            label: format!("Characteristic of {element}"),
            role: TccRole::Nominal,
            element_id: Some(s(element)),
            option: None,
            points: vec![
                TccPoint {
                    current_a: 1200.0,
                    time_s: 30.0,
                },
                TccPoint {
                    current_a: 6000.0,
                    time_s: 1.5,
                },
            ],
        }],
        markers: vec![TccMarker {
            label: format!("Pickup of {element}"),
            role: TccMarkerRole::Pickup,
            option: None,
            current_a: 1200.0,
            time_s: None,
        }],
    }
}

// ---------------------------------------------------------------------------
// The user's determination, exclusions, not supported
// ---------------------------------------------------------------------------

fn without(status: Status, code: StatusCode) -> WithoutOverride {
    WithoutOverride {
        status,
        status_code: code,
        application: None,
        governing_option: None,
        margin_percent: None,
        not_supported: Vec::new(),
        errors: Vec::new(),
    }
}

/// An override of the given kind beside what the tool determines without
/// it.
fn determination(
    sample: &mut Sample,
    kind: OverrideKind,
    without: WithoutOverride,
) -> OverrideResult {
    OverrideResult {
        kind,
        statement_type: (kind == OverrideKind::NotSubject)
            .then_some(StatementType::TransmissionLine),
        self_contained: false,
        fields: Vec::new(),
        without_override: without,
        reason: sample.text("Reason of the override"),
        reference: sample.text("Reference of the override"),
        by: s("A. Reviewer"),
        date: s("2026-01-15"),
    }
}

/// Every calculation field of an override, each with what the tool
/// determines without it.
fn every_field(sample: &mut Sample) -> Vec<OverriddenField> {
    [
        OverrideField::Application,
        OverrideField::Option,
        OverrideField::UnitsBehind,
        OverrideField::Load,
        OverrideField::VoltageKv,
    ]
    .into_iter()
    .map(|field| OverriddenField {
        field,
        entered: sample.text("Entered by the user"),
        determined: Some(sample.text("Determined without the override")),
        ratio: matches!(field, OverrideField::Load | OverrideField::VoltageKv)
            .then(|| sample.q(Unit::Dimensionless)),
    })
    .collect()
}

fn not_supported(sample: &mut Sample, code: NotSupportedCode, lifted: bool) -> NotSupportedReason {
    NotSupportedReason {
        code,
        text: sample.text("Why the arrangement is not supported"),
        way_forward: sample.text("What the user can do next"),
        related: ids(&["gsu1", "ct2"]),
        lifted,
    }
}

fn exclusion(
    sample: &mut Sample,
    number: u8,
    check: ExclusionCheck,
    effective: bool,
) -> ExclusionResult {
    ExclusionResult {
        exclusion: match number {
            1 => ExclusionId::E1,
            2 => ExclusionId::E2,
            3 => ExclusionId::E3,
            4 => ExclusionId::E4,
            5 => ExclusionId::E5,
            6 => ExclusionId::E6,
            7 => ExclusionId::E7,
            _ => ExclusionId::E8,
        },
        number,
        text: sample.text("Text of the exclusion"),
        justification: sample.text("Justification of the claim"),
        evidence_reference: sample.text("Evidence of the claim"),
        check,
        check_detail: sample.text("What was checked"),
        supervised_element: None,
        supervised_by_override: false,
        effective,
    }
}

// ---------------------------------------------------------------------------
// The basis record
// ---------------------------------------------------------------------------

fn entry(sample: &mut Sample, key: &str, kind: BasisKind, user: bool, title: &str) -> BasisEntry {
    BasisEntry {
        key: s(key),
        kind,
        source: if user {
            BasisSource::UserSelected
        } else {
            BasisSource::SoftwareDefault
        },
        origin: if user {
            BasisOrigin::UserChoice
        } else {
            BasisOrigin::EngineeringJudgement
        },
        extends_table1: false,
        title: sample.text(title),
        statement: sample.text("Statement of the entry"),
        state: sample.text("State of the entry"),
        reference: sample.text("Reference of the entry"),
        effect: matches!(kind, BasisKind::Choice | BasisKind::SoftwareAssumption)
            .then_some(AssumptionEffect::Conservative),
        how_to_change: sample.text("How to change the entry"),
        by: String::new(),
        date: String::new(),
        applies_to: Vec::new(),
        note: None,
    }
}

/// An entry the user made, with author and date.
fn user_entry(sample: &mut Sample, key: &str, kind: BasisKind, title: &str) -> BasisEntry {
    BasisEntry {
        by: s("A. Reviewer"),
        date: s("2026-01-15"),
        ..entry(sample, key, kind, true, title)
    }
}

fn note(sample: &mut Sample, entry: &BasisEntry, current: bool) -> UserNote {
    UserNote {
        text: sample.text("Wording of the user"),
        written_for: if current {
            entry.state.clone()
        } else {
            sample.text("Earlier state of the entry")
        },
        current,
        by: s("B. Author"),
        date: s("2026-02-01"),
    }
}

/// The entries every test evaluation has: a choice, the entry
/// `configurations`, an assumption of the software and a selection made
/// through an input, in the order of the record.
fn common_record(sample: &mut Sample, configurations_by_user: bool) -> Vec<BasisEntry> {
    vec![
        entry(
            sample,
            "choice:capability-sum",
            BasisKind::Choice,
            false,
            "Question of the choice",
        ),
        BasisEntry {
            effect: None,
            ..entry(
                sample,
                "configurations",
                BasisKind::OperatingConfigurations,
                configurations_by_user,
                "Operating configurations",
            )
        },
        entry(
            sample,
            "assumption:verdict-by-any-met-option",
            BasisKind::SoftwareAssumption,
            false,
            "Assumption of the software",
        ),
        BasisEntry {
            effect: None,
            ..entry(
                sample,
                "input:ratio-source",
                BasisKind::InputSelection,
                true,
                "Selection made through an input",
            )
        },
    ]
}

// ---------------------------------------------------------------------------
// The evaluation as a whole
// ---------------------------------------------------------------------------

fn project_info(sample: &mut Sample) -> ProjectInfo {
    let mut signatory = |name: &str| Signatory {
        name: sample.text(name),
        title: sample.text("Title of the signatory"),
        date: sample.text("2026-12-01"),
    };
    ProjectInfo {
        prepared_by: signatory("A. Preparer"),
        reviewed_by: signatory("A. Reviewer"),
        approved_by: signatory("A. Approver"),
        facility_name: sample.text("Plant A"),
        entity_name: sample.text("Entity A"),
        ncr_id: sample.text("NCR00000"),
        functions: vec![
            FunctionalEntity::GeneratorOwner,
            FunctionalEntity::TransmissionOwner,
        ],
        region: sample.text("Region A"),
        transmission_planner: sample.text("Planner A"),
        capability_reference: sample.text("Capability submission"),
        document_number: sample.text("DOC-1"),
        revision: sample.text("Revision B"),
        study_date: sample.text("2026-11-30"),
        revision_history: vec![RevisionEntry {
            revision: sample.text("Revision A"),
            date: sample.text("2026-10-01"),
            description: sample.text("First issue"),
            by: sample.text("A. Preparer"),
        }],
        notes: sample.text("Notes of the study"),
    }
}

/// The counts of the elements, by the rules of architecture 17.2.
fn summary_of(elements: &[ElementResult]) -> Summary {
    let mut summary = Summary::default();
    for element in elements {
        if !element.enabled {
            summary.disabled += 1;
            continue;
        }
        summary.total += 1;
        let by_override = (element.override_result.as_ref())
            .is_some_and(|over| over.kind == OverrideKind::Calculation);
        match element.status {
            Status::Compliant if by_override => summary.compliant_by_override += 1,
            Status::Compliant => summary.compliant += 1,
            Status::NonCompliant if by_override => summary.non_compliant_by_override += 1,
            Status::NonCompliant => summary.non_compliant += 1,
            Status::Incomplete => summary.incomplete += 1,
            Status::NotSupported => summary.not_supported += 1,
            Status::EntityEvaluated => summary.entity_evaluated += 1,
            Status::Excluded => summary.excluded += 1,
            Status::NotApplicable => {
                summary.not_applicable += 1;
                if element.status_code == StatusCode::NotSubjectByStatement {
                    summary.not_applicable_by_statement += 1;
                }
            }
        }
        if matches!(element.status, Status::Compliant | Status::NonCompliant)
            && element.extends_table1
        {
            summary.extended_beyond_table1 += 1;
        }
    }
    summary
}

/// Whether the status of an element rests on its override (architecture
/// 17.2).
fn rests_on_override(element: &ElementResult) -> bool {
    element.override_result.as_ref().is_some_and(|over| {
        over.kind != OverrideKind::Calculation
            || matches!(element.status, Status::Compliant | Status::NonCompliant)
            || (matches!(element.status, Status::Excluded | Status::NotApplicable)
                && over.without_override.status != element.status)
    })
}

/// The roll-up of every device of the elements (architecture 17.2).
fn devices_of(sample: &mut Sample, plant: &Plant, elements: &[ElementResult]) -> Vec<DeviceResult> {
    const WORST_FIRST: [Status; 7] = [
        Status::NonCompliant,
        Status::Incomplete,
        Status::NotSupported,
        Status::EntityEvaluated,
        Status::Compliant,
        Status::Excluded,
        Status::NotApplicable,
    ];
    let mut devices: Vec<DeviceResult> = Vec::new();
    for element in elements {
        if !(devices.iter()).any(|device| device.device_id == element.device_id) {
            devices.push(DeviceResult {
                device_id: element.device_id.clone(),
                device_name: element.device_name.clone(),
                kind: element.device_kind,
                manufacturer: sample.text("Manufacturer"),
                model: sample.text("Model"),
                responsible_entity: sample.text("Responsible entity"),
                settings_reference: sample.text("Settings sheet"),
                settings_file: sample.text("Settings file"),
                settings_revision: sample.text("Settings revision"),
                settings_date: sample.text("2026-03-01"),
                status: None,
                by_override: 0,
                element_ids: Vec::new(),
                inputs: vec![InputUse {
                    reference: false,
                    ..input_use(sample, plant, "Input of the device", "ct1", true)
                }],
                tcc_plot: devices.is_empty().then(|| tcc_plot(&element.device_id)),
            });
        }
        let device = (devices.iter_mut())
            .find(|device| device.device_id == element.device_id)
            .expect("the device was added");
        device.element_ids.push(element.element_id.clone());
        if element.enabled {
            let rank = |status| WORST_FIRST.iter().position(|known| *known == status);
            if device
                .status
                .is_none_or(|worst| rank(element.status) < rank(worst))
            {
                device.status = Some(element.status);
            }
            if rests_on_override(element) {
                device.by_override += 1;
            }
        }
    }
    devices
}

/// An evaluation of these elements and this record, and its project with
/// the plant information confirmed.
fn case(
    name: &'static str,
    sample: &mut Sample,
    plant: &Plant,
    elements: Vec<ElementResult>,
    mut basis: Vec<BasisEntry>,
    configurations: ConfigurationBasis,
) -> Case {
    // Every entry applies to the elements that name it; the entries that
    // hold for the whole study apply to none (architecture 22, rule 8).
    for entry in &mut basis {
        if matches!(
            entry.kind,
            BasisKind::OperatingConfigurations | BasisKind::UserAssumption
        ) {
            continue;
        }
        entry.applies_to = (elements.iter())
            .filter(|element| element.basis.contains(&entry.key))
            .map(|element| element.element_id.clone())
            .collect();
    }
    let mut project = plant.project();
    project.info = project_info(sample);
    let mut evaluation = Evaluation {
        engine_version: prc025_engine::version().to_string(),
        standard: prc025_engine::STANDARD.to_string(),
        schema_version: project.schema_version,
        input_fingerprint: prc025_engine::study_fingerprint(&project),
        project_info: project.info.clone(),
        study: project.study.clone(),
        configurations,
        summary: summary_of(&elements),
        devices: devices_of(sample, plant, &elements),
        nodes: vec![NodeResult {
            node_id: s("ct1"),
            worst_severity: Some(Severity::Warning),
            errors: 0,
            warnings: 1,
            infos: 0,
            missing_required: 0,
            missing_optional: 1,
            status: None,
        }],
        elements,
        basis,
        orphan_notes: Vec::new(),
        diagnostics: vec![diagnostic(
            sample,
            Severity::Info,
            DiagnosticCode::EngineNotImplemented,
        )],
    };
    evaluation
        .diagnostics
        .iter_mut()
        .for_each(|entry| entry.at = None);
    project.confirmation = Some(Confirmation {
        by: s("C. Confirmer"),
        date: s("2026-12-21"),
        fingerprint: evaluation.input_fingerprint.clone(),
        engine_version: evaluation.engine_version.clone(),
        states: Vec::new(),
    });
    Case {
        name,
        project,
        evaluation,
    }
}

/// The configurations of a plant as the study lists them: one group with
/// a state for every configuration.
fn generated(sample: &mut Sample, plant: &Plant) -> ConfigurationBasis {
    ConfigurationBasis {
        dependences: Vec::new(),
        groups: vec![ConfigurationGroup {
            units: plant.nodes(&plant.units()),
            states: (plant.configurations.iter())
                .map(|(id, name, in_service)| ConfigurationState {
                    id: s(id),
                    name: s(name),
                    in_service: plant.nodes(in_service),
                    evaluated: true,
                    reason: String::new(),
                    real_power: (in_service.iter())
                        .filter(|unit| plant.synchronous.contains(unit))
                        .map(|unit| StateRealPower {
                            unit: plant.node(unit),
                            mw: sample.some(Unit::Mw),
                            entered: false,
                            reference: String::new(),
                        })
                        .collect(),
                })
                .collect(),
        }],
    }
}

const RELAY_11: Device = Device("relay11", "Relay 11", DeviceKind::Relay);
const RELAY_12: Device = Device("relay12", "Relay 12", DeviceKind::Relay);
const RELAY_13: Device = Device("relay13", "Relay 13", DeviceKind::Relay);
const TRIP_UNIT: Device = Device("breaker52", "Breaker 52", DeviceKind::TripUnit);
const DISTANCE: (FunctionCode, &str) = (FunctionCode::Distance, "21");
const OVERCURRENT: (FunctionCode, &str) = (FunctionCode::TimeOvercurrent, "51");
const RESTRAINED: (FunctionCode, &str) = (FunctionCode::VoltageRestrained, "51V-R");
const CONTROLLED: (FunctionCode, &str) = (FunctionCode::VoltageControlled, "51V-C");
const LONG_TIME: (FunctionCode, &str) = (FunctionCode::TripUnitLongTime, "L");

fn nodes_with(units: &[(&'static str, &'static str)]) -> Vec<(&'static str, &'static str)> {
    let devices = [RELAY_11, RELAY_12, RELAY_13, TRIP_UNIT].map(|device| (device.0, device.1));
    (COMMON_NODES.iter())
        .chain(units)
        .chain(&devices)
        .copied()
        .collect()
}

// ---------------------------------------------------------------------------
// The four evaluations
// ---------------------------------------------------------------------------

/// A single synchronous unit with one relay: a distance element that meets
/// its governing option and a voltage-restrained overcurrent element. No
/// choice of the user; every group of the basis that the user fills is
/// empty.
pub(crate) fn single_synchronous_unit() -> Case {
    let plant = Plant {
        nodes: nodes_with(&[("g1", "Unit 1")]),
        synchronous: vec!["g1"],
        asynchronous: Vec::new(),
        reactive: Vec::new(),
        transformers: vec![("gsu1", TransformerRole::Gsu)],
        configurations: vec![("g1", "Unit 1", vec!["g1"])],
    };
    let sample = &mut Sample::new();
    let mut distance = evaluated(
        sample,
        &plant,
        RELAY_11,
        "e21",
        "21P1",
        DISTANCE,
        StatusCode::MeetsOption,
        &[
            ("1a", State::Met, LimitKind::MaxImpedance),
            ("1b", State::NotMet, LimitKind::MaxImpedance),
            ("1c", State::MissingInputs, LimitKind::MaxImpedance),
        ],
    );
    distance.rx_plot = Some(rx_plot());
    distance.diagnostics = vec![diagnostic(
        sample,
        Severity::Warning,
        DiagnosticCode::CtRatioMismatch,
    )];
    let restrained = evaluated(
        sample,
        &plant,
        RELAY_11,
        "e51v",
        "51V1",
        RESTRAINED,
        StatusCode::MeetsOption,
        &[("1c", State::Met, LimitKind::MinPickup)],
    );
    let basis = common_record(sample, false);
    let configurations = generated(sample, &plant);
    case(
        "single synchronous unit",
        sample,
        &plant,
        vec![distance, restrained],
        basis,
        configurations,
    )
}

/// The plant of the multi-unit evaluation: two combustion turbines and a
/// steam turbine that runs only with one of them.
fn multi_unit() -> Plant {
    Plant {
        nodes: nodes_with(&[("ctg1", "CTG1"), ("ctg2", "CTG2"), ("stg", "STG")]),
        synchronous: vec!["ctg1", "ctg2", "stg"],
        asynchronous: Vec::new(),
        reactive: Vec::new(),
        transformers: vec![("gsu1", TransformerRole::Gsu)],
        configurations: vec![
            (
                "ctg1+ctg2+stg",
                "CTG1 + CTG2 + STG",
                vec!["ctg1", "ctg2", "stg"],
            ),
            ("ctg1+stg", "CTG1 + STG", vec!["ctg1", "stg"]),
            ("ctg1", "CTG1", vec!["ctg1"]),
        ],
    }
}

/// A multi-unit plant with several operating configurations. One element
/// for every status code of the catalogue, and beside them every way in
/// which the user's determination enters a result: an election, an
/// override of every kind with what the tool determines without it, an
/// exclusion that rests on an override, exclusions verified, claimed and
/// not verified, and set aside, reasons that are open, lifted and answered
/// by an own evaluation, missing inputs of both kinds, diagnostics of
/// every severity, every group of the basis record with entries of the
/// software and of the user, a current note, a stale note and orphan
/// notes, a de-selected state and a Real Power entered by the user.
pub(crate) fn multi_unit_plant() -> Case {
    let plant = multi_unit();
    let sample = &mut Sample::new();
    let met = [
        ("1a", State::Met, LimitKind::MinPickup),
        ("1b", State::NotMet, LimitKind::MinPickup),
    ];
    let not_met = [
        ("1a", State::NotMet, LimitKind::MinPickup),
        ("1b", State::NotMet, LimitKind::MinPickup),
    ];
    let mut elements = Vec::new();
    let mut basis = common_record(sample, true);
    let mut determinations = Vec::new();
    for (position, code) in StatusCode::ALL.iter().copied().enumerate() {
        let id = format!("code-{code}");
        let label = format!("Element {position}");
        let device = [RELAY_11, RELAY_12, RELAY_13][position % 3];
        let mut element = match code {
            StatusCode::MeetsOption => {
                evaluated(sample, &plant, device, &id, &label, OVERCURRENT, code, &met)
            }
            StatusCode::DoesNotMeetElectedOption => {
                let mut element =
                    evaluated(sample, &plant, device, &id, &label, OVERCURRENT, code, &met);
                // The user named Option 1b; the setting meets Option 1a only.
                for option in &mut element.options {
                    option.elected = option.option == "1b";
                    option.governing = option.elected;
                }
                element.governing_option = Some(s("1b"));
                element.governing_basis = Some(GoverningBasis::Elected);
                element.elected_option = Some(s("1b"));
                let key = format!("elected:{id}");
                determinations.push(user_entry(
                    sample,
                    &key,
                    BasisKind::ElectedOption,
                    "Elected option",
                ));
                element.basis.push(key);
                element
            }
            StatusCode::MeetsNoOption => evaluated(
                sample,
                &plant,
                device,
                &id,
                &label,
                OVERCURRENT,
                code,
                &not_met,
            ),
            StatusCode::InputsMissing => {
                let mut element = evaluated(
                    sample,
                    &plant,
                    device,
                    &id,
                    &label,
                    OVERCURRENT,
                    code,
                    &[
                        ("1a", State::MissingInputs, LimitKind::MinPickup),
                        ("1b", State::InvalidInputs, LimitKind::MinPickup),
                        ("1c", State::NotAvailable, LimitKind::MinPickup),
                    ],
                );
                element.missing.push(missing(sample, &plant, true, &[]));
                element
            }
            StatusCode::ModelError => {
                let mut element = bare(sample, device, &id, &label, OVERCURRENT, code);
                element.diagnostics = vec![
                    diagnostic(
                        sample,
                        Severity::Error,
                        DiagnosticCode::GeneratingUnitNotConnected,
                    ),
                    diagnostic(sample, Severity::Warning, DiagnosticCode::ValueUnusual),
                    diagnostic(
                        sample,
                        Severity::Info,
                        DiagnosticCode::ReportedBelowNameplate,
                    ),
                ];
                element
            }
            StatusCode::Exclusion1
            | StatusCode::Exclusion2
            | StatusCode::Exclusion3
            | StatusCode::Exclusion4
            | StatusCode::Exclusion5
            | StatusCode::Exclusion6
            | StatusCode::Exclusion7
            | StatusCode::Exclusion8 => {
                let number = (code.as_str().chars().last())
                    .and_then(|digit| digit.to_digit(10))
                    .and_then(|digit| u8::try_from(digit).ok())
                    .expect("the code of an exclusion ends in its number");
                let device = if number == 8 { TRIP_UNIT } else { device };
                let function = if number == 8 { LONG_TIME } else { OVERCURRENT };
                let mut element = bare(sample, device, &id, &label, function, code);
                // Exclusion 4 is claimed and cannot be checked by the tool.
                let check = if number == 4 {
                    ExclusionCheck::NotCheckable
                } else {
                    ExclusionCheck::Verified
                };
                let mut claim = exclusion(sample, number, check, true);
                if number == 3 {
                    claim.supervised_element = Some(SupervisedElement {
                        element_id: s("code-meets-option"),
                        at: Some(InputRef {
                            target: RefTarget::Element,
                            element_id: Some(s("code-meets-option")),
                            ..InputRef::default()
                        }),
                        element_label: s("Element 0"),
                        device_id: s(RELAY_11.0),
                        device_name: s(RELAY_11.1),
                        valid: true,
                        status: Some(Status::Compliant),
                        status_code: Some(StatusCode::MeetsOption),
                    });
                }
                element.exclusion = Some(claim);
                let key = format!("exclusion:{id}");
                determinations.push(user_entry(
                    sample,
                    &key,
                    BasisKind::Exclusion,
                    "Exclusion claimed",
                ));
                element.basis = vec![key];
                element
            }
            StatusCode::ElementDisabled => {
                let mut element = bare(sample, device, &id, &label, OVERCURRENT, code);
                element.enabled = false;
                element
            }
            StatusCode::NotSubjectByStatement => {
                let mut element = bare(sample, device, &id, &label, OVERCURRENT, code);
                let margin = sample.margin(true);
                element.override_result = Some(determination(
                    sample,
                    OverrideKind::NotSubject,
                    WithoutOverride {
                        application: Some(Application::GsuSync),
                        governing_option: Some(s("1a")),
                        margin_percent: Some(margin),
                        ..without(Status::Compliant, StatusCode::MeetsOption)
                    },
                ));
                element
            }
            StatusCode::NoGeneratingUnitBehind
            | StatusCode::LowSideUat
            | StatusCode::DirectionalTowardGeneration
            | StatusCode::DirectionalAwayFromUat => {
                let mut element = bare(sample, device, &id, &label, OVERCURRENT, code);
                locate(
                    sample,
                    &plant,
                    &mut element,
                    Application::Uat,
                    LocationClass::UatLowSide,
                );
                element.direction = Direction::TowardGeneration;
                element
            }
            StatusCode::NotSupported => {
                let mut element = bare(sample, device, &id, &label, DISTANCE, code);
                element.not_supported = vec![
                    not_supported(sample, NotSupportedCode::ParallelPaths, false),
                    not_supported(sample, NotSupportedCode::ParallelGsu, false),
                ];
                element
            }
            StatusCode::OwnEvaluation => {
                let mut element = bare(sample, device, &id, &label, DISTANCE, code);
                element.not_supported = vec![not_supported(
                    sample,
                    NotSupportedCode::SharedUatFeeder,
                    false,
                )];
                element.override_result = Some(determination(
                    sample,
                    OverrideKind::OwnEvaluation,
                    WithoutOverride {
                        not_supported: vec![NotSupportedCode::SharedUatFeeder],
                        ..without(Status::NotSupported, StatusCode::NotSupported)
                    },
                ));
                element
            }
        };
        if element.override_result.is_some() {
            let key = format!("override:{id}");
            determinations.push(user_entry(
                sample,
                &key,
                BasisKind::ElementOverride,
                "User's determination",
            ));
            element.basis.push(key);
        }
        elements.push(element);
    }

    // A verdict with an override of kind `calculation` that enters every
    // field and lifts a reason: "Compliant (override)", extends Table 1.
    let mut by_override = evaluated(
        sample,
        &plant,
        RELAY_12,
        "by-override",
        "Element by override",
        OVERCURRENT,
        StatusCode::MeetsOption,
        &met,
    );
    by_override.extends_table1 = true;
    by_override.not_supported = vec![not_supported(sample, NotSupportedCode::ParallelPaths, true)];
    for option in &mut by_override.options {
        option.entered_criterion = true;
    }
    by_override.governing_basis = Some(GoverningBasis::Elected);
    by_override.elected_option = Some(s("1a"));
    let margin = sample.margin(false);
    by_override.override_result = Some(OverrideResult {
        self_contained: true,
        fields: every_field(sample),
        ..determination(
            sample,
            OverrideKind::Calculation,
            WithoutOverride {
                application: Some(Application::GsuSync),
                governing_option: Some(s("1b")),
                margin_percent: Some(margin),
                ..without(Status::NonCompliant, StatusCode::MeetsNoOption)
            },
        )
    });
    by_override.tcc_plot = Some(tcc_plot("by-override"));
    by_override
        .basis
        .push(s("assumption:row-of-another-relay-type"));

    // An exclusion that holds only with the values of an override:
    // "Excluded (override)".
    let mut excluded = bare(
        sample,
        RELAY_12,
        "excluded-by-override",
        "Element excluded by override",
        OVERCURRENT,
        StatusCode::Exclusion2,
    );
    excluded.exclusion = Some(exclusion(sample, 2, ExclusionCheck::Verified, true));
    excluded.override_result = Some(OverrideResult {
        fields: every_field(sample).into_iter().take(1).collect(),
        ..determination(
            sample,
            OverrideKind::Calculation,
            WithoutOverride {
                errors: vec![DiagnosticCode::GeneratingUnitNotConnected],
                ..without(Status::Incomplete, StatusCode::ModelError)
            },
        )
    });

    // A claim that the engine checked and set aside: the element is
    // evaluated.
    let mut set_aside = evaluated(
        sample,
        &plant,
        RELAY_13,
        "claim-set-aside",
        "Element with a claim set aside",
        OVERCURRENT,
        StatusCode::MeetsOption,
        &met,
    );
    set_aside.exclusion = Some(exclusion(sample, 1, ExclusionCheck::Failed, false));

    for (element, with_claim) in [
        (&mut by_override, false),
        (&mut excluded, true),
        (&mut set_aside, true),
    ] {
        if element.override_result.is_some() {
            let key = format!("override:{}", element.element_id);
            determinations.push(user_entry(
                sample,
                &key,
                BasisKind::ElementOverride,
                "User's determination",
            ));
            element.basis.push(key);
        }
        if with_claim {
            let key = format!("exclusion:{}", element.element_id);
            determinations.push(user_entry(
                sample,
                &key,
                BasisKind::Exclusion,
                "Exclusion claimed",
            ));
            element.basis.push(key);
        }
    }
    elements.extend([by_override, excluded, set_aside]);

    // The record: a choice with a current note, an assumption that extends
    // Table 1 with a stale note, the determinations, and two assumptions of
    // the user, one of them incomplete.
    let current = note(sample, &basis[0], true);
    basis[0].note = Some(current);
    let mut extends = entry(
        sample,
        "assumption:row-of-another-relay-type",
        BasisKind::SoftwareAssumption,
        false,
        "Assumption that extends Table 1",
    );
    extends.extends_table1 = true;
    extends.note = Some(note(sample, &extends, false));
    basis.insert(3, extends);
    basis.extend(determinations);
    basis.push(user_entry(
        sample,
        "user:ua-1",
        BasisKind::UserAssumption,
        "Assumption of the user",
    ));
    let mut incomplete = user_entry(
        sample,
        "user:ua-2",
        BasisKind::UserAssumption,
        "Assumption of the user without an author",
    );
    incomplete.by = String::new();
    basis.push(incomplete);
    // An assumption of the user for the whole study is named by every
    // element that was evaluated.
    for element in &mut elements {
        if element.basis.contains(&s("configurations")) {
            element.basis.push(s("user:ua-1"));
        }
    }

    // The configurations: a dependence, a de-selected state with its
    // reason and a Real Power entered by the user with its reference,
    // which one element used.
    let mut configurations = generated(sample, &plant);
    configurations.dependences = vec![DependenceSummary {
        unit: plant.node("stg"),
        runs_only_with: plant.nodes(&["ctg1", "ctg2"]),
    }];
    let group = &mut configurations.groups[0];
    group.states.push(ConfigurationState {
        id: s("ctg2"),
        name: s("CTG2"),
        in_service: plant.nodes(&["ctg2"]),
        evaluated: false,
        reason: sample.text("Why the state is not evaluated"),
        real_power: vec![StateRealPower {
            unit: plant.node("ctg2"),
            mw: sample.some(Unit::Mw),
            entered: false,
            reference: String::new(),
        }],
    });
    let entered = &mut group.states[1].real_power[1];
    entered.entered = true;
    entered.reference = sample.text("Reference of the entered Real Power");
    let entered = entered.clone();
    let used = InputValue {
        name: s("Real Power of STG in CTG1 + STG"),
        symbol: s("MW"),
        value: entered.mw.clone().expect("the Real Power is entered"),
        at: Some(InputRef {
            target: RefTarget::Project,
            path: s("operatingConfigurations.changes[0].realPower[0].mw"),
            ..InputRef::default()
        }),
        source_name: s("STG"),
        reference: entered.reference.clone(),
    };
    // A compliant and a non-compliant element used it.
    for element in &mut elements {
        if matches!(
            element.status_code,
            StatusCode::MeetsOption | StatusCode::MeetsNoOption
        ) && element.element_id.starts_with("code-")
        {
            element.inputs.push(used.clone());
        }
    }

    let mut case = case(
        "multi-unit plant",
        sample,
        &plant,
        elements,
        basis,
        configurations,
    );
    let evaluation = &mut case.evaluation;
    evaluation.orphan_notes = (0..2)
        .map(|_| BasisNote {
            entry: sample.text("assumption:no-longer-applied"),
            text: sample.text("Wording of the user for an entry no longer in effect"),
            written_for: sample.text("State the orphan note was written for"),
            by: s("B. Author"),
            date: s("2026-02-01"),
        })
        .collect();
    evaluation.diagnostics = vec![
        diagnostic(sample, Severity::Error, DiagnosticCode::DuplicateId),
        Diagnostic {
            at: Some(InputRef {
                target: RefTarget::Project,
                path: s("assumptions[ua-2].by"),
                ..InputRef::default()
            }),
            ..diagnostic(
                sample,
                Severity::Warning,
                DiagnosticCode::UserAssumptionIncomplete,
            )
        },
        diagnostic(sample, Severity::Warning, DiagnosticCode::BasisNoteStale),
        diagnostic(sample, Severity::Info, DiagnosticCode::EngineNotImplemented),
    ];
    case
}

/// An asynchronous plant whose elements are non-compliant, for the
/// document "Recommendations": a pickup (bound "at least"), a reach and a
/// control voltage (bound "at most"), a requirement that is no single
/// number, an option that inputs would open, an element that extends
/// Table 1 and one that is non-compliant with an override.
pub(crate) fn asynchronous_plant() -> Case {
    let plant = Plant {
        nodes: nodes_with(&[
            ("pv1", "Feeder 1"),
            ("pv2", "Feeder 2"),
            ("ut1", "Collector transformer 1"),
        ]),
        synchronous: Vec::new(),
        asynchronous: vec!["pv1", "pv2"],
        reactive: Vec::new(),
        transformers: vec![
            ("gsu1", TransformerRole::Gsu),
            ("ut1", TransformerRole::Collector),
        ],
        configurations: vec![("async", "Feeder 1 + Feeder 2", vec!["pv1", "pv2"])],
    };
    let sample = &mut Sample::new();
    let mut basis = common_record(sample, false);
    let mut extends = entry(
        sample,
        "assumption:row-of-another-relay-type",
        BasisKind::SoftwareAssumption,
        false,
        "Assumption that extends Table 1",
    );
    extends.extends_table1 = true;
    basis.insert(3, extends);

    let mut pickup = evaluated(
        sample,
        &plant,
        RELAY_11,
        "e51",
        "51F1",
        OVERCURRENT,
        StatusCode::MeetsNoOption,
        &[
            ("5a", State::NotMet, LimitKind::MinPickup),
            ("5b", State::NotMet, LimitKind::CharacteristicClearance),
            ("5c", State::MissingInputs, LimitKind::MinPickup),
            ("5d", State::InvalidInputs, LimitKind::MinPickup),
            ("5e", State::NotAvailable, LimitKind::MinPickup),
        ],
    );
    pickup.tcc_plot = Some(tcc_plot("e51"));

    let mut reach = evaluated(
        sample,
        &plant,
        RELAY_11,
        "e21",
        "21F1",
        DISTANCE,
        StatusCode::MeetsNoOption,
        &[("4", State::NotMet, LimitKind::MaxImpedance)],
    );
    reach.extends_table1 = true;
    reach.rx_plot = Some(rx_plot());
    reach.basis.push(s("assumption:row-of-another-relay-type"));

    let mut control = evaluated(
        sample,
        &plant,
        RELAY_12,
        "e51c",
        "51C1",
        CONTROLLED,
        StatusCode::MeetsNoOption,
        &[("6", State::NotMet, LimitKind::MaxVoltage)],
    );
    let margin = sample.margin(true);
    control.override_result = Some(OverrideResult {
        fields: every_field(sample),
        ..determination(
            sample,
            OverrideKind::Calculation,
            WithoutOverride {
                governing_option: Some(s("6")),
                margin_percent: Some(margin),
                ..without(Status::Compliant, StatusCode::MeetsOption)
            },
        )
    });
    control.basis.push(s("override:e51c"));
    basis.push(user_entry(
        sample,
        "override:e51c",
        BasisKind::ElementOverride,
        "User's determination",
    ));

    let compliant = evaluated(
        sample,
        &plant,
        RELAY_12,
        "e67",
        "67F1",
        (FunctionCode::DirectionalTimeOvercurrent, "67 (time)"),
        StatusCode::MeetsOption,
        &[("5a", State::Met, LimitKind::MinPickup)],
    );
    let configurations = generated(sample, &plant);
    case(
        "asynchronous plant",
        sample,
        &plant,
        vec![pickup, reach, control, compliant],
        basis,
        configurations,
    )
}

/// A hybrid plant: a synchronous unit, an asynchronous resource and a
/// reactive device behind one relay, evaluated under a pair of options
/// with two rows of Table 1; an element at a unit auxiliary transformer;
/// and a trip unit. No element is non-compliant.
pub(crate) fn hybrid_plant() -> Case {
    let plant = Plant {
        nodes: nodes_with(&[
            ("g1", "Unit 1"),
            ("bess1", "Storage 1"),
            ("svc1", "SVC 1"),
            ("uat1", "UAT 1"),
        ]),
        synchronous: vec!["g1"],
        asynchronous: vec!["bess1"],
        reactive: vec!["svc1"],
        transformers: vec![("gsu1", TransformerRole::Gsu)],
        configurations: vec![
            ("g1+async", "Unit 1; Storage 1", vec!["g1", "bess1"]),
            ("async", "Storage 1", vec!["bess1"]),
        ],
    };
    let sample = &mut Sample::new();
    let basis = common_record(sample, false);
    let pair = evaluated(
        sample,
        &plant,
        RELAY_11,
        "e51h",
        "51H1",
        OVERCURRENT,
        StatusCode::MeetsOption,
        &[("7a+10", State::Met, LimitKind::MinPickup)],
    );
    let mut auxiliary = evaluated(
        sample,
        &plant,
        RELAY_12,
        "e51u",
        "51U1",
        OVERCURRENT,
        StatusCode::MeetsOption,
        &[("13a", State::Met, LimitKind::MinPickup)],
    );
    auxiliary.application = Some(Application::Uat);
    auxiliary.uats = vec![UatUse {
        transformer: plant.node("uat1"),
        max_mva: sample.some(Unit::Mva),
        rated_current: sample.some(Unit::APrimary),
        associated_units: plant.nodes(&["g1"]),
        associated_mw: sample.some(Unit::Mw),
        measured_current: sample.some(Unit::APrimary),
        measurement_mw: sample.some(Unit::Mw),
        measurement: MeasurementUse::Usable,
    }];
    let trip_unit = evaluated(
        sample,
        &plant,
        TRIP_UNIT,
        "e-lt",
        "Long-time",
        LONG_TIME,
        StatusCode::MeetsOption,
        &[("13a", State::Met, LimitKind::MinPickup)],
    );
    let configurations = generated(sample, &plant);
    case(
        "hybrid plant",
        sample,
        &plant,
        vec![pair, auxiliary, trip_unit],
        basis,
        configurations,
    )
}

/// An evaluation with this many elements, ten to a relay, each evaluated
/// in full.
pub(crate) fn plant_with(count: usize) -> Case {
    let plant = multi_unit();
    let sample = &mut Sample::new();
    let elements = (0..count)
        .map(|position| {
            let mut element = evaluated(
                sample,
                &plant,
                RELAY_11,
                &format!("e{position}"),
                &format!("Element {position}"),
                OVERCURRENT,
                StatusCode::MeetsOption,
                &[
                    ("1a", State::Met, LimitKind::MinPickup),
                    ("1b", State::NotMet, LimitKind::MinPickup),
                ],
            );
            element.device_id = format!("relay{}", position / 10);
            element.device_name = format!("Relay {}", position / 10);
            element
        })
        .collect();
    let basis = common_record(sample, false);
    let configurations = generated(sample, &plant);
    case(
        "many elements",
        sample,
        &plant,
        elements,
        basis,
        configurations,
    )
}
