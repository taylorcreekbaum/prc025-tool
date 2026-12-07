//! Input data model.
//!
//! A [`Project`] is a one-line diagram (nodes joined by power and signal
//! edges) plus the study metadata needed for an evidence report. Everything
//! the engine needs is entered on the diagram's components; the engine derives
//! each relay element's application, the generation behind it and the Table 1
//! options that can be carried out from the data that is present.
//!
//! Conventions
//! - Numeric fields carry their unit in the name (`_kv` line-to-line kV,
//!   `_mva`, `_mw`, `_mvar`, `_a` amperes, `_v` volts, `_deg` degrees).
//! - `Option<f64>` means "not entered". Missing data never causes a failure:
//!   it makes the options that need it unavailable and produces a diagnostic
//!   that names the component and field.
//! - Instrument transformer ratios on [`Ct`] / [`Vt`] are the ratios actually
//!   installed in the field. Ratios stored in [`ProgrammedConfig`] are what is
//!   programmed in the relay. The two are never assumed equal.
//! - JSON uses camelCase keys; enums are internally tagged with `type`.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Current project file schema version.
pub const SCHEMA_VERSION: u32 = 1;

// ---------------------------------------------------------------------------
// Project
// ---------------------------------------------------------------------------

/// A complete study: metadata, study settings and the one-line diagram.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Project {
    pub schema_version: u32,
    #[serde(default)]
    pub info: ProjectInfo,
    #[serde(default)]
    pub study: StudySettings,
    #[serde(default)]
    pub nodes: Vec<Node>,
    #[serde(default)]
    pub edges: Vec<Edge>,
}

