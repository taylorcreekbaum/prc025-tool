//! Output data model: what [`crate::evaluate`] returns.
//!
//! Everything the UI and the evidence report show comes from here, so the
//! numbers on screen, in the PDF and in exports are always the same numbers.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Result of evaluating a project.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Evaluation {
    pub engine_version: String,
    /// `PRC-025-2`.
    pub standard: String,
    pub summary: Summary,
    /// One entry per load-responsive element found on the diagram.
    pub elements: Vec<ElementResult>,
    /// Project- and component-level findings (missing data, topology issues,
    /// programmed-versus-installed mismatches).
    pub diagnostics: Vec<Diagnostic>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Summary {
    pub total: u32,
    pub compliant: u32,
    pub non_compliant: u32,
    pub incomplete: u32,
    pub excluded: u32,
    pub not_applicable: u32,
    pub review_required: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum Status {
    /// The setting meets the governing Table 1 option.
    Compliant,
    /// The setting does not meet the governing Table 1 option.
    NonCompliant,
    /// Not enough data to carry out any option; see `missing`.
    Incomplete,
    /// An Attachment 1 exclusion is claimed.
    Excluded,
    /// The element is outside the standard (e.g. directional toward the
    /// generator, no generation behind it, disabled).
    NotApplicable,
    /// The topology is one Table 1 does not directly address (multiple
    /// lines, multi-winding transformer). An indicative result is given but
    /// the entity must confirm by engineering analysis or simulation.
    ReviewRequired,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum Severity {
    Error,
    Warning,
    Info,
}

/// A finding tied, where possible, to a component, element and field so the
/// UI can point at it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Diagnostic {
    pub severity: Severity,
    /// Stable machine-readable code (e.g. `ct-ratio-mismatch`).
    pub code: String,
    pub message: String,
    pub node_id: Option<String>,
    pub element_id: Option<String>,
    /// Dotted field path on the node's component (e.g. `zPercent`).
    pub field: Option<String>,
}

/// Table 1 application group of an element.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum Application {
    /// Synchronous generating unit(s), incl. aggregation Elements (Options 1-3).
    SyncGenerator,
    /// Asynchronous generating unit(s), incl. aggregation Elements (Options 4-6).
    AsyncGenerator,
    /// Generator-side of the GSU, synchronous (Options 7-9).
    GsuSync,
    /// Generator-side of the GSU, asynchronous only (Options 10-12).
    GsuAsync,
    /// Generator-side of the GSU, synchronous and asynchronous combined.
    GsuHybrid,
    /// Unit auxiliary transformer high side (Options 13a, 13b).
    Uat,
    /// High side of the GSU / Elements connecting to the Transmission
    /// system, synchronous (Options 14-16).
    InterconnectionSync,
    /// High side of the GSU / connecting Elements, asynchronous only
    /// (Options 17-19).
    InterconnectionAsync,
    /// High side of the GSU / connecting Elements, combined types.
    InterconnectionHybrid,
}

/// Evaluation of one protective element.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ElementResult {
    /// Node id of the relay (or of the breaker carrying the trip unit).
    pub device_id: String,
    pub device_name: String,
    pub element_id: String,
    pub element_label: String,
    /// IEEE device function shown in reports: `21`, `50`, `51`, `51V-R`,
    /// `51V-C`, `67`, `L`, `S`, `I`.
    pub function: String,
    pub status: Status,
    /// One-sentence reason for the status.
    pub status_reason: String,
    pub application: Option<Application>,
    /// How the application was derived from the diagram.
    pub application_basis: String,
    pub location: Option<Location>,
    pub generation: Option<GenerationBehind>,
    /// The setting as entered, as the relay applies it, and as it acts on the
    /// primary circuit through the installed instrument transformers.
    pub setting: Option<SettingInterpretation>,
    /// Every Table 1 option for this application and relay type, available
    /// or not, simplest first.
    pub options: Vec<OptionResult>,
    /// Option id that determines `status` (most precise available, or the
    /// entity's elected option).
    pub governing_option: Option<String>,
    /// Exclusion claimed, if any: number, verbatim text, justification.
    pub exclusion: Option<ExclusionResult>,
    /// R-X diagram data (distance elements).
    pub rx_plot: Option<RxPlot>,
    /// Time-current data (overcurrent elements with a curve).
    pub tcc_plot: Option<TccPlot>,
    pub diagnostics: Vec<Diagnostic>,
}

