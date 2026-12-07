//! Desktop shell: exposes the native engine to the web UI and owns file
//! access. Everything crosses the boundary as JSON strings.

mod files;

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
            read_text_file,
            path_exists,
            write_text_file,
            write_binary_file
        ])
        .run(tauri::generate_context!())
        .expect("error while running PRC-025 Loadability Studio");
}
