//! The calculation, layer by layer (`docs/architecture.md`): the project,
//! the electrical nodes, the location of every element, its application,
//! its operating configurations, the voltage and the limits, then the
//! settings and their comparison with the limits.
//!
//! | Module | Rules |
//! | --- | --- |
//! | [`network`] | section 3: terminals, electrical nodes, branches, signal wiring, validity of the diagram |
//! | [`equipment`] | section 4: generating units, transformer roles, the connectivity pass |
//! | [`location`] | section 5: the current inputs, the cut, the two sides, the part behind, the voltage input |
//! | [`application`] | section 6: the table of rows 1 to 11 and the classes of 5.5 |
//! | [`operating`] | section 7, items 7 to 14: the configurations of an element |
//! | [`voltage`] | section 8: the nominal voltage, the ratio chain and the taps, the impedance of the GSU, the calculated and the simulated voltage |
//! | [`options`] | sections 8.8, 9.2, 9.4 and 10.1: the options of the cell with their voltage, criterion, limit and availability |
//! | [`fields`] | sections 10.1 and 19.3: a value under its field rule, a missing input, what an option lacks |
//! | [`settings`] | section 11: a setting as programmed and as installed, the conversion of every unit, the ratios and their mismatch |
//! | [`comparison`] | sections 10.1 and 10.2: the comparison of a setting with its limit, the margin, the governing configuration, the availability as far as the settings decide it |
//! | [`distance`] | section 12: the characteristic test of a distance element |
//! | [`restraint`] | section 13.1: the two comparisons of a 51V-R |
//! | [`capability`] | section 14: the fastest characteristic against the capability (Option 5b) |
//! | [`not_supported`] | section 16.3: the reasons the diagram alone shows |
//! | [`determination`] | section 16.4: the override of an element, as far as the location needs it |
//!
//! [`element_facts`] is the one entry point: for a project and its
//! generated configurations it returns one [`ElementFacts`] for every
//! protective element, enabled or not, with the diagnostics raised and, for
//! every option of its cell, the availability, the limit in primary
//! quantities and at the relay, and the comparison of the setting with
//! it in every configuration. The verdict of an element, the exclusions,
//! the statuses and the override are not decided here. A layer reads the layers before it and nothing after it;
//! every rule is implemented once, in the function whose comment names it.

// `evaluate` does not call the layers until the calculation is complete;
// until then the tests are their only caller.
#![cfg_attr(not(test), allow(dead_code))]

pub(crate) mod application;
pub(crate) mod capability;
pub(crate) mod comparison;
pub(crate) mod determination;
pub(crate) mod distance;
pub(crate) mod equipment;
pub(crate) mod fields;
pub(crate) mod location;
pub(crate) mod network;
pub(crate) mod not_supported;
pub(crate) mod operating;
pub(crate) mod options;
pub(crate) mod restraint;
pub(crate) mod settings;
pub(crate) mod voltage;

use crate::basis_record::name_or_id;
use crate::catalog::DiagnosticCode;
use crate::configurations::quantity;
use crate::configurations::{unit_never_in_service, ElementConfiguration, Generated};
use crate::model::{
    Application, Component, Direction, ElementFunction, OvercurrentKind, Project,
    ProtectionElement, TransformerRole,
};
use crate::result::{
    Derivation, DeviceKind, Diagnostic, FunctionCode, GenerationBehind, InputRef, InputUse,
    LocationClass, MissingInput, NodeRef, NotSupportedReason, RefTarget, SettingInterpretation,
    Severity, SplitOutcome, TransformerOnPath, UatUse, Unit,
};

use application::Classified;
use comparison::OptionCompared;
use determination::Determined;
use equipment::Equipment;
use location::{Device, Location, NeutralLeads};
use network::{BranchKind, Defect, Net, Walk};
use options::{ElementLimits, OptionLimits, Tables};
use voltage::CalculationZone;

/// What the layers find for a project (architecture 3 to 7 and 16.3).
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Located {
    /// One entry for every protective element of the project, enabled or
    /// not, in file order: the devices in the order of `nodes`, the
    /// elements of a device in entry order.
    pub elements: Vec<ElementFacts>,
    /// The diagnostics that concern no element (architecture 18), Errors
    /// first, then Warnings, then Infos, each in the order raised.
    pub diagnostics: Vec<Diagnostic>,
}

