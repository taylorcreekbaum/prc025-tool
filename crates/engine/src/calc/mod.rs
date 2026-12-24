//! Numerical kernels of the engine.
//!
//! Pure functions over plain numbers and model types: no knowledge of the
//! diagram, no I/O, no clock, no global state. Every function is total: bad
//! input gives an error value, never a panic. The rules each function
//! implements are in `docs/architecture.md`; the section is named in the
//! documentation of the function.
//!
//! Three modules are shared by the kernels and by the calculation layers
//! above them. `math` holds every elementary function the engine uses
//! other than the four operations and the square root (rules, sections 2
//! and 9.4). `compare` holds the comparison of a value with its limit and
//! the margin (rules, section 10.2). `ratio` holds the comparison of two
//! ratios (rules, section 11.3, item 1).

pub mod compare;
pub mod complex;
pub mod curves;
pub mod distance;
pub mod math;
pub mod ratio;
pub mod xfmr;
