//! Sine and cosine of an angle in degrees, the same on every platform.
//!
//! `evaluate` gives the same bytes on every platform (architecture, section
//! 2). The sine and cosine of the standard library come from the
//! mathematical library of the platform and differ in the last binary place
//! between the native build and the WebAssembly build, which is enough to
//! change the last digit of a reach. The functions here use additions,
//! multiplications, one remainder and one square root only, which IEEE 754
//! defines exactly.
//!
//! The angle is reduced in degrees, where the reduction is exact, to at
//! most 45 degrees, and the Taylor series is summed to the term that no
//! longer changes a double (`x^15` for the sine, `x^16` for the cosine).
//! The multiples of 90 degrees are exact, and the sine and cosine of 45
//! degrees are the same number. Against a 60-digit reference the result is
//! within 2 units in the last place (largest error found in 250 000 angles:
//! 1.54).

/// Radians per degree, the double nearest to pi / 180.
const RAD_PER_DEG: f64 = 0.017453292519943295;

/// `(-1)^k / (2k + 1)!` for `k` = 1 to 7.
const SIN: [f64; 7] = [
    -1.0 / 6.0,
    1.0 / 120.0,
    -1.0 / 5_040.0,
    1.0 / 362_880.0,
    -1.0 / 39_916_800.0,
    1.0 / 6_227_020_800.0,
    -1.0 / 1_307_674_368_000.0,
];

/// `(-1)^k / (2k)!` for `k` = 2 to 8.
const COS: [f64; 7] = [
    1.0 / 24.0,
    -1.0 / 720.0,
    1.0 / 40_320.0,
    -1.0 / 3_628_800.0,
    1.0 / 479_001_600.0,
    -1.0 / 87_178_291_200.0,
    1.0 / 20_922_789_888_000.0,
];

/// `c[0] + c[1] z + ... + c[6] z^6`.
fn series(c: &[f64; 7], z: f64) -> f64 {
    c.iter()
        .rev()
        .fold(0.0, |sum, coefficient| coefficient + z * sum)
}

/// Sine of `x` radians, `|x| <= pi / 4`.
fn sin_small(x: f64) -> f64 {
    let z = x * x;
    x + (z * x) * series(&SIN, z)
}

/// Cosine of `x` radians, `|x| <= pi / 4`.
fn cos_small(x: f64) -> f64 {
    let z = x * x;
    // 1 - z/2 + z^2 (...), with the rounding of 1 - z/2 put back.
    let half = 0.5 * z;
    let w = 1.0 - half;
    w + (((1.0 - w) - half) + (z * z) * series(&COS, z))
}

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
        // The two series differ in the last place here; sine and cosine of
        // 45 degrees are the same number.
        let half_root_two = 0.5_f64.sqrt();
        (half_root_two, half_root_two)
    } else if f < 45.0 {
        let y = f * RAD_PER_DEG;
        (sin_small(y), cos_small(y))
    } else {
        let y = (90.0 - f) * RAD_PER_DEG;
        (cos_small(y), sin_small(y))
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
