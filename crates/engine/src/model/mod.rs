//! Input data model (project file schema version 2).
//!
//! A [`Project`] is a one-line diagram (nodes joined by power and signal
//! edges), the operating configurations of the plant and the study metadata
//! needed for an evidence report. Everything the engine needs is entered on
//! the diagram's components. The rules that turn this data into results are
//! in `docs/architecture.md`; section numbers quoted here refer to it.
//!
//! Conventions
//! - Numeric fields carry their unit in the name: `_kv` line-to-line kV,
//!   `_mva`, `_mw`, `_mvar`, `_a` amperes, `_v` volts, `_deg` degrees, `_s`
//!   seconds, `_percent`, `_pu` per unit. A field without a unit suffix has a
//!   sibling field that states its unit (for example `pickup` and `unit`).
//! - `Option<T>` means "not entered". A value that is not entered is never
//!   replaced by a silent default: the options that need it are reported as
//!   `MissingInputs` and the field is named in the result.
//! - Dates are text in ISO form `YYYY-MM-DD`. The engine never reads a clock.
//! - Instrument transformer ratios on [`Ct`] / [`Vt`] are the ratios installed
//!   in the field. Ratios stored on a [`RelayInput`] are what is programmed in
//!   the relay. The two are never assumed equal.
//! - Which CT or VT feeds which relay input is stated once, by the signal
//!   edges of the diagram, and nowhere else.
//! - JSON uses camelCase keys. Enums that carry data are internally tagged
//!   with `type`; plain enums are camelCase strings. Every field is always
//!   written (nothing is skipped when empty), which is what lets the loader
//!   report keys it does not know.
//! - Fields marked "Documentation only" are printed in the report and are
//!   part of the input fingerprint but never change a calculated value.
//!   Fields marked "Display only" affect the drawing alone and are not part
//!   of the fingerprint.

mod equipment;
mod protection;

pub use equipment::*;
pub use protection::*;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Current project file schema version.
///
/// The number is raised whenever a file written by the previous version
/// would be read differently by the typed parser: a key renamed, moved or
/// removed, a value's meaning or unit changed, or a default changed. Adding
/// an optional key whose absence means "not entered" does not raise it. Each
/// raise comes with one migration step in `crate::migrate`.
pub const SCHEMA_VERSION: u32 = 2;

/// Largest number of *relevant units of an element* for which the engine
/// evaluates every combination of in-service units when
/// [`Project::operating_configurations`] is empty (2^8 - 1 = 255
/// combinations per element at most). The relevant units of an element are
/// its counted generating units behind and, where it has an option with a
/// calculated voltage, the units of that calculation (architecture 7,
/// item 3). The bound is counted for each element, never over the unit
/// symbols of the project.
///
/// Above the bound the options for which "every unit in service" is the
/// most restrictive case are evaluated for that case alone
/// (`all-units-configuration-only`); every other option is not calculated
/// (`configuration-enumeration-limit`) until operating configurations are
/// entered (architecture 7, item 6).
pub const MAX_ENUMERATED_UNITS: usize = 8;

// ---------------------------------------------------------------------------
// Project
// ---------------------------------------------------------------------------

/// A complete study: metadata, study settings, operating configurations and
/// the one-line diagram.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Project {
    pub schema_version: u32,
    /// Application that wrote the file. Documentation only; written by the
    /// shell on save, never read by the engine and not part of the
    /// fingerprint.
    #[serde(default)]
    pub saved_by: Option<SavedBy>,
    #[serde(default)]
    pub info: ProjectInfo,
    #[serde(default)]
    pub study: StudySettings,
    /// Named sets of generating units that can be in service together
    /// (owner decision D2). Empty means every combination of generating
    /// units is assumed possible, subject to [`MAX_ENUMERATED_UNITS`].
    #[serde(default)]
    pub operating_configurations: Vec<OperatingConfiguration>,
    #[serde(default)]
    pub nodes: Vec<Node>,
    #[serde(default)]
    pub edges: Vec<Edge>,
    /// Free text placed on the diagram. Display only.
    #[serde(default)]
    pub annotations: Vec<Annotation>,
}

/// Name and version of the application that wrote a project file.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct SavedBy {
    pub application: String,
    pub version: String,
}

