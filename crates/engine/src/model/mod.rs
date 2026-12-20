//! Input data model (project file schema version 2).
//!
//! A [`Project`] is a one-line diagram (nodes joined by power and signal
//! edges), the operating configurations of the plant, the compliance choices
//! of the study, the assumptions and notes of the engineer and the study
//! metadata needed for an evidence report. What the engine calculates from
//! is entered on the diagram's components; what the engineer determines in
//! place of the tool is entered on the protective element
//! ([`ElementOverride`]). The rules that turn this data into results are in
//! `docs/architecture.md`; section numbers quoted here refer to it.
//!
//! Conventions
//! - Numeric fields carry their unit in the name: `_kv` line-to-line kV,
//!   `_mva`, `_mw`, `_mvar`, `_a` amperes, `_v` volts, `_deg` degrees, `_s`
//!   seconds, `_percent`, `_pu` per unit. A field without a unit suffix has a
//!   sibling field that states its unit (for example `pickup` and `unit`).
//! - `Option<T>` means "not entered" and is written as `null`. A value that
//!   is not entered is never replaced by a silent default: the options that
//!   need it are `missingInputs` and the field is named in the result. A
//!   compliance choice of [`StudySettings`] that is not entered takes the
//!   default of the catalogue, and the basis record then reads "default of
//!   the software" and not "selected by the engineer" (architecture 22.2).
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

/// Largest number of *members* of the relevant units of an element for
/// which the engine evaluates every combination when
/// [`Project::operating_configurations`] is empty (2^8 - 1 = 255 sets per
/// element at most).
///
/// The relevant units of an element are the generating units behind it and,
/// where it has an option with a calculated voltage, the units of that
/// calculation (architecture 7, item 3). Their members are the synchronous
/// units, one member each, and the group of all asynchronous resource
/// symbols, one member: the resources are in service or out of service
/// together (architecture 7, item 5). The bound is counted for each element,
/// never over the unit symbols of the project.
///
/// Above the bound nothing is enumerated and the engine picks no reduced
/// set of its own: the operating configurations are then a required entry,
/// every option of the element is `missingInputs` with a missing input at
/// `operatingConfigurations`, and the element is `Incomplete`
/// (architecture 7, item 6).
pub const MAX_ENUMERATED_UNITS: usize = 8;

// ---------------------------------------------------------------------------
// Project
// ---------------------------------------------------------------------------

/// A complete study: metadata, compliance choices, operating
/// configurations, the assumptions and notes of the engineer and the
/// one-line diagram.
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
    /// The compliance choices of the study (architecture 22.2), each `null`
    /// until the engineer enters it.
    #[serde(default)]
    pub study: StudySettings,
    /// Named sets of generating units that can be in service together
    /// (owner decision D2, architecture 7). Only the entered configurations
    /// are evaluated. Empty: every combination of the synchronous units is
    /// assumed possible, the asynchronous resources in or out of service
    /// together, up to [`MAX_ENUMERATED_UNITS`] members for an element.
    #[serde(default)]
    pub operating_configurations: Vec<OperatingConfiguration>,
    /// Assumptions the engineer adds to the basis record (architecture
    /// 22.4). Empty until one is entered. They change no number.
    #[serde(default)]
    pub assumptions: Vec<UserAssumption>,
    /// The engineer's wording for entries the software made in the basis
    /// record (architecture 22.4). Empty until one is entered. They change
    /// no number.
    #[serde(default)]
    pub basis_notes: Vec<BasisNote>,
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

/// The four compliance choices of the study (architecture 22.2): points
/// the standard leaves open and engineers decide differently. All are
/// study-wide; what holds for one element alone is entered as its
/// [`ElementOverride`].
///
/// Each field is `None` (`null` in the file) until the engineer enters it.
/// The default of the catalogue (`catalog().choices`) is then in effect and
/// the basis record reads "default of the software". An entered value, also
/// one equal to the default, reads "selected by the engineer". A value that
/// is not one of the enumeration does not load. The fields are in the order
/// of the catalogue.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct StudySettings {
    /// Choice `restrained-overcurrent-voltage`: which pickup of a
    /// voltage-restrained overcurrent element (51V-R) is compared with the
    /// limit. Default of the catalogue: [`RestraintEvaluation::AtFullVoltage`].
    pub restraint_evaluation: Option<RestraintEvaluation>,
    /// Choice `capability-sum`: how the capabilities of the resources and
    /// reactive devices behind an Option 5b element are added. Default of
    /// the catalogue: [`CapabilitySum::VectorAtRatedPowerFactor`].
    pub capability_sum: Option<CapabilitySum>,
    /// Choice `reactive-devices-with-synchronous`: whether static or dynamic
    /// reactive devices behind an element that has only synchronous
    /// generation behind it are part of the criterion. Default of the
    /// catalogue: [`ReactiveWithSynchronous::Exclude`].
    pub reactive_with_synchronous: Option<ReactiveWithSynchronous>,
    /// Choice `parallel-export-paths`: which generation an element on one
    /// of several paths between the GSU and the Transmission system is
    /// evaluated for. Default of the catalogue:
    /// [`ParallelExportPaths::AllConnectedGeneration`].
    pub parallel_export_paths: Option<ParallelExportPaths>,
}