/// Where the element measures.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Location {
    pub ct_id: Option<String>,
    pub ct_name: Option<String>,
    pub vt_id: Option<String>,
    pub vt_name: Option<String>,
    /// Plain-language description (e.g. "generator-side of GSU T1").
    pub description: String,
    /// Nominal voltage at the relay location, kV, if known.
    pub nominal_kv: Option<f64>,
    /// GSU transformer between the relay and the Transmission system (or
    /// between the generation and the relay for high-side relays).
    pub gsu_id: Option<String>,
    pub gsu_name: Option<String>,
}

/// Generation whose output flows through the element toward the system.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct GenerationBehind {
    pub synchronous: Vec<SyncUnitSummary>,
    pub asynchronous: Vec<AsyncUnitSummary>,
    pub reactive_devices: Vec<ReactiveSummary>,
    /// Sum of synchronous Real Power basis (reported or elected), MW.
    pub sync_mw: f64,
    /// Sum of nameplate MVA x rated pf of synchronous units, MW.
    pub sync_nameplate_mw: f64,
    /// Asynchronous aggregate MW at rated power factor.
    pub async_mw: f64,
    /// Asynchronous aggregate Mvar incl. reactive devices.
    pub async_mvar: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SyncUnitSummary {
    pub id: String,
    pub name: String,
    pub nameplate_mva: f64,
    pub rated_pf: f64,
    /// MW used as the Real Power basis.
    pub mw: f64,
    /// True when `mw` is an elected capability above the reported value.
    pub elected: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct AsyncUnitSummary {
    pub id: String,
    pub name: String,
    pub unit_mva: f64,
    pub unit_count: u32,
    pub rated_pf: f64,
    pub mw: f64,
    pub mvar: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ReactiveSummary {
    pub id: String,
    pub name: String,
    pub mvar: f64,
}

/// A setting followed from what was typed to what it means in the field.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SettingInterpretation {
    /// Quantity name (e.g. "Pickup", "Reach at MTA", "Voltage control").
    pub quantity: String,
    /// As entered, with its unit (e.g. `1.20 x CT rating`).
    pub entered: String,
    /// Value at the relay terminals (secondary A, ohms or V).
    pub relay_secondary: Option<f64>,
    pub secondary_unit: String,
    /// What the setting means in the primary circuit through the installed
    /// instrument transformers. This is the value tested for compliance.
    pub actual_primary: Option<f64>,
    /// What the relay would display as primary through its programmed ratios.
    pub programmed_primary: Option<f64>,
    pub primary_unit: String,
    /// Installed and programmed ratios used, as text (e.g. `25000:5`).
    pub installed_ct: Option<String>,
    pub programmed_ct: Option<String>,
    pub installed_vt: Option<String>,
    pub programmed_vt: Option<String>,
    /// True when a programmed ratio differs from the installed one in a way
    /// that changes the result.
    pub mismatch: bool,
    /// Conversion steps, for the report.
    pub steps: Vec<CalcStep>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum Availability {
    /// All inputs present; the option was calculated.
    Available,
    /// Inputs are missing; see `missing`.
    MissingInputs,
}

/// One Table 1 option evaluated (or explained as unavailable) for an element.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct OptionResult {
    /// Table 1 option id, e.g. `1b`. For combined generation types the ids
    /// are joined, e.g. `8a+11`.
    pub option: String,
    /// Higher = more precise within this element's alternatives.
    pub precision_rank: u8,
    pub availability: Availability,
    /// What must be entered to enable this option.
    pub missing: Vec<MissingInput>,
    /// Table 1 text, verbatim, for the report.
    pub bus_voltage_text: String,
    pub setting_criteria_text: String,
    /// Voltage used, line-to-line kV at the relay location.
    pub voltage_kv: Option<f64>,
    pub voltage_basis: String,
    /// Full calculation, in order.
    pub steps: Vec<CalcStep>,
    pub limit: Option<Limit>,
    /// Whether the setting meets this option.
    pub pass: Option<bool>,
    /// Margin to the limit as a percentage of the limit; positive = inside
    /// the allowed region.
    pub margin_percent: Option<f64>,
    pub notes: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct MissingInput {
    pub node_id: Option<String>,
    pub node_name: Option<String>,
    pub element_id: Option<String>,
    pub field: String,
    /// Plain-language description (e.g. "GSU nameplate impedance (%Z)").
    pub description: String,
}

/// One line of a calculation, ready to print.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CalcStep {
    /// Symbol being computed (e.g. `V_gen`).
    pub symbol: String,
    pub description: String,
    /// General formula in plain text (e.g. `V_gen = 0.95 x V_nom x N_GSU`).
    pub formula: String,
    /// The same formula with numbers substituted.
    pub substitution: String,
    /// Result text with unit (e.g. `20.81 kV`, `8.035 ohm at 58.7 deg`).
    pub result: String,
    pub value: Option<f64>,
    pub angle_deg: Option<f64>,
    pub unit: String,
    /// Basis in the standard (e.g. `Table 1, Option 1a`, `Attachment 1`).
    pub reference: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum LimitKind {
    /// The impedance element must not operate at the load point; for a mho
    /// this is a maximum reach at the maximum torque angle.
    MaxImpedance,
    /// The pickup must be greater than this current.
    MinPickup,
    /// The voltage control setting must be less than this voltage.
    MaxVoltage,
    /// The lower tolerance of the tripping characteristic must stay above
    /// the resource capability (Option 5b).
    CharacteristicClearance,
}

/// The limit an option produces, in every form a reader needs.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Limit {
    pub kind: LimitKind,
    /// Limit in the primary circuit (A, ohms at the load angle, or kV).
    pub primary: f64,
    pub primary_unit: String,
    /// Limit at the relay terminals through the installed ratios.
    pub secondary: Option<f64>,
    pub secondary_unit: String,
    /// Limit expressed in the unit the setting was entered in.
    pub in_setting_unit: Option<f64>,
    pub setting_unit: String,
    /// Load (transient) angle, degrees, for impedance limits.
    pub load_angle_deg: Option<f64>,
    /// For a mho: maximum allowable reach at the element's MTA, secondary ohms.
    pub max_reach_at_mta: Option<f64>,
    /// Sentence stating the criterion with the number filled in.
    pub statement: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ExclusionResult {
    pub number: u8,
    /// Verbatim Attachment 1 text of the exclusion.
    pub text: String,
    pub justification: String,
    /// Result of any check the engine can make of the claim (e.g. Exclusion 6
    /// curve test), if applicable.
    pub check: Option<String>,
}

/// Data for an R-X diagram in secondary ohms at the relay.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct RxPlot {
    /// Closed outline of the operating characteristic.
    pub characteristic: Vec<RxPoint>,
    /// Outline of the load-encroachment blocking region, if any.
    pub load_encroachment: Vec<RxPoint>,
    /// Load points with the option margin applied, one per available option.
    pub load_points: Vec<RxLoadPoint>,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct RxPoint {
    pub r: f64,
    pub x: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct RxLoadPoint {
    pub option: String,
    pub r: f64,
    pub x: f64,
    /// True when the element would operate at this point.
    pub operates: bool,
}

/// Data for a time-current plot in primary amperes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct TccPlot {
    /// Nominal tripping characteristic.
    pub curve: Vec<TccPoint>,
    /// Lower-tolerance tripping characteristic.
    pub lower_tolerance: Vec<TccPoint>,
    /// Resource capability (Option 5b), if applicable.
    pub capability: Vec<TccPoint>,
    /// Vertical markers: option limits in primary amperes.
    pub markers: Vec<TccMarker>,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct TccPoint {
    pub current_a: f64,
    pub time_s: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct TccMarker {
    pub label: String,
    pub current_a: f64,
}
