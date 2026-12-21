//! PRC-025-2 generator relay loadability calculation engine.
//!
//! Pure functions over a [`model::Project`]: no I/O, no clock, no global
//! state. The same code runs natively in the desktop shell and as
//! WebAssembly in the browser build. Everything that crosses the boundary is
//! JSON-serialisable.
//!
//! Entry points
//! - [`new_project`], [`default_components`], [`default_elements`],
//!   [`example_projects`], [`catalog`]: templates and reference data.
//! - [`load_project`]: read a project file, migrating older schema versions
//!   and reporting unknown keys. [`parse_project`] and
//!   [`normalize_project_json`] are the same without the report.
//! - [`evaluate`]: project in, [`result::Evaluation`] out. The calculation
//!   is not implemented in this build: the evaluation holds no element
//!   result. It holds what needs no calculation: the snapshot of the
//!   project, the fingerprint and the basis record of the study with the
//!   choices in effect, the assumptions and the notes of the engineer.
//! - [`study_fingerprint`]: fingerprint of the study data of a project.
//! - [`engineering_basis_markdown`]: the register of the engineering
//!   assumptions and compliance choices, `docs/engineering-basis.md`, rendered
//!   from the catalogue.
//!
//! The rules are in `docs/architecture.md`.

pub mod basis_doc;
mod basis_record;
pub mod catalog;
mod catalog_basis;
mod fingerprint;
pub mod migrate;
pub mod model;
pub mod result;
mod table1_text;

#[cfg(test)]
mod tests;

use model::Project;
use result::{ConfigurationBasis, Diagnostic, Evaluation, Severity, Summary};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

pub use basis_doc::engineering_basis_markdown;
pub use catalog::{assumptions_register, catalog, default_elements};
pub use fingerprint::study_fingerprint;
pub use migrate::{load_project, LoadWarning, LoadedProject};

/// Engine version string.
pub fn version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

/// Standard this engine evaluates against.
pub const STANDARD: &str = "PRC-025-2";

/// Errors of the JSON entry points. [`evaluate`] itself never fails.
#[derive(Debug, thiserror::Error)]
pub enum EngineError {
    #[error("the project file could not be read: {0}")]
    InvalidProject(String),
    #[error("the project file was written by a newer version of this tool (file format {found}, this version reads up to {supported})")]
    UnsupportedSchema { found: u32, supported: u32 },
    #[error("the result could not be serialised: {0}")]
    Serialize(String),
}

/// A built-in example project.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ExampleProject {
    pub id: String,
    pub title: String,
    pub description: String,
    pub project: Project,
}

/// An empty project at the current schema version.
pub fn new_project() -> Project {
    Project {
        schema_version: model::SCHEMA_VERSION,
        saved_by: None,
        info: Default::default(),
        study: Default::default(),
        operating_configurations: Vec::new(),
        assumptions: Vec::new(),
        basis_notes: Vec::new(),
        nodes: Vec::new(),
        edges: Vec::new(),
        annotations: Vec::new(),
    }
}

/// One default-valued component of every kind, in palette order. The UI uses
/// these as templates when a component is dropped on the diagram, so defaults
/// are defined once, here. No default can produce a pass: every value a
/// calculation needs starts as "not entered".
pub fn default_components() -> Vec<model::Component> {
    use model::Component as C;
    vec![
        C::Bus(Default::default()),
        C::Grid(Default::default()),
        C::SyncGenerator(Default::default()),
        C::AsyncResource(Default::default()),
        C::ReactiveDevice(Default::default()),
        C::Load(Default::default()),
        C::Transformer2W(Default::default()),
        C::Transformer3W(Default::default()),
        C::Line(Default::default()),
        C::Breaker(Default::default()),
        C::Ct(Default::default()),
        C::Vt(Default::default()),
        C::Relay(Default::default()),
    ]
}

/// Built-in example projects. This build holds none.
pub fn example_projects() -> Vec<ExampleProject> {
    Vec::new()
}