/// Which 51V-R comparison decides an option (architecture 13.1). Both
/// comparisons are calculated whichever decides; when the outcome of an
/// option differs between them the Warning `choice-changes-outcome` is
/// raised on the element.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum RestraintEvaluation {
    /// The pickup setting at full restraint voltage is compared with the
    /// limit, as in the standard's worked examples. Default of the
    /// catalogue. Without the restraint data the element is evaluated like
    /// a 51 and `restraint-data-not-entered` (Info) says that the pickup at
    /// the option's voltage was not checked.
    AtFullVoltage,
    /// The pickup as reduced by the restraint characteristic at the option's
    /// voltage must exceed the limit. The more conservative option; needs
    /// the restraint characteristic and the full restraint voltage of the
    /// element.
    AtCalculatedVoltage,
}

/// Sum of the capabilities behind an Option 5b element (architecture 14.3).
/// Both sums are calculated whichever is in effect; when the outcome of the
/// option differs between them the Warning `choice-changes-outcome` is
/// raised on the element.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum CapabilitySum {
    /// The complex powers are added as in the standard's Option 5b example
    /// (Eq. 71 to 76): each resource at its rated power factor, reactive
    /// devices as Reactive Power (3470 A on that example; the standard
    /// prints 3473 A from rounded values). Default of the catalogue.
    VectorAtRatedPowerFactor,
    /// The current magnitudes are added. Never below the vector sum, so it
    /// can fail an element the vector sum passes and never the reverse
    /// (3690 A on the same example: 6.35 % above the 3470 A of the vector
    /// sum, 6.25 % above the 3473 A printed in the standard). The more
    /// conservative option.
    Arithmetic,
}

/// Reactive devices behind an element with synchronous generation only
/// (architecture 5.6). The synchronous rows of Table 1 name no reactive
/// device; the asynchronous rows include them. With an asynchronous unit in
/// service behind the element the devices are always included; that is not
/// part of the choice.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum ReactiveWithSynchronous {
    /// Literal reading of the synchronous rows: the devices are left out of
    /// the criterion and named on the element by the Info diagnostic
    /// `reactive-device-not-in-synchronous-criterion`. Default of the
    /// catalogue.
    Exclude,
    /// The rated Mvar of the devices is added as an asynchronous-type
    /// contribution (130 % of rated Mvar at zero power factor, vector sum
    /// with the synchronous criterion). The more conservative option.
    AddAt130Percent,
}

/// An element on one of several export paths: its cut does not split the
/// diagram (two generator tie lines, a closed tie between blocks;
/// architecture 5.3 and 6, rule 6).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum ParallelExportPaths {
    /// The element is evaluated for all generation connected to it without
    /// passing through the Transmission system, as with every other path
    /// out of service. Extends Table 1; never less restrictive than a
    /// share. Default of the catalogue.
    AllConnectedGeneration,
    /// The element is `NotSupported` (`parallel-paths`); the engineer names
    /// the generation or the criterion by an override.
    NotEvaluated,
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

/// An assumption the engineer adds to the basis record (architecture 22.4,
/// entry `user:<id>`). It changes no number.
///
/// `statement`, `by` and `date` are required: an assumption with one of
/// them empty raises `user-assumption-incomplete` (Warning) and is printed
/// as incomplete. A text is empty when it holds no character other than
/// white space.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct UserAssumption {
    /// Unique among the assumptions of the project (`duplicate-id`). Field
    /// paths name the assumption by it: `assumptions[<id>].statement`.
    pub id: String,
    /// Short name.
    pub title: String,
    /// The assumption, in the engineer's words. Required.
    pub statement: String,
    /// Ids of protective elements or nodes the assumption applies to.
    /// Empty: the whole study.
    pub applies_to: Vec<String>,
    /// The document it rests on.
    pub reference: String,
    /// Who made the assumption. Required.
    pub by: String,
    /// When, ISO date `YYYY-MM-DD`. Required.
    pub date: String,
}

/// The engineer's wording for an entry the software made in the basis
/// record (architecture 22.4): a justification, a plant-specific basis, a
/// disagreement. It is printed with the software's statement and never
/// replaces it; it changes no number.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct BasisNote {
    /// The key of the entry the note is written for, e.g.
    /// `choice:capability-sum`. Field paths name the note by it:
    /// `basisNotes[<entry>]`. One note per entry (`duplicate-id`).
    pub entry: String,
    /// The engineer's wording.
    pub text: String,
    /// The `state` of the entry when the note was written. The note is
    /// current while this equals the present state of the entry, character
    /// for character; otherwise it is kept, returned as not current and
    /// reported by `basis-note-stale` (Warning).
    pub written_for: String,
    /// Who wrote the note.
    pub by: String,
    /// When, ISO date `YYYY-MM-DD`.
    pub date: String,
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
/// Ids of nodes, edges, operating configurations, protective elements and
/// assumptions are opaque strings. Each must be unique among its kind across
/// the whole project (diagnostic `duplicate-id`, Error). Equal `name` tags
/// on two nodes raise `duplicate-name` (Warning).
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
