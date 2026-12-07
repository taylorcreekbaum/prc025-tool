//! Evaluation results.
//!
//! An [`Evaluation`] contains everything the user interface and the report
//! need: neither recalculates, reformats or re-rounds anything.
//!
//! Conventions
//! - Every number that is shown to a person is a [`Quantity`]: the raw
//!   value, its unit and the text to print. Pass and fail are always decided
//!   on raw values. The only bare numbers are whole numbers (counts,
//!   ranks, iteration counts), the raw values behind `CalcStep.result`, and
//!   plot coordinates (architecture 17.4).
//! - Every reference to an input is an [`InputRef`] (architecture 19).
//! - Codes are closed sets: [`StatusCode`], [`DiagnosticCode`] and
//!   [`BeyondTable1Code`] are enums whose JSON form is the stable
//!   kebab-case text listed in `docs/architecture.md` and in `catalog()`,
//!   so that a consumer can check every code it handles against the
//!   exported type. Assumption ids are kebab-case strings (the register is
//!   data, owner decision D8).
//! - Lists have a defined order: elements in diagram order (nodes in file
//!   order, then elements in entry order), options in Table 1 order,
//!   configurations as defined in architecture 7, diagnostics by severity
//!   (error, warning, info) and then in the order raised.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::catalog::{Assumption, BeyondTable1Code, DiagnosticCode, StatusCode};
use crate::model::{
    AppliedOn, Direction, ExclusionId, ProjectInfo, ReactiveKind, RestraintEvaluation, SchemeRole,
    SimulationLocation, StudySettings, TransformerRole,
};

// ---------------------------------------------------------------------------
// Evaluation
// ---------------------------------------------------------------------------

/// Result of evaluating a project. Also the evidence snapshot for Measure
/// M1: it echoes the identification data and study settings it was
/// calculated from and carries a fingerprint of the inputs.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Evaluation {
    pub engine_version: String,
    /// Standard evaluated against, e.g. `PRC-025-2`.
    pub standard: String,
    /// Schema version of the project that was evaluated.
    pub schema_version: u32,
    /// SHA-256 (hexadecimal) of the study data of the project, layout
    /// excluded; equal to `study_fingerprint(project)`. The report refuses a
    /// project whose fingerprint differs.
    pub input_fingerprint: String,
    /// Identification and sign-off data as evaluated.
    pub project_info: ProjectInfo,
    /// Study settings as evaluated.
    pub study: StudySettings,
    /// Operating configurations of the project as understood by the engine.
    pub configurations: ConfigurationBasis,
    pub summary: Summary,
    /// One entry per relay and per trip unit, in diagram order.
    pub devices: Vec<DeviceResult>,
    /// One entry per protective element, enabled or not, in diagram order.
    pub elements: Vec<ElementResult>,
    /// One entry per node that has a diagnostic, a missing input or a
    /// status, in diagram order.
    pub nodes: Vec<NodeResult>,
    /// Register entries applied anywhere in this evaluation, in register
    /// order (owner decision D8).
    pub assumptions: Vec<Assumption>,
    /// Diagnostics that do not belong to one element. Element diagnostics
    /// are in [`ElementResult::diagnostics`]; no diagnostic is listed twice.
    pub diagnostics: Vec<Diagnostic>,
}

/// How operating configurations were obtained (owner decision D2).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct ConfigurationBasis {
    /// True when the project lists no configuration and every combination
    /// of generating units was assumed possible.
    pub enumerated: bool,
    /// The bound of the enumeration (`MAX_ENUMERATED_UNITS`), counted on
    /// the relevant units of each element. An element above it has
    /// `OptionResult::all_units_only` or missing inputs on its options
    /// (architecture 7, item 6).
    pub max_enumerated_units: u32,
    /// The configurations entered in the project, with their units resolved.
    pub entered: Vec<ConfigurationSummary>,
}

/// An operating configuration as evaluated.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct ConfigurationSummary {
    /// Id of the entered configuration, or `auto:` followed by the node ids
    /// of the in-service units joined by `+` for an enumerated one.
    pub id: String,
    pub name: String,
    pub basis: String,
    /// Generating units in service.
    pub in_service: Vec<NodeRef>,
}

/// Counts of enabled elements by status.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct Summary {
    /// Enabled elements.
    pub total: u32,
    pub compliant: u32,
    pub non_compliant: u32,
    pub incomplete: u32,
    pub excluded: u32,
    pub not_applicable: u32,
    pub review_required: u32,
    /// Elements for which the tool calculated nothing and an effective
    /// acceptance records the entity's own evaluation (status
    /// `entityEvaluated`). Not part of `compliant`.
    pub entity_evaluated: u32,
    /// Elements that are not enabled (not part of `total`).
    pub disabled: u32,
    /// Enabled elements with at least one beyond-Table-1 reason.
    pub beyond_table1: u32,
    /// Of those, elements with an effective acceptance whose status follows
    /// a calculation of the tool. Elements counted in `entity_evaluated`
    /// are not counted here.
    pub accepted: u32,
    /// Of `not_applicable`, the elements that are outside the standard by a
    /// statement of the entity that the tool cannot verify (status codes
    /// `not-load-responsive`, `transmission-line-prc-023`,
    /// `does-not-trip-generator`, `comm-supervisor-no-trip-on-loss`).
    pub not_applicable_claimed: u32,
}

/// Status of an element (exact conditions: architecture 16).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum Status {
    /// The setting meets the governing Table 1 option.
    Compliant,
    /// The setting does not meet the elected option or, with none elected,
    /// any option that could be calculated.
    NonCompliant,
    /// Inputs or connections are missing or invalid: no verdict.
    Incomplete,
    /// An Attachment 1 exclusion applies.
    Excluded,
    /// The element is outside the standard; `status_code` says why.
    NotApplicable,
    /// A result exists but cannot be declared by the tool alone: Table 1
    /// does not directly address the case and no acceptance is recorded, or
    /// an unverified ratio mismatch changes the verdict.
    ReviewRequired,
    /// Table 1 gives no criterion for the element, the tool calculated
    /// nothing, and an effective acceptance records the entity's own
    /// evaluation (architecture 16.3). It is not a statement of compliance
    /// by the tool and is never counted as `Compliant`.
    EntityEvaluated,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum Severity {
    /// A defect of the model that prevents a verdict for what it concerns.
    Error,
    /// The verdict stands but something needs attention.
    Warning,
    /// A statement of how the engine read the model.
    Info,
}

// ---------------------------------------------------------------------------
// References, quantities, diagnostics
// ---------------------------------------------------------------------------