/// The facts of one protective element, in the types of `result.rs`.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ElementFacts {
    pub device_id: String,
    pub device_name: String,
    pub device_kind: DeviceKind,
    pub element_id: String,
    pub element_label: String,
    pub enabled: bool,
    /// The element type as reported (architecture 9.1).
    pub function: FunctionCode,
    /// How the element is located. `None` only for a disabled element.
    pub derivation: Option<Derivation>,
    /// The application the tool derives (rows 4 and 6 to 11 of section 6).
    pub derived_application: Option<Application>,
    /// The application in effect (architecture 16.4).
    pub application: Option<Application>,
    /// `B`, the units behind (architecture 5.4, item 4), in file order.
    pub units_behind: Vec<NodeRef>,
    /// The units in effect (architecture 16.4): the units an applied
    /// override names, otherwise `B`.
    pub units_in_effect: Vec<NodeRef>,
    /// `R`, the relevant units (architecture 7, item 7), in file order.
    /// Empty where no configuration is formed for the element.
    pub relevant_units: Vec<NodeRef>,
    /// The units of the calculation (architecture 8.5), in file order.
    pub calculation_units: Vec<NodeRef>,
    /// `G`, the transformers of the calculation (architecture 8.5), in
    /// file order. The layer of the limits compares their in-service
    /// ratios (section 6, rule 5).
    pub calculation_gsus: Vec<NodeRef>,
    /// The UATs of the element (architecture 5.4, item 6), for the class
    /// `uat`; empty for every other class.
    pub uats: Vec<NodeRef>,
    /// The reactive devices in the part behind (architecture 5.6, item 1).
    pub reactive_devices: Vec<NodeRef>,
    /// The configurations the element is evaluated in (architecture 7,
    /// item 8), each with the Real Power of its synchronous units.
    pub configurations: Vec<ElementConfiguration>,
    /// More combinations than the bound (architecture 7, item 9): nothing
    /// is formed, and `missing` holds the missing input.
    pub above_bound: bool,
    /// The "not supported" reasons the diagram alone shows, in the order
    /// of the table of architecture 16.3.
    pub not_supported: Vec<NotSupportedReason>,
    /// The inputs that the derivation of the element lacks (sections 5 to
    /// 7 and 16.4). Those of the options are in `option_missing`;
    /// [`ElementFacts::all_missing`] gives both.
    pub missing: Vec<MissingInput>,
    /// Every diagnostic of sections 3 to 7, 16.3 and 16.4 that concerns
    /// the element, once: Errors, then Warnings, then Infos, each in the
    /// order raised. Those of the options are in `option_diagnostics`;
    /// [`ElementFacts::all_diagnostics`] gives both.
    pub diagnostics: Vec<Diagnostic>,
    /// The override of the element as read (architecture 16.4).
    pub determined: Determined,
    /// Every option of the cell of the element, in the order of the cell,
    /// then an option an override elects outside it (architecture 9.2 and
    /// 10.1), each with its availability and, where it is calculated, the
    /// voltage, the criterion and the limit of every configuration.
    pub options: Vec<OptionLimits>,
    /// Every missing input of an option, once, with the options that need
    /// it and whether the element has no verdict without it (architecture
    /// 10.1 and 17.3, item 1).
    pub option_missing: Vec<MissingInput>,
    /// The diagnostics that the options raise (sections 4.1, 5.6, 8 and
    /// 9), once, in the order raised (architecture 17.3, item 2).
    pub option_diagnostics: Vec<Diagnostic>,
    /// The generation in effect with its values (architecture 5.6).
    pub generation: Option<GenerationBehind>,
    /// The UATs of the element with the rating, the measurement and the
    /// associated units that Options 13a and 13b use (architecture 9.4).
    pub uat_uses: Vec<UatUse>,
    /// The current inputs of the element in the order of
    /// `currentInputs`, then its voltage input (architecture 11.3 and
    /// 11.4).
    pub inputs: Vec<InputUse>,
    /// Every setting of the element as programmed and as installed
    /// (architecture 11).
    pub settings: Vec<SettingInterpretation>,
    /// Every option of `options` after the comparison of the setting
    /// with its limit, in the same order (architecture 10.1, 10.2 and 11
    /// to 14): the state with what the settings lack, the outcome and the
    /// margin of every configuration, the governing configuration and its
    /// numbers. Which option governs the element is not decided here.
    pub compared: Vec<OptionCompared>,
    /// Every missing input of an option, of its limit and of its setting,
    /// once, with the options that need it and whether the element has no
    /// verdict without it (architecture 10.3). It takes the place of
    /// `option_missing` once the settings are read.
    pub compared_missing: Vec<MissingInput>,
    /// The diagnostics of sections 10.3 and 11 to 14, once, in the order
    /// raised.
    pub setting_diagnostics: Vec<Diagnostic>,
    /// A setting was converted through an installed ratio that differs
    /// from the programmed one (architecture 11.3, register entry
    /// `installed-ratios-used`).
    pub ratio_mismatch: bool,
    /// A distance element directional toward the generating units whose
    /// reversed characteristic has no point with `R > 0` and `X >= 0`
    /// (architecture 12.1): the status `directional-toward-generation`
    /// follows from it.
    pub no_export_when_reversed: bool,
}

