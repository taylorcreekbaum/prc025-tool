//! WebAssembly bindings: the same engine the desktop app runs natively.
//! Everything crosses the boundary as JSON strings.

use wasm_bindgen::prelude::*;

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
