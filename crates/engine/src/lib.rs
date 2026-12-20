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
//! - [`evaluate`]: project in, [`result::Evaluation`] out.
//! - [`study_fingerprint`]: fingerprint of the study data of a project.
//! - [`engineering_basis_markdown`]: the register of the engineering
//!   assumptions and compliance choices, `docs/engineering-basis.md`, rendered
//!   from the catalogue.
//!
//! The rules are in `docs/architecture.md`.

pub mod basis_doc;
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

/// Built-in example projects.
pub fn example_projects() -> Vec<ExampleProject> {
    Vec::new()
}

/// Evaluate every load-responsive protective element on the diagram against
/// PRC-025-2 Table 1. Total: bad or missing data becomes diagnostics and
/// `Incomplete` results, never an error or a panic.
///
/// The calculation is not implemented yet: the result is a well-formed
/// evaluation without elements that carries the evidence snapshot (project
/// information, study settings, fingerprint) and one information diagnostic.
pub fn evaluate(project: &Project) -> Evaluation {
    Evaluation {
        engine_version: version().to_string(),
        standard: STANDARD.to_string(),
        schema_version: project.schema_version,
        input_fingerprint: study_fingerprint(project),
        project_info: project.info.clone(),
        study: project.study.clone(),
        configurations: ConfigurationBasis {
            enumerated: project.operating_configurations.is_empty(),
            max_enumerated_units: model::MAX_ENUMERATED_UNITS as u32,
            entered: Vec::new(),
        },
        summary: Summary::default(),
        devices: Vec::new(),
        elements: Vec::new(),
        nodes: Vec::new(),
        assumptions: Vec::new(),
        diagnostics: vec![Diagnostic {
            severity: Severity::Info,
            code: catalog::DiagnosticCode::EngineNotImplemented,
            message: "The calculation engine is not implemented yet.".to_string(),
            at: None,
            related: Vec::new(),
        }],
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

/// JSON in, JSON out form of [`evaluate`].
pub fn evaluate_json(project_json: &str) -> Result<String, EngineError> {
    let project = parse_project(project_json)?;
    serde_json::to_string(&evaluate(&project)).map_err(|e| EngineError::Serialize(e.to_string()))
}

/// JSON in, text out form of [`study_fingerprint`].
pub fn study_fingerprint_json(project_json: &str) -> Result<String, EngineError> {
    Ok(study_fingerprint(&parse_project(project_json)?))
}