impl ElementFacts {
    /// Every diagnostic that concerns the element, once (architecture
    /// 17.3, item 2): those of the derivation, then those of the options,
    /// then those of the settings and the comparison, Errors first, then
    /// Warnings, then Infos, each in the order raised.
    pub(crate) fn all_diagnostics(&self) -> Vec<Diagnostic> {
        let mut all = self.limit_diagnostics();
        for diagnostic in &self.setting_diagnostics {
            fields::raise(&mut all, diagnostic.clone());
        }
        by_severity(&mut all);
        all
    }

    /// The diagnostics of the element up to the limit of every option:
    /// those of the derivation, then those of the options.
    pub(crate) fn limit_diagnostics(&self) -> Vec<Diagnostic> {
        let mut all = self.diagnostics.clone();
        for diagnostic in &self.option_diagnostics {
            fields::raise(&mut all, diagnostic.clone());
        }
        by_severity(&mut all);
        all
    }

    /// Every missing input of the element, once by its place (architecture
    /// 17.3, item 1): those of the derivation, then those of the options
    /// with their settings. An input that the derivation lacks is required
    /// whatever the options say.
    pub(crate) fn all_missing(&self) -> Vec<MissingInput> {
        merged(&self.missing, &self.compared_missing)
    }

    /// The missing inputs of the element up to the limit of every option:
    /// those of the derivation, then those of the limits.
    pub(crate) fn limit_missing(&self) -> Vec<MissingInput> {
        merged(&self.missing, &self.option_missing)
    }
}

/// The missing inputs of the derivation, then those of the options, each
/// place once.
fn merged(derivation: &[MissingInput], options: &[MissingInput]) -> Vec<MissingInput> {
    let mut all = derivation.to_vec();
    for input in options {
        match all.iter_mut().find(|other| other.at == input.at) {
            Some(other) => other.needed_by = input.needed_by.clone(),
            None => all.push(input.clone()),
        }
    }
    all
}

/// The element type as reported (architecture 9.1).
pub(crate) fn function_code(element: &ProtectionElement) -> FunctionCode {
    let directional = element.direction != Direction::NonDirectional;
    match &element.function {
        ElementFunction::Distance(_) => FunctionCode::Distance,
        ElementFunction::VoltageRestrained(_) => FunctionCode::VoltageRestrained,
        ElementFunction::VoltageControlled(_) => FunctionCode::VoltageControlled,
        ElementFunction::Overcurrent(settings) => match settings.kind {
            OvercurrentKind::Instantaneous50 if directional => {
                FunctionCode::DirectionalInstantaneous
            }
            OvercurrentKind::Instantaneous50 => FunctionCode::Instantaneous,
            OvercurrentKind::Time51 if directional => FunctionCode::DirectionalTimeOvercurrent,
            OvercurrentKind::Time51 => FunctionCode::TimeOvercurrent,
            OvercurrentKind::TripUnitLongTime => FunctionCode::TripUnitLongTime,
            OvercurrentKind::TripUnitShortTime => FunctionCode::TripUnitShortTime,
            OvercurrentKind::TripUnitInstantaneous => FunctionCode::TripUnitInstantaneous,
        },
    }
}

/// Errors, then Warnings, then Infos, each in the order raised
/// (architecture 18).
fn by_severity(diagnostics: &mut [Diagnostic]) {
    diagnostics.sort_by_key(|diagnostic| match diagnostic.severity {
        Severity::Error => 0,
        Severity::Warning => 1,
        Severity::Info => 2,
    });
}

/// What is found once for the project, and what the elements have used of
/// it: a diagnostic that concerned no element is listed once for the study
/// (architecture 18).
struct Study<'a> {
    net: Net<'a>,
    tables: Tables,
    equipment: Equipment,
    leads: NeutralLeads,
    generated: &'a Generated,
    /// One mark for every defect of the drawing, every transformer without
    /// a role and every transformer with its windings in the wrong order:
    /// it concerned an element.
    defect_used: Vec<bool>,
    role_used: Vec<bool>,
    order_used: Vec<bool>,
    /// The ids of the units whose `unit-never-in-service` is on an element.
    never_used: Vec<String>,
    /// One mark for every diagnostic of the configurations
    /// (`Generated.diagnostics`): an element holds it.
    generated_used: Vec<bool>,
    no_grid_used: bool,
    enabled_elements: usize,
    all_elements: usize,
}