/// Address of an input (grammar: architecture 19).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct InputRef {
    pub target: RefTarget,
    /// Node the input belongs to (`node` and `element` targets).
    pub node_id: Option<String>,
    /// Element the input belongs to (`element` target).
    pub element_id: Option<String>,
    /// Edge (`edge` target).
    pub edge_id: Option<String>,
    /// Field path relative to the target object; empty for the object as a
    /// whole.
    pub path: String,
}

/// The object a field path is relative to.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum RefTarget {
    /// The `Project` object.
    #[default]
    Project,
    /// The `Node` object with id `node_id`.
    Node,
    /// The `ProtectionElement` object with id `element_id`.
    Element,
    /// The `Edge` object with id `edge_id`.
    Edge,
}

/// Id and name of a node.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct NodeRef {
    pub id: String,
    pub name: String,
}

/// A value with its unit and the text to print for it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Quantity {
    /// Full-precision value in `unit`.
    pub value: f64,
    pub unit: Unit,
    /// Value and unit formatted by the engine (architecture 17.4), e.g.
    /// `6.987 ohm sec`. The user interface and the report print this text
    /// and never format `value` themselves.
    pub text: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum Unit {
    /// Primary line-to-line kV.
    Kv,
    /// Relay volts, line-to-line.
    VSecondaryLineToLine,
    /// Relay volts, line-to-neutral.
    VSecondaryLineToNeutral,
    /// Primary amperes.
    APrimary,
    /// Relay amperes.
    ASecondary,
    /// Primary ohms.
    OhmPrimary,
    /// Relay ohms.
    OhmSecondary,
    Mva,
    Mw,
    Mvar,
    PerUnit,
    Percent,
    Degree,
    Second,
    /// A ratio or multiple without unit.
    Dimensionless,
}

/// A message about the model or the evaluation (table of codes:
/// architecture 18).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Diagnostic {
    pub severity: Severity,
    /// Code of the table of architecture 18.
    pub code: DiagnosticCode,
    pub message: String,
    /// What the diagnostic is about. `None` for the project as a whole.
    pub at: Option<InputRef>,
    /// Other inputs involved (for example the second CT of a mismatch).
    pub related: Vec<InputRef>,
}

/// An input that is needed and not entered, or a connection or component
/// that is needed and not drawn. Missing inputs are not repeated as
/// diagnostics.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct MissingInput {
    pub at: InputRef,
    pub kind: MissingKind,
    /// Kind `connection` at a node, for a power connection that is not
    /// drawn: the port of the node (architecture 3.1) that needs it. `None`
    /// for every other missing input; the missing wiring of a relay input
    /// is addressed by `at` (`inputs[id]`).
    pub port: Option<String>,
    /// What is expected there, e.g. `kV, line-to-line` or
    /// `a CT wired to this input`. Text for a person: a consumer prints it
    /// and never parses it; everything it needs to act on is in `at`,
    /// `kind` and `port`.
    pub expects: String,
    /// Name of the node the input belongs to, for messages.
    pub node_name: String,
    pub description: String,
    /// Ids of the options that need the input. Empty when the element as a
    /// whole needs it.
    pub needed_by: Vec<String>,
    /// True when the element has no verdict without it; false when only
    /// additional options stay unavailable.
    pub required: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum MissingKind {
    /// A value is not entered.
    Value,
    /// A choice with no default is not made.
    Choice,
    /// A connection is not drawn.
    Connection,
    /// A component is not on the diagram.
    Component,
}

// ---------------------------------------------------------------------------
// Roll-ups
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum DeviceKind {
    Relay,
    TripUnit,
}

/// Roll-up for one relay or trip unit, with its Measure M1 identification.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DeviceResult {
    /// Node id of the relay, or of the breaker that carries the trip unit.
    pub device_id: String,
    pub device_name: String,
    pub kind: DeviceKind,
    pub manufacturer: String,
    pub model: String,
    pub responsible_entity: String,
    pub settings_reference: String,
    pub settings_file: String,
    pub settings_revision: String,
    pub settings_date: String,
    /// Worst status of the enabled elements, in the order of architecture
    /// 16.1, note 4. `None` when the device has no enabled element.
    pub status: Option<Status>,
    /// Ids of all elements of the device, enabled or not, in entry order.
    pub element_ids: Vec<String>,
    /// Inputs of the device with what is wired to each.
    pub inputs: Vec<InputUse>,
    /// All time-current characteristics of the device on one plot.
    pub tcc_plot: Option<TccPlot>,
}

/// A relay input (or a trip unit's sensor) and what feeds it.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct InputUse {
    /// `RelayInput.id`; empty for a trip unit.
    pub input_id: String,
    pub input_label: String,
    /// CTs or VTs wired to the input (for a trip unit, the breaker).
    pub sources: Vec<NodeRef>,
    /// Installed ratio as text, e.g. `25000:5 wye` (summed CTs: the common
    /// ratio).
    pub installed_ratio: String,
    /// Programmed ratio as text.
    pub programmed_ratio: String,
    /// True when installed and programmed ratio differ.
    pub mismatch: bool,
    /// True when the installed ratio has no verified basis.
    pub installed_unverified: bool,
    /// Current inputs in the derivation of an element: the ratio that
    /// converts the relay current of the element to primary amperes when
    /// the whole current flows through the CTs of this input,
    /// `CTR_i x CTR_p,ref / CTR_p` (architecture 11.4). Equal to the
    /// installed ratio for an element with one input. `None` when a ratio
    /// is missing, for voltage inputs and in `DeviceResult.inputs`.
    /// Dimensionless.
    pub effective_ratio: Option<Quantity>,
    /// True for the reference input of the element: the first current input
    /// it names, whose programmed ratio is the base of its settings.
    pub reference: bool,
    /// True for the input whose effective ratio is used for
    /// `actualPrimary`: the lowest of the element's inputs, the first one
    /// among equals.
    pub governs: bool,
}

/// Roll-up for one node of the diagram.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct NodeResult {
    pub node_id: String,
    /// Worst severity of the diagnostics located on the node (`at.nodeId`),
    /// project-level and element-level together.
    pub worst_severity: Option<Severity>,
    pub errors: u32,
    pub warnings: u32,
    pub infos: u32,
    /// Missing inputs on this node that keep an element without a verdict.
    pub missing_required: u32,
    /// Missing inputs on this node that only keep further options
    /// unavailable.
    pub missing_optional: u32,
    /// For a relay or a breaker with a trip unit: the device status.
    pub status: Option<Status>,
}

// ---------------------------------------------------------------------------
// Element result
// ---------------------------------------------------------------------------

