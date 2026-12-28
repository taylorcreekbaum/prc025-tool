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
//!   [`NotSupportedCode`] are enums whose JSON form is the stable
//!   kebab-case text listed in `docs/architecture.md` and in `catalog()`,
//!   so that a consumer can check every code it handles against the
//!   exported type. Kinds, roles, classes and sources are enums as well.
//!   Nothing that a consumer needs is held in free text alone
//!   (architecture 17.3).
//! - How a result was obtained is part of it: the basis record
//!   ([`Evaluation::basis`], architecture 22) lists everything that was
//!   chosen or assumed, by the software or by the user, and every
//!   element, option and calculation step names the entries it rests on by
//!   their keys.
//! - What rests on a determination of the user is shown beside what the
//!   tool determines without it ([`OverrideResult`]) and is counted apart
//!   ([`Summary`], architecture 17.2).
//! - Lists have a defined order: elements in diagram order (nodes in file
//!   order, then elements in entry order), options in Table 1 order,
//!   configurations as defined in architecture 7, diagnostics by severity
//!   (error, warning, info) and then in the order raised.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::catalog::{AssumptionEffect, BasisOrigin, DiagnosticCode, NotSupportedCode, StatusCode};
use crate::model::{
    Application, BasisNote, Direction, ExclusionId, OverrideKind, ProjectInfo, ReactiveKind,
    RestraintEvaluation, SimulationLocation, StatementType, StudySettings, TransformerRole,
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
    /// Study settings as entered. A compliance choice that is not entered
    /// is `None` here; the option in effect is in its entry of `basis`.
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
    /// The basis record (architecture 22): one entry for everything that
    /// was chosen or assumed for a result, by the software or by the
    /// user. In this order: the compliance choices, the entry
    /// `configurations`, the assumptions of the software that were applied,
    /// the selections made through inputs, the determinations per element,
    /// the assumptions of the user.
    pub basis: Vec<BasisEntry>,
    /// Notes of the user whose entry is not in the record, as stored
    /// and in file order (architecture 22.4). None is dropped silently.
    pub orphan_notes: Vec<BasisNote>,
    /// Diagnostics that concern no element. Element diagnostics are in
    /// [`ElementResult::diagnostics`]; no diagnostic is listed in both
    /// places.
    pub diagnostics: Vec<Diagnostic>,
}

/// The operating configurations of the study: the whole generated list,
/// whether a state is evaluated or not (owner decision D2; architecture 7,
/// item 16). Both lists are empty while `unit-dependence-invalid` stands.
/// The two bounds are data of the catalogue (`catalog().maxGroupUnits`,
/// `catalog().maxCombinations`) and are not repeated here. Nothing in these
/// records is formed by a consumer: the interface and the report print the
/// names, the marks and the reasons as they are.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct ConfigurationBasis {
    /// One entry for every dependence in effect, in file order.
    pub dependences: Vec<DependenceSummary>,
    /// One entry for every group of units, ordered by the position in the
    /// file of the first unit of each (architecture 7, item 3).
    pub groups: Vec<ConfigurationGroup>,
}

/// A dependence in effect (architecture 7, item 2): the unit runs only
/// when at least one of the named units is in service.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct DependenceSummary {
    pub unit: NodeRef,
    /// The units it names, each once.
    pub runs_only_with: Vec<NodeRef>,
}

/// A group of units with its states (architecture 7, items 3 and 4):
/// synchronous units joined by dependences, a synchronous unit alone, or
/// all asynchronous resource symbols of the project.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct ConfigurationGroup {
    /// The units of the group, in file order.
    pub units: Vec<NodeRef>,
    /// Every state of the group, evaluated or not, in the order of
    /// architecture 7, item 4.
    pub states: Vec<ConfigurationState>,
}

