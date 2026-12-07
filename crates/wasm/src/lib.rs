use wasm_bindgen::prelude::*;

#[wasm_bindgen]
pub fn engine_version() -> String {
    prc025_engine::version().to_string()
}