/// Element type as reported.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum FunctionCode {
    /// 21
    Distance,
    /// 50
    Instantaneous,
    /// 51
    TimeOvercurrent,
    /// 67 (instantaneous)
    DirectionalInstantaneous,
    /// 67 (time)
    DirectionalTimeOvercurrent,
    /// 51V-R
    VoltageRestrained,
    /// 51V-C
    VoltageControlled,
    /// Trip unit long-time (L)
    TripUnitLongTime,
    /// Trip unit short-time (S)
    TripUnitShortTime,
    /// Trip unit instantaneous (I)
    TripUnitInstantaneous,
}

/// Table 1 application of an element.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum Application {
    /// Synchronous generating unit (Options 1 to 3).
    SyncGenerator,
    /// Asynchronous generating unit or aggregation Element (Options 4 to 6).
    AsyncGenerator,
    /// Generator side of the GSU, synchronous (Options 7 to 9).
    GsuSync,
    /// Generator side of the GSU, asynchronous only (Options 10 to 12).
    GsuAsync,
    /// Generator side of the GSU, both types (hybrid rule).
    GsuHybrid,
    /// Unit auxiliary transformer (Option 13).
    Uat,
    /// High side of the GSU or remote end of the line, synchronous
    /// (Options 14 to 16).
    InterconnectionSync,
    /// The same, asynchronous only (Options 17 to 19).
    InterconnectionAsync,
    /// The same, both types (hybrid rule).
    InterconnectionHybrid,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum ApplicationSource {
    /// Derived from the relay location on the diagram.
    Derived,
    /// `ProtectionElement.applied_on` overrides the derived application.
    UserOverride,
}

/// Why an option governs (owner decision D1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum GoverningBasis {
    /// The entity elected the option (`option_override`).
    Elected,
    /// No option elected: the passing option with the largest margin.
    LargestMargin,
    /// No option elected and none passes: the option with the smallest
    /// shortfall.
    SmallestShortfall,
}

/// Result for one protective element.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ElementResult {
    pub device_id: String,
    pub device_name: String,
    pub device_kind: DeviceKind,
    pub element_id: String,
    pub element_label: String,
    /// False: listed only; `status` is `NotApplicable` with code
    /// `element-disabled` and nothing else is filled in.
    pub enabled: bool,
    pub function: FunctionCode,
    /// Display form of `function`, e.g. `21`, `51V-R`, `67 (time)`.
    pub function_text: String,
    pub direction: Direction,
    pub scheme: SchemeRole,
    pub trips_generator: bool,
    pub setting_group: String,

    pub status: Status,
    /// Code of the condition that decided the status (architecture 16.2).
    pub status_code: StatusCode,
    /// The same as a sentence.
    pub status_reason: String,
    /// When `status` is `ReviewRequired`: the status the calculation alone
    /// gives (`Compliant` or `NonCompliant`), so that the indicative result
    /// stays visible. `None` otherwise or when nothing was calculated.
    pub calculated_status: Option<Status>,

    /// How the engine located the element. `None` only for a disabled
    /// element.
    pub derivation: Option<Derivation>,
    pub application: Option<Application>,
    pub application_source: ApplicationSource,
    /// Sentence that explains the application.
    pub application_basis: String,
    /// Generation behind the element, all units in service.
    pub generation: Option<GenerationBehind>,
    /// Class `uat` only: the unit auxiliary transformers of the element
    /// with the rating, the measurement and the associated units used by
    /// Options 13a and 13b. Empty for every other class.
    pub uats: Vec<UatUse>,
    /// Operating configurations evaluated for this element.
    pub configurations: Vec<ConfigurationSummary>,
    /// Every input value used, with its provenance.
    pub inputs: Vec<InputValue>,
    /// Every setting of the element converted to relay and primary
    /// quantities.
    pub settings: Vec<SettingInterpretation>,
    /// All options of the application, calculable or not, in Table 1 order.
    pub options: Vec<OptionResult>,
    /// Option that decides the verdict.
    pub governing_option: Option<String>,
    pub governing_basis: Option<GoverningBasis>,
    /// Ids of every available option the setting meets.
    pub options_met: Vec<String>,
    /// `option_override` as entered, when valid.
    pub elected_option: Option<String>,
    /// The verdict under every combination of the programmed and the
    /// installed value of each ratio that is mismatched and not verified
    /// (architecture 11.3, item 4). Empty when the element has no such
    /// ratio. The first entry takes every installed ratio as drawn and is
    /// the source of every other number of this result.
    pub ratio_alternatives: Vec<RatioAlternative>,

    /// Reasons why Table 1 does not directly address this element. Empty
    /// when it does (owner decision D6).
    pub beyond_table1: Vec<BeyondTable1Reason>,
    /// The acceptance recorded on the element and whether it takes effect.
    pub acceptance: Option<AcceptanceResult>,
    pub exclusion: Option<ExclusionResult>,
    /// Ids of the assumptions applied to this element (owner decision D8).
    pub assumptions: Vec<String>,
    /// Missing inputs of the element and of its options, without
    /// duplicates.
    pub missing: Vec<MissingInput>,
    pub rx_plot: Option<RxPlot>,
    pub tcc_plot: Option<TccPlot>,
    pub diagnostics: Vec<Diagnostic>,
}

/// The verdict of an element under one combination of ratios (architecture
/// 11.3, item 4).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct RatioAlternative {
    /// Ids of the relay inputs whose programmed ratio is taken to be the
    /// installed one in this combination, in the order of the element's
    /// current inputs, then its voltage input. Empty: every installed ratio
    /// is as drawn.
    pub programmed_taken_for: Vec<String>,
    /// `Compliant` or `NonCompliant`: the verdict of architecture 10.3 with
    /// these ratios.
    pub status: Status,
    /// Governing option of that verdict and its margin.
    pub governing_option: Option<String>,
    pub margin_percent: Option<Quantity>,
}

/// Outcome of removing the relay's current transformers from the network.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum SplitOutcome {
    /// One side reaches a grid, the other does not.
    Split,
    /// Both sides reach a grid (parallel paths, several lines).
    BothSidesReachGrid,
    /// Neither side reaches a grid.
    NeitherSideReachesGrid,
}

/// Class of the relay location (architecture 5).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum LocationClass {
    /// High-voltage terminals of a unit auxiliary transformer.
    Uat,
    /// Low-voltage side of a unit auxiliary transformer.
    UatLowSide,
    /// Between the generating units and the high-voltage terminals of the
    /// GSU.
    GeneratorSide,
    /// High side of the GSU, or an Element that connects the GSU to the
    /// Transmission system.
    Interconnection,
    /// On a line that is not used exclusively to export energy.
    TransmissionLine,
    /// No generating unit behind the relay.
    NoGeneration,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum GenerationType {
    Synchronous,
    Asynchronous,
    Hybrid,
}