/// One state of a group: a set of its units in service together, or the
/// whole group out of service (architecture 7, items 4 and 16).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct ConfigurationState {
    /// The node ids of the units in service joined by `+`, in file order;
    /// `out:` and the node ids of the units of the group for the state out
    /// of service. An opaque text that is compared whole and never split.
    pub id: String,
    /// The name the engine formed for the state, as printed.
    pub name: String,
    /// The units in service. Empty for the state out of service.
    pub in_service: Vec<NodeRef>,
    /// `false` when the user de-selected the state: it is not evaluated.
    pub evaluated: bool,
    /// The reason of the entry that applies to the state, as entered.
    /// Empty without one. It is printed beside a state that is not
    /// evaluated.
    pub reason: String,
    /// One entry for every synchronous unit in service, also in a state
    /// that is not evaluated.
    pub real_power: Vec<StateRealPower>,
}

/// The Real Power of a synchronous unit in one state (architecture 7,
/// items 6 and 16).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct StateRealPower {
    pub unit: NodeRef,
    /// The Real Power of the unit in the state: the value entered by the
    /// user where one is applied, otherwise the Real Power basis of the
    /// unit. `None` where no value can be used: the Real Power basis of
    /// the unit is not entered, or the entered value is outside its range.
    /// A value without its reference is shown as entered, although no
    /// option uses it.
    pub mw: Option<Quantity>,
    /// True when an applied entry of the user names the unit, also where
    /// `mw` is `None`.
    pub entered: bool,
    /// The reference of that entry, as entered. Empty without one.
    pub reference: String,
}

/// An operating configuration as evaluated for an element (architecture
/// 7, items 8 and 16).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct ConfigurationSummary {
    /// The id of the first combination the configuration stands for: the
    /// ids of its states with units in service, joined by `+` in the order
    /// of the groups. An opaque text.
    pub id: String,
    /// The names of those states joined by "; ".
    pub name: String,
    /// The relevant units of the element that are in service.
    pub in_service: Vec<NodeRef>,
    /// Every further combination that is equal for the element and is
    /// evaluated with this one, each with its id and its name.
    pub also_stands_for: Vec<ConfigurationRef>,
}

/// A combination that a configuration of an element also stands for
/// (architecture 7, item 8).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct ConfigurationRef {
    pub id: String,
    pub name: String,
}

/// Counts of the elements (architecture 17.2). Every enabled element is in
/// exactly one of the nine counts from `compliant` to `not_applicable`, and
/// `total` is their sum. What rests on a determination of the user is
/// counted apart: nothing but `compliant` is a pass determined by the tool.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct Summary {
    /// Enabled elements.
    pub total: u32,
    /// `Compliant` by the tool's own determination: no override, or an
    /// election.
    pub compliant: u32,
    /// `Compliant` in the run with an override that needs a reason.
    pub compliant_by_override: u32,
    /// `NonCompliant` by the tool's own determination: no override, or an
    /// election.
    pub non_compliant: u32,
    /// `NonCompliant` in the run with an override that needs a reason.
    pub non_compliant_by_override: u32,
    pub incomplete: u32,
    /// Elements whose arrangement is outside the scope of the tool
    /// (architecture 16.3). Nothing is calculated for them.
    pub not_supported: u32,
    /// Elements for which the user records an evaluation made outside
    /// the tool (code `own-evaluation`).
    pub entity_evaluated: u32,
    pub excluded: u32,
    /// `NotApplicable`, by the tool or by statement.
    pub not_applicable: u32,
    /// Of `not_applicable`: the elements with the code
    /// `not-subject-by-statement`, a statement of the user that the
    /// tool does not verify.
    pub not_applicable_by_statement: u32,
    /// Of the four counts of verdicts: the elements with
    /// [`ElementResult::extends_table1`].
    pub extended_beyond_table1: u32,
    /// Elements that are not enabled. They are in no other count.
    pub disabled: u32,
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
    /// The element is outside the standard, by the location, the direction
    /// or a statement of the user; `status_code` says which.
    NotApplicable,
    /// The arrangement is outside the scope of the tool: at least one
    /// "not supported" reason is not lifted and nothing is calculated
    /// (architecture 16.3). It is never counted as `Compliant` and ranks
    /// worse than `Compliant` in every roll-up.
    NotSupported,
    /// The tool gives no verdict of its own and the user records an
    /// evaluation made outside the tool (architecture 16.4). It is not a
    /// statement of compliance by the tool and is never counted as
    /// `Compliant`.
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
/// diagnostics. A missing input names no port: a power connection that is
/// not drawn is an Error of the drawing and no missing input (architecture
/// 17.3, item 1).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct MissingInput {
    pub at: InputRef,
    pub kind: MissingKind,
    /// What is expected there, e.g. `kV, line-to-line` or
    /// `a CT wired to this input`. Text for a person: a consumer prints it
    /// and never parses it; everything it needs to act on is in `at` and
    /// `kind`. A CT or VT that is not wired to a relay input is addressed
    /// by `at` (the relay, `component.inputs[n]`; architecture 19.2).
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
    /// Number of enabled elements of the device whose status rests on an
    /// override of any kind (architecture 17.2): a verdict by override, a
    /// statement, an own evaluation, and an element that is `Excluded` or
    /// `NotApplicable` only with its override. A whole number; the roll-up
    /// reads, for example, "Compliant, 2 by override".
    pub by_override: u32,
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
    /// True when installed and programmed ratio differ (architecture 11.3,
    /// item 1). Reported per input.
    pub mismatch: bool,
    /// True for the reference input of the element: the first current input
    /// it names, whose ratios convert its settings (architecture 11.4).
    /// False for every other input and in `DeviceResult.inputs`.
    pub reference: bool,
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

