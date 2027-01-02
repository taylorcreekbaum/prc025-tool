//! WebAssembly bindings: the same engine and the same report model the
//! desktop app uses natively. Everything crosses the boundary as JSON
//! strings.

use wasm_bindgen::prelude::*;

pub mod sketch;

#[wasm_bindgen]
pub fn engine_version() -> String {
    prc025_engine::version().to_string()
}

/// Evaluate a project (JSON) and return the evaluation (JSON).
#[wasm_bindgen]
pub fn evaluate_json(project_json: &str) -> Result<String, JsError> {
    prc025_engine::evaluate_json(project_json).map_err(|e| JsError::new(&e.to_string()))
}

/// An empty project at the current schema version (JSON).
#[wasm_bindgen]
pub fn new_project_json() -> String {
    serde_json::to_string(&prc025_engine::new_project()).expect("project serialises")
}

/// Built-in example projects (JSON array of `ExampleProject`).
#[wasm_bindgen]
pub fn example_projects_json() -> String {
    serde_json::to_string(&prc025_engine::example_projects()).expect("examples serialise")
}

/// One default-valued component of every kind (JSON array of `Component`).
#[wasm_bindgen]
pub fn default_components_json() -> String {
    serde_json::to_string(&prc025_engine::default_components()).expect("components serialise")
}

/// Parse a project file and return it with every default filled in (JSON).
#[wasm_bindgen]
pub fn normalize_project_json(project_json: &str) -> Result<String, JsError> {
    prc025_engine::normalize_project_json(project_json).map_err(|e| JsError::new(&e.to_string()))
}

/// Read a project file: migrate older versions and report unknown keys
/// (JSON `LoadedProject`).
#[wasm_bindgen]
pub fn load_project_json(project_json: &str) -> Result<String, JsError> {
    prc025_engine::load_project_json(project_json).map_err(|e| JsError::new(&e.to_string()))
}

/// Reference data of the contract (JSON `Catalog`): the Table 1 options
/// with their families and derived cells, the exclusions, the diagnostic,
/// status and "not supported" codes, the feature-request sentence, the
/// field rules, the relay presets, the element templates, the compliance
/// choices, the register of the software's assumptions with its topics,
/// the inputs the basis record lists, the four fixed notices, and the two
/// bounds of the operating configurations.
#[wasm_bindgen]
pub fn catalog_json() -> String {
    serde_json::to_string(&prc025_engine::catalog()).expect("catalog serialises")
}

/// One default-valued protective element of every type (JSON array of
/// `ElementTemplate`).
#[wasm_bindgen]
pub fn default_elements_json() -> String {
    serde_json::to_string(&prc025_engine::default_elements()).expect("templates serialise")
}

/// Fingerprint of the study data of a project (hexadecimal SHA-256).
#[wasm_bindgen]
pub fn study_fingerprint(project_json: &str) -> Result<String, JsError> {
    prc025_engine::study_fingerprint_json(project_json).map_err(|e| JsError::new(&e.to_string()))
}

/// Whether the plant information of a project (JSON) is confirmed
/// (architecture 21.3): the `ConfirmationState` as text, `notConfirmed`,
/// `confirmed` or `lapsed`. The interface shows its standing notice by it.
#[wasm_bindgen]
pub fn confirmation_state(project_json: &str) -> Result<String, JsError> {
    prc025_engine::confirmation_state_json(project_json).map_err(|e| JsError::new(&e.to_string()))
}

/// Build the report model of an evaluation (JSON `ReportModel`). Fails with
/// the `ReportError` as JSON (architecture 21): a stale evaluation, another
/// engine version, plant information that is not confirmed, unusable
/// arguments or, in this revision, not implemented.
#[wasm_bindgen]
pub fn build_report_json(
    project_json: &str,
    evaluation_json: &str,
    assets_json: &str,
) -> Result<String, JsError> {
    prc025_report::build_report_json(project_json, evaluation_json, assets_json)
        .map_err(|e| JsError::new(&e))
}

/// Build the document "Recommendations" of an evaluation (JSON
/// `ReportModel`, architecture 21.4). Fails with the `ReportError` as JSON,
/// for the same reasons as `build_report_json`.
#[wasm_bindgen]
pub fn build_recommendations_json(
    project_json: &str,
    evaluation_json: &str,
) -> Result<String, JsError> {
    prc025_report::build_recommendations_json(project_json, evaluation_json)
        .map_err(|e| JsError::new(&e))
}

/// Whether two ratios are equal by the one comparison of ratios of the
/// engine (architecture 11.3, item 1): the programmed ratio of a relay
/// input against the installed ratio of its CT or VT.
#[wasm_bindgen]
pub fn ratios_equal(a: f64, b: f64) -> bool {
    prc025_engine::calc::ratio::ratios_equal(a, b)
}

/// The outline of a distance characteristic as entered (JSON in, JSON
/// out): see [`sketch::distance_outline_json`].
#[wasm_bindgen]
pub fn distance_outline_json(settings_json: &str) -> Result<String, JsError> {
    sketch::distance_outline_json(settings_json).map_err(|e| JsError::new(&e))
}