/// The facts of every protective element of a project, with the
/// diagnostics raised (architecture 3 to 7, 8.5, 8.7, 16.3 and 16.4).
///
/// `generated` is the list of operating configurations of the same project
/// (`configurations::generate`). The function reads nothing else, keeps
/// nothing and returns the same value for the same input.
pub(crate) fn element_facts(project: &Project, generated: &Generated) -> Located {
    let net = Net::new(project);
    let equipment = equipment::survey(&net);
    let leads = location::neutral_leads(&net, &equipment);
    let mut study = Study {
        defect_used: vec![false; net.defects.len()],
        role_used: vec![false; equipment.role_missing.len()],
        order_used: vec![false; equipment.winding_order.len()],
        never_used: Vec::new(),
        generated_used: vec![false; generated.diagnostics.len()],
        no_grid_used: false,
        enabled_elements: 0,
        all_elements: 0,
        net,
        tables: Tables::new(),
        equipment,
        leads,
        generated,
    };
    let mut elements = Vec::new();
    for (position, node) in project.nodes.iter().enumerate() {
        let (kind, relay, list) = match &node.component {
            Component::Relay(relay) => (DeviceKind::Relay, Some(relay), relay.elements.as_slice()),
            Component::Breaker(breaker) => match &breaker.trip_unit {
                Some(trip_unit) => (DeviceKind::TripUnit, None, trip_unit.elements.as_slice()),
                None => continue,
            },
            _ => continue,
        };
        let device = Device {
            position,
            node,
            kind,
            relay,
        };
        for element in list {
            study.all_elements += 1;
            elements.push(if element.enabled {
                study.enabled_elements += 1;
                element_of(&mut study, &device, element)
            } else {
                listed(&device, element)
            });
        }
    }
    Located {
        elements,
        diagnostics: study_diagnostics(&study),
    }
}

/// The entry of an element with nothing derived: a disabled element is
/// listed only (architecture 17.1).
fn listed(device: &Device, element: &ProtectionElement) -> ElementFacts {
    ElementFacts {
        device_id: device.node.id.clone(),
        device_name: device.node.name.clone(),
        device_kind: device.kind,
        element_id: element.id.clone(),
        element_label: element.label.clone(),
        enabled: element.enabled,
        function: function_code(element),
        derivation: None,
        derived_application: None,
        application: None,
        units_behind: Vec::new(),
        units_in_effect: Vec::new(),
        relevant_units: Vec::new(),
        calculation_units: Vec::new(),
        calculation_gsus: Vec::new(),
        uats: Vec::new(),
        reactive_devices: Vec::new(),
        configurations: Vec::new(),
        above_bound: false,
        not_supported: Vec::new(),
        missing: Vec::new(),
        diagnostics: Vec::new(),
        determined: Determined::default(),
        options: Vec::new(),
        option_missing: Vec::new(),
        option_diagnostics: Vec::new(),
        generation: None,
        uat_uses: Vec::new(),
        inputs: Vec::new(),
        settings: Vec::new(),
        compared: Vec::new(),
        compared_missing: Vec::new(),
        setting_diagnostics: Vec::new(),
        ratio_mismatch: false,
        no_export_when_reversed: false,
    }
}