/// Why an option governs (owner decision D1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum GoverningBasis {
    /// The user named the option: an election inside the derived cell,
    /// or the option of an override that needs a reason (architecture
    /// 16.4).
    Elected,
    /// No option elected: the passing option with the largest margin.
    LargestMargin,
    /// No option elected and none passes: the option with the smallest
    /// shortfall.
    SmallestShortfall,
}

/// Result for one protective element (architecture 17.1).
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
    /// The element type as reported (architecture 9.1).
    pub function: FunctionCode,
    /// Display form of `function`, e.g. `21`, `51V-R`, `67 (time)`.
    pub function_text: String,
    pub direction: Direction,
    pub setting_group: String,

    /// With an override that needs a reason, the status, its code and its
    /// reason are those of the run with the override (architecture 16.1,
    /// note 1); the outcome without it is in `override_result`.
    pub status: Status,
    /// Code of the condition that decided the status (architecture 16.2).
    pub status_code: StatusCode,
    /// The same as a sentence.
    pub status_reason: String,
    /// True when the status is a verdict and `basis` names at least one
    /// entry with `extends_table1`: the element is evaluated although no
    /// row of Table 1 is written for its relay type at its location or for
    /// its arrangement. The mark "extends Table 1" is shown beside the
    /// status.
    pub extends_table1: bool,
    /// The "not supported" reasons of the element, in the order of the
    /// table of architecture 16.3. Empty for an arrangement within the
    /// scope of the tool. A reason that is not lifted makes the element
    /// `NotSupported`.
    pub not_supported: Vec<NotSupportedReason>,
    /// Present for an override that needs a reason, also an invalid one:
    /// what the user set, beside what the tool determines without it.
    /// `None` for an election and for an element without an override.
    pub override_result: Option<OverrideResult>,

    /// How the engine located the element. `None` only for a disabled
    /// element.
    pub derivation: Option<Derivation>,
    /// The application in effect. Whether the user selected it is read
    /// from `override_result.fields`.
    pub application: Option<Application>,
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
    /// All options of the cell of the application and the relay type, and
    /// an option elected outside it, calculable or not, in Table 1 order.
    pub options: Vec<OptionResult>,
    /// Option that decides the verdict. `None` without a verdict of the
    /// run this result holds.
    pub governing_option: Option<String>,
    pub governing_basis: Option<GoverningBasis>,
    /// Ids of every available option the setting meets.
    pub options_met: Vec<String>,
    /// The option the user named, when it is valid: an election, or
    /// the option of an override.
    pub elected_option: Option<String>,
    /// The exclusion claim and its check (architecture 15).
    pub exclusion: Option<ExclusionResult>,
    /// Keys of the entries of [`Evaluation::basis`] that apply to the
    /// element, in the order of the record (architecture 22, rule 8).
    /// Empty for a disabled element.
    pub basis: Vec<String>,
    /// Missing inputs of the element and of its options, without
    /// duplicates.
    pub missing: Vec<MissingInput>,
    pub rx_plot: Option<RxPlot>,
    pub tcc_plot: Option<TccPlot>,
    /// Every diagnostic that concerns the element, once.
    pub diagnostics: Vec<Diagnostic>,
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
/// sides, the generator zone, the row of the table of architecture 6 that
/// decided, the path to the grid and the transformers on it.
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
    /// Node ids of the generating units of the generator zone, `Z`
    /// (architecture 5.4), in file order. The units behind, `B`, are among
    /// `behind_node_ids`.
    pub zone_unit_ids: Vec<String>,
    /// The row of the table of architecture 6 that decided the class and
    /// the application, 1 to 11. A whole number, printed as it is. `None`
    /// where the derivation did not reach the table.
    pub application_rule: Option<u8>,
    /// `location` a simulation result must have to be used by this element
    /// (architecture 8.7). It follows the class of the location: `None`
    /// for every class but `generatorSide` and `interconnection`, and for
    /// an element without a *behind*.
    pub simulation_location: Option<SimulationLocation>,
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
    /// Ratio of reactance to resistance, dimensionless (architecture 8.4):
    /// the ratio entered (`zAndXOverR`), the ratio read from the typical
    /// curve (`zOnly` with `typicalXOverR`), or the quotient `X% / R%` of
    /// the two values entered (`rAndX`). Absent when the resistance is zero
    /// (`pureReactance`, or `rAndX` with `R% = 0`) and where that quotient
    /// is not a finite number.
    pub x_over_r: Option<Quantity>,
    pub source: ImpedanceSource,
    /// MVA used to read the typical X/R curve: base x cooling multiplier,
    /// as computed (architecture 8.4, steps 1 and 3).
    pub lookup_mva: Option<Quantity>,
    /// True when `lookup_mva` is less than 2.5 MVA or greater than 500 MVA
    /// and the end value of the curve was held (`typical-xr-out-of-range`).
    pub out_of_range: bool,
    pub text: String,
}

