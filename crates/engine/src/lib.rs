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
//!   project, the fingerprint, the operating configurations the units and
//!   their dependences allow, and the basis record of the study with the
//!   choices in effect, the assumptions and the notes of the user.
//! - [`study_fingerprint`]: fingerprint of the study data of a project.
//! - [`confirmation_state`]: whether the plant information of a project is
//!   confirmed, not confirmed, or confirmed for other inputs or with
//!   another version of the engine.
//! - [`engineering_basis_markdown`]: the register of the engineering
//!   assumptions and compliance choices, `docs/engineering-basis.md`, rendered
//!   from the catalogue.
//!
//! The rules are in `docs/architecture.md`.

pub mod basis_doc;
mod basis_record;
pub mod calc;
pub mod catalog;
mod catalog_basis;
mod configurations;
mod confirmation;
mod eval;
mod fingerprint;
pub mod migrate;
pub mod model;
pub mod result;
mod table1_text;

#[cfg(test)]
mod tests;

use model::Project;
use result::{Diagnostic, Evaluation, Severity, Summary};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

pub use basis_doc::engineering_basis_markdown;
pub use catalog::{assumptions_register, catalog, default_elements};
pub use confirmation::{confirmation_state, ConfirmationState};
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
        operating_configurations: Default::default(),
        assumptions: Vec::new(),
        basis_notes: Vec::new(),
        confirmation: None,
        migration_notes: Vec::new(),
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

/// The built-in examples, in the order of the list the user sees: the id
/// of a scope fixture (architecture 1.3), the file of that fixture, and the
/// name and the one-line description of the example.
const EXAMPLES: &[(&str, &str, &str, &str)] = &[
    (
        "scope-a-single-unit",
        include_str!("../tests/fixtures/cases/scope-a-single-unit.json"),
        "One synchronous unit",
        "A steam unit with its GSU, a unit auxiliary transformer and one line to the grid.",
    ),
    (
        "scope-b-1x1-shared-bus",
        include_str!("../tests/fixtures/cases/scope-b-1x1-shared-bus.json"),
        "1x1 combined cycle on one generator bus",
        "Combustion turbine and steam turbine on one generator bus with one GSU.",
    ),
    (
        "scope-c-1x1-separate-gsu",
        include_str!("../tests/fixtures/cases/scope-c-1x1-separate-gsu.json"),
        "1x1 combined cycle with two GSUs",
        "Combustion turbine and steam turbine, each on its own GSU, on one high-voltage bus.",
    ),
    (
        "scope-d-common-hv-bus",
        include_str!("../tests/fixtures/cases/scope-d-common-hv-bus.json"),
        "Several units on one high-voltage bus",
        "Three independent units, each on its own GSU, with one line to the grid.",
    ),
    (
        "scope-e-separate-interconnections",
        include_str!("../tests/fixtures/cases/scope-e-separate-interconnections.json"),
        "Two units with separate lines",
        "Two units on one site, each with its own GSU and its own line to the grid.",
    ),
    (
        "scope-f-2x1",
        include_str!("../tests/fixtures/cases/scope-f-2x1.json"),
        "2x1 combined cycle",
        "Two combustion turbines on one GSU and the steam turbine on another, with the six operating states of the block.",
    ),
    (
        "scope-g-asynchronous-one-symbol",
        include_str!("../tests/fixtures/cases/scope-g-asynchronous-one-symbol.json"),
        "Wind plant, one symbol",
        "A wind plant drawn with one symbol for all turbines behind the main transformer.",
    ),
    (
        "scope-g-asynchronous-by-feeder",
        include_str!("../tests/fixtures/cases/scope-g-asynchronous-by-feeder.json"),
        "Wind plant, by collector feeder",
        "The same wind plant drawn with its three collector feeders and their relays.",
    ),
    (
        "scope-h-hybrid-shared-bus",
        include_str!("../tests/fixtures/cases/scope-h-hybrid-shared-bus.json"),
        "Hybrid plant on one generator bus",
        "A gas turbine and battery storage on one generator bus with one GSU.",
    ),
    (
        "scope-h-hybrid-separate-gsu",
        include_str!("../tests/fixtures/cases/scope-h-hybrid-separate-gsu.json"),
        "Hybrid plant with two GSUs",
        "A synchronous unit and a solar plant, each on its own GSU, on one high-voltage bus.",
    ),
    (
        "scope-three-winding-gsu-two-units",
        include_str!("../tests/fixtures/cases/scope-three-winding-gsu-two-units.json"),
        "Two units on a three-winding GSU",
        "Two units on the two low-voltage windings of one three-winding GSU.",
    ),
];