/// How the engine located the element on the diagram: the cut, the two
/// sides, the path to the grid and the transformers on it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Derivation {
    /// Current inputs of the element in the order it names them, each with
    /// the CTs wired to it (trip unit: one entry, the breaker). Empty when
    /// no input could be resolved.
    pub current_inputs: Vec<InputUse>,
    /// Voltage input and the VTs wired to it.
    pub voltage_input: Option<InputUse>,
    /// Node ids of the devices removed to make the cut: every CT of every
    /// current input of the element, or the breaker of a trip unit.
    pub cut_device_ids: Vec<String>,
    /// Outcome of the cut on the network as drawn. The class `uat` and the
    /// class `uatLowSide` are decided on the network with every unit
    /// auxiliary transformer opened (architecture 5.5) and can go with
    /// `bothSidesReachGrid` here.
    pub split: Option<SplitOutcome>,
    /// Nodes on the side of the cut away from the grid. For the outcome
    /// `bothSidesReachGrid`: every node connected to the cut without
    /// passing a node that holds a grid symbol (architecture 5.3).
    pub behind_node_ids: Vec<String>,
    /// Grid symbols reached from the other side.
    pub grid_node_ids: Vec<String>,
    /// Diagram nodes that have a terminal in the relay location node
    /// (architecture 5.3), in file order.
    pub relay_location_node_ids: Vec<String>,
    pub location_class: Option<LocationClass>,
    pub generation_type: Option<GenerationType>,
    /// The walks of architecture 5.4, one per node of the cut: grid-ward
    /// walks first, each group in file order of the start node. Empty where
    /// the walks were not made.
    pub walks: Vec<WalkEnd>,
    /// Whether the element is "on the GSU" and "at a unit" (architecture
    /// 5.4), as the walks show. `None` where the walks were not made.
    pub on_gsu: Option<bool>,
    pub at_unit: Option<bool>,
    /// Applications the location admits before the relay type and
    /// `applied_on` decide (architecture 6): two entries for an element
    /// that is both on the GSU and at a unit, otherwise one.
    pub application_candidates: Vec<Application>,
    /// Application class before and after `applied_on` is considered.
    pub applied_on_derived: Option<AppliedOn>,
    pub applied_on_resolved: Option<AppliedOn>,
    /// `location` a simulation result must have to be used by this element
    /// (architecture 8.7). `None` where no simulation option exists.
    pub simulation_location: Option<SimulationLocation>,
    /// Equipment the relay is applied on: the first generating unit,
    /// transformer, line or bus reached from the cut along the unbranched
    /// series path.
    pub applied_on_element: Option<NodeRef>,
    /// Nominal voltage at the relay location, with the node it was read
    /// from.
    pub nominal_kv: Option<Quantity>,
    pub nominal_source: Option<NodeRef>,
    /// Nodes from the relay location to the grid along the path used, in
    /// order.
    pub path_to_grid: Vec<NodeRef>,
    /// Transformers on that path, from the relay toward the grid.
    pub transformers: Vec<TransformerOnPath>,
    /// The derivation as one paragraph.
    pub description: String,
}

/// Side of the cut on which a walk of architecture 5.4 starts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum WalkDirection {
    /// The walk starts at a grid-side node of the cut.
    GridWard,
    /// The walk starts at a unit-side node of the cut.
    UnitWard,
}

/// What ended a walk (architecture 5.4, table of the procedure).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum WalkEndKind {
    /// Rule 1: a node that holds a `bus` symbol.
    Bus,
    /// Rule 2: port `t` of one generating unit with nothing else on the
    /// node than VTs.
    Unit,
    /// Rule 3: a node that holds a `grid` symbol.
    Grid,
    /// Rules 2, 4 and 6: a node where the current divides.
    Tap,
    /// Rule 5: a node with no exit.
    DeadEnd,
    /// Rule 8: a terminal of a transformer.
    TransformerTerminal,
    /// Rule 9: a terminal of a line that is not a plant conductor.
    LineTerminal,
}

/// One walk of architecture 5.4 and where it ended. The walks are what
/// decides "on the GSU", "at a unit" and "on a line"; they are reported so
/// that no consumer repeats the topology rules.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct WalkEnd {
    pub direction: WalkDirection,
    /// Diagram nodes that have a terminal in the electrical node of the cut
    /// where the walk starts, in file order.
    pub start_node_ids: Vec<String>,
    pub end: WalkEndKind,
    /// The equipment at which the walk ended: the bus, the generating
    /// unit, the grid symbol, the transformer or the line. `None` for a tap
    /// or a dead end, which are described by `end_node_ids`.
    pub ended_at: Option<NodeRef>,
    /// Port of `ended_at` that the walk reached (`hv`, `lv`, `w1` to `w3`,
    /// `a`, `b`, `t`). `None` where the equipment has one terminal for the
    /// walk (bus, grid) and for a tap or a dead end.
    pub port: Option<String>,
    /// Diagram nodes that have a terminal in the electrical node where the
    /// walk ended, in file order.
    pub end_node_ids: Vec<String>,
    /// Breakers, CTs and plant conductors the walk passed through, in the
    /// order passed.
    pub passed: Vec<NodeRef>,
}

/// A transformer between the relay and the grid, as used.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct TransformerOnPath {
    pub id: String,
    pub name: String,
    pub role: Option<TransformerRole>,
    /// Port names of the windings on the relay side and on the grid side.
    pub relay_side_port: String,
    pub grid_side_port: String,
    /// Winding voltages used, taps applied, line-to-line kV.
    pub relay_side_kv: Option<Quantity>,
    pub grid_side_kv: Option<Quantity>,
    /// `relay_side_kv / grid_side_kv`, dimensionless.
    pub ratio: Option<Quantity>,
    /// How the tap position entered the ratio, e.g.
    /// `DETC on hv, in-service 346.5 kV` or `LTC on lv at 13.11 kV (lowest)`.
    pub tap_basis: String,
    /// True when the ratio is a factor of the ratio chain of this element.
    pub in_ratio_chain: bool,
    /// Complex impedance used by the "b" voltage calculation, when used.
    pub impedance: Option<ImpedanceUsed>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum ImpedanceSource {
    /// R % and X % entered.
    EnteredRAndX,
    /// Z % and X/R entered.
    EnteredZAndXOverR,
    /// Z % entered, typical X/R by size (user choice).
    TypicalXOverR,
    /// Z % entered, taken as pure reactance (user choice).
    PureReactance,
}

/// Complex impedance of a transformer or winding pair as used.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ImpedanceUsed {
    /// `hv-lv`, `w1-w2`, `w1-w3` or `w2-w3`.
    pub pair: String,
    pub base_mva: Quantity,
    /// Per unit on `base_mva`.
    pub r_pu: Quantity,
    pub x_pu: Quantity,
    /// Dimensionless.
    pub x_over_r: Option<Quantity>,
    pub source: ImpedanceSource,
    /// MVA used to read the typical X/R curve (base x cooling multiplier).
    pub lookup_mva: Option<Quantity>,
    /// True when `lookup_mva` is outside the 2.5 to 500 MVA range of the
    /// curve and the end value was held.
    pub out_of_range: bool,
    pub text: String,
}