/// A unit auxiliary transformer of an element of class `uat` and how it
/// entered Options 13a and 13b (architecture 9.4). Only the UATs of the
/// element are listed; no limit is formed over other equipment on the same
/// feeder.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct UatUse {
    pub transformer: NodeRef,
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
    /// True when a field-forcing result is entered on the unit
    /// (`component.fieldForcing`, architecture 8.7, rule 3).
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
    /// True when the user named this option (`elementOverride.option`).
    pub elected: bool,
    /// True when this option decides the verdict.
    pub governing: bool,
    /// True when the criterion of the option was entered by the user
    /// (`elementOverride.load`, architecture 9.4) and not formed by the
    /// tool from the generation behind the element.
    pub entered_criterion: bool,
    /// True for one available option of the element and for no other: the
    /// option with the largest margin, among equal margins the one with
    /// the higher `precision_rank`, then the later in Table 1 order. It is
    /// the option that allows the most, marked whichever option is elected
    /// (architecture 10.3). The document "Recommendations" reads it.
    pub least_restrictive: bool,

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
    /// Keys of the entries of [`Evaluation::basis`] applied to this option:
    /// the union over its steps (architecture 17.1).
    pub basis: Vec<String>,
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
    /// Entered by the user in the override of the element
    /// (`elementOverride.voltageKv`) and used as it is: no per-unit value,
    /// no ratio product and no method.
    EnteredByUser,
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
    /// Calculated voltages: the method used.
    pub method: Option<VoltageMethod>,
    /// Calculated voltages: number of iterations (0 for the closed form).
    /// A whole number, printed as it is.
    pub iterations: Option<u32>,
    /// Simulated voltages: reference, date and case of the simulation.
    pub simulation_reference: String,
    pub text: String,
}