/// Evaluate a project against PRC-025-2, Table 1. Total: the function
/// works on every project that loads, bad or missing data becomes
/// diagnostics, and nothing is an error or a panic.
///
/// The calculation is not implemented in this build. No element is
/// evaluated: `devices`, `elements` and `nodes` are empty and every count of
/// `summary` is 0. The diagnostic `engine-not-implemented` (Info) says so,
/// with the text of the catalogue. No result of this build is a finding on
/// a setting.
///
/// What needs no calculation is returned in full (architecture 17.1 and
/// 22):
///
/// - What was evaluated: the engine version, the standard, the file format
///   version, the fingerprint of the study data, and the identification and
///   the study settings as entered. A compliance choice that is not entered
///   stays `None` in `study`.
/// - `configurations`: whether configurations are entered, the bound of the
///   enumeration, and the entered configurations with their units named.
/// - `basis`, the basis record of the study, in the order of architecture
///   22: every compliance choice with the option in effect (a choice that
///   is not entered takes the default of the catalogue and is marked
///   `softwareDefault`; an entered choice is marked `userSelected`, also
///   where it equals the default; no other value gains a default); the
///   entry `configurations`; the register of the software's assumptions;
///   every assumption of the engineer. Which elements a choice or an entry
///   of the register applies to is found by the calculation: until then
///   every choice and the whole register are listed with an empty
///   `appliesTo`, and no entry is formed for an input, an elected option,
///   an override or an exclusion claim.
/// - The notes of the engineer, each held against the state of its entry:
///   `BasisEntry.note` with `current`, and `orphanNotes` for a note whose
///   entry is not in the record.
/// - `diagnostics`, Errors first: `duplicate-id` for two assumptions with
///   one id and for two notes on one entry, `user-assumption-incomplete`,
///   `basis-note-stale`, then `engine-not-implemented`. The other
///   diagnostics of the model are raised by the calculation.
pub fn evaluate(project: &Project) -> Evaluation {
    let record = basis_record::study_record(project);
    let mut diagnostics = record.diagnostics;
    let not_implemented = catalog::DiagnosticCode::EngineNotImplemented;
    diagnostics.push(Diagnostic {
        severity: Severity::Info,
        code: not_implemented,
        // The text of the catalogue, which the document of the engineering
        // basis quotes (architecture 22.6, item 4).
        message: catalog::diagnostics()
            .into_iter()
            .find(|info| info.code == not_implemented)
            .map(|info| info.when)
            .unwrap_or_default(),
        at: None,
        related: Vec::new(),
    });
    // Errors, then Warnings, then Infos, each in the order raised.
    diagnostics.sort_by_key(|diagnostic| match diagnostic.severity {
        Severity::Error => 0,
        Severity::Warning => 1,
        Severity::Info => 2,
    });
    Evaluation {
        engine_version: version().to_string(),
        standard: STANDARD.to_string(),
        schema_version: project.schema_version,
        input_fingerprint: study_fingerprint(project),
        // The project holds no confirmation record yet (architecture 21.3).
        confirmation: result::ConfirmationResult {
            state: result::ConfirmationState::NotConfirmed,
            by: String::new(),
            date: String::new(),
        },
        project_info: project.info.clone(),
        study: project.study.clone(),
        configurations: ConfigurationBasis {
            enumerated: project.operating_configurations.is_empty(),
            max_enumerated_units: model::MAX_ENUMERATED_UNITS as u32,
            entered: basis_record::entered_configurations(project),
        },
        summary: Summary::default(),
        devices: Vec::new(),
        elements: Vec::new(),
        nodes: Vec::new(),
        basis: record.basis,
        orphan_notes: record.orphan_notes,
        diagnostics,
    }
}

/// Parse a project from JSON: the schema version is checked, older versions
/// are migrated, unknown keys are ignored. Use [`load_project`] to learn
/// about migration notes and unknown keys.
pub fn parse_project(project_json: &str) -> Result<Project, EngineError> {
    load_project(project_json).map(|loaded| loaded.project)
}

/// Parse a project and write it back at the current schema version with
/// every default filled in, so files from older versions or edited by hand
/// come out complete.
pub fn normalize_project_json(project_json: &str) -> Result<String, EngineError> {
    let project = parse_project(project_json)?;
    serde_json::to_string(&project).map_err(|e| EngineError::Serialize(e.to_string()))
}

/// JSON in, JSON out form of [`load_project`]: returns a `LoadedProject`.
pub fn load_project_json(project_json: &str) -> Result<String, EngineError> {
    let loaded = load_project(project_json)?;
    serde_json::to_string(&loaded).map_err(|e| EngineError::Serialize(e.to_string()))
}

/// JSON in, JSON out form of [`evaluate`]: the project file is read as
/// [`parse_project`] reads it, and the `Evaluation` is returned as JSON.
pub fn evaluate_json(project_json: &str) -> Result<String, EngineError> {
    let project = parse_project(project_json)?;
    serde_json::to_string(&evaluate(&project)).map_err(|e| EngineError::Serialize(e.to_string()))
}

/// JSON in, text out form of [`study_fingerprint`].
pub fn study_fingerprint_json(project_json: &str) -> Result<String, EngineError> {
    Ok(study_fingerprint(&parse_project(project_json)?))
}