/// A unit auxiliary transformer of an element of class `uat` and how it
/// entered Options 13a and 13b (architecture 9.4).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct UatUse {
    pub transformer: NodeRef,
    /// Role of the transformer. `uat` except on a feeder that also
    /// supplies other transformers (`uat-feeder-shared`): those are listed
    /// too, because their rating is part of the Option 13a limit.
    pub role: Option<TransformerRole>,
    /// Maximum nameplate rating used by Option 13a, MVA (winding `w1` of a
    /// three-winding transformer).
    pub max_mva: Option<Quantity>,
    /// Current at that rating and the rated high-voltage winding voltage,
    /// primary amperes at the relay location.
    pub rated_current: Option<Quantity>,
    /// `associatedUnits` of the transformer, as entered.
    pub associated_units: Vec<NodeRef>,
    /// Sum of the Real Power basis of the associated units, MW (`MW_b` of
    /// synchronous units, `MVA_b x ratedPf` of asynchronous resources).
    /// `None` while no unit is associated or a basis is missing.
    pub associated_mw: Option<Quantity>,
    /// `uatMeasurement.currentA` and `uatMeasurement.generatorMw`.
    pub measured_current: Option<Quantity>,
    pub measurement_mw: Option<Quantity>,
    pub measurement: MeasurementUse,
}

/// Whether the measurement of a unit auxiliary transformer can be used by
/// Option 13b.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum MeasurementUse {
    /// The transformer has no measurement.
    NotEntered,
    /// A value of the measurement, or the associated units, is missing:
    /// Option 13b is `MissingInputs`.
    Incomplete,
    /// `generatorMw` is at least the Real Power basis of the associated
    /// units: used.
    Usable,
    /// `generatorMw` is below that basis, or an associated id is not a
    /// generating unit: Option 13b is `InvalidInputs`
    /// (`measurement-not-usable`).
    NotUsable,
}

/// Generation behind the element with every unit in service.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct GenerationBehind {
    pub generation_type: GenerationType,
    pub synchronous: Vec<SyncUnitSummary>,
    pub asynchronous: Vec<AsyncUnitSummary>,
    pub reactive_devices: Vec<ReactiveSummary>,
    /// True when the reactive devices are part of the criterion.
    pub reactive_devices_included: bool,
    /// Sum of the Real Power bases of the synchronous units, MW.
    pub sync_mw: Option<Quantity>,
    /// Sum of nameplate MVA x rated power factor of the synchronous units.
    pub sync_nameplate_mw: Option<Quantity>,
    /// Sum of the MVA bases of the asynchronous resources.
    pub async_mva: Option<Quantity>,
    /// Sum of the rated Mvar of the reactive devices.
    pub reactive_device_mvar: Option<Quantity>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SyncUnitSummary {
    pub node_id: String,
    pub name: String,
    pub nameplate_mva: Option<Quantity>,
    /// Rated power factor, dimensionless.
    pub rated_pf: Option<Quantity>,
    pub rated_kv: Option<Quantity>,
    pub reported_mw: Option<Quantity>,
    pub elected_mw: Option<Quantity>,
    /// Real Power basis used: the elected value when entered, else the
    /// reported value.
    pub mw_basis: Option<Quantity>,
    /// `nameplate_mva * rated_pf`.
    pub nameplate_mw: Option<Quantity>,
    /// Unit or project capability reference, whichever applies.
    pub capability_reference: String,
    pub capability_date: String,
    /// True when a simulation result is entered for the unit.
    pub has_simulation: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct AsyncUnitSummary {
    pub node_id: String,
    pub name: String,
    pub unit_mva: Option<Quantity>,
    /// Number of units of the symbol; `None` while it is not entered
    /// (architecture 4.1). A whole number, printed as it is.
    pub unit_count: Option<u32>,
    /// Rated power factor, dimensionless.
    pub rated_pf: Option<Quantity>,
    pub rated_kv: Option<Quantity>,
    /// `unit_mva * unit_count`.
    pub nameplate_mva: Option<Quantity>,
    pub reported_mva: Option<Quantity>,
    /// MVA basis used: the larger of nameplate and reported.
    pub mva_basis: Option<Quantity>,
    pub capability_reference: String,
    pub capability_date: String,
    /// True when a capability curve with its reference is entered.
    pub has_capability_curve: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ReactiveSummary {
    pub node_id: String,
    pub name: String,
    pub kind: ReactiveKind,
    pub rated_mvar: Option<Quantity>,
}

/// An input value used by the evaluation of an element, for the report's
/// table of inputs.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct InputValue {
    /// What the value is, e.g. `GSU nameplate impedance`.
    pub name: String,
    /// Symbol used in the calculation steps, when it has one.
    pub symbol: String,
    pub value: Quantity,
    /// Where it was entered.
    pub at: Option<InputRef>,
    /// Name of the node it belongs to.
    pub source_name: String,
    /// Provenance entered with it (capability reference, ratio basis, tap
    /// evidence, simulation reference), or empty.
    pub reference: String,
}

/// Role of a setting in the evaluation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum SettingRole {
    /// Compared with a limit by at least one option.
    Tested,
    /// Shapes the characteristic that is tested (offset, angle, blinder).
    Supporting,
    /// Reported only.
    Informational,
}

/// One setting converted to relay terminals and to primary quantities
/// (architecture 11).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SettingInterpretation {
    /// Unique within the element, e.g. `reach`, `pickup`, `controlVoltage`.
    pub id: String,
    /// Where the setting is entered.
    pub at: InputRef,
    pub role: SettingRole,
    /// Name of the quantity, e.g. `Forward reach`.
    pub quantity: String,
    /// The value as entered, with its unit as text.
    pub entered: String,
    /// The setting at the relay terminals.
    pub relay_secondary: Option<Quantity>,
    /// Angle that belongs to the setting (maximum torque angle), degrees.
    pub angle_deg: Option<Quantity>,
    /// Primary value through the installed CT and VT: what the power
    /// system sees. This is the value compared with primary limits.
    pub actual_primary: Option<Quantity>,
    /// Primary value through the programmed ratios: what the relay
    /// displays.
    pub programmed_primary: Option<Quantity>,
    /// True when programmed and installed CT ratio differ.
    pub ct_mismatch: bool,
    /// True when programmed and installed VT ratio differ.
    pub vt_mismatch: bool,
    /// True when a mismatch exists and an installed ratio has no verified
    /// basis.
    pub mismatch_unverified: bool,
    pub steps: Vec<CalcStep>,
}

