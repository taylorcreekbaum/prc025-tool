//! PRC-025-2 generator relay loadability calculation engine.
//!
//! Pure functions over a [`model::Project`]: no I/O, no clock, no global
//! state. The same code runs natively in the desktop shell and as
//! WebAssembly in the browser build.

pub mod model;
pub mod result;

/// Engine version string.
pub fn version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

#[cfg(test)]
mod tests {
    #[test]
    fn version_is_set() {
        assert!(!super::version().is_empty());
    }
}
