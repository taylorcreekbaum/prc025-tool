//! Desktop shell: exposes the native engine to the web UI and owns file
//! access. Everything crosses the boundary as JSON strings.

mod files;
// The same file as the WebAssembly bindings use, so that both platforms
// answer with the same text.
#[path = "../../../crates/wasm/src/sketch.rs"]
mod sketch;

#[tauri::command]
fn engine_version() -> String {
    prc025_engine::version().to_string()
}

#[tauri::command]
fn evaluate_json(project_json: String) -> Result<String, String> {
    prc025_engine::evaluate_json(&project_json).map_err(|e| e.to_string())
}

#[tauri::command]
fn new_project_json() -> Result<String, String> {
    serde_json::to_string(&prc025_engine::new_project()).map_err(|e| e.to_string())
}

#[tauri::command]
fn example_projects_json() -> Result<String, String> {
    serde_json::to_string(&prc025_engine::example_projects()).map_err(|e| e.to_string())
}

#[tauri::command]
fn default_components_json() -> Result<String, String> {
    serde_json::to_string(&prc025_engine::default_components()).map_err(|e| e.to_string())
}

#[tauri::command]
fn normalize_project_json(project_json: String) -> Result<String, String> {
    prc025_engine::normalize_project_json(&project_json).map_err(|e| e.to_string())
}

/// Read a project file: migrate older versions and report unknown keys
/// (JSON `LoadedProject`).
#[tauri::command]
fn load_project_json(project_json: String) -> Result<String, String> {
    prc025_engine::load_project_json(&project_json).map_err(|e| e.to_string())
}

/// Reference data of the contract (JSON `Catalog`).
#[tauri::command]
fn catalog_json() -> Result<String, String> {
    serde_json::to_string(&prc025_engine::catalog()).map_err(|e| e.to_string())
}

/// One default-valued protective element of every type (JSON array of
/// `ElementTemplate`).
#[tauri::command]
fn default_elements_json() -> Result<String, String> {
    serde_json::to_string(&prc025_engine::default_elements()).map_err(|e| e.to_string())
}

/// Fingerprint of the study data of a project (hexadecimal SHA-256).
#[tauri::command]
fn study_fingerprint(project_json: String) -> Result<String, String> {
    prc025_engine::study_fingerprint_json(&project_json).map_err(|e| e.to_string())
}

/// Whether the plant information of a project is confirmed: the
/// `ConfirmationState` as text.
#[tauri::command]
fn confirmation_state(project_json: String) -> Result<String, String> {
    prc025_engine::confirmation_state_json(&project_json).map_err(|e| e.to_string())
}

/// Build the report model of an evaluation (JSON `ReportModel`). Fails with
/// the `ReportError` as JSON.
#[tauri::command]
fn build_report_json(
    project_json: String,
    evaluation_json: String,
    assets_json: String,
) -> Result<String, String> {
    prc025_report::build_report_json(&project_json, &evaluation_json, &assets_json)
}

/// Build the document "Recommendations" of an evaluation (JSON
/// `ReportModel`). Fails with the `ReportError` as JSON.
#[tauri::command]
fn build_recommendations_json(
    project_json: String,
    evaluation_json: String,
) -> Result<String, String> {
    prc025_report::build_recommendations_json(&project_json, &evaluation_json)
}

/// Whether two ratios are equal by the one comparison of ratios of the
/// engine (architecture 11.3, item 1).
#[tauri::command]
fn ratios_equal(a: f64, b: f64) -> bool {
    prc025_engine::calc::ratio::ratios_equal(a, b)
}

/// The outline of a distance characteristic as entered (JSON in, JSON out).
#[tauri::command]
fn distance_outline_json(settings_json: String) -> Result<String, String> {
    sketch::distance_outline_json(&settings_json)
}

/// Read a text file the user picked in an open dialog.
#[tauri::command]
fn read_text_file(path: String) -> Result<String, String> {
    files::read_text(&path)
}

/// True when a file exists at the path (asked before a save replaces a file
/// the save dialog did not ask about).
#[tauri::command]
fn path_exists(path: String) -> bool {
    files::exists(&path)
}

/// Write a text file to a path the user picked in a save dialog.
#[tauri::command]
fn write_text_file(path: String, contents: String) -> Result<(), String> {
    files::write_atomic(&path, contents.as_bytes())
}

/// Write a binary file (PDF, spreadsheet) to a path the user picked. The
/// contents arrive as base64.
#[tauri::command]
fn write_binary_file(path: String, contents_base64: String) -> Result<(), String> {
    files::write_atomic(&path, &files::decode_base64(&contents_base64)?)
}

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![
            engine_version,
            evaluate_json,
            new_project_json,
            example_projects_json,
            default_components_json,
            normalize_project_json,
            load_project_json,
            catalog_json,
            default_elements_json,
            study_fingerprint,
            confirmation_state,
            build_report_json,
            build_recommendations_json,
            ratios_equal,
            distance_outline_json,
            read_text_file,
            path_exists,
            write_text_file,
            write_binary_file
        ])
        .run(tauri::generate_context!())
        .expect("error while running PRC-025 Loadability Studio");
}