// ---------------------------------------------------------------------------
// Option result
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum Availability {
    /// Calculated.
    Available,
    /// Inputs are missing; see `missing`.
    MissingInputs,
    /// Inputs are entered but cannot be used (out of range, simulation at
    /// the wrong location or below the Real Power basis); see
    /// `availability_reason`.
    InvalidInputs,
    /// The option cannot be carried out for this arrangement; see
    /// `availability_reason`.
    NotAvailable,
}

/// One row of Table 1, all four columns verbatim (Measure M1: the
/// evidence shows the row that was applied, also where the row was written
/// for another relay type).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Table1Row {
    /// Option id of the row, `1a` to `19`.
    pub option: String,
    /// Column "Application".
    pub application_text: String,
    /// Column "Relay Type".
    pub relay_type_text: String,
    /// Column "Bus Voltage".
    pub bus_voltage_text: String,
    /// Column "Pickup Setting Criteria".
    pub setting_criteria_text: String,
}

/// Result of one Table 1 option (for a hybrid application, of one pair of
/// options such as `7a+10`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct OptionResult {
    /// Option id, e.g. `1b`, or a hybrid pair `7b+10`. An identifier: the
    /// rows it stands for are in `rows` and are never parsed out of it.
    pub option: String,
    /// The Table 1 rows of this option: one for a Table 1 option, two for
    /// a hybrid pair, the synchronous row first.
    pub rows: Vec<Table1Row>,
    /// 1 = simplest. Orders the report only (owner decision D1).
    pub precision_rank: u8,
    pub availability: Availability,
    pub availability_reason: String,
    pub missing: Vec<MissingInput>,
    /// True when the entity elected this option.
    pub elected: bool,
    /// True when this option decides the verdict.
    pub governing: bool,
    /// Beyond-Table-1 codes that apply to this option in particular (for
    /// example a three-winding voltage model).
    pub beyond_table1: Vec<BeyondTable1Code>,

    /// True when no configuration is entered, the element has more than
    /// `MAX_ENUMERATED_UNITS` relevant units and this option was evaluated
    /// for every unit in service alone, because that case is the most
    /// restrictive one for it (architecture 7, item 6). `configurations`
    /// then holds that one outcome.
    pub all_units_only: bool,
    /// One outcome per operating configuration evaluated (owner decision
    /// D2). The most restrictive one is the option's result and is the
    /// source of the fields below.
    pub configurations: Vec<ConfigurationOutcome>,
    pub governing_configuration_id: Option<String>,
    /// Voltage of the governing configuration with its basis.
    pub voltage: Option<VoltageBasis>,
    /// Load of the governing configuration, margins included.
    pub load: Option<LoadPoint>,
    /// Calculation of the governing configuration, step by step.
    pub steps: Vec<CalcStep>,
    pub limit: Option<Limit>,
    /// `SettingInterpretation.id` of the setting compared with the limit.
    pub compared_setting: Option<String>,
    /// Outcome of the comparison that decides this option.
    pub pass: Option<bool>,
    /// Margin of the deciding comparison in percent of the limit, that of
    /// the governing configuration: positive exactly when the option is met
    /// (architecture 10.2). The text carries the sign, e.g. `+1.2 %`.
    pub margin_percent: Option<Quantity>,
    /// 51V-R only: the restraint outcome of the governing configuration.
    pub restraint: Option<RestraintOutcome>,
    /// 21 only, and Option 5b.
    pub characteristic: Option<CharacteristicOutcome>,
    /// Ids of the assumptions applied to this option.
    pub assumptions: Vec<String>,
    pub notes: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum VoltageKind {
    /// Per-unit value x system nominal voltage x ratio chain.
    TurnsRatio,
    /// Calculated from 0.85 per unit at the high-voltage terminals of a
    /// two-winding GSU.
    CalculatedTwoWinding,
    /// The same through the star equivalent of a three-winding GSU.
    CalculatedThreeWinding,
    /// Entered from a simulation.
    Simulated,
    /// 1.0 per unit of the winding voltage of the unit auxiliary
    /// transformer.
    UatWindingNominal,
    /// Per-unit value x line nominal voltage at the relay location.
    LineNominal,
    /// No voltage enters the limit (Option 13b uses a measured current).
    NotUsed,
}

/// Where a nominal voltage was read from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum NominalSource {
    Bus,
    Line,
    Grid,
    /// Winding voltage of a unit auxiliary transformer (Option 13a only).
    UatWinding,
    /// Entered with a simulation result.
    Simulation,
}

/// The voltage used by an option and how it was obtained.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct VoltageBasis {
    pub kind: VoltageKind,
    /// Voltage at the relay location, line-to-line kV.
    pub voltage_kv: Option<Quantity>,
    /// Per-unit factor of Table 1 (0.95, 0.85, 1.0) or, for a calculated
    /// voltage, the calculated per-unit value on the low-voltage side.
    pub per_unit: Option<Quantity>,
    /// System nominal voltage used, line-to-line kV.
    pub nominal_kv: Option<Quantity>,
    pub nominal_source: Option<NominalSource>,
    pub nominal_source_node: Option<NodeRef>,
    /// Product of the ratios below, dimensionless.
    pub ratio_product: Option<Quantity>,
    /// Ids of the transformers whose ratio is a factor, in path order; the
    /// details are in `Derivation.transformers`.
    pub ratio_transformer_ids: Vec<String>,
    /// Calculated voltages: the method actually used.
    pub method: Option<VoltageMethod>,
    /// Calculated voltages: number of iterations (0 for the closed form).
    pub iterations: Option<u32>,
    /// Calculated voltages through GSU transformers in parallel: the group
    /// and the impedance that replaced the impedance of one transformer
    /// (architecture 8.5). `None` for a single transformer.
    pub parallel_group: Option<ParallelGroupUse>,
    /// Simulated voltages: reference, date and case of the simulation.
    pub simulation_reference: String,
    pub text: String,
}

/// A parallel group of GSU transformers as used by a calculated voltage
/// (architecture 8.5).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ParallelGroupUse {
    /// The transformers of the group, in file order.
    pub transformers: Vec<NodeRef>,
    /// MVA base of the impedance below: that of the first transformer.
    pub base_mva: Quantity,
    /// `1 / sum(Y_j)` of the group, per unit on `base_mva`.
    pub r_pu: Quantity,
    pub x_pu: Quantity,
    /// The transformer with the lowest in-service ratio, whose ratio is
    /// used for the voltage at the relay.
    pub ratio_transformer: NodeRef,
}

