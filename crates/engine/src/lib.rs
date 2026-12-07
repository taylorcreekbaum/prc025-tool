//! PRC-025-2 generator relay loadability calculation engine.
//!
//! Pure functions over a [`model::Project`]: no I/O, no clock, no global
//! state. The same code runs natively in the desktop shell and as
//! WebAssembly in the browser build.

pub mod model;
pub mod result;

use model::Project;
use result::{Diagnostic, Evaluation, Severity, Summary};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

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
        info: Default::default(),
        study: Default::default(),
        nodes: Vec::new(),
        edges: Vec::new(),
    }
}

/// One default-valued component of every kind, in palette order. The UI uses
/// these as templates when a component is dropped on the diagram, so defaults
/// are defined once, here.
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
pub fn evaluate(project: &Project) -> Evaluation {
    let _ = project;
    Evaluation {
        engine_version: version().to_string(),
        standard: STANDARD.to_string(),
        summary: Summary::default(),
        elements: Vec::new(),
        diagnostics: vec![Diagnostic {
            severity: Severity::Info,
            code: "engine-not-implemented".to_string(),
            message: "The calculation engine is not implemented yet.".to_string(),
            node_id: None,
            element_id: None,
            field: None,
        }],
    }
}

/// Parse a project from JSON, checking the schema version.
pub fn parse_project(project_json: &str) -> Result<Project, EngineError> {
    let project: Project =
        serde_json::from_str(project_json).map_err(|e| EngineError::InvalidProject(e.to_string()))?;
    if project.schema_version > model::SCHEMA_VERSION {
        return Err(EngineError::UnsupportedSchema {
            found: project.schema_version,
            supported: model::SCHEMA_VERSION,
        });
    }
    Ok(project)
}

/// Parse a project and write it back with every default filled in, so files
/// from older versions or edited by hand come out complete.
pub fn normalize_project_json(project_json: &str) -> Result<String, EngineError> {
    let project = parse_project(project_json)?;
    serde_json::to_string(&project).map_err(|e| EngineError::Serialize(e.to_string()))
}

/// JSON in, JSON out form of [`evaluate`].
pub fn evaluate_json(project_json: &str) -> Result<String, EngineError> {
    let project = parse_project(project_json)?;
    serde_json::to_string(&evaluate(&project)).map_err(|e| EngineError::Serialize(e.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_is_set() {
        assert!(!version().is_empty());
    }

    #[test]
    fn empty_project_round_trips_and_evaluates() {
        let json = serde_json::to_string(&new_project()).unwrap();
        let out = evaluate_json(&json).unwrap();
        let eval: Evaluation = serde_json::from_str(&out).unwrap();
        assert_eq!(eval.standard, STANDARD);
        assert_eq!(eval.summary.total, 0);
    }

    #[test]
    fn default_components_cover_every_kind_once() {
        let kinds: Vec<String> = default_components()
            .iter()
            .map(|c| serde_json::to_value(c).unwrap()["type"].as_str().unwrap().to_string())
            .collect();
        let mut unique = kinds.clone();
        unique.sort();
        unique.dedup();
        assert_eq!(kinds.len(), 13);
        assert_eq!(unique.len(), kinds.len());
    }

    #[test]
    fn partial_project_is_normalised() {
        let out = normalize_project_json(r#"{"schemaVersion":1}"#).unwrap();
        let p: Project = serde_json::from_str(&out).unwrap();
        assert_eq!(p, new_project());
    }

    #[test]
    fn newer_schema_is_rejected() {
        let mut p = new_project();
        p.schema_version = model::SCHEMA_VERSION + 1;
        let json = serde_json::to_string(&p).unwrap();
        assert!(matches!(
            evaluate_json(&json),
            Err(EngineError::UnsupportedSchema { .. })
        ));
    }
}