/// Method of a calculated ("b") voltage as carried out.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum VoltageMethod {
    /// Closed form with complex impedance (architecture 8.5).
    ExactClosedForm,
    /// Iteration of the three-winding star equivalent to convergence
    /// (architecture 8.6).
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
    /// Calculated ("b") voltages only: the flow through the GSU transformer
    /// of the voltage calculation (architecture 8.5).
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
    /// Citation: table row, equation or page of the standard.
    pub reference: String,
    /// Keys of the entries of [`Evaluation::basis`] that the step applies:
    /// register entries (`assumption:<id>`) and compliance choices
    /// (`choice:<id>`). A step that uses a value of the override says so in
    /// its text.
    pub basis: Vec<String>,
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

/// The limit of an option (architecture 10.2). `primary` and `secondary`
/// are the limit of Table 1 that the comparison is made with and are no
/// bound on a setting; `in_setting_unit` is the bound on the setting that
/// is tested, rounded to the safe side.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Limit {
    pub kind: LimitKind,
    /// The limit of Table 1 in primary quantities, rounded like every
    /// `Quantity` and not to the safe side. No bound on a setting: for a
    /// 51V-R decided at the option's voltage it is the limit on the
    /// effective pickup, not on the pickup setting.
    pub primary: Option<Quantity>,
    /// The same limit at the relay terminals through the installed ratios,
    /// rounded like every `Quantity` and not to the safe side. No bound on
    /// a setting.
    pub secondary: Option<Quantity>,
    /// The bound on the setting that is tested, as text in the unit in
    /// which that setting is entered, rounded to the safe side: for a
    /// pickup the smallest value at the printed decimals for which the
    /// comparison is met in every configuration evaluated for the option,
    /// for a reach or a control voltage the largest. A setting equal to it
    /// meets the option. A bound, not a setting: the tool does not know
    /// the setting steps of a relay. For a distance element: the bound on
    /// `reach` of a mho that contains the origin, found with the whole
    /// characteristic in every orientation that is tested. Empty for
    /// Option 5b and for a distance characteristic for which architecture
    /// 10.2 gives no bound, where the requirement is no single number.
    pub in_setting_unit: String,
    /// Distance: angle of the load, degrees.
    pub load_angle_deg: Option<Quantity>,
    /// Distance, a mho that contains the origin only: the largest forward
    /// reach along the maximum torque angle for which the circle alone,
    /// without blinders and load encroachment, meets the limit in every
    /// orientation that is tested, at the relay terminals (architecture
    /// 12.2). Every forward reach below it meets the limit; the value
    /// itself does not.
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
    /// Comparison that decides `pass`: the option in effect of the choice
    /// `restrained-overcurrent-voltage`.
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
    /// element operates, their end points included, relay ohms. The test
    /// is made in primary ohms (architecture 12.2); these are the same
    /// lengths at the relay terminals.
    pub operating_intervals: Vec<ReachInterval>,
    /// Distance: largest |Z| on the load-angle ray for which the element
    /// operates, relay ohms; 0 where it does not operate on the ray.
    pub reach_at_load_angle: Option<Quantity>,
    /// Distance: the orientation of the characteristic that gave
    /// `operating_intervals` and `reach_at_load_angle` (architecture 12.1).
    pub orientation: Option<CharacteristicOrientation>,
    /// Option 5b: smallest ratio of relay current to capability current
    /// over the tested time range, minus one, in percent with sign,
    /// limited to 999. It is 999 where the element cannot operate within
    /// any test time at any current (architecture 14.4).
    pub clearance_percent: Option<Quantity>,
    /// Option 5b: test time at which the clearance is smallest; the
    /// earliest of several test times with the same ratio. 900 s, the end
    /// of the test, where the element cannot operate within any test time
    /// at any current.
    pub limiting_time_s: Option<Quantity>,
    /// Option 5b: capability current just before that time.
    pub limiting_current: Option<Quantity>,
    /// Option 5b: the capability current at that time by the arithmetic sum
    /// and by the vector sum of the standard's example (architecture 14.3).
    /// Both are reported whichever option of the choice `capability-sum` is
    /// in effect for the test.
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
// The user's determination
// ---------------------------------------------------------------------------