/// Identification and sign-off data printed on the evidence report.
/// Documentation only: no field of this structure changes a calculation.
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
    /// Used in the report for every unit that has no reference of its own.
    pub capability_reference: String,
    pub document_number: String,
    pub revision: String,
    /// Study date as entered by the user (ISO `YYYY-MM-DD`).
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
    /// ISO date `YYYY-MM-DD`.
    pub date: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct RevisionEntry {
    pub revision: String,
    /// ISO date `YYYY-MM-DD`.
    pub date: String,
    pub description: String,
    pub by: String,
}

/// Study-wide calculation choices. Every choice is listed in the result as
/// an assumption with origin "user choice" (owner decision D8).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct StudySettings {
    /// How the generator bus voltage of the "b" options (1b, 2b, 7b, 8b, 9b)
    /// is obtained for a two-winding GSU. Default [`VoltageIteration::Exact`].
    pub voltage_iteration: VoltageIteration,
    /// How a voltage-restrained (51V-R) pickup is compared with the limit.
    /// Default [`RestraintEvaluation::AtFullVoltage`].
    pub restraint_evaluation: RestraintEvaluation,
    /// Treatment of static or dynamic reactive devices behind an element
    /// that has only synchronous generation behind it. Default
    /// [`ReactiveWithSynchronous::Exclude`].
    pub reactive_with_synchronous: ReactiveWithSynchronous,
    /// How the currents of several resources and reactive devices are added
    /// for the capability of Option 5b. Default
    /// [`CapabilitySum::Arithmetic`].
    pub capability_sum: CapabilitySum,
}

impl Default for StudySettings {
    fn default() -> Self {
        Self {
            voltage_iteration: VoltageIteration::Exact,
            restraint_evaluation: RestraintEvaluation::AtFullVoltage,
            reactive_with_synchronous: ReactiveWithSynchronous::Exclude,
            capability_sum: CapabilitySum::Arithmetic,
        }
    }
}

/// Sum of the capability currents behind an Option 5b element
/// (architecture 14.3). Both sums are always reported; this setting chooses
/// the one the test uses.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum CapabilitySum {
    /// The current magnitudes are added. Never below the vector sum, so it
    /// cannot pass an element the other sum fails (3690 A on the standard's
    /// Option 5b example, 6.35 % above the value printed there). Default.
    Arithmetic,
    /// The complex powers are added as in the standard's Option 5b example
    /// (Eq. 71 to 76): each resource at its rated power factor, reactive
    /// devices as Reactive Power (3470 A on that example; the standard
    /// prints 3473 A from rounded values).
    VectorAtRatedPowerFactor,
}

/// Method for the calculated generator bus voltage of a "b" option through a
/// two-winding GSU (owner decision D5, architecture 8.5).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum VoltageIteration {
    /// Closed-form solution with the complex transformer impedance. With a
    /// pure reactance it equals the fixed point of the standard's iteration
    /// (0.99961 per unit on the standard's Option 1b example). Default.
    Exact,
    /// The iteration of the standard's worked example: start at 0.95 per
    /// unit, stop when the voltage changes by less than 1 % of the previous
    /// value (0.9998 per unit on the same example). Applies only when the
    /// transformer impedance is a pure reactance; for any other impedance the
    /// exact solution is used and the result says so.
    StandardOnePercent,
}

/// Which 51V-R comparison decides pass or fail (architecture 13).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum RestraintEvaluation {
    /// The pickup setting at full restraint voltage is compared with the
    /// limit, as in the standard's worked examples. The comparison at the
    /// option's voltage is still calculated and shown; when it fails a
    /// warning `restrained-pickup-below-limit` is raised. Default.
    AtFullVoltage,
    /// The pickup as reduced by the restraint characteristic at the option's
    /// bus voltage must exceed the limit. Stricter than the standard's
    /// examples; needs the restraint characteristic and the full restraint
    /// voltage of the element.
    AtCalculatedVoltage,
}

/// Reactive devices behind an element with synchronous generation only. The
/// synchronous rows of Table 1 do not mention reactive devices; the
/// asynchronous rows include them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum ReactiveWithSynchronous {
    /// Literal reading of the synchronous rows: the devices are left out of
    /// the criterion. They are listed in the result with an information
    /// diagnostic `reactive-device-not-in-synchronous-criterion`. Default.
    Exclude,
    /// The rated Mvar of the devices is added as an asynchronous-type
    /// contribution (130 % of rated Mvar at zero power factor, vector sum
    /// with the synchronous criterion). More restrictive.
    AddAt130Percent,
}