/// Identification and sign-off data printed on the evidence report.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct ProjectInfo {
    /// Generating facility / plant name.
    pub facility_name: String,
    /// Registered entity name.
    pub entity_name: String,
    /// NERC Compliance Registry id of the entity (e.g. `NCR00000`).
    pub ncr_id: String,
    /// Functions under which the entity applies the relays in this study.
    pub functions: Vec<FunctionalEntity>,
    /// Regional Entity (e.g. SERC, WECC, RF, MRO, NPCC, Texas RE).
    pub region: String,
    /// Transmission Planner the capabilities were reported to.
    pub transmission_planner: String,
    /// Reference for the reported capabilities (document, submission, date).
    pub capability_reference: String,
    pub document_number: String,
    pub revision: String,
    /// Study date as entered by the user (ISO `YYYY-MM-DD`). The engine never
    /// reads the system clock.
    pub study_date: String,
    pub prepared_by: Signatory,
    pub reviewed_by: Signatory,
    pub approved_by: Signatory,
    pub revision_history: Vec<RevisionEntry>,
    pub notes: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum FunctionalEntity {
    GeneratorOwner,
    TransmissionOwner,
    DistributionProvider,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct Signatory {
    pub name: String,
    pub title: String,
    pub date: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct RevisionEntry {
    pub revision: String,
    pub date: String,
    pub description: String,
    pub by: String,
}

/// Study-wide calculation choices.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct StudySettings {
    /// How the generator bus voltage iteration of the "b" options is ended.
    pub voltage_iteration: VoltageIteration,
    /// How a voltage-restrained (51V-R) pickup is compared with the limit.
    pub restraint_evaluation: RestraintEvaluation,
}

impl Default for StudySettings {
    fn default() -> Self {
        Self {
            voltage_iteration: VoltageIteration::Converged,
            restraint_evaluation: RestraintEvaluation::AtCalculatedVoltage,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum VoltageIteration {
    /// Iterate to numerical convergence (1e-9 per unit). Default.
    Converged,
    /// Stop when successive iterations differ by less than 1 %, starting from
    /// 0.95 per unit, exactly as the standard's worked example does.
    StandardOnePercent,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum RestraintEvaluation {
    /// Compare the pickup as reduced by the restraint characteristic at the
    /// option's bus voltage (the relay's real sensitivity under the stressed
    /// condition). Default; the more demanding reading.
    AtCalculatedVoltage,
    /// Compare the pickup setting at 100 % restraint voltage.
    AtFullVoltage,
}

// ---------------------------------------------------------------------------
// Diagram
// ---------------------------------------------------------------------------

/// A component placed on the one-line diagram.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Node {
    /// Unique, stable id.
    pub id: String,
    /// Tag shown on the diagram and in reports (e.g. `G1`, `T1`, `52-G`).
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub x: f64,
    #[serde(default)]
    pub y: f64,
    /// Rotation in degrees: 0, 90, 180 or 270.
    #[serde(default)]
    pub rotation: u16,
    /// Bus length in diagram units (buses only).
    #[serde(default)]
    pub size: Option<f64>,
    #[serde(default)]
    pub notes: String,
    pub component: Component,
}

/// A connection between two ports.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Edge {
    pub id: String,
    pub kind: EdgeKind,
    pub from: PortRef,
    pub to: PortRef,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum EdgeKind {
    /// Primary power circuit.
    Power,
    /// Secondary wiring from a CT or VT to a relay.
    Signal,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PortRef {
    pub node: String,
    /// Port name; see [`Component`] for the ports each component has.
    pub port: String,
}

/// Component data.
///
/// Ports (power unless noted):
/// - `bus`: any port name (`p0`, `p1`, ...) - all are the same electrical node
/// - `grid`, `syncGenerator`, `asyncResource`, `reactiveDevice`, `load`: `t`
/// - `transformer2W`: `hv`, `lv`
/// - `transformer3W`: `w1` (highest voltage), `w2`, `w3`
/// - `line`, `breaker`: `a`, `b`
/// - `ct`: `a`, `b` in series with the power circuit; `s` signal
/// - `vt`: `p` power; `s` signal
/// - `relay`: `i` and `v` signal inputs (any number of CTs / VTs may be wired)
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "camelCase")]
#[ts(export)]
pub enum Component {
    Bus(Bus),
    Grid(Grid),
    SyncGenerator(SyncGenerator),
    AsyncResource(AsyncResource),
    ReactiveDevice(ReactiveDevice),
    Load(Load),
    Transformer2W(Transformer2W),
    Transformer3W(Transformer3W),
    Line(Line),
    Breaker(Breaker),
    Ct(Ct),
    Vt(Vt),
    Relay(Relay),
}

// ---------------------------------------------------------------------------
// Primary equipment
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct Bus {
    /// System nominal voltage of this bus, line-to-line kV.
    pub nominal_kv: Option<f64>,
}

/// The Transmission system (the boundary of the plant). At least one is
/// required; "toward the Transmission system" means toward a grid node.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct Grid {
    /// Nominal voltage at the connection, used when no bus supplies one.
    pub nominal_kv: Option<f64>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct SyncGenerator {
    /// Nameplate MVA rating at rated power factor.
    pub nameplate_mva: Option<f64>,
    /// Rated power factor (0-1).
    pub rated_pf: Option<f64>,
    /// Rated terminal voltage, line-to-line kV.
    pub rated_kv: Option<f64>,
    /// Maximum gross Real Power capability reported to the Transmission
    /// Planner, MW. If seasonal capabilities differ, the maximum.
    pub gross_mw_reported: Option<f64>,
    /// A capability higher than the reported one that the owner elects to
    /// base settings on (Attachment 1 allows this). Must be >= reported.
    pub elected_mw: Option<f64>,
    /// Field-forcing simulation result at the generator terminals, enabling
    /// the simulation ("c") options for relays that see only this unit's bus.
    pub field_forcing: Option<SimulationResult>,
}

/// Result of a dynamic simulation of field-forcing, as Table 1 defines it.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct SimulationResult {
    /// Highest Reactive Power achieved during field-forcing, Mvar, at the
    /// location the result is attached to.
    pub max_mvar: Option<f64>,
    /// Voltage coincident with that Reactive Power at the same location,
    /// line-to-line kV.
    pub coincident_kv: Option<f64>,
    /// Study reference (report number, case, date) printed as evidence.
    pub reference: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct AsyncResource {
    pub technology: AsyncTechnology,
    /// Nameplate MVA of one unit at rated power factor.
    pub unit_mva: Option<f64>,
    /// Number of identical units represented by this symbol.
    pub unit_count: u32,
    /// Rated power factor of the unit (0-1).
    pub rated_pf: Option<f64>,
    /// Rated terminal voltage, line-to-line kV.
    pub rated_kv: Option<f64>,
    /// Aggregate capability reported to the Transmission Planner that the
    /// owner elects to use instead of the nameplate-derived values. Must not
    /// be lower than the nameplate-derived capability.
    pub elected_mw: Option<f64>,
    pub elected_mvar: Option<f64>,
    /// Resource current capability versus time for Option 5b, as multiples of
    /// the current at nameplate MVA and the Table 1 bus voltage. Empty means a
    /// flat 1.0 at all times.
    pub capability_curve: Vec<CurvePoint>,
}

impl Default for AsyncResource {
    fn default() -> Self {
        Self {
            technology: AsyncTechnology::SolarPv,
            unit_mva: None,
            unit_count: 1,
            rated_pf: None,
            rated_kv: None,
            elected_mw: None,
            elected_mvar: None,
            capability_curve: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum AsyncTechnology {
    WindType1,
    WindType2,
    WindType3,
    WindType4,
    SolarPv,
    BatteryStorage,
    Other,
}

/// A point on a time-current curve.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct CurvePoint {
    pub time_s: f64,
    /// Current as a multiple of the curve's stated base.
    pub multiple: f64,
}

/// Static or dynamic reactive power device (capacitor bank, SVC, STATCOM...).
/// Its Mvar is included in the asynchronous aggregate of every relay it
/// contributes power flow through, as Table 1 requires.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct ReactiveDevice {
    pub kind: ReactiveKind,
    /// Maximum Mvar output (capacitive, i.e. Mvar supplied).
    pub rated_mvar: Option<f64>,
}

impl Default for ReactiveDevice {
    fn default() -> Self {
        Self { kind: ReactiveKind::CapacitorBank, rated_mvar: None }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum ReactiveKind {
    CapacitorBank,
    Svc,
    Statcom,
    SynchronousCondenser,
    Other,
}

/// Plant or auxiliary load. Never subtracted from generation (conservative).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct Load {
    pub mva: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct Transformer2W {
    pub role: TransformerRole,
    /// MVA base of the nameplate impedance.
    pub base_mva: Option<f64>,
    /// Maximum nameplate MVA rating (highest cooling stage).
    pub max_mva: Option<f64>,
    /// Rated high-voltage winding voltage at the nominal tap, kV.
    pub hv_kv: Option<f64>,
    /// Rated low-voltage winding voltage at the nominal tap, kV.
    pub lv_kv: Option<f64>,
    pub tap: TapChanger,
    /// Nameplate impedance at the nominal turns ratio, percent on `base_mva`.
    pub z_percent: Option<f64>,
    /// X/R ratio. When absent the impedance is treated as pure reactance,
    /// as the standard's examples do.
    pub x_over_r: Option<f64>,
    /// Vector group (e.g. `YNd1`). Informational.
    pub vector_group: String,
    /// Measured loading for Option 13b (unit auxiliary transformers only).
    pub uat_measurement: Option<UatMeasurement>,
}

impl Default for Transformer2W {
    fn default() -> Self {
        Self {
            role: TransformerRole::Gsu,
            base_mva: None,
            max_mva: None,
            hv_kv: None,
            lv_kv: None,
            tap: TapChanger::default(),
            z_percent: None,
            x_over_r: None,
            vector_group: String::new(),
            uat_measurement: None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum TransformerRole {
    /// Generator step-up transformer (the step-up to the voltage of the
    /// Elements that connect the plant to the Transmission system).
    Gsu,
    /// Unit auxiliary transformer supplying overall auxiliary power needed to
    /// keep the generating unit(s) online.
    Uat,
    /// Step-up transformer inside the aggregation (collector) system of
    /// dispersed power producing resources (pad-mount / feeder transformer).
    Collector,
    /// Any other transformer (station service not needed to keep units online,
    /// excitation, etc.). Relays on it are outside the standard.
    Other,
}

/// Tap changer data, used for the turns ratio as Attachment 1 requires.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct TapChanger {
    pub kind: TapKind,
    /// Winding the taps are on.
    pub side: WindingSide,
    /// De-energized tap changer: voltage of the tap actually in service, kV.
    /// When absent the nominal winding voltage is used.
    pub in_service_kv: Option<f64>,
    /// Load tap changer range, kV of the tapped winding.
    pub min_kv: Option<f64>,
    pub max_kv: Option<f64>,
}

impl Default for TapChanger {
    fn default() -> Self {
        Self { kind: TapKind::Detc, side: WindingSide::Hv, in_service_kv: None, min_kv: None, max_kv: None }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum TapKind {
    /// Fixed ratio or de-energized tap changer: the in-service tap is used.
    Detc,
    /// Load tap changer: the tap giving the lowest generator bus voltage is used.
    Ltc,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum WindingSide {
    Hv,
    Lv,
}

/// Measured unit auxiliary transformer loading (Option 13b).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct UatMeasurement {
    /// Measured high-side current with the generator at its maximum gross MW
    /// capability reported to the Transmission Planner, primary amperes.
    pub current_a: Option<f64>,
    /// Bus voltage coincident with the measurement, line-to-line kV.
    pub bus_kv: Option<f64>,
    /// Generator gross MW at the time of the measurement.
    pub generator_mw: Option<f64>,
    /// Source of the measurement (historian tag, test report, date).
    pub reference: String,
}

/// Three-winding transformer. Table 1 does not directly address this
/// topology; relays whose path crosses one are evaluated with the turns-ratio
/// ("a") methods only and flagged for engineering review.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct Transformer3W {
    pub role: TransformerRole,
    /// Winding voltages in service, kV (`w1` highest).
    pub w1_kv: Option<f64>,
    pub w2_kv: Option<f64>,
    pub w3_kv: Option<f64>,
    pub max_mva: Option<f64>,
}

impl Default for Transformer3W {
    fn default() -> Self {
        Self { role: TransformerRole::Gsu, w1_kv: None, w2_kv: None, w3_kv: None, max_mva: None }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct Line {
    /// Line nominal voltage, kV. Used when the terminals have no bus voltage.
    pub nominal_kv: Option<f64>,
    /// True when the line is used exclusively to export energy directly from
    /// the generating unit or plant (it may also supply plant loads).
    pub export_only: bool,
    pub length: String,
}

impl Default for Line {
    fn default() -> Self {
        Self { nominal_kv: None, export_only: true, length: String::new() }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct Breaker {
    /// Normally open devices do not connect their two sides.
    pub normally_open: bool,
    /// Integral low-voltage trip unit (L / S / I) with adjustable settings.
    /// The breaker's current sensor plays the role of the CT.
    pub trip_unit: Option<TripUnit>,
}

/// Low-voltage breaker trip unit. Its elements are evaluated like relay
/// elements at the breaker's location.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct TripUnit {
    pub manufacturer: String,
    pub model: String,
    pub settings_reference: String,
    /// Installed current sensor rating, primary amperes.
    pub sensor_a: Option<f64>,
    /// Installed rating plug, primary amperes (defaults to the sensor rating).
    pub plug_a: Option<f64>,
    /// True when the device has no adjustable settings (Exclusion 8).
    pub non_adjustable: bool,
    pub elements: Vec<ProtectionElement>,
}

// ---------------------------------------------------------------------------
// Instrument transformers (as installed)
// ---------------------------------------------------------------------------

/// Current transformer as installed. `a`/`b` are in series with the circuit.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct Ct {
    /// Connected (in-service tap) primary rating, amperes.
    pub primary_a: Option<f64>,
    /// Secondary rating, amperes (5 or 1).
    pub secondary_a: Option<f64>,
    pub connection: CtConnection,
    /// Where the installed ratio comes from.
    pub basis: RatioBasis,
}

impl Default for Ct {
    fn default() -> Self {
        Self { primary_a: None, secondary_a: Some(5.0), connection: CtConnection::Wye, basis: RatioBasis::default() }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum CtConnection {
    Wye,
    /// Delta-connected CT secondaries: the relay sees sqrt(3) times the
    /// secondary line current for balanced load.
    Delta,
}

/// Voltage transformer as installed. The ratio applies equally to
/// line-to-line and line-to-neutral quantities.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct Vt {
    /// Ratio numerator (e.g. 200 for 200:1, or 24000 for 24000:120).
    pub ratio_primary: Option<f64>,
    /// Ratio denominator (e.g. 1, or 120).
    pub ratio_secondary: Option<f64>,
    pub connection: VtConnection,
    pub basis: RatioBasis,
}

impl Default for Vt {
    fn default() -> Self {
        Self { ratio_primary: None, ratio_secondary: Some(1.0), connection: VtConnection::Wye, basis: RatioBasis::default() }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum VtConnection {
    Wye,
    OpenDelta,
}

/// Provenance of an installed instrument transformer ratio.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct RatioBasis {
    pub source: RatioSource,
    /// Drawing number, nameplate photo, test report, date.
    pub reference: String,
}

impl Default for RatioBasis {
    fn default() -> Self {
        Self { source: RatioSource::Unverified, reference: String::new() }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum RatioSource {
    /// Not yet confirmed against the field; reported as a caution.
    Unverified,
    Drawing,
    Nameplate,
    /// Confirmed by test or inspection (ratio test, commissioning record).
    FieldVerified,
}

// ---------------------------------------------------------------------------
// Relays and elements
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct Relay {
    pub manufacturer: String,
    pub model: String,
    /// Id of the vendor preset the unit conventions were taken from
    /// (`generic`, `sel`, `ge-ur`, `ge-sr`, `beckwith`). Informational.
    pub preset: String,
    /// Settings file / setting sheet revision and date ("as-left" evidence).
    pub settings_reference: String,
    /// Values programmed in the relay that scale its settings.
    pub programmed: ProgrammedConfig,
    pub elements: Vec<ProtectionElement>,
}

/// Scaling values as programmed in the relay (or trip unit). These are what
/// the device believes; they are compared with the installed [`Ct`] / [`Vt`].
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct ProgrammedConfig {
    /// CT primary rating as programmed, amperes.
    pub ct_primary_a: Option<f64>,
    /// CT secondary rating as programmed, amperes.
    pub ct_secondary_a: Option<f64>,
    /// VT ratio as programmed (x:1).
    pub vt_ratio: Option<f64>,
    /// Relay nominal (rated) secondary current, amperes (1 or 5).
    pub nominal_current_a: Option<f64>,
    /// Nominal secondary voltage as programmed, volts.
    pub nominal_voltage_v: Option<f64>,
    /// Whether `nominal_voltage_v` is line-to-line or line-to-neutral.
    pub nominal_voltage_basis: VoltageBasis,
    /// MVA base programmed for per-unit settings (machine or system base).
    pub base_mva: Option<f64>,
    /// kV base programmed for per-unit settings.
    pub base_kv: Option<f64>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum VoltageBasis {
    #[default]
    LineToLine,
    LineToNeutral,
}

/// One load-responsive protective element of a relay or trip unit.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ProtectionElement {
    pub id: String,
    /// Element name as the relay calls it (e.g. `21P Zone 2`, `51V`, `50P1`).
    #[serde(default)]
    pub label: String,
    #[serde(default = "default_true")]
    pub enabled: bool,
    pub function: ElementFunction,
    /// CT node this element measures. `None` = the only CT wired to the relay.
    #[serde(default)]
    pub ct: Option<String>,
    /// VT node this element measures. `None` = the only VT wired to the relay.
    #[serde(default)]
    pub vt: Option<String>,
    #[serde(default)]
    pub direction: Direction,
    #[serde(default)]
    pub scheme: SchemeRole,
    /// The Element the relay is applied on. `auto` derives it from topology.
    #[serde(default)]
    pub applied_on: AppliedOn,
    /// For unit auxiliary transformer relays: operation trips the associated
    /// generator (immediately or consequentially).
    #[serde(default = "default_true")]
    pub trips_generator: bool,
    /// A claimed Attachment 1 exclusion, with its justification.
    #[serde(default)]
    pub exclusion: Option<ExclusionClaim>,
    /// Table 1 option the entity elects to document (e.g. `1a`). `None` =
    /// the most precise option the entered data supports.
    #[serde(default)]
    pub option_override: Option<String>,
    /// Simulation result at this relay's location, enabling the simulation
    /// options (overrides generator-level results).
    #[serde(default)]
    pub simulation: Option<SimulationResult>,
    /// Pickup tolerance of the element, percent (used by Option 5b).
    #[serde(default)]
    pub tolerance_percent: Option<f64>,
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum Direction {
    /// Responds to current in either direction (50, 51, 51V).
    #[default]
    NonDirectional,
    /// Directional toward the Transmission system.
    TowardTransmission,
    /// Directional toward the generator; not affected by generator output.
    TowardGeneration,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum SchemeRole {
    /// Trips on its own.
    #[default]
    Standalone,
    /// Supervisory (fault detector) element of a current-based
    /// communication-assisted scheme that can trip for loss of communications.
    CommSchemeSupervisorTripsOnLoss,
    /// Supervisory element of a communication-assisted scheme that cannot
    /// trip for loss of communications (not load-responsive on its own).
    CommSchemeSupervisorNoTripOnLoss,
    /// Phase fault detector supervising a phase distance element (Exclusion 3
    /// applies when that distance element meets the standard).
    DistanceSupervisor,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum AppliedOn {
    #[default]
    Auto,
    GeneratingUnit,
    Gsu,
    Interconnection,
    Uat,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct ExclusionClaim {
    /// Attachment 1 exclusion number, 1-8.
    pub number: u8,
    pub justification: String,
}

/// Element type with its settings.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "camelCase")]
#[ts(export)]
pub enum ElementFunction {
    /// Phase distance (21).
    Distance(DistanceSettings),
    /// Phase overcurrent: 50, 51, 67, or a trip unit L / S / I stage.
    Overcurrent(OvercurrentSettings),
    /// Voltage-restrained phase time overcurrent (51V-R).
    VoltageRestrained(VoltageRestrainedSettings),
    /// Voltage-controlled phase time overcurrent (51V-C).
    VoltageControlled(VoltageControlledSettings),
}

// --- distance ---------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct DistanceSettings {
    pub shape: DistanceShape,
    /// Forward reach along the characteristic angle.
    pub reach: Option<f64>,
    /// Reverse offset (offset mho); 0 or absent for a self-polarized mho.
    pub reverse_offset: Option<f64>,
    /// Resistive reach (quadrilateral only), same unit as `reach`.
    pub resistive_reach: Option<f64>,
    pub unit: ImpedanceUnit,
    /// Maximum torque angle / characteristic (line) angle, degrees.
    pub mta_deg: Option<f64>,
    /// Lens characteristic angle, degrees (90 = circle, >90 = lens).
    pub lens_angle_deg: Option<f64>,
    pub load_encroachment: Option<LoadEncroachment>,
    pub blinders: Option<Blinders>,
}

impl Default for DistanceSettings {
    fn default() -> Self {
        Self {
            shape: DistanceShape::Mho,
            reach: None,
            reverse_offset: None,
            resistive_reach: None,
            unit: ImpedanceUnit::SecondaryOhms,
            mta_deg: None,
            lens_angle_deg: None,
            load_encroachment: None,
            blinders: None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum DistanceShape {
    /// Mho circle through the origin (or offset by `reverse_offset`).
    Mho,
    /// Lens formed by two circular arcs on the reach chord.
    Lens,
    /// Quadrilateral: reactance line at `reach`, resistive blinders at
    /// `resistive_reach` parallel to the characteristic angle.
    Quadrilateral,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum ImpedanceUnit {
    SecondaryOhms,
    /// Primary ohms; the relay scales with its programmed CT and VT ratios.
    PrimaryOhms,
    /// Per unit on the programmed MVA and kV base.
    PerUnit,
    /// Percent on the programmed MVA and kV base.
    Percent,
}

/// Load-encroachment blocking: the distance element is blocked while the
/// measured impedance magnitude exceeds `reach` and its angle lies between
/// `negative_angle_deg` and `positive_angle_deg` (forward load region).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct LoadEncroachment {
    /// Minimum load impedance magnitude of the blocking region, in the
    /// distance element's `unit`.
    pub reach: Option<f64>,
    pub positive_angle_deg: Option<f64>,
    pub negative_angle_deg: Option<f64>,
}

/// Blinders: two lines parallel to `angle_deg`, each `resistive_reach` from
/// the origin; the element can operate only between them.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct Blinders {
    /// Perpendicular distance from the origin, in the distance element's `unit`.
    pub resistive_reach: Option<f64>,
    pub angle_deg: Option<f64>,
}

// --- overcurrent ------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct OvercurrentSettings {
    pub kind: OvercurrentKind,
    pub pickup: Option<f64>,
    pub unit: CurrentUnit,
    /// Time characteristic. Needed for Option 5b and to substantiate
    /// Exclusions 6 and 7; otherwise informational.
    pub curve: Option<TimeCurve>,
}

impl Default for OvercurrentSettings {
    fn default() -> Self {
        Self { kind: OvercurrentKind::Time51, pickup: None, unit: CurrentUnit::SecondaryAmps, curve: None }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum OvercurrentKind {
    /// Instantaneous / definite-time phase overcurrent (50).
    Instantaneous50,
    /// Phase time overcurrent (51).
    Time51,
    /// Phase directional instantaneous overcurrent (67).
    DirectionalInstantaneous67,
    /// Phase directional time overcurrent (67).
    DirectionalTime67,
    /// Trip unit long-time stage (L).
    TripUnitLongTime,
    /// Trip unit short-time stage (S).
    TripUnitShortTime,
    /// Trip unit instantaneous stage (I).
    TripUnitInstantaneous,
}

/// How a current pickup is entered. The engine converts every form to the
/// current that actually flows in the primary circuit at pickup, using the
/// installed CT ratio for the secondary-to-primary step.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum CurrentUnit {
    /// Amperes at the relay terminals.
    SecondaryAmps,
    /// Primary amperes; the relay divides by its programmed CT ratio.
    PrimaryAmps,
    /// Multiple of the CT rating (per unit of the programmed CT primary,
    /// equivalently of the programmed CT secondary at the relay terminals).
    MultipleOfCtRating,
    /// Multiple of the relay nominal secondary current.
    MultipleOfNominal,
    /// Per unit of the base current from the programmed MVA and kV base,
    /// which the relay refers to its terminals with the programmed CT ratio.
    PerUnitOfBase,
    /// Trip units: multiple of the sensor rating (In).
    MultipleOfSensor,
    /// Trip units: multiple of the rating plug.
    MultipleOfPlug,
    /// Trip units: multiple of the long-time pickup (Ir) of the same device.
    MultipleOfLongTimePickup,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct TimeCurve {
    pub family: CurveFamily,
    /// Time dial / time multiplier.
    pub time_dial: Option<f64>,
    /// Definite time delay, seconds (definite-time family, or added delay).
    pub definite_time_s: Option<f64>,
    /// User-defined curve (multiple of pickup versus seconds).
    pub points: Vec<CurvePoint>,
}

impl Default for TimeCurve {
    fn default() -> Self {
        Self { family: CurveFamily::IeeeVeryInverse, time_dial: None, definite_time_s: None, points: Vec::new() }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum CurveFamily {
    DefiniteTime,
    IeeeModeratelyInverse,
    IeeeVeryInverse,
    IeeeExtremelyInverse,
    IecStandardInverse,
    IecVeryInverse,
    IecExtremelyInverse,
    /// Trip unit I2t long-time characteristic.
    I2t,
    Custom,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct VoltageRestrainedSettings {
    /// Pickup at 100 % restraint voltage.
    pub pickup: Option<f64>,
    pub unit: CurrentUnit,
    /// Voltage at which the pickup equals the setting. `None` = the relay's
    /// programmed nominal voltage.
    pub full_restraint_voltage: Option<f64>,
    pub voltage_unit: VoltageUnit,
    /// Lowest pickup multiplier of the restraint characteristic (typically
    /// 0.25); the pickup varies linearly with voltage above it.
    pub minimum_multiplier: Option<f64>,
    pub curve: Option<TimeCurve>,
}

impl Default for VoltageRestrainedSettings {
    fn default() -> Self {
        Self {
            pickup: None,
            unit: CurrentUnit::SecondaryAmps,
            full_restraint_voltage: None,
            voltage_unit: VoltageUnit::SecondaryVoltsLineToLine,
            minimum_multiplier: Some(0.25),
            curve: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct VoltageControlledSettings {
    /// Current pickup (informational: Options 3 and 6 test the voltage only).
    pub pickup: Option<f64>,
    pub unit: CurrentUnit,
    /// Voltage below which the overcurrent element is enabled.
    pub control_voltage: Option<f64>,
    pub voltage_unit: VoltageUnit,
    pub curve: Option<TimeCurve>,
}

impl Default for VoltageControlledSettings {
    fn default() -> Self {
        Self {
            pickup: None,
            unit: CurrentUnit::SecondaryAmps,
            control_voltage: None,
            voltage_unit: VoltageUnit::SecondaryVoltsLineToLine,
            curve: None,
        }
    }
}

/// How a voltage setting is entered. Converted to primary line-to-line kV
/// with the installed VT ratio for the secondary-to-primary step.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum VoltageUnit {
    SecondaryVoltsLineToLine,
    SecondaryVoltsLineToNeutral,
    /// Primary line-to-line kV; the relay divides by its programmed VT ratio.
    PrimaryKvLineToLine,
    /// Per unit of the programmed nominal secondary voltage.
    PerUnitOfNominal,
    /// Percent of the programmed nominal secondary voltage.
    PercentOfNominal,
}