/// What the user set for an element in place of the tool, beside what
/// the tool determines without it (architecture 16.4). Present for every
/// override that needs a reason; an election has none.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct OverrideResult {
    /// Kind of the override, as entered.
    pub kind: OverrideKind,
    /// Kind `notSubject`: the statement, as entered. `None` for another
    /// reason and for the other kinds.
    pub statement_type: Option<StatementType>,
    /// True when the override enters every quantity of the limit, so that
    /// nothing of the derivation is needed (architecture 16.4).
    pub self_contained: bool,
    /// One entry for every calculation field that is entered, in the order
    /// `application`, `option`, `unitsBehind`, `load`, `voltageKv`. Empty
    /// for the kinds `notSubject` and `ownEvaluation`.
    pub fields: Vec<OverriddenField>,
    /// The outcome of the run without the override.
    pub without_override: WithoutOverride,
    /// Reason, reference, author and date of the override, as entered.
    pub reason: String,
    pub reference: String,
    pub by: String,
    pub date: String,
}

/// One calculation field of an override: what the user entered and
/// what the tool determines without the override.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct OverriddenField {
    pub field: OverrideField,
    /// The entered value as text for a person, written by the engine with
    /// the rules of architecture 17.4. Never parsed.
    pub entered: String,
    /// The value of the run without the override, as text: the application
    /// the tool derives, the governing option, the units behind, the
    /// criterion, the voltage. `None` where the tool has none.
    pub determined: Option<String>,
    /// Entered over determined, for `load` (magnitudes) and `voltageKv`,
    /// where both exist. Dimensionless.
    pub ratio: Option<Quantity>,
}

/// The calculation fields of an override (`ElementOverride`), in the order
/// in which [`OverrideResult::fields`] lists them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum OverrideField {
    Application,
    Option,
    UnitsBehind,
    Load,
    VoltageKv,
}

/// The outcome of the run without the override (architecture 16.1, note 1).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct WithoutOverride {
    pub status: Status,
    pub status_code: StatusCode,
    /// The application the tool derives, where it derives one.
    pub application: Option<Application>,
    /// Governing option and its margin, when that run ends in a verdict.
    pub governing_option: Option<String>,
    /// Percent, with sign.
    pub margin_percent: Option<Quantity>,
    /// Codes of the "not supported" reasons raised in that run.
    pub not_supported: Vec<NotSupportedCode>,
    /// Codes of the Errors that decided, when that run ends in `Incomplete`
    /// with the code `model-error`: each code once, in the order of the
    /// table of architecture 18. Empty otherwise.
    pub errors: Vec<DiagnosticCode>,
}

// ---------------------------------------------------------------------------
// The basis record
// ---------------------------------------------------------------------------