/// The facts of one enabled element: sections 5, 6, 7, 16.3 and 16.4 in
/// that order, then the options with their limits (sections 8 and 9), then
/// the diagnostics of the project that concern it (architecture 18,
/// scope).
fn element_of(study: &mut Study, device: &Device, element: &ProtectionElement) -> ElementFacts {
    let net = &study.net;
    let function = function_code(element);
    let found = location::locate(net, &study.leads, device, element);
    let decided = application::classify(net, &found, function, device, element);
    let read = determination::determine(
        net,
        device,
        element,
        function,
        decided.application,
        &found.units_behind,
        decided.shared_uat_feeder,
    );

    // The application and the units in effect (architecture 16.4).
    let in_effect = read.application.or(decided.application);
    let units: Vec<usize> = (read.units.clone()).unwrap_or_else(|| found.units_behind.clone());
    let none = |application: Option<Application>| {
        application.is_some_and(|application| determination::cell(application, function).is_empty())
    };
    let no_criterion = none(decided.application) || none(read.application);
    // Architecture 16.4, rule 8: the reason `parallel-paths` lifted by an
    // override that is not self-contained.
    let lifted_without_split = decided.parallel_paths
        && not_supported::lifts_parallel_paths(&read)
        && !read.self_contained;
    let class = if lifted_without_split {
        in_effect.map(application::class_of)
    } else {
        decided.class
    };
    let location_node = if lifted_without_split {
        found.t_nodes.first().copied()
    } else {
        found.location
    };

    // The relevant units (architecture 7, items 7 and 17).
    let calculation = voltage::calculation_zone(net, &found);
    let calculated = in_effect.is_some_and(|application| {
        (determination::cell(application, function).iter())
            .any(|option| determination::is_calculated(option))
    }) || (read.option.as_deref()).is_some_and(determination::is_calculated);
    let per_configuration = in_effect.is_some_and(|application| application != Application::Uat);
    let mut relevant = units.clone();
    if calculated {
        relevant.extend(&calculation.units);
    }
    relevant.sort_unstable();
    relevant.dedup();
    let operated = operating::operating(
        net,
        study.generated,
        device,
        element,
        &units,
        &relevant,
        per_configuration,
    );
    if !per_configuration || units.is_empty() {
        relevant.clear();
    }

    // The options with their limits (sections 8 and 9). The reasons the
    // diagram alone shows come first: an option of an arrangement that is
    // not supported is not calculated (architecture 10.1).
    let mut reasons =
        not_supported::reasons(net, &study.equipment, &found, &decided, &read, no_criterion);
    let simulation_location = if lifted_without_split {
        None
    } else {
        voltage::simulation_location(net, &found, class)
    };
    let limits = options::limits(
        &options::Ask {
            net,
            tables: &study.tables,
            device,
            element,
            function,
            found: &found,
            class,
            application: in_effect,
            read: &read,
            units: &units,
            calculation: &calculation,
            operated: &operated,
            generated: study.generated,
            location_node,
            lifted_without_split,
            simulation_location,
        },
        &mut reasons,
    );

    // The diagnostics, in the order raised.
    let mut diagnostics = found.diagnostics.clone();
    for (defect, used) in net.defects.iter().zip(study.defect_used.iter_mut()) {
        if defect_concerns(defect, device, &found) {
            diagnostics.push(defect.diagnostic.clone());
            *used = true;
        }
    }
    for unplaced in &study.equipment.not_connected {
        diagnostics.push(equipment::unit_not_connected(net, unplaced));
    }
    for (transformer, used) in (study.equipment.role_missing.iter()).zip(&mut study.role_used) {
        if role_concerns(net, &found, *transformer) {
            diagnostics.push(equipment::role_missing(net, *transformer));
            *used = true;
        }
    }
    for (transformer, used) in (study.equipment.winding_order.iter()).zip(&mut study.order_used) {
        if order_concerns(net, &found, &calculation, *transformer) {
            diagnostics.push(equipment::winding_order(net, *transformer));
            *used = true;
        }
    }
    for diagnostic in decided.diagnostics.iter().chain(&operated.diagnostics) {
        match diagnostic.code {
            DiagnosticCode::NoGridNode => study.no_grid_used = true,
            DiagnosticCode::UnitNeverInService => {
                let id = (diagnostic.at.as_ref()).and_then(|at| at.node_id.clone());
                study.never_used.extend(id);
            }
            _ => {}
        }
        diagnostics.push(diagnostic.clone());
    }
    // A diagnostic of the configurations that the element holds, among
    // those of its derivation or of its options, is not listed again for
    // the study (architecture 17.3, item 2).
    let of_the_configurations = study.generated.diagnostics.iter();
    for (diagnostic, used) in of_the_configurations.zip(&mut study.generated_used) {
        if operated.diagnostics.contains(diagnostic) || limits.diagnostics.contains(diagnostic) {
            *used = true;
        }
    }
    if !found.open_on_boundary.is_empty() {
        diagnostics.push(open_device_bounds_element(net, device, element, &found));
    }
    diagnostics.extend(determination::statement_on_only_path(
        net,
        device,
        element,
        found.split,
        &found.units_behind,
    ));
    diagnostics.extend(read.diagnostics.iter().cloned());
    by_severity(&mut diagnostics);

    let mut missing = found.missing.clone();
    missing.extend(read.missing.iter().cloned());
    missing.extend(operated.missing.iter().cloned());

    let refs = |positions: &[usize]| -> Vec<NodeRef> {
        positions
            .iter()
            .map(|position| net.node_ref(*position))
            .collect()
    };
    let is_uat = class == Some(LocationClass::Uat);
    // Sections 10.2 and 11 to 14: the settings and their comparison with
    // the limit of every option.
    let counted_devices: &[usize] = if lifted_without_split {
        &[]
    } else {
        &found.reactive_devices
    };
    let compared = comparison::compare(&comparison::Ask {
        net,
        specs: &study.tables.specs,
        device,
        element,
        found: &found,
        units: &units,
        reactive_devices: counted_devices,
        limits: &limits,
    });
    let mut inputs = found.current_inputs.clone();
    inputs.extend(found.voltage_input.iter().cloned());
    ElementFacts {
        inputs,
        settings: compared.settings,
        compared: compared.options,
        compared_missing: compared.missing,
        setting_diagnostics: compared.diagnostics,
        ratio_mismatch: compared.ratio_mismatch,
        no_export_when_reversed: compared.no_export_when_reversed,
        derivation: Some(derivation(
            net,
            &found,
            &decided,
            class,
            location_node,
            simulation_location,
            &limits,
        )),
        derived_application: decided.application,
        application: in_effect,
        units_behind: refs(&found.units_behind),
        units_in_effect: refs(&units),
        relevant_units: refs(&relevant),
        calculation_units: refs(&calculation.units),
        calculation_gsus: refs(&calculation.gsus),
        uats: if is_uat {
            refs(&found.uats)
        } else {
            Vec::new()
        },
        reactive_devices: refs(&found.reactive_devices),
        configurations: operated.configurations,
        above_bound: operated.above_bound,
        not_supported: reasons,
        missing,
        diagnostics,
        determined: read,
        options: limits.options,
        option_missing: limits.missing,
        option_diagnostics: limits.diagnostics,
        generation: limits.generation,
        uat_uses: limits.uats,
        ..listed(device, element)
    }
}

