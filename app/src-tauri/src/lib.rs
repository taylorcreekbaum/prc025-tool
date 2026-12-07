//! Desktop shell: exposes the native engine to the web UI.

#[tauri::command]
fn engine_version() -> String {
    prc025_engine::version().to_string()
}

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![engine_version])
        .run(tauri::generate_context!())
        .expect("error while running PRC-025 Loadability Studio");
}