/// One entry of the basis record (architecture 22): something that was
/// chosen or assumed for a result, by the software or by the user. An
/// entry carries its full text, so that an evaluation is self-contained
/// and the report prints the text that was in force when it was
/// calculated. A consumer reads the key, the kind, the source and the
/// origin and prints the texts as they are.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct BasisEntry {
    /// Unique in the record. Its form is given by the kind: `choice:<id>`,
    /// `configurations`, `assumption:<id>`, `input:<id>`,
    /// `elected:<elementId>`, `override:<elementId>`,
    /// `exclusion:<elementId>`, `user:<id>`.
    pub key: String,
    pub kind: BasisKind,
    /// Shown as "default of the software" or "selected by the user".
    pub source: BasisSource,
    /// Shown as "text of the standard", "worked example", "engineering
    /// judgement" or "choice of the user".
    pub origin: BasisOrigin,
    /// True when, by the entry, the element is evaluated although no row
    /// of Table 1 is written for its relay type at its location or for its
    /// arrangement.
    pub extends_table1: bool,
    /// Short name.
    pub title: String,
    /// What is in effect, as a sentence. For an entry the software made it
    /// is the software's own text; it is always printed.
    pub statement: String,
    /// What is in effect, in a fixed short form written by the engine: the
    /// option of a choice, the entered values, the devices drawn open. A
    /// note of the user is held against it.
    pub state: String,
    /// The passage of the standard, the section of the design rules, or the
    /// reference the user entered.
    pub reference: String,
    /// For a register entry and for a choice. `None` for every other kind.
    pub effect: Option<AssumptionEffect>,
    /// Text for the reader: the input, the choice or the override that
    /// changes what is in effect, or that it is fixed.
    pub how_to_change: String,
    /// Who and when, where the user's record holds them: an override,
    /// an elected option, an assumption of the user. Empty otherwise.
    pub by: String,
    pub date: String,
    /// Ids of the elements the entry applies to, in file order. Empty: the
    /// entry holds for the whole study, or it applies to no element: a
    /// choice the user selected that affected none, and an assumption
    /// of the user that names only disabled elements (architecture 22,
    /// rule 8, and 22.4, rule 3). [`ElementResult::basis`] says for each
    /// element which entries apply to it.
    pub applies_to: Vec<String>,
    /// The note of the user on this entry, for the kinds `choice`,
    /// `softwareAssumption`, `inputSelection` and
    /// `operatingConfigurations`.
    pub note: Option<UserNote>,
}

/// What an entry of the basis record is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum BasisKind {
    /// A compliance choice (architecture 22.2).
    Choice,
    /// An entry of the register of the software's assumptions
    /// (architecture 22.1).
    SoftwareAssumption,
    /// An input of the closed list of architecture 22.3.
    InputSelection,
    /// The one entry `configurations` (architecture 7).
    OperatingConfigurations,
    /// An election inside the derived cell.
    ElectedOption,
    /// An override that needs a reason.
    ElementOverride,
    /// An exclusion claim, or a trip unit stated non-adjustable.
    Exclusion,
    /// An assumption of the user (architecture 22.4).
    UserAssumption,
}

/// Who set what an entry of the basis record states.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum BasisSource {
    /// The default of the software: nothing was entered.
    SoftwareDefault,
    /// Selected or entered by the user, also where the selection equals
    /// the default.
    UserSelected,
}

/// The note of the user on an entry the software made (architecture
/// 22.4). It is printed with the software's statement, never in its place.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct UserNote {
    pub text: String,
    /// The state of the entry when the note was written.
    pub written_for: String,
    /// True when `written_for` equals the present `state` of the entry,
    /// character for character. A note that is not current is printed with
    /// what it was written for.
    pub current: bool,
    pub by: String,
    pub date: String,
}

// ---------------------------------------------------------------------------
// Not supported, exclusion
// ---------------------------------------------------------------------------

/// A reason why the arrangement of the element is outside the scope of the
/// tool (architecture 16.3).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct NotSupportedReason {
    /// Code of the table of architecture 16.3.
    pub code: NotSupportedCode,
    /// The message to the user, with the equipment named.
    pub text: String,
    /// What the user can do next.
    pub way_forward: String,
    /// Ids of the nodes concerned.
    pub related: Vec<String>,
    /// True when an override of kind `calculation` supplies what the reason
    /// left open: the element is then evaluated with the override and the
    /// reason stays in the list.
    pub lifted: bool,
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

/// An exclusion claim of Attachment 1 and its check (architecture 15).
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
    /// What was checked, with the numbers; with an override of kind
    /// `calculation` it says that the check was made with the values of
    /// the override.
    pub check_detail: String,
    /// Exclusion 3 only: the supervised element named by the claim and what
    /// the engine found for it. `None` for every other exclusion and when
    /// no element is named.
    pub supervised_element: Option<SupervisedElement>,
    /// Exclusion 3 only: true when the supervised element is `Compliant`
    /// by an override that needs its reason. The exclusion holds, and the
    /// result says on what it rests (architecture 15, rule 9).
    pub supervised_by_override: bool,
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
    /// element with status `Compliant`, by the tool or by override.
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