/// The sentence that ends the description of every built-in example
/// (architecture 2). An example is a complete plant, so that it can be
/// evaluated as it stands: its ratings, settings, simulation results and
/// measurements, with their references and dates, are invented. The user
/// who starts from one is told so before any of them can be taken for
/// evidence of a plant.
pub const EXAMPLE_VALUES_NOTICE: &str =
    "Every value, reference and date is an example and is to be replaced by that of the plant.";

/// Built-in example projects: one starting template for each supported
/// arrangement (architecture 1.3 and 2). The projects are those of the
/// scope fixtures and are read from the files of those fixtures, so that an
/// example is a plant the tests hold against the rules. An example carries
/// no confirmation record: the user who starts from it confirms the plant
/// information of the plant it becomes. Every description ends with
/// [`EXAMPLE_VALUES_NOTICE`].
pub fn example_projects() -> Vec<ExampleProject> {
    EXAMPLES
        .iter()
        .map(|(id, file, title, description)| {
            let case: serde_json::Value = serde_json::from_str(file).expect("a case file is JSON");
            let project = parse_project(&case["project"].to_string())
                .expect("the project of a scope fixture loads");
            ExampleProject {
                id: (*id).to_string(),
                title: (*title).to_string(),
                description: format!("{description} {EXAMPLE_VALUES_NOTICE}"),
                project,
            }
        })
        .collect()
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
/// - `configurations`: the dependences in effect and every group of units
///   with its states, evaluated or de-selected, each with the Real Power of
///   its synchronous units (architecture 7, items 2 to 6 and 16). They are
///   formed from the generating units, the dependences and the changes of
///   the project alone. While a dependence is invalid nothing is generated
///   and both lists are empty. The configurations of an element are formed
///   by the calculation, from the units behind it.
/// - `basis`, the basis record of the study, in the order of architecture
///   22: every compliance choice with the option in effect (a choice that
///   is not entered takes the default of the catalogue and is marked
///   `softwareDefault`; an entered choice is marked `userSelected`, also
///   where it equals the default; no other value gains a default); the
///   entry `configurations`, with every dependence in effect, every
///   de-selected state and every applied Real Power; the register of the
///   software's assumptions;
///   every assumption of the user. Which elements a choice or an entry
///   of the register applies to is found by the calculation: until then
///   every choice and the whole register are listed with an empty
///   `appliesTo`, and no entry is formed for an input, an elected option,
///   an override or an exclusion claim.
/// - The notes of the user, each held against the state of its entry:
///   `BasisEntry.note` with `current`, and `orphanNotes` for a note whose
///   entry is not in the record.
/// - `diagnostics`, Errors first, then Warnings, then Infos, each in the
///   order raised. Of the operating configurations:
///   `unit-dependence-invalid`; or `configuration-entry-not-applied` and
///   `value-out-of-range` at a Real Power entered for a unit in a
///   configuration, then `unit-never-in-service`. No element result exists
///   in this build, so each of them stands here and none is left out; with
///   the calculation those that concern elements are listed on them
///   (architecture 17.3, item 2). Of the record: `duplicate-id` for two
///   assumptions with one id and for two notes on one entry,
///   `user-assumption-incomplete`, `basis-note-stale`. Then
///   `engine-not-implemented`. The other diagnostics of the model are
///   raised by the calculation.
///
/// The record of the confirmation is not read (architecture 21.3, item 4):
/// [`confirmation_state`] reads it from the project where it is needed.
pub fn evaluate(project: &Project) -> Evaluation {
    let generated = configurations::generate(project);
    let record = basis_record::study_record(project, &generated);
    let mut diagnostics = generated.diagnostics.clone();
    diagnostics.extend(
        (generated.never_in_service().into_iter()).map(configurations::unit_never_in_service),
    );
    diagnostics.extend(record.diagnostics);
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
        project_info: project.info.clone(),
        study: project.study.clone(),
        configurations: generated.basis(),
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

/// JSON in, text out form of [`confirmation_state`]: the name of the state
/// as the contract writes it, `notConfirmed`, `confirmed` or `lapsed`.
pub fn confirmation_state_json(project_json: &str) -> Result<String, EngineError> {
    let state = confirmation_state(&parse_project(project_json)?);
    match serde_json::to_value(state) {
        Ok(serde_json::Value::String(name)) => Ok(name),
        Ok(other) => Err(EngineError::Serialize(other.to_string())),
        Err(e) => Err(EngineError::Serialize(e.to_string())),
    }
}
