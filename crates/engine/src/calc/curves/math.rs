//! The transcendental functions used by the curves kernel, in one place.
//!
//! Addition, subtraction, multiplication, division and square root are
//! correctly rounded on every platform. The functions below are not: the
//! native build takes them from the system mathematics library and the
//! WebAssembly build from the library compiled into it, and the two can
//! differ in the last bit. Every use in this kernel goes through this
//! module so that one implementation can be substituted for all targets.

/// Natural logarithm.
pub(super) fn ln(x: f64) -> f64 {
    x.ln()
}

/// `e^x`.
pub(super) fn exp(x: f64) -> f64 {
    x.exp()
}

/// `e^x - 1`, accurate for small `x`.
pub(super) fn exp_m1(x: f64) -> f64 {
    x.exp_m1()
}