/// Method of a calculated ("b") voltage as carried out.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum VoltageMethod {
    /// Closed form with complex impedance (D5).
    ExactClosedForm,
    /// The standard's iteration from 0.95 per unit to less than 1 % change.
    StandardOnePercent,
    /// Iteration of the three-winding star equivalent to convergence (D4).
    ThreeWindingStar,
}

/// Apparent power of an option's criterion.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct LoadPoint {
    pub p_mw: Quantity,
    pub q_mvar: Quantity,
    pub s_mva: Quantity,
    /// `atan2(Q, P)`.
    pub angle_deg: Quantity,
}

/// One option under one operating configuration.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ConfigurationOutcome {
    pub configuration_id: String,
    pub configuration_name: String,
    /// Generating units behind the relay that are in service.
    pub in_service_behind: Vec<String>,
    /// Generating units in service whose output flows through the
    /// transformer of the voltage calculation.
    pub in_service_through_transformer: Vec<String>,
    /// Calculated ("b") voltages only: the transformers of role GSU that
    /// carry that output, each with its share. One entry with share 1 for
    /// a single transformer; several for transformers in parallel
    /// (architecture 8.5).
    pub transformer_flows: Vec<TransformerFlow>,
    pub load: Option<LoadPoint>,
    pub voltage_kv: Option<Quantity>,
    pub voltage_pu: Option<Quantity>,
    /// Limit in primary quantities.
    pub limit: Option<Quantity>,
    /// Outcome and margin of the comparison that decides the option in
    /// this configuration (architecture 10.2). The margin is positive
    /// exactly when `pass` is true.
    pub pass: Option<bool>,
    pub margin_percent: Option<Quantity>,
    /// 51V-R only: restraint voltage, multiplier, effective pickup and both
    /// comparisons in this configuration (architecture 13.1).
    pub restraint: Option<RestraintOutcome>,
    /// True for the most restrictive configuration.
    pub governing: bool,
    /// False when this configuration could not be calculated; the reason
    /// is in `note`.
    pub calculated: bool,
    pub note: String,
}

/// Flow through one transformer of role GSU in a calculated voltage.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct TransformerFlow {
    pub transformer: NodeRef,
    /// Magnitude of the share of the total current, 0 to 1: admittance of
    /// this transformer over the sum of the admittances of the parallel
    /// group, on a common base. Dimensionless.
    pub share: Quantity,
    /// Real and Reactive Power entering the low-voltage terminals of this
    /// transformer, MW and Mvar.
    pub mw: Quantity,
    pub mvar: Quantity,
}

/// A line of a calculation.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CalcStep {
    pub symbol: String,
    pub description: String,
    /// Formula in symbols.
    pub formula: String,
    /// The same with the values substituted.
    pub substitution: String,
    /// Result as text, with unit. This is what is printed.
    pub result: String,
    /// The raw result behind `result`, for checking. Never formatted by a
    /// consumer (architecture 17.4).
    pub value: Option<f64>,
    /// Angle of a complex result, degrees; raw, like `value`.
    pub angle_deg: Option<f64>,
    pub unit: Option<Unit>,
    /// Citation: table row, equation or page of the standard, or an
    /// assumption id.
    pub reference: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum LimitKind {
    /// Distance: the setting must be less than the limit.
    MaxImpedance,
    /// Overcurrent: the setting must be greater than the limit.
    MinPickup,
    /// 51V-C: the control voltage must be less than the limit.
    MaxVoltage,
    /// Option 5b: the characteristic must not infringe on the capability.
    CharacteristicClearance,
}

/// The limit of an option in the forms needed for display and comparison.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Limit {
    pub kind: LimitKind,
    /// Limit in primary quantities.
    pub primary: Option<Quantity>,
    /// Limit at the relay terminals through the installed ratios.
    pub secondary: Option<Quantity>,
    /// Limit in the unit of the entered setting, as text.
    pub in_setting_unit: String,
    /// Distance: angle of the load, degrees.
    pub load_angle_deg: Option<Quantity>,
    /// Distance, mho shapes only: largest forward reach along the maximum
    /// torque angle that meets the limit, at the relay terminals.
    pub max_reach_at_mta: Option<Quantity>,
    /// The requirement as a sentence, e.g.
    /// `The reach must be less than 7.793 ohm sec at 85.00 deg.`
    pub statement: String,
}

/// 51V-R: the two comparisons and which one decides (architecture 13.1),
/// for one configuration of one option.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct RestraintOutcome {
    /// Comparison that decides `pass` (study setting).
    pub deciding: RestraintEvaluation,
    /// Full restraint voltage in primary kV.
    pub full_restraint_kv: Option<Quantity>,
    /// Voltage of the option as a fraction of the full restraint voltage
    /// (`v`), per unit.
    pub restraint_voltage_pu: Option<Quantity>,
    /// Pickup multiplier of the restraint characteristic at that voltage
    /// (`m`), dimensionless.
    pub restraint_multiplier: Option<Quantity>,
    /// Pickup at the option's voltage, `m x I_pickup`, primary amperes.
    pub effective_pickup: Option<Quantity>,
    pub pass_at_full_voltage: Option<bool>,
    pub pass_at_calculated_voltage: Option<bool>,
    /// `100 x (I_pickup - I_lim) / I_lim`, percent with sign.
    pub margin_at_full_voltage: Option<Quantity>,
    /// `100 x (I_eff - I_lim) / I_lim`, percent with sign. `None` where
    /// the restraint data are not entered.
    pub margin_at_calculated_voltage: Option<Quantity>,
}

/// Distance elements: the characteristic test. Option 5b: the clearance
/// test.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CharacteristicOutcome {
    /// Distance: intervals of |Z| on the load-angle ray for which the
    /// element operates, relay ohms.
    pub operating_intervals: Vec<ReachInterval>,
    /// Distance: largest |Z| on the load-angle ray for which the element
    /// operates.
    pub reach_at_load_angle: Option<Quantity>,
    /// Distance: the orientation of the characteristic that gave
    /// `operating_intervals` and `reach_at_load_angle` (architecture 12.1).
    pub orientation: Option<CharacteristicOrientation>,
    /// Option 5b: smallest ratio of relay current to capability current
    /// over the tested time range, minus one, in percent with sign.
    pub clearance_percent: Option<Quantity>,
    /// Option 5b: time at which the clearance is smallest.
    pub limiting_time_s: Option<Quantity>,
    /// Option 5b: capability current at that time.
    pub limiting_current: Option<Quantity>,
    /// Option 5b: the capability current at that time by the arithmetic sum
    /// and by the vector sum of the standard's example (architecture 14.3).
    /// Both are reported whichever `study.capabilitySum` selects for the
    /// test.
    pub capability_arithmetic: Option<Quantity>,
    pub capability_vector: Option<Quantity>,
    pub text: String,
}

