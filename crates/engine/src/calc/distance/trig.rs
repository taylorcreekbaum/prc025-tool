//! Sine and cosine of an angle in degrees, the same on every platform.
//!
//! `evaluate` gives the same bytes on every platform (architecture,
//! sections 2 and 9.4). The sine and cosine are those of `calc::math`,
//! which the whole engine shares and which takes nothing from the
//! mathematics library of the platform. What this module adds is the
//! angle in degrees: it is reduced in degrees, where the reduction is
//! exact, to at most 45 degrees before it is turned into radians. The
//! multiples of 90 degrees are therefore exact, the sine and cosine of 45
//! degrees are the same number, and an angle next to 90 degrees keeps the
//! digits of its small cosine. Against a calculation with 60-digit
//! decimals the result is within 2 units in the last place (largest error
//! found in 40 000 angles: 1.40).

use crate::calc::math;

/// Radians per degree, the double nearest to pi / 180.
pub(super) const RAD_PER_DEG: f64 = 0.017453292519943295;

/// `(sin, cos)` of `deg` degrees. `deg` must be finite.
pub(super) fn sin_cos_deg(deg: f64) -> (f64, f64) {
    // The remainder and the subtractions below are exact, so the reduced
    // angle `f` in [0, 90) carries no rounding.
    let r = deg.abs() % 360.0;
    let (quarter, f) = if r < 90.0 {
        (0, r)
    } else if r < 180.0 {
        (1, r - 90.0)
    } else if r < 270.0 {
        (2, r - 180.0)
    } else {
        (3, r - 270.0)
    };
    let (s, c) = if f == 45.0 {
        // The two functions differ in the last place here; sine and cosine
        // of 45 degrees are the same number.
        let half_root_two = 0.5_f64.sqrt();
        (half_root_two, half_root_two)
    } else if f < 45.0 {
        let y = f * RAD_PER_DEG;
        (math::sin(y), math::cos(y))
    } else {
        let y = (90.0 - f) * RAD_PER_DEG;
        (math::cos(y), math::sin(y))
    };
    let (s, c) = match quarter {
        0 => (s, c),
        1 => (c, -s),
        2 => (-s, -c),
        _ => (-c, s),
    };
    let s = if deg < 0.0 { -s } else { s };
    // Adding zero turns a negative zero into a positive one.
    (s + 0.0, c + 0.0)
}