/// The scope of an edge diagnostic (architecture 3.3 and 18, "by the place
/// of the input named in `at`"). A defect of the wiring concerns the
/// element when an end of the edge that exists is on the element's own
/// record. That is its relay; where the edge ends at an input of the
/// relay, only the elements that read that input; or a CT or VT wired to
/// an input the element reads. Every other edge could have joined
/// equipment behind any relay and concerns every enabled element.
fn defect_concerns(defect: &Defect, device: &Device, found: &Location) -> bool {
    if !defect.wiring {
        return true;
    }
    let at_device = defect.nodes.contains(&device.position)
        && match defect.input {
            Some((relay, input)) if relay == device.position => found.inputs_read.contains(&input),
            _ => true,
        };
    at_device
        || (defect.nodes.iter()).any(|node| found.cut.contains(node) || found.vts.contains(node))
}

/// The scope of `transformer-role-missing` (architecture 4.2): the element
/// has a node of its `T` connected to a terminal of the transformer on the
/// study network with the UATs joined.
fn role_concerns(net: &Net, found: &Location, transformer: usize) -> bool {
    let connected = net.reach(
        &found.t_nodes,
        &Walk {
            uats_joined: true,
            ..Walk::default()
        },
    );
    net.branch_of(transformer).is_some_and(|branch| {
        (branch.ends.iter()).any(|end| connected.get(*end).copied().unwrap_or(false))
    })
}

/// The scope of `transformer-winding-order` (architecture 4.2, the three
/// cases).
fn order_concerns(
    net: &Net,
    found: &Location,
    calculation: &CalculationZone,
    transformer: usize,
) -> bool {
    let Some(branch) = net.branch_of(transformer) else {
        return false;
    };
    // A terminal in *behind* or in a node of `T`.
    if (branch.ends.iter()).any(|end| found.is_behind(*end) || found.t_nodes.contains(end)) {
        return true;
    }
    // On the path to the grid, or among the transformers of the voltage
    // calculation.
    let on_path = found
        .path
        .iter()
        .any(|(step, _, _)| net.branches.get(*step).map(|branch| branch.node) == Some(transformer));
    if on_path || calculation.gsus.contains(&transformer) {
        return true;
    }
    // A transformer of role `uat` at an element of rows 1 and 2.
    let uat = branch.kind
        == BranchKind::Transformer {
            role: Some(TransformerRole::Uat),
        };
    if uat && found.split == Some(SplitOutcome::NeitherSideReachesGrid) {
        let part = net.reach(
            &found.t_nodes,
            &Walk {
                removed: &found.cut,
                ..Walk::default()
            },
        );
        return (branch.ends.iter()).any(|end| part.get(*end).copied().unwrap_or(false));
    }
    false
}