/// An interval of |Z| on the load-angle ray, relay ohms.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ReachInterval {
    pub from: Quantity,
    pub to: Quantity,
}

/// Orientation in which a distance characteristic was tested.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum CharacteristicOrientation {
    /// As entered: the element's forward direction is toward the
    /// Transmission system, exported power at positive R.
    AsEntered,
    /// Turned by 180 degrees: the element's forward direction is toward the
    /// generating units, so exported power appears in its reverse
    /// direction.
    Reversed,
}

// ---------------------------------------------------------------------------
// Beyond Table 1, acceptance, exclusion
// ---------------------------------------------------------------------------

/// A reason why Table 1 does not directly address the element (D6).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct BeyondTable1Reason {
    /// Code of the table of architecture 16.3.
    pub code: BeyondTable1Code,
    pub text: String,
    /// Citation of the standard.
    pub reference: String,
    /// True when an effective acceptance covers this reason.
    pub accepted: bool,
}

/// The acceptance recorded on the element, as evaluated.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct AcceptanceResult {
    pub accepted_by: String,
    pub date: String,
    pub justification: String,
    pub reference: String,
    /// `Acceptance.covers` as entered.
    pub covers: Vec<String>,
    /// Entries of `covers` that are not beyond-Table-1 reason codes
    /// (`acceptance-code-unknown`); they cover nothing.
    pub unknown_codes: Vec<String>,
    /// True when the acceptance is complete and covers every reason. The
    /// status then follows the calculation; where the tool calculated
    /// nothing (reason `no-table1-criterion`) the status is
    /// `entityEvaluated`, code `accepted-entity-evaluation`, which is not a
    /// statement of compliance by the tool (architecture 16.3).
    pub effective: bool,
    /// Reason codes reported now that the acceptance does not cover.
    pub uncovered: Vec<BeyondTable1Code>,
    /// Names of the acceptance fields that are empty.
    pub incomplete_fields: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum ExclusionCheck {
    /// The engine checked the conditions of the exclusion and they hold.
    Verified,
    /// The engine cannot check the conditions: claimed by the entity, not
    /// verified by the tool.
    NotCheckable,
    /// The engine checked the conditions and they do not hold: the claim is
    /// set aside and the element is evaluated.
    Failed,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ExclusionResult {
    pub exclusion: ExclusionId,
    /// Number of the exclusion, 1 to 8.
    pub number: u8,
    /// Text of the exclusion, verbatim.
    pub text: String,
    pub justification: String,
    pub evidence_reference: String,
    pub check: ExclusionCheck,
    /// What was checked, with the numbers.
    pub check_detail: String,
    /// Exclusion 3 only: the supervised element named by the claim and what
    /// the engine found for it. `None` for every other exclusion and when
    /// no element is named.
    pub supervised_element: Option<SupervisedElement>,
    /// True when the exclusion decides the status (`Excluded`).
    pub effective: bool,
}

/// The distance element that an Exclusion 3 claim names as supervised
/// (architecture 15).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SupervisedElement {
    /// `ExclusionClaim.supervisedElement` as entered.
    pub element_id: String,
    /// The element it names. `None` when no element of the project has
    /// that id; the fields below are then empty.
    pub at: Option<InputRef>,
    pub element_label: String,
    pub device_id: String,
    pub device_name: String,
    /// True when the named element is another element, is a distance
    /// element and is fed from the same current transformers as the
    /// claiming element. False raises `supervised-element-invalid`.
    pub valid: bool,
    /// Status and status code of the named element in this evaluation.
    /// `None` when it is not valid. The exclusion holds only for an enabled
    /// element with status `Compliant`.
    pub status: Option<Status>,
    pub status_code: Option<StatusCode>,
}

// ---------------------------------------------------------------------------
// Plot data
// ---------------------------------------------------------------------------

/// R-X diagram of a distance element in primary ohms, with power flowing
/// toward the Transmission system as +R (architecture 17.5).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct RxPlot {
    /// Factor from primary ohms to relay ohms through the installed ratios
    /// (CT ratio / VT ratio), for a secondary axis. Plot data: used to
    /// scale an axis, not printed.
    pub secondary_per_primary: Option<f64>,
    pub shapes: Vec<RxShape>,
    pub load_points: Vec<RxLoadPoint>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum RxRole {
    /// Outline of the shape as set (before blinders and load encroachment).
    Characteristic,
    /// Outline of the region in which the element operates.
    OperatingRegion,
    Blinder,
    LoadEncroachment,
    /// Arc of radius |Z limit| of an option.
    Limit,
    MtaLine,
    /// Ray at the load angle of an option, from |Z limit| outward.
    LoadRay,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct RxShape {
    pub id: String,
    pub role: RxRole,
    /// Option the shape belongs to (`limit`, `loadRay`).
    pub option: Option<String>,
    /// True: the last point joins the first.
    pub closed: bool,
    /// True: the shape continues beyond its end points (clipped line).
    pub open_ended: bool,
    pub points: Vec<RxPoint>,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct RxPoint {
    pub r: f64,
    pub x: f64,
}

/// The limit impedance of an option under one configuration.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct RxLoadPoint {
    pub option: String,
    pub configuration_id: String,
    pub r: f64,
    pub x: f64,
    /// True when the element operates at this point.
    pub operates: bool,
    /// True for the governing configuration of the option.
    pub governing: bool,
}

/// Time-current diagram in primary amperes at the relay location and
/// seconds (architecture 17.5).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct TccPlot {
    pub series: Vec<TccSeries>,
    pub markers: Vec<TccMarker>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum TccRole {
    /// Characteristic as set.
    Nominal,
    /// Fastest operation within tolerance.
    LowerTolerance,
    /// Slowest operation within tolerance.
    UpperTolerance,
    /// Summed resource capability (Option 5b).
    Capability,
    /// 51V-R characteristic at the voltage of an option.
    AtOptionVoltage,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct TccSeries {
    pub id: String,
    pub label: String,
    pub role: TccRole,
    /// Element the series belongs to (device plots).
    pub element_id: Option<String>,
    pub option: Option<String>,
    /// Ordered by increasing current.
    pub points: Vec<TccPoint>,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct TccPoint {
    pub current_a: f64,
    pub time_s: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum TccMarkerRole {
    Pickup,
    /// Limit of an option (vertical line).
    Limit,
    /// Rated or full-load current.
    RatedCurrent,
    /// A point checked by an exclusion (for example 218 % at 7 s).
    CheckPoint,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct TccMarker {
    pub label: String,
    pub role: TccMarkerRole,
    pub option: Option<String>,
    pub current_a: f64,
    /// `None` for a vertical line at `current_a`.
    pub time_s: Option<f64>,
}