/// A set of generating units that can be in service together (D2).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct OperatingConfiguration {
    /// Unique among the configurations of the project.
    pub id: String,
    /// Name printed in results, e.g. `2x1 combined cycle`.
    pub name: String,
    /// Node ids of the `syncGenerator` and `asyncResource` symbols that are
    /// in service. Every other generating unit is out of service and
    /// contributes neither MW nor Mvar. An `asyncResource` symbol is in or
    /// out as a whole, whatever its `unitCount`.
    pub in_service: Vec<String>,
    /// Why this configuration exists or bounds the plant's operation, e.g.
    /// `1x1 CT1+ST during CT2 outage`. Documentation only.
    pub basis: String,
}

/// Free text on the diagram. Display only.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct Annotation {
    pub id: String,
    /// Top-left corner, diagram units.
    pub x: f64,
    pub y: f64,
    pub text: String,
}

// ---------------------------------------------------------------------------
// Diagram
// ---------------------------------------------------------------------------

/// A component placed on the one-line diagram.
///
/// Ids of nodes, edges, operating configurations and protective elements are
/// opaque strings. Node ids, edge ids and element ids must each be unique
/// across the whole project (diagnostic `duplicate-id`, Error). Equal `name`
/// tags on two nodes raise `duplicate-name` (Warning).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Node {
    /// Unique, stable id.
    pub id: String,
    /// Tag shown on the diagram and in reports (e.g. `G1`, `T1`, `52-G`).
    #[serde(default)]
    pub name: String,
    /// Top-left corner of the unrotated symbol's bounding box, diagram
    /// units. Display only.
    #[serde(default)]
    pub x: f64,
    /// See `x`. Display only.
    #[serde(default)]
    pub y: f64,
    /// Rotation about the symbol centre, clockwise, degrees: 0, 90, 180 or
    /// 270. Display only. A file may hold any number of degrees:
    /// `load_project` brings it to the nearest quarter turn and never fails
    /// on it (architecture 20.2).
    #[serde(default)]
    pub rotation: u16,
    /// Bus length in diagram units (buses only). Display only.
    #[serde(default)]
    pub size: Option<f64>,
    /// Documentation only.
    #[serde(default)]
    pub notes: String,
    pub component: Component,
}

/// A connection between two ports. Edges are undirected: `from` and `to` can
/// be exchanged without changing the meaning. Any port accepts any number of
/// edges. All power ports joined by power edges form one electrical node.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Edge {
    pub id: String,
    /// Must equal the kind of both ports (diagnostic `edge-kind-mismatch`).
    pub kind: EdgeKind,
    pub from: PortRef,
    pub to: PortRef,
    /// Intermediate points of the drawn wire, in order from `from` to `to`.
    /// Display only.
    #[serde(default)]
    pub waypoints: Vec<DiagramPoint>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum EdgeKind {
    /// Primary power circuit.
    Power,
    /// Secondary wiring from a CT or VT secondary (`s`) to a relay input.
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

/// A point in diagram units.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct DiagramPoint {
    pub x: f64,
    pub y: f64,
}

/// Component data.
///
/// Ports (power unless noted):
/// - `bus`: any port name (`p0`, `p1`, ...); the names are opaque and all are
///   the same electrical node
/// - `grid`, `reactiveDevice`, `load`: `t`
/// - `syncGenerator`, `asyncResource`: `t` (line terminals) and `n` (neutral
///   end of the winding). A CT in series with `n` measures that unit only.
/// - `transformer2W`: `hv`, `lv`
/// - `transformer3W`: `w1`, `w2`, `w3`
/// - `line`, `breaker`: `a`, `b`
/// - `ct`: `a`, `b` in series with the power circuit; `s` signal
/// - `vt`: `p` tapped on the power circuit; `s` signal
/// - `relay`: one signal port per [`RelayInput`], the port name being the
///   input id. A relay as created has the inputs `i` (current) and `v`
///   (voltage).
///
/// A CT or VT secondary may feed any number of relay inputs. Several CT
/// secondaries wired to one current input are summed by the relay.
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
    #[serde(rename = "transformer2W")]
    Transformer2W(Transformer2W),
    #[serde(rename = "transformer3W")]
    Transformer3W(Transformer3W),
    Line(Line),
    Breaker(Breaker),
    Ct(Ct),
    Vt(Vt),
    Relay(Relay),
}