/// `open-device-bounds-element` (architecture 5.4, item 3).
fn open_device_bounds_element(
    net: &Net,
    device: &Device,
    element: &ProtectionElement,
    found: &Location,
) -> Diagnostic {
    Diagnostic {
        severity: Severity::Warning,
        code: DiagnosticCode::OpenDeviceBoundsElement,
        message: format!(
            "Element {}: drawn open on the boundary of the part behind it: {}. The state with such a device closed is not evaluated.",
            name_or_id(&element.label, &element.id),
            net.labels(&found.open_on_boundary)
        ),
        at: Some(location::element_ref(device, element, "")),
        related: (found.open_on_boundary.iter())
            .map(|breaker| net.input_ref(*breaker))
            .collect(),
    }
}

/// `Derivation` of an element (architecture 5.3, 5.4, item 7, and 17.1).
/// The nominal voltage, the voltages and ratios of the transformers of the
/// ratio chain and the impedance of the GSU are those the options of the
/// element read (section 8); what no option read stays empty.
fn derivation(
    net: &Net,
    found: &Location,
    decided: &Classified,
    class: Option<LocationClass>,
    location_node: Option<usize>,
    simulation_location: Option<crate::model::SimulationLocation>,
    limits: &ElementLimits,
) -> Derivation {
    let ids = |positions: &[usize]| -> Vec<String> {
        positions.iter().map(|position| net.id(*position)).collect()
    };
    // The diagram nodes with a terminal in *behind*, and the units of the
    // neutral-side CTs of the cut.
    let mut behind: Vec<usize> = (net.all_terminals())
        .filter(|(_, _, node)| found.is_behind(*node))
        .map(|(position, _, _)| position)
        .chain(found.neutral_units.iter().copied())
        .collect();
    behind.sort_unstable();
    behind.dedup();
    let mut at_location: Vec<usize> = location_node.map_or_else(Vec::new, |node| {
        (net.terminals_in(node).iter())
            .map(|(position, _)| *position)
            .collect()
    });
    at_location.dedup();

    // The path to the grid: the components whose branches are passed, then
    // the grid symbol reached.
    let mut path: Vec<NodeRef> = Vec::new();
    let mut transformers: Vec<TransformerOnPath> = Vec::new();
    let mut end = found.location;
    for (step, from, to) in &found.path {
        let Some(branch) = net.branches.get(*step) else {
            continue;
        };
        path.push(net.node_ref(branch.node));
        end = Some(*to);
        if let BranchKind::Transformer { role } = branch.kind {
            let port_at = |node: usize| {
                (net.node(branch.node))
                    .map_or(&[][..], |component| {
                        equipment::winding_ports(&component.component)
                    })
                    .iter()
                    .find(|port| net.node_at(branch.node, **port) == Some(node))
                    .map_or_else(String::new, |port| port.name().to_string())
            };
            let reference = net.node_ref(branch.node);
            // The transformer in the ratio chain of the element, with its
            // ratio in service where that could be formed (8.2, 8.3).
            let in_chain = (limits.chain.as_ref()).and_then(|chain| {
                (chain.steps.iter()).find(|step| step.transformer == branch.node)
            });
            let ratio = in_chain.and_then(|step| step.ratio.as_ref().ok());
            let is_gsu = (limits.chain.as_ref())
                .and_then(|chain| chain.steps.last())
                .is_some_and(|step| step.transformer == branch.node);
            transformers.push(TransformerOnPath {
                id: reference.id,
                name: reference.name,
                role,
                relay_side_port: port_at(*from),
                grid_side_port: port_at(*to),
                relay_side_kv: ratio.map(|ratio| quantity(ratio.relay_kv, Unit::Kv)),
                grid_side_kv: ratio.map(|ratio| quantity(ratio.grid_kv, Unit::Kv)),
                ratio: ratio.map(|ratio| quantity(ratio.value, Unit::Dimensionless)),
                tap_basis: ratio.map_or_else(String::new, |ratio| ratio.basis.clone()),
                in_ratio_chain: in_chain.is_some(),
                impedance: match (in_chain, &limits.impedance) {
                    (Some(step), Some(impedance)) if is_gsu => {
                        voltage::impedance_on_path(impedance, step.relay_port, step.grid_port)
                    }
                    _ => None,
                },
            });
        }
    }
    if !found.path.is_empty() || found.location.is_some_and(|node| net.holds_grid(node)) {
        let grid = end.and_then(|node| {
            (net.terminals_in(node).into_iter()).find(|(position, _)| {
                matches!(
                    net.node(*position).map(|node| &node.component),
                    Some(Component::Grid(_))
                )
            })
        });
        path.extend(grid.map(|(position, _)| net.node_ref(position)));
    }

    Derivation {
        current_inputs: found.current_inputs.clone(),
        voltage_input: found.voltage_input.clone(),
        cut_device_ids: ids(&found.cut),
        split: found.split,
        behind_node_ids: ids(&behind),
        grid_node_ids: ids(&found.grids),
        relay_location_node_ids: ids(&at_location),
        location_class: class,
        generation_type: decided.generation_type,
        zone_unit_ids: ids(&found.zone_units),
        application_rule: decided.rule,
        simulation_location,
        nominal_kv: (limits.nominal.as_ref()).map(|nominal| quantity(nominal.kv, Unit::Kv)),
        nominal_source: (limits.nominal.as_ref()).map(|nominal| net.node_ref(nominal.at)),
        path_to_grid: path,
        transformers,
        description: description(net, found, decided),
    }
}

