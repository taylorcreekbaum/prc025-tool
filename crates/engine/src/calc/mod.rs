//! Numerical kernels of the engine.
//!
//! Pure functions over plain numbers and model types: no knowledge of the
//! diagram, no I/O, no clock, no global state. Every function is total: bad
//! input gives an error value, never a panic. The rules each function
//! implements are in `docs/architecture.md`; the section is named in the
//! documentation of the function.

pub mod complex;
pub mod curves;
pub mod distance;
pub mod xfmr;