/// The derivation as one paragraph, from the facts alone.
fn description(net: &Net, found: &Location, decided: &Classified) -> String {
    let mut sentences: Vec<String> = Vec::new();
    if found.cut.is_empty() {
        sentences
            .push("No current transformer of the element is found, so no cut is made.".to_string());
    } else if !found.cut_made {
        sentences.push(format!(
            "The cut at {} is not made: the current inputs of the element are not in order.",
            net.labels(&found.cut)
        ));
    } else {
        sentences.push(format!("The cut is made at {}.", net.labels(&found.cut)));
    }
    match found.split {
        Some(SplitOutcome::Split) => sentences.push(
            "One side of the cut reaches a grid symbol and the other does not.".to_string(),
        ),
        Some(SplitOutcome::BothSidesReachGrid) => sentences.push(if found.evaluated_without_split {
            "Both sides of the cut reach a grid symbol: the element is on one of several export paths and is evaluated for all the generation connected to it.".to_string()
        } else {
            "Both sides of the cut reach a grid symbol.".to_string()
        }),
        Some(SplitOutcome::NeitherSideReachesGrid) => {
            sentences.push("Neither side of the cut reaches a grid symbol.".to_string());
        }
        None => {}
    }
    if found.has_behind {
        sentences.push(if found.units_behind.is_empty() {
            "No generating unit is behind the element.".to_string()
        } else {
            format!(
                "Generating units behind the element: {}.",
                net.labels(&found.units_behind)
            )
        });
    }
    if let Some(rule) = decided.rule {
        sentences.push(format!(
            "Row {rule} of the table of applications decides (design rules, section 6)."
        ));
    }
    sentences.join(" ")
}

/// The diagnostics that concern no element, listed once for the study
/// (architecture 18): the defects of the drawing, the transformers without
/// a role or with their windings in the wrong order that no element is
/// connected to, the roles that contradict their position, and what the
/// operating configurations raise for the project.
fn study_diagnostics(study: &Study) -> Vec<Diagnostic> {
    let net = &study.net;
    let mut diagnostics: Vec<Diagnostic> = Vec::new();
    for (defect, used) in net.defects.iter().zip(&study.defect_used) {
        if !used {
            diagnostics.push(defect.diagnostic.clone());
        }
    }
    if study.enabled_elements == 0 {
        for unplaced in &study.equipment.not_connected {
            diagnostics.push(equipment::unit_not_connected(net, unplaced));
        }
    }
    if study.all_elements > 0 && !net.has_grid() && !study.no_grid_used {
        diagnostics.push(Diagnostic {
            severity: Severity::Error,
            code: DiagnosticCode::NoGridNode,
            message: application::NO_GRID_NODE.to_string(),
            at: Some(InputRef {
                target: RefTarget::Project,
                path: "nodes".to_string(),
                ..InputRef::default()
            }),
            related: Vec::new(),
        });
    }
    for (transformer, used) in (study.equipment.role_missing.iter()).zip(&study.role_used) {
        if !used {
            diagnostics.push(equipment::role_missing(net, *transformer));
        }
    }
    for (transformer, used) in (study.equipment.winding_order.iter()).zip(&study.order_used) {
        if !used {
            diagnostics.push(equipment::winding_order(net, *transformer));
        }
    }
    diagnostics.extend(study.equipment.role_suspect.iter().cloned());
    for (diagnostic, used) in (study.generated.diagnostics.iter()).zip(&study.generated_used) {
        if !used {
            diagnostics.push(diagnostic.clone());
        }
    }
    for unit in study.generated.never_in_service() {
        if !study.never_used.contains(&unit.id) {
            diagnostics.push(unit_never_in_service(unit));
        }
    }
    by_severity(&mut diagnostics);
    diagnostics
}
