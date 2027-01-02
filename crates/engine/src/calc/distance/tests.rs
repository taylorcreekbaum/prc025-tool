//! Tests of the distance kernel.
//!
//! Expected numbers were computed before the code was run, by means that do
//! not share code with the kernel:
//! - the worked examples of the standard from `spec/examples/S1..S4.json`
//!   (the full-precision recomputation of each step) and the expected
//!   results of the case fixtures under `crates/engine/tests/fixtures/cases`;
//! - closed forms worked out by hand and stated at the test;
//! - a reference written in Python directly from the sentences of
//!   architecture 12.1 (membership by the comparator angle with complex
//!   numbers, lines by their R-axis intercepts), scanned along the ray at
//!   200 000 steps with every transition refined by bisection; its results
//!   are the constants marked "reference";
//! - Python calculations with 60 decimal digits (module `decimal`), named
//!   at the test; their results are the constants marked "decimal";
//! - a brute-force scan in this file, at steps of 1e-6 ohm, of a membership
//!   function (`as_written`) that is also written from the sentences of
//!   architecture 12.1 and uses nothing of the kernel.
//!
//! Where an expected value needs a sine, a cosine or a hypotenuse, the test
//! takes it from `calc::math` with the angle in radians, and an angle from
//! `calc::complex`, and compares within a tolerance: no test calls the
//! mathematics library of the platform (architecture 9.4), and none of
//! these values goes through the reduction in degrees of the kernel
//! (module `trig`).

use super::build::Shape;
use super::trig::sin_cos_deg;
use super::*;
use crate::calc::compare::{compare, Requirement};
use crate::calc::math;
use crate::model::{
    BlinderMeasure, Blinders, DistanceSettings, DistanceShape, ImpedancePoint, ImpedanceUnit,
    LoadEncroachment, OffsetForm,
};

/// Tangent of an angle in radians, for expected values.
fn tan(x: f64) -> f64 {
    math::sin(x) / math::cos(x)
}

/// `(sin, cos)` of an angle in radians, for expected values.
fn sin_cos(x: f64) -> (f64, f64) {
    (math::sin(x), math::cos(x))
}

/// The angle of the point `(x, y)` in degrees, -180 to 180, for expected
/// values: the angle of a complex number (`calc::complex`).
fn atan2_deg(y: f64, x: f64) -> f64 {
    crate::calc::complex::Complex::new(x, y).arg_deg()
}

/// `base^exponent` for a base greater than 0, for the spread of the
/// numbers a test is run with.
fn power(base: f64, exponent: f64) -> f64 {
    math::exp(exponent * math::ln(base))
}

// ---------------------------------------------------------------------------
// Settings
// ---------------------------------------------------------------------------

fn mho(reach: f64, offset: f64, mta: f64) -> DistanceSettings {
    DistanceSettings {
        shape: DistanceShape::Mho,
        offset_form: OffsetForm::ForwardReachAndReverseOffset,
        reach: Some(reach),
        offset: Some(offset),
        mta_deg: Some(mta),
        ..Default::default()
    }
}

fn mho_diameter(diameter: f64, offset: f64, mta: f64) -> DistanceSettings {
    DistanceSettings {
        offset_form: OffsetForm::DiameterAndOffset,
        ..mho(diameter, offset, mta)
    }
}

fn lens(reach: f64, offset: f64, mta: f64, comparator: f64) -> DistanceSettings {
    DistanceSettings {
        shape: DistanceShape::Lens,
        comparator_angle_deg: Some(comparator),
        ..mho(reach, offset, mta)
    }
}

fn lens_diameter(diameter: f64, offset: f64, mta: f64, comparator: f64) -> DistanceSettings {
    DistanceSettings {
        offset_form: OffsetForm::DiameterAndOffset,
        ..lens(diameter, offset, mta, comparator)
    }
}

fn quad(reach: f64, offset: f64, resistive: f64, mta: f64) -> DistanceSettings {
    DistanceSettings {
        shape: DistanceShape::Quadrilateral,
        resistive_reach: Some(resistive),
        ..mho(reach, offset, mta)
    }
}

fn polygon(points: &[(f64, f64)]) -> DistanceSettings {
    DistanceSettings {
        shape: DistanceShape::Polygon,
        polygon: points
            .iter()
            .map(|&(r, x)| ImpedancePoint { r, x })
            .collect(),
        ..Default::default()
    }
}

fn with_blinders(
    mut s: DistanceSettings,
    reach: f64,
    angle: f64,
    measure: BlinderMeasure,
) -> DistanceSettings {
    s.blinders = Some(Blinders {
        resistive_reach: Some(reach),
        angle_deg: Some(angle),
        measure,
    });
    s
}

fn with_arc(mut s: DistanceSettings, reach: f64, positive: f64, negative: f64) -> DistanceSettings {
    s.load_encroachment = Some(LoadEncroachment::ImpedanceArc {
        reach: Some(reach),
        positive_angle_deg: Some(positive),
        negative_angle_deg: Some(negative),
    });
    s
}

fn with_resistive(mut s: DistanceSettings, reach: f64, angle: f64) -> DistanceSettings {
    s.load_encroachment = Some(LoadEncroachment::ResistiveReach {
        resistive_reach: Some(reach),
        angle_deg: Some(angle),
    });
    s
}

/// The margin of architecture 10.2 for a reach that must be below its
/// limit, with the reach at the upper end of its rounding (architecture
/// 12.2): 16 units in the last place of the largest distance of the shape
/// from the origin are added before the comparison. Written out here with
/// its own number, not with the constant of the kernel.
fn margin_at_upper_end(c: &Characteristic, reach: f64, limit: f64) -> f64 {
    margin_over_sine(c, reach, limit, 1.0)
}

/// The same where the reach is the crossing with an edge of a polygon: the
/// 16 units are divided by the sine of the angle between the ray and the
/// edge (architecture 12.2). `over_sine` is 1 over that sine, 1 for an
/// edge the ray meets at a right angle.
fn margin_over_sine(c: &Characteristic, reach: f64, limit: f64, over_sine: f64) -> f64 {
    let upper = reach + 16.0 * f64::EPSILON * c.extent * over_sine;
    compare(Requirement::Below, upper, limit)
        .unwrap()
        .margin_percent
}

/// What a comparison added to the reach before it compared.
fn bound_added(cmp: &LimitComparison) -> f64 {
    cmp.reach_compared - cmp.ray.reach
}

/// The ray at `theta_deg` degrees on the characteristic as entered.
fn at(theta_deg: f64) -> TestRay {
    TestRay::as_entered(theta_deg)
}

fn built(s: &DistanceSettings) -> Characteristic {
    characteristic(s, 1.0).expect("the settings of this test are complete and valid")
}

fn ray(s: &DistanceSettings, theta: f64) -> RayTest {
    built(s).ray_test(at(theta)).expect("finite angle")
}

fn close(a: f64, b: f64, tol: f64) -> bool {
    (a - b).abs() <= tol
}

#[track_caller]
fn assert_close(actual: f64, expected: f64, tol: f64) {
    assert!(
        close(actual, expected, tol),
        "actual {actual:.15e}, expected {expected:.15e}, difference {:.3e}, tolerance {tol:.1e}",
        actual - expected
    );
}

#[track_caller]
fn assert_intervals(actual: &[[f64; 2]], expected: &[(f64, f64)], tol: f64) {
    assert_eq!(
        actual.len(),
        expected.len(),
        "number of intervals: actual {actual:?}, expected {expected:?}"
    );
    for (a, e) in actual.iter().zip(expected) {
        assert!(
            close(a[0], e.0, tol) && close(a[1], e.1, tol),
            "actual {actual:?}, expected {expected:?}"
        );
    }
}

// ---------------------------------------------------------------------------
// Membership as architecture 12.1 writes it, independent of the kernel
// ---------------------------------------------------------------------------

/// `Z_F` and `Z_R` as (R, X) pairs.
fn ends(s: &DistanceSettings) -> ((f64, f64), (f64, f64)) {
    let m = s.mta_deg.unwrap().to_radians();
    let (reach, offset) = (s.reach.unwrap(), s.offset.unwrap());
    let (zf, zr) = match s.offset_form {
        OffsetForm::ForwardReachAndReverseOffset => (reach, -offset),
        OffsetForm::DiameterAndOffset => (offset + reach, offset),
    };
    (
        (zf * math::cos(m), zf * math::sin(m)),
        (zr * math::cos(m), zr * math::sin(m)),
    )
}

/// R of the line inclined at `angle_deg` through `(intercept, 0)` at the
/// height `x`.
fn line_r(intercept: f64, angle_deg: f64, x: f64) -> f64 {
    if angle_deg == 90.0 {
        intercept
    } else {
        intercept + x / tan(angle_deg.to_radians())
    }
}

/// The operating region of architecture 12.1 at the point `(r, x)`, for
/// sample points. A sample point lies on a boundary only by rounding (the
/// boundaries themselves have tests of their own), so the shape and the
/// blinders are asked without their boundary: rounding then never puts a
/// point outside the region into it. The load region is asked as the rule
/// has it, without its limits.
fn as_written(s: &DistanceSettings, r: f64, x: f64) -> bool {
    let in_shape = match s.shape {
        DistanceShape::Mho => {
            // Inside the circle whose diameter runs from Z_R to Z_F.
            let (f, b) = ends(s);
            let (cr, cx) = ((f.0 + b.0) / 2.0, (f.1 + b.1) / 2.0);
            let radius = math::hypot(f.0 - b.0, f.1 - b.1) / 2.0;
            math::hypot(r - cr, x - cx) < radius
        }
        DistanceShape::Lens => {
            // |arg((Z_F - Z) / (Z - Z_R))| < comparator angle.
            let (f, b) = ends(s);
            let (ar, ax) = (f.0 - r, f.1 - x);
            let (br, bx) = (r - b.0, x - b.1);
            let den = br * br + bx * bx;
            if den == 0.0 || (ar == 0.0 && ax == 0.0) {
                false
            } else {
                // (a / b) = a conj(b) / |b|^2
                let re = (ar * br + ax * bx) / den;
                let im = (ax * br - ar * bx) / den;
                atan2_deg(im, re).abs() < s.comparator_angle_deg.unwrap()
            }
        }
        DistanceShape::Quadrilateral => {
            let (reach, offset) = (s.reach.unwrap(), s.offset.unwrap());
            let (rr, mta) = (s.resistive_reach.unwrap(), s.mta_deg.unwrap());
            -offset < x && x < reach && line_r(-rr, mta, x) < r && r < line_r(rr, mta, x)
        }
        DistanceShape::Polygon => {
            let n = s.polygon.len();
            let mut inside = false;
            for i in 0..n {
                let (p, q) = (s.polygon[i], s.polygon[(i + 1) % n]);
                if (p.x > x) != (q.x > x) && p.r + (x - p.x) * (q.r - p.r) / (q.x - p.x) > r {
                    inside = !inside;
                }
            }
            inside
        }
    };
    let between_blinders = match &s.blinders {
        None => true,
        Some(b) => {
            let angle = b.angle_deg.unwrap();
            let intercept = match b.measure {
                BlinderMeasure::RAxisIntercept => b.resistive_reach.unwrap(),
                BlinderMeasure::Perpendicular => {
                    b.resistive_reach.unwrap() / math::sin(angle.to_radians())
                }
            };
            line_r(-intercept, angle, x) < r && r < line_r(intercept, angle, x)
        }
    };
    let arg = atan2_deg(x, r);
    let in_load_region = match &s.load_encroachment {
        None => false,
        Some(LoadEncroachment::ImpedanceArc {
            reach,
            positive_angle_deg,
            negative_angle_deg,
        }) => {
            math::hypot(r, x) > reach.unwrap()
                && negative_angle_deg.unwrap() < arg
                && arg < positive_angle_deg.unwrap()
        }
        Some(LoadEncroachment::ResistiveReach {
            resistive_reach,
            angle_deg,
        }) => r > resistive_reach.unwrap() && arg.abs() < angle_deg.unwrap(),
    };
    in_shape && between_blinders && !in_load_region
}

/// Operating intervals on the ray at `theta` from a scan of `as_written` at
/// steps of `step` ohm from 0 to `to`. An interval that starts at the first
/// sample is reported from 0.
fn scan(s: &DistanceSettings, theta: f64, to: f64, step: f64) -> Vec<(f64, f64)> {
    let (sin, cos) = sin_cos(theta.to_radians());
    let n = (to / step).ceil() as u64;
    let mut out = Vec::new();
    let mut start: Option<f64> = None;
    for i in 1..=n {
        let rho = i as f64 * step;
        let inside = as_written(s, rho * cos, rho * sin);
        match (inside, start) {
            (true, None) => start = Some(if i == 1 { 0.0 } else { rho }),
            (false, Some(from)) => {
                out.push((from, rho - step));
                start = None;
            }
            _ => {}
        }
    }
    assert!(start.is_none(), "the scan must end outside the region");
    out
}

/// The analytic intervals agree with the scan to within one step.
#[track_caller]
fn assert_scan(s: &DistanceSettings, theta: f64) {
    const STEP: f64 = 1.0e-6;
    let c = built(s);
    let t = c.ray_test(at(theta)).unwrap();
    let scanned = scan(s, theta, c.extent * 1.05 + 0.01, STEP);
    assert_intervals(&t.intervals, &scanned, STEP * 1.000_001);
    let last = scanned.last().map_or(0.0, |i| i.1);
    assert_close(t.reach, last, STEP * 1.000_001);
}

// ---------------------------------------------------------------------------
// The standard's worked examples
// ---------------------------------------------------------------------------

/// (example, |Z_sec_limit| ohm secondary, load angle deg, Z_max at MTA 85 ohm
/// secondary): the full-precision values of `spec/examples/S1..S4.json`
/// (`recomputed_value`, `recomputed_angle_deg` of the steps `Z_sec_limit`
/// and `Z_max`). Printed in the standard: 7.793, 8.633 (8.628 at full
/// precision), 11.63, 77.0, 7.17, 20.11, 15.283, 43.0, 29.941 (29.925 at
/// full precision).
const WORKED_EXAMPLES: [(&str, f64, f64, f64); 9] = [
    ("opt-1a", 6.9865445856, 58.700602135, 7.79321143227),
    ("opt-1b-7b", 7.73529349168, 58.700602135, 8.62841093086),
    ("opt-1c-7c", 9.49591510061, 49.7679878774, 11.6254298564),
    ("opt-4", 46.1364032793, 31.7883306171, 77.0403176361),
    ("opt-7a-10", 6.3242430862, 56.7889827639, 7.17675087573),
    ("opt-10", 14.0191772763, 39.2083489148, 20.1058214265),
    ("opt-14a", 12.9277545554, 52.7653868327, 15.2833624996),
    ("opt-14b", 26.0359794823, 32.1933458779, 43.0698015194),
    ("opt-17", 20.8657929786, 39.2083489148, 29.9250019656),
];

#[test]
fn worked_examples_reach_limit_at_mta() {
    for (id, z, theta, z_max) in WORKED_EXAMPLES {
        // The standard: Z_max < |Z_sec_limit| / cos(MTA - theta), MTA 85.
        // The reach that is set does not enter the formula.
        for reach in [1.0, 6.5, 500.0] {
            let c = built(&mho(reach, 0.0, 85.0));
            let Some(bound) = c.max_reach_at_mta(&[on_ray(theta, z)]).unwrap() else {
                panic!("{id}: a reach is expected");
            };
            // The file gives 12 significant digits.
            assert_close(bound, z_max, 1.0e-10 * z_max);
        }
    }
}

#[test]
fn worked_examples_reach_just_below_passes_just_above_fails() {
    for (id, z, theta, z_max) in WORKED_EXAMPLES {
        for (factor, expect_met) in [(0.999, true), (1.001, false)] {
            let reach = z_max * factor;
            let c = built(&mho(reach, 0.0, 85.0));
            let cmp = c.compare_with_limit(at(theta), z).unwrap();
            assert_eq!(cmp.met, expect_met, "{id} at {factor} of the limit");
            // rho_max = reach x cos(MTA - theta) = factor x z
            assert_close(cmp.ray.reach, factor * z, 1.0e-9 * z);
            assert_intervals(&cmp.ray.intervals, &[(0.0, factor * z)], 1.0e-9 * z);
            // margin = 100 (z - rho_max) / z = 100 (1 - factor)
            assert_close(cmp.margin_percent, 100.0 * (1.0 - factor), 1.0e-7);
            assert_eq!(cmp.operates_at_limit, !expect_met, "{id}");
            // A plain mho is not reshaped when it meets the limit
            // (architecture 12.3).
            assert_eq!(c.is_reshaped(at(theta), z).unwrap(), !expect_met, "{id}");
        }
    }
}

#[test]
fn option_1a_example_printed_values() {
    // Option 1a as printed: 6.9873 ohm at 58.7 deg, MTA 85 deg,
    // cos(26.3 deg) = 0.896486, reach limit 7.794 from the printed operands
    // (the standard prints 7.793 from unrounded operands).
    let c = built(&mho(7.0, 0.0, 85.0));
    let reach = c
        .max_reach_at_mta(&[on_ray(58.7, 6.9873)])
        .unwrap()
        .expect("a reach");
    assert_close(reach, 6.9873 / math::cos((26.3_f64).to_radians()), 1.0e-12);
    assert_close(reach, 7.794, 5.0e-4);
    // A relay set to 7.0 ohm at 85 deg reaches 7.0 x cos(26.3 deg) =
    // 7.0 x 0.896486430383 = 6.275405012684 ohm along the load ray; the
    // margin is 100 x (6.9873 - 6.275405) / 6.9873 = 10.188413 %.
    let cmp = c.compare_with_limit(at(58.7), 6.9873).unwrap();
    assert_close(cmp.ray.reach, 6.275_405_012_684, 1.0e-11);
    assert_close(cmp.margin_percent, 10.188_413_082_5, 1.0e-8);
    assert!(cmp.met);
}

// ---------------------------------------------------------------------------
// Mho
// ---------------------------------------------------------------------------

#[test]
fn mho_through_origin_matches_closed_form_at_many_angles() {
    for (reach, mta) in [(7.793, 85.0), (20.0, 90.0), (0.37, 60.0), (155.0, 12.5)] {
        let c = built(&mho(reach, 0.0, mta));
        let mut theta = -360.0;
        while theta <= 540.0 {
            let t = c.ray_test(at(theta)).unwrap();
            // rho_max = reach x cos(MTA - theta), 0 when the cosine is not
            // positive (architecture 12.2).
            let expected = (reach * math::cos((mta - theta).to_radians())).max(0.0);
            assert_close(t.reach, expected, 1.0e-12 * reach);
            if expected > 1.0e-9 * reach {
                assert_intervals(&t.intervals, &[(0.0, expected)], 1.0e-12 * reach);
                assert_eq!(t.intervals[0][0], 0.0);
            } else {
                assert!(t.intervals.is_empty(), "theta {theta}: {:?}", t.intervals);
            }
            theta += 0.25;
        }
    }
}

#[test]
fn offset_mho_matches_closed_form() {
    // Circle on the diameter from -o to F along MTA; the ray at d = MTA -
    // theta leaves it at the positive root of
    // rho^2 - rho (F - o) cos d - F o = 0.
    for (f, o, mta) in [
        (8.3, 2.5, 85.0),
        (20.0, 8.0, 85.0),
        (6.0, 7.5, 85.0),
        (10.0, 0.01, 30.0),
    ] {
        let c = built(&mho(f, o, mta));
        let mut theta = -180.0;
        while theta < 180.0 {
            let b = (f - o) * math::cos((mta - theta).to_radians());
            let expected = 0.5 * (b + (b * b + 4.0 * f * o).sqrt());
            let t = c.ray_test(at(theta)).unwrap();
            assert_intervals(&t.intervals, &[(0.0, expected)], 1.0e-12 * (f + o));
            assert_close(t.reach, expected, 1.0e-12 * (f + o));
            theta += 1.7;
        }
    }
}

#[test]
fn architecture_examples_of_section_12_1() {
    // "a mho with forward reach 20 ohm, reverse offset 8 ohm and MTA 85
    // degrees, directional toward the generating units, reaches 8.37 ohm
    // along the load ray of Option 1a at 58.7 degrees": reversed, so the ray
    // at 58.7 + 180 degrees. Reference: 8.366362975929.
    assert_close(
        ray(&mho(20.0, 8.0, 85.0), 58.7 + 180.0).reach,
        8.366_362_975_929,
        1.0e-11,
    );
    // "with reach 8.3 ohm and MTA 85 degrees a reverse offset of 2.5 ohm
    // reaches 7.845 ohm along the ray at 58.7 degrees, the same element
    // without offset 7.441 ohm". Reference: 7.844714403762, 7.440837372183.
    assert_close(
        ray(&mho(8.3, 2.5, 85.0), 58.7).reach,
        7.844_714_403_762,
        1.0e-11,
    );
    assert_close(
        ray(&mho(8.3, 0.0, 85.0), 58.7).reach,
        7.440_837_372_183,
        1.0e-11,
    );
    // Fixture v07: reach 6, offset 7.5, MTA 85 at 58.7 degrees: 6.069 as
    // entered, 7.414 reversed. Reference: 6.069450545118, 7.414180190693.
    assert_close(
        ray(&mho(6.0, 7.5, 85.0), 58.7).reach,
        6.069_450_545_118,
        1.0e-11,
    );
    assert_close(
        ray(&mho(6.0, 7.5, 85.0), 238.7).reach,
        7.414_180_190_693,
        1.0e-11,
    );
}

#[test]
fn both_offset_forms_of_the_same_circle_agree() {
    // Values that are exact in binary: the two forms give the same bits.
    let forward = built(&mho(8.25, 2.5, 85.0));
    let diameter = built(&mho_diameter(10.75, -2.5, 85.0));
    assert_eq!(forward, diameter);
    let mut theta = -180.0;
    while theta <= 180.0 {
        assert_eq!(
            forward.ray_test(at(theta)).unwrap(),
            diameter.ray_test(at(theta)).unwrap()
        );
        theta += 7.3;
    }
    // Values that are not exact in binary (10.8 - 2.5 is not 8.3 to the last
    // bit): equal to rounding.
    let forward = built(&mho(8.3, 2.5, 85.0));
    let diameter = built(&mho_diameter(10.8, -2.5, 85.0));
    let mut theta = -180.0;
    while theta <= 180.0 {
        let (a, b) = (
            forward.ray_test(at(theta)).unwrap(),
            diameter.ray_test(at(theta)).unwrap(),
        );
        assert_close(a.reach, b.reach, 1.0e-13 * 10.8);
        assert_eq!(a.intervals.len(), b.intervals.len());
        theta += 7.3;
    }
    // The same for a lens.
    let forward = built(&lens(8.25, 2.5, 75.0, 70.0));
    let diameter = built(&lens_diameter(10.75, -2.5, 75.0, 70.0));
    let mut theta = -180.0;
    while theta <= 180.0 {
        assert_eq!(
            forward.ray_test(at(theta)).unwrap(),
            diameter.ray_test(at(theta)).unwrap()
        );
        theta += 7.3;
    }
}

// ---------------------------------------------------------------------------
// Lens and tomato
// ---------------------------------------------------------------------------

#[test]
fn lens_and_tomato_match_the_reference() {
    // Reference values (Python, from |arg((Z_F - Z)/(Z - Z_R))| < angle).
    let l1 = lens(10.0, 2.0, 75.0, 60.0);
    for (theta, to) in [
        (30.0, 4.867_098_869_638),
        (60.0, 8.334_049_443_865),
        (75.0, 10.0),
        (100.0, 7.128_224_758_923),
        (200.0, 1.675_176_576_684),
        (-20.0, 2.068_721_524_085),
        (255.0, 2.0),
    ] {
        let t = ray(&l1, theta);
        assert_intervals(&t.intervals, &[(0.0, to)], 1.0e-10);
        assert_close(t.reach, to, 1.0e-10);
    }
    let t1 = lens(10.0, 2.0, 75.0, 120.0);
    for (theta, to) in [
        (30.0, 12.195_749_364_819),
        (60.0, 11.291_760_541_660),
        (75.0, 10.0),
        (100.0, 11.864_192_267_029),
        (200.0, 5.048_339_243_228),
        (-20.0, 8.545_112_577_127),
        (255.0, 2.0),
    ] {
        let t = ray(&t1, theta);
        assert_intervals(&t.intervals, &[(0.0, to)], 1.0e-10);
        assert_close(t.reach, to, 1.0e-10);
    }
    // Lens and tomato on the diameter from 2 to 8 ohm at 80 degrees: the
    // origin is outside, the ray enters and leaves.
    let l2 = lens_diameter(6.0, 2.0, 80.0, 70.0);
    for (theta, from, to) in [
        (80.0, 2.0, 8.0),
        (70.0, 2.201_678_639_055, 7.267_182_283_635),
        (60.0, 2.680_109_122_295, 5.969_906_175_424),
        (95.0, 2.384_752_744_327, 6.709_290_947_692),
    ] {
        assert_intervals(&ray(&l2, theta).intervals, &[(from, to)], 1.0e-10);
    }
    assert!(ray(&l2, 260.0).intervals.is_empty());
    assert_eq!(ray(&l2, 260.0).reach, 0.0);
    let t2 = lens_diameter(6.0, 2.0, 80.0, 110.0);
    for (theta, from, to) in [
        (80.0, 2.0, 8.0),
        (70.0, 1.927_836_913_728, 8.299_457_223_826),
        (50.0, 2.087_502_215_088, 7.664_662_525_555),
        (110.0, 2.087_502_215_088, 7.664_662_525_555),
    ] {
        assert_intervals(&ray(&t2, theta).intervals, &[(from, to)], 1.0e-10);
    }
    assert!(ray(&t2, 260.0).intervals.is_empty());
}

#[test]
fn lens_at_90_degrees_is_the_mho() {
    let circle = built(&mho(10.0, 2.0, 75.0));
    let lens_90 = built(&lens(10.0, 2.0, 75.0, 90.0));
    let mut theta = -180.0;
    while theta <= 180.0 {
        let (a, b) = (
            circle.ray_test(at(theta)).unwrap(),
            lens_90.ray_test(at(theta)).unwrap(),
        );
        assert_eq!(a.intervals, b.intervals);
        theta += 3.1;
    }
}

#[test]
fn lens_and_tomato_agree_with_a_brute_force_scan() {
    for comparator in [60.0, 120.0] {
        let s = lens(1.0, 0.2, 75.0, comparator);
        for theta in [30.0, 100.0, 200.0, -20.0] {
            assert_scan(&s, theta);
        }
        let s = lens_diameter(0.6, 0.2, 80.0, comparator - 5.0);
        for theta in [70.0, 95.0] {
            assert_scan(&s, theta);
        }
    }
}

/// Sine of an angle between 0 and 180 degrees. Above 90 degrees it is
/// taken of 180 degrees less the angle, a difference without rounding:
/// the sine of the platform, given radians next to pi, is wrong from the
/// eighth digit on.
fn sin_deg(deg: f64) -> f64 {
    if deg > 90.0 {
        math::sin((180.0 - deg).to_radians())
    } else {
        math::sin(deg.to_radians())
    }
}

#[test]
fn lens_through_the_origin_matches_closed_form() {
    // With Z_R at the origin the boundary arg((Z_F - Z) / Z) = +-a gives,
    // for a ray at the angle d from the MTA,
    //   rho = F sin(a - |d|) / sin(a)   for |d| < a, no operation otherwise
    // (a = 90 degrees: F cos d).
    let f = 10.0;
    for comparator in [
        1.0, 5.0, 45.0, 60.0, 89.999, 90.0, 90.001, 120.0, 175.0, 179.0,
    ] {
        let c = built(&lens(f, 0.0, 75.0, comparator));
        for fraction in [-0.999, -0.75, -0.5, -0.1, 0.0, 0.3, 0.5, 0.9, 0.999] {
            let d: f64 = fraction * comparator;
            let expected = f * sin_deg(comparator - d.abs()) / sin_deg(comparator);
            let t = c.ray_test(at(75.0 + d)).unwrap();
            // d(rho)/d(theta) = F cos(a - |d|) / sin(a), at most F / sin(a).
            // The angle 75 + d is rounded to 1.4e-14 degree (2.5e-16 rad)
            // and the direction of the ray to about as much again: the
            // term 1e-15 rad / sin(a), 6e-14 at the ends of the range of
            // the comparator angle, 1 and 179 degrees.
            let tol = expected * 1.0e-11 + f * (1.0e-11 + 1.0e-15 / sin_deg(comparator));
            assert_close(t.reach, expected, tol);
            assert_intervals(&t.intervals, &[(0.0, expected)], tol);
        }
        for fraction in [1.001, 1.5, -1.001, -2.0] {
            let d: f64 = fraction * comparator;
            if d.abs() < 180.0 {
                let t = c.ray_test(at(75.0 + d)).unwrap();
                assert_eq!(t.reach, 0.0, "comparator {comparator}, d {d}: {t:?}");
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Quadrilateral
// ---------------------------------------------------------------------------

#[test]
fn quadrilateral_matches_the_reference() {
    // Reference values (Python, lines by their intercepts).
    let q = quad(8.0, 1.5, 3.0, 70.0);
    for (theta, to) in [
        (1.0, 3.019_641_138_937),
        (30.0, 4.385_706_600_245),
        (70.0, 8.513_422_179_807),
        (110.0, 4.385_706_600_245),
        (179.0, 2.981_515_049_105),
        (250.0, 1.596_266_658_714),
        (-45.0, 2.121_320_343_560),
    ] {
        let t = ray(&q, theta);
        assert_intervals(&t.intervals, &[(0.0, to)], 1.0e-10);
        assert_close(t.reach, to, 1.0e-10);
    }
    // Hand values: along the sides (70 degrees) the ray leaves at the
    // reactance line, 8 / sin 70; straight up it leaves at X = 8; straight
    // down at X = -1.5.
    assert_close(
        ray(&q, 70.0).reach,
        8.0 / math::sin(70.0_f64.to_radians()),
        1.0e-12,
    );
    assert_close(ray(&q, 90.0).reach, 8.0, 1.0e-12);
    assert_close(ray(&q, -90.0).reach, 1.5, 1.0e-12);
}

#[test]
fn quadrilateral_corners_and_extent() {
    let c = built(&quad(8.0, 1.5, 3.0, 70.0));
    let Shape::Quadrilateral { corners, .. } = c.shape.clone() else {
        panic!("quadrilateral expected");
    };
    let cot = 1.0 / tan(70.0_f64.to_radians());
    let expected = [
        (3.0 - 1.5 * cot, -1.5),
        (3.0 + 8.0 * cot, 8.0),
        (-3.0 + 8.0 * cot, 8.0),
        (-3.0 - 1.5 * cot, -1.5),
    ];
    for (a, e) in corners.iter().zip(&expected) {
        assert_close(a.r, e.0, 1.0e-13);
        assert_close(a.x, e.1, 1.0e-13);
    }
    // The farthest corner is the upper right one.
    assert_close(c.extent, math::hypot(3.0 + 8.0 * cot, 8.0), 1.0e-13);
}

#[test]
fn quadrilateral_agrees_with_a_brute_force_scan() {
    let s = quad(0.8, 0.15, 0.3, 70.0);
    for theta in [1.0, 30.0, 110.0, 250.0] {
        assert_scan(&s, theta);
    }
    let s = quad(0.5, 0.0, 0.4, 90.0);
    for theta in [20.0, 160.0] {
        assert_scan(&s, theta);
    }
}

// ---------------------------------------------------------------------------
// Polygon
// ---------------------------------------------------------------------------

const P1: [(f64, f64); 7] = [
    (-1.0, -1.0),
    (4.0, -0.5),
    (5.0, 3.0),
    (2.5, 2.0),
    (3.0, 6.0),
    (-1.0, 7.0),
    (-2.0, 3.0),
];

/// A square with a notch cut in from the right between X = 2 and X = 3.
const P3: [(f64, f64); 8] = [
    (-1.0, -1.0),
    (6.0, -1.0),
    (6.0, 2.0),
    (2.0, 2.0),
    (2.0, 3.0),
    (6.0, 3.0),
    (6.0, 6.0),
    (-1.0, 6.0),
];

#[test]
fn polygon_matches_the_reference() {
    let p1 = polygon(&P1);
    for (theta, to) in [
        (10.0, 4.429_944_157_227),
        (35.0, 4.066_435_493_398),
        (45.0, 3.636_549_160_388),
        (60.0, 5.743_505_394_631),
        (90.0, 6.75),
        (135.0, 2.357_022_603_955),
        (200.0, 1.219_277_074_944),
        (300.0, 0.982_505_502_884),
    ] {
        let t = ray(&p1, theta);
        assert_intervals(&t.intervals, &[(0.0, to)], 1.0e-10);
        assert_close(t.reach, to, 1.0e-10);
    }
    // A triangle away from the origin.
    let p2 = polygon(&[(2.0, 1.0), (5.0, 1.0), (3.5, 4.0)]);
    for (theta, from, to) in [
        (15.0, 3.863_703_305_156, 5.021_293_255_826),
        (20.0, 2.923_804_400_163, 4.951_820_174_195),
        (30.0, 2.434_964_517_348, 4.928_203_230_276),
        (45.0, 4.242_640_687_119, 5.185_449_728_701),
    ] {
        assert_intervals(&ray(&p2, theta).intervals, &[(from, to)], 1.0e-10);
    }
    assert!(ray(&p2, 50.0).intervals.is_empty());
    assert_eq!(ray(&p2, 50.0).reach, 0.0);
}

#[test]
fn polygon_with_a_notch_gives_two_intervals() {
    let p3 = polygon(&P3);
    // Hand values at 30 degrees: the ray leaves at X = 2 (rho = 2 / sin 30 =
    // 4), returns at X = 3 (rho = 6) and leaves at R = 6 (rho = 6 / cos 30).
    let t = ray(&p3, 30.0);
    assert_intervals(
        &t.intervals,
        &[(0.0, 4.0), (6.0, 6.928_203_230_275_509)],
        1.0e-12,
    );
    assert_close(t.reach, 6.928_203_230_275_509, 1.0e-12);
    // Reference at 40 and 20 degrees.
    assert_intervals(
        &ray(&p3, 40.0).intervals,
        &[
            (0.0, 3.111_447_653_721),
            (4.667_171_480_581, 7.832_443_735_994),
        ],
        1.0e-10,
    );
    assert_intervals(
        &ray(&p3, 20.0).intervals,
        &[(0.0, 5.847_608_800_326)],
        1.0e-10,
    );
    // The order of the corners does not matter.
    let mut reversed = P3;
    reversed.reverse();
    assert_eq!(
        ray(&polygon(&reversed), 40.0).intervals,
        ray(&p3, 40.0).intervals
    );
    // A first corner repeated at the end, and a corner entered twice, give
    // the same polygon.
    let mut repeated = P3.to_vec();
    repeated.insert(3, P3[3]);
    repeated.push(P3[0]);
    assert_eq!(ray(&polygon(&repeated), 40.0), ray(&p3, 40.0));
}

#[test]
fn polygon_agrees_with_a_brute_force_scan() {
    let scale = |pts: &[(f64, f64)], k: f64| -> Vec<(f64, f64)> {
        pts.iter().map(|p| (p.0 * k, p.1 * k)).collect()
    };
    let p1 = polygon(&scale(&P1, 0.1));
    for theta in [10.0, 45.0, 60.0, 200.0] {
        assert_scan(&p1, theta);
    }
    let p3 = polygon(&scale(&P3, 0.1));
    for theta in [30.0, 40.0, 20.0] {
        assert_scan(&p3, theta);
    }
    let p2 = polygon(&scale(&[(2.0, 1.0), (5.0, 1.0), (3.5, 4.0)], 0.2));
    for theta in [20.0, 45.0] {
        assert_scan(&p2, theta);
    }
}

// ---------------------------------------------------------------------------
// Blinders
// ---------------------------------------------------------------------------

#[test]
fn blinders_in_both_measures() {
    // Mho 10 ohm at 85 degrees with blinders inclined at 85 degrees that
    // cross the R axis at +-2 ohm. Reference values.
    let expected = [
        (20.0, 2.198_358_465_724),
        (58.7, 4.496_770_355_295),
        (85.0, 10.0),
        (120.0, 3.473_624_908_406),
        (150.0, 2.198_358_465_724),
    ];
    let by_intercept = with_blinders(
        mho(10.0, 0.0, 85.0),
        2.0,
        85.0,
        BlinderMeasure::RAxisIntercept,
    );
    // The same lines by their perpendicular distance, 2 sin 85.
    let by_distance = with_blinders(
        mho(10.0, 0.0, 85.0),
        2.0 * math::sin(85.0_f64.to_radians()),
        85.0,
        BlinderMeasure::Perpendicular,
    );
    for (theta, to) in expected {
        let a = ray(&by_intercept, theta);
        let b = ray(&by_distance, theta);
        assert_intervals(&a.intervals, &[(0.0, to)], 1.0e-10);
        assert_intervals(&b.intervals, &[(0.0, to)], 1.0e-10);
        assert_close(a.reach, b.reach, 1.0e-13);
    }
    // Hand values at 58.7 degrees: the blinder is left at
    // rho = 2 sin 85 / sin(85 - 58.7) = 4.4967703553, the circle at
    // 10 cos(26.3) = 8.9649; the blinder decides.
    let t = ray(&by_intercept, 58.7);
    let exit = 2.0 * math::sin(85.0_f64.to_radians()) / math::sin(26.3_f64.to_radians());
    assert_close(t.reach, exit, 1.0e-12);
    // Along the blinders the ray never leaves them.
    let t = ray(&by_intercept, 85.0);
    assert_close(t.reach, 10.0, 1.0e-12);

    // Offset mho 10 / 3 at 80 degrees, blinders at 60 degrees, 1.5 ohm
    // perpendicular. Reference values.
    let b3 = with_blinders(
        mho(10.0, 3.0, 80.0),
        1.5,
        60.0,
        BlinderMeasure::Perpendicular,
    );
    for (theta, to) in [
        (0.0, 1.732_050_807_569),
        (20.0, 2.333_585_740_291),
        (40.0, 4.385_706_600_245),
        (60.0, 9.677_744_268_363),
        (80.0, 4.385_706_600_245),
        (140.0, 1.523_139_917_829),
        (220.0, 3.417_089_695_727),
        (300.0, 1.732_050_807_569),
    ] {
        assert_intervals(&ray(&b3, theta).intervals, &[(0.0, to)], 1.0e-10);
    }
}

#[test]
fn blinders_agree_with_a_brute_force_scan() {
    let s = with_blinders(
        mho(1.0, 0.3, 80.0),
        0.15,
        60.0,
        BlinderMeasure::Perpendicular,
    );
    for theta in [20.0, 80.0, 220.0] {
        assert_scan(&s, theta);
    }
    let s = with_blinders(
        mho(1.0, 0.0, 85.0),
        0.2,
        85.0,
        BlinderMeasure::RAxisIntercept,
    );
    for theta in [58.7, 120.0] {
        assert_scan(&s, theta);
    }
    // Blinders that cut a polygon into two pieces: a bar from X = 1 to 3
    // and vertical blinders at +-1 (reference: 1.1547 to 2 at 60 degrees).
    let bar = with_blinders(
        polygon(&[(-4.0, 1.0), (4.0, 1.0), (4.0, 3.0), (-4.0, 3.0)]),
        1.0,
        90.0,
        BlinderMeasure::RAxisIntercept,
    );
    assert_intervals(&ray(&bar, 90.0).intervals, &[(1.0, 3.0)], 1.0e-12);
    assert_intervals(
        &ray(&bar, 60.0).intervals,
        &[(1.154_700_538_379, 2.0)],
        1.0e-10,
    );
    assert_intervals(
        &ray(&bar, 120.0).intervals,
        &[(1.154_700_538_379, 2.0)],
        1.0e-10,
    );
    assert!(ray(&bar, 30.0).intervals.is_empty());
}

// ---------------------------------------------------------------------------
// Load encroachment
// ---------------------------------------------------------------------------

#[test]
fn load_encroachment_impedance_arc() {
    // Mho 10 ohm at 85 degrees; load region beyond 4 ohm between -20 and
    // +40 degrees. Reference values.
    let s = with_arc(mho(10.0, 0.0, 85.0), 4.0, 40.0, -20.0);
    for (theta, to) in [
        (30.0, 4.0),
        (39.9, 4.0),
        (40.1, 7.083_398_377_245),
        (50.0, 8.191_520_442_890),
        (10.0, 2.588_190_451_025),
    ] {
        let t = ray(&s, theta);
        assert_intervals(&t.intervals, &[(0.0, to)], 1.0e-10);
    }
    assert!(ray(&s, -10.0).intervals.is_empty());
    // Hand values at 30 degrees: the circle reaches 10 cos 55 = 5.7358, the
    // load region starts at 4.
    assert_eq!(ray(&s, 30.0).reach, 4.0);
    // Inside the angle limits but short of the load region: 10 cos 75 =
    // 2.588 < 4, the load region does not matter.
    assert_close(
        ray(&s, 10.0).reach,
        10.0 * math::cos(75.0_f64.to_radians()),
        1.0e-12,
    );
}

#[test]
fn load_encroachment_resistive_reach() {
    // Mho 10 / 2 at 85 degrees; load region R > 3 within +-35 degrees.
    // Reference values; inside the limits the cut is at 3 / cos(theta).
    let s = with_resistive(mho(10.0, 2.0, 85.0), 3.0, 35.0);
    for (theta, to) in [
        (20.0, 3.192_533_317_428),
        (34.9, 3.657_859_096_895),
        (35.1, 7.737_727_318_162),
        (-20.0, 3.192_533_317_428),
        (-34.0, 2.935_250_813_919),
        (0.0, 3.0),
        (60.0, 9.382_166_172_749),
    ] {
        assert_intervals(&ray(&s, theta).intervals, &[(0.0, to)], 1.0e-10);
    }
    // At -34 degrees the circle ends before the load region begins
    // (3 / cos 34 = 3.6186 > 2.9353).
    assert_close(ray(&s, -34.0).reach, 2.935_250_813_919, 1.0e-10);
}

#[test]
fn load_encroachment_agrees_with_a_brute_force_scan() {
    let s = with_arc(mho(1.0, 0.0, 85.0), 0.4, 40.0, -20.0);
    for theta in [30.0, 39.9, 40.1, 10.0] {
        assert_scan(&s, theta);
    }
    let s = with_resistive(mho(1.0, 0.2, 85.0), 0.3, 35.0);
    for theta in [20.0, 34.9, 35.1, -34.0] {
        assert_scan(&s, theta);
    }
}

#[test]
fn tomato_with_blinders_and_load_encroachment() {
    // Reference values.
    let s = with_arc(
        with_blinders(
            lens(12.0, 1.0, 80.0, 115.0),
            4.0,
            80.0,
            BlinderMeasure::RAxisIntercept,
        ),
        5.0,
        35.0,
        -15.0,
    );
    for (theta, to) in [
        (10.0, 4.192_042_083_670),
        (30.0, 5.0),
        (36.0, 5.670_745_764_491),
        (60.0, 11.517_540_966_287),
        (80.0, 12.0),
        (120.0, 6.128_355_544_952),
        (200.0, 3.341_281_747_108),
        (280.0, 1.260_060_369_135),
        (340.0, 4.0),
    ] {
        let t = ray(&s, theta);
        assert_intervals(&t.intervals, &[(0.0, to)], 1.0e-10);
        assert_close(t.reach, to, 1.0e-10);
    }
    let small = with_arc(
        with_blinders(
            lens(1.2, 0.1, 80.0, 115.0),
            0.4,
            80.0,
            BlinderMeasure::RAxisIntercept,
        ),
        0.5,
        35.0,
        -15.0,
    );
    for theta in [10.0, 30.0, 36.0, 120.0, 340.0] {
        assert_scan(&small, theta);
    }
}

// ---------------------------------------------------------------------------
// Rays on a boundary
// ---------------------------------------------------------------------------

/// A body around the origin with a tooth that hangs down to the point
/// (5, 0) of the R axis.
const TOOTH: [(f64, f64); 8] = [
    (-1.0, -1.0),
    (2.0, -1.0),
    (2.0, 1.0),
    (4.0, 1.0),
    (5.0, 0.0),
    (6.0, 1.0),
    (6.0, 3.0),
    (-1.0, 3.0),
];

#[test]
fn ray_next_to_a_tangent_of_a_circle() {
    // Circle on the diameter from 2 to 8 ohm at 80 degrees (centre 5,
    // radius 3). The tangents from the origin make asin(3/5) = 36.8699
    // degrees with the diameter and touch at sqrt(5^2 - 3^2) = 4 ohm.
    let s = mho_diameter(6.0, 2.0, 80.0);
    let half_angle = 36.869_897_645_844_01;
    // The tangent angle is not a double. At the doubles next to it the ray
    // cuts a piece shorter than 1e-6 ohm at the point of contact or cannot
    // be told from the tangent, and then touches there.
    for theta in [80.0 + half_angle, 80.0 - half_angle] {
        let t = ray(&s, theta);
        assert_eq!(t.intervals.len(), 1, "{t:?}");
        for i in &t.intervals {
            assert!(
                close(i[0], 4.0, 1.0e-6) && close(i[1], 4.0, 1.0e-6),
                "{t:?}"
            );
        }
    }
    // 1e-12 degree outside the tangent (70 doubles away) the ray passes the
    // circle by seven times the rounding of its distance from the centre:
    // nothing. No tolerance makes a ray that misses touch.
    for theta in [80.0 + half_angle + 1.0e-12, 80.0 - half_angle - 1.0e-12] {
        let t = ray(&s, theta);
        assert!(t.intervals.is_empty(), "{t:?}");
        assert_eq!(t.reach, 0.0);
    }
    // 1e-9 degree inside: 25 sin^2 d = 9 - 4.19e-10, a chord of
    // 2 x 2.05e-5 ohm about 4 ohm.
    let t = ray(&s, 80.0 + half_angle - 1.0e-9);
    assert_intervals(&t.intervals, &[(4.0 - 2.047e-5, 4.0 + 2.047e-5)], 2.0e-8);
    // One degree inside: the chord, 5 cos(35.87) -+ sqrt(9 - 25 sin^2(35.87)).
    let d = (half_angle - 1.0).to_radians();
    let half_chord = (9.0 - 25.0 * math::sin(d) * math::sin(d)).sqrt();
    let t = ray(&s, 80.0 + half_angle - 1.0);
    assert_intervals(
        &t.intervals,
        &[(
            5.0 * math::cos(d) - half_chord,
            5.0 * math::cos(d) + half_chord,
        )],
        1.0e-11,
    );
}

#[test]
fn ray_that_cannot_be_told_from_a_tangent_meets_the_circle() {
    // Circles the origin is outside of (`diameterAndOffset`: diameter,
    // offset, MTA) and a ray next to a tangent. In 80-digit arithmetic on
    // the same doubles each of these rays cuts the circle, over less than a
    // millionth of an ohm, and reaches the distance in the last column.
    // In double precision the distance of the
    // centre from the ray comes out a last place larger than the radius.
    // That difference is within the rounding of the distance, so the ray is
    // taken to meet the circle: decided on the computed numbers alone, the
    // element would not operate at all on a ray on which it does. The part
    // of the ray in the circle is taken as long as the rounding allows
    // (architecture 12.2): the reach is not below the exact one, and at
    // most 1e-7 of the distance of the centre above it.
    for (diameter, offset, mta, theta, exact) in [
        (
            13.6,
            6.0,
            90.0,
            57.910_048_743_719_7,
            10.844_353_456_519_622,
        ),
        (
            13.6,
            6.0,
            90.0,
            122.089_951_256_280_3,
            10.844_353_456_519_622,
        ),
        (6.3, 2.6, 85.0, 51.781_999_094_089_41, 4.810_405_397_946_461),
        (12.3, 4.7, 13.3, 47.828_790_273_154_64, 8.938_680_059_837_19),
    ] {
        let c = built(&mho_diameter(diameter, offset, mta));
        let t = c.ray_test(at(theta)).unwrap();
        assert_eq!(t.intervals.len(), 1, "{diameter} {offset} {mta}: {t:?}");
        let most = 1.0e-7 * (offset + 0.5 * diameter);
        assert!(t.reach >= exact, "{diameter} {offset} {mta}: {t:?}");
        assert!(t.reach <= exact + most, "{diameter} {offset} {mta}: {t:?}");
        // A short piece of the ray about the point of contact.
        assert!(t.intervals[0][0] <= t.intervals[0][1]);
        assert!(t.intervals[0][1] - t.intervals[0][0] <= 1.0e-6 + 2.0 * most);
        // A limit well inside the point of contact is not met.
        let cmp = c.compare_with_limit(at(theta), 0.9 * exact).unwrap();
        assert!(!cmp.met && cmp.margin_percent < -10.0, "{cmp:?}");
    }
    // A ray of the same kind on which double precision sees the chord: the
    // circle of 3.97 ohm from 0.8 ohm at 85 degrees and the ray at
    // 39.5411509760164 degrees, which cuts it from 1.953458452397544 to
    // 1.953458490666386 ohm in 60-digit arithmetic on the same doubles.
    // (With the sine the kernel summed itself until it took the functions
    // of `calc::math`, this ray was one of the rows above.) The chord is
    // taken with the rounding on its long side: the far end is not nearer
    // than the exact one, the near end not farther, and both lie within
    // 1e-7 of the distance of the centre (0.8 + 3.97 / 2 = 2.785 ohm).
    let c = built(&mho_diameter(3.97, 0.8, 85.0));
    let t = c.ray_test(at(39.541_150_976_016_4)).unwrap();
    assert_eq!(t.intervals.len(), 1, "{t:?}");
    assert!(t.intervals[0][0] <= 1.953_458_452_397_544, "{t:?}");
    assert!(t.reach >= 1.953_458_490_666_386, "{t:?}");
    assert_close(t.intervals[0][0], 1.953_458_452_397_544, 2.785e-7);
    assert_close(t.reach, 1.953_458_490_666_386, 2.785e-7);
    let cmp = c
        .compare_with_limit(at(39.541_150_976_016_4), 0.9 * 1.953_458_490_666_386)
        .unwrap();
    assert!(!cmp.met && cmp.margin_percent < -10.0, "{cmp:?}");

    // The circle from 2 to 8 ohm at 80 degrees (centre 5 ohm out), which
    // the ray from the origin touches at 43.13010235415598 degrees, 4 ohm
    // out. The ray 8e-14 degree outside the tangent passes the circle by
    // 2e-15 of its radius, less than the rounding of that distance: it
    // meets the circle, and reaches 4 ohm and at most 1e-7 x 5 ohm more.
    // The ray 3e-13 degree outside passes it by more: nothing.
    let c = built(&mho_diameter(6.0, 2.0, 80.0));
    let t = c.ray_test(at(43.130_102_354_155_9)).unwrap();
    assert_eq!(t.intervals.len(), 1, "{t:?}");
    assert!(t.intervals[0][0] <= 4.0 && 4.0 <= t.reach, "{t:?}");
    assert_close(t.reach, 4.0, 5.0e-7);
    let t = c.ray_test(at(43.130_102_354_155_7)).unwrap();
    assert!(t.intervals.is_empty(), "{t:?}");
    assert_eq!(t.reach, 0.0);
    // The same at the other tangent, 80 + 36.86989764584402 degrees.
    let other = ray_reach(&c, 116.869_897_645_844_1);
    assert!((4.0..=4.000_000_5).contains(&other), "{other}");
    assert_eq!(ray_reach(&c, 116.869_897_645_844_3), 0.0);
    // Behind the origin the line of the ray touches and the ray does not.
    assert_eq!(ray_reach(&c, 43.130_102_354_155_9 + 180.0), 0.0);
}

fn ray_reach(c: &Characteristic, theta_deg: f64) -> f64 {
    c.ray_test(at(theta_deg)).unwrap().reach
}

#[test]
fn ray_perpendicular_to_a_mho_through_the_origin_does_not_operate() {
    // The ray is tangent at the origin itself: reach x cos(90) = 0. The
    // origin alone is no interval.
    for mta in [85.0, 90.0, 60.0] {
        let c = built(&mho(10.0, 0.0, mta));
        for theta in [mta + 90.0, mta - 90.0, mta + 180.0] {
            let t = c.ray_test(at(theta)).unwrap();
            assert!(t.intervals.is_empty(), "{t:?}");
            assert_eq!(t.reach, 0.0);
        }
    }
}

#[test]
fn ray_through_a_corner_of_a_polygon() {
    let triangle = polygon(&[(2.0, 1.0), (5.0, 1.0), (3.5, 4.0)]);
    // Next to the corner (2, 1) and on into the triangle: it enters at
    // sqrt(5) and leaves through the side from (5, 1) to (3.5, 4), where
    // R = 5 - (X - 1) / 2 meets R = 2 X at X = 2.2, rho = 2.2 sqrt(5).
    let t = ray(&triangle, 26.565_051_177_077_99);
    assert_intervals(
        &t.intervals,
        &[(5.0_f64.sqrt(), 2.2 * 5.0_f64.sqrt())],
        1.0e-12,
    );

    // A corner that the ray meets from outside to outside: the tooth with
    // its tip on the R axis. The ray along the axis leaves the body at
    // R = 2 and touches the tip at R = 5: a second interval of no length,
    // which is the reach (module documentation, "Boundaries").
    let c = built(&polygon(&TOOTH));
    let t = c.ray_test(at(0.0)).unwrap();
    assert_eq!(t.intervals, vec![[0.0, 2.0], [5.0, 5.0]]);
    assert_eq!(t.reach, 5.0);
    // A limit of 4 ohm lies between the two: not met, and the element does
    // not operate at the limit point.
    // The two edges of the tip run at 45 degrees to the ray: the bound on
    // the rounding of the point of contact is 16 units over sin(45 deg).
    let cmp = c.compare_with_limit(at(0.0), 4.0).unwrap();
    assert!(!cmp.met && !cmp.operates_at_limit);
    assert_eq!(
        cmp.margin_percent,
        margin_over_sine(&c, 5.0, 4.0, 2.0_f64.sqrt())
    );
    assert_close(cmp.margin_percent, -25.0, 1.0e-11);
    // A limit equal to the point of contact: not met, margin 0.
    let cmp = c.compare_with_limit(at(0.0), 5.0).unwrap();
    assert!(!cmp.met && cmp.operates_at_limit);
    assert_eq!(cmp.margin_percent, 0.0);
    // The ray a millionth of a degree below the axis does not meet the tip.
    assert_close(c.ray_test(at(-1.0e-6)).unwrap().reach, 2.0, 1.0e-12);
    // Entered clockwise it is the same polygon.
    let mut clockwise = TOOTH;
    clockwise.reverse();
    assert_eq!(ray(&polygon(&clockwise), 0.0), t);
}

#[test]
fn ray_that_cannot_be_told_from_one_through_a_corner_meets_it() {
    // Triangles with a corner that the ray passes on the inside: in
    // 80-digit arithmetic on the same doubles each ray enters and leaves
    // the triangle within 1e-13 ohm of the corner, at the distance in the
    // last column (own calculation). In double precision the
    // corner comes out on the other side of the ray, by less than the
    // rounding of its distance from the ray. The corner is then taken to
    // be met: decided on the computed numbers alone, the element would not
    // operate at all on a ray on which it does.
    for (corners, theta, exact) in [
        (
            [(1.2, 8.1), (7.9, 0.5), (1.2, 2.1)],
            3.621_484_704_117_339_7,
            7.915_806_970_865_320_5,
        ),
        (
            [(2.5, 1.1), (3.5, 2.1), (9.0, 2.6)],
            30.963_756_532_073_52,
            4.081_666_326_391_71,
        ),
        (
            [(9.0, 2.3), (1.2, 6.3), (8.1, 4.9)],
            79.215_702_132_437_4,
            6.413_267_497_929_585,
        ),
        (
            [(7.3, 7.3), (7.7, 1.7), (9.0, 7.6)],
            12.449_996_507_806_6,
            7.885_429_601_486_529,
        ),
        (
            [(4.4, 8.4), (5.5, 8.1), (0.8, 3.9)],
            55.823_011_226_207_1,
            9.790_812_019_439_45,
        ),
    ] {
        let c = built(&polygon(&corners));
        let t = c.ray_test(at(theta)).unwrap();
        assert!(!t.intervals.is_empty(), "{corners:?}: {t:?}");
        assert_close(t.reach, exact, 1.0e-13);
        let cmp = c.compare_with_limit(at(theta), 0.9 * exact).unwrap();
        assert!(!cmp.met && cmp.margin_percent < -10.0, "{cmp:?}");
    }

    // The first triangle: its corner (7.9, 0.5) lies at 3.62148470411734
    // degrees, 7.9158 ohm out, and the triangle above that ray. At the
    // doubles next to that angle the corner is met.
    let c = built(&polygon(&[(1.2, 8.1), (7.9, 0.5), (1.2, 2.1)]));
    let corner = math::hypot(7.9_f64, 0.5);
    for theta in [
        3.621_484_704_117_339,
        3.621_484_704_117_339_7,
        3.621_484_704_117_34,
        3.621_484_704_117_340_6,
    ] {
        assert_close(ray_reach(&c, theta), corner, 1.0e-14);
    }
    // 4e-14 degree below it (90 doubles) the ray passes the corner by more
    // than the rounding and does not meet the triangle; 1e-11 degree above
    // it runs through the triangle over 1e-12 ohm and leaves it 3e-13 ohm
    // before the corner.
    let t = c.ray_test(at(3.621_484_704_117_3)).unwrap();
    assert!(t.intervals.is_empty(), "{t:?}");
    let t = c.ray_test(at(3.621_484_704_12)).unwrap();
    assert_eq!(t.intervals.len(), 1, "{t:?}");
    assert!(t.intervals[0][0] < t.intervals[0][1] && t.reach < corner);
    assert_close(t.reach, corner, 1.0e-12);

    // An edge both of whose corners cannot be told from points of the ray
    // lies on it: the square with its lower edge from (3, 4) to (6, 8),
    // along the ray at atan(4/3). The sine and cosine of that angle are not
    // 0.8 and 0.6 to the last place, and the reach is the far corner.
    let tilted = polygon(&[(3.0, 4.0), (6.0, 8.0), (2.0, 11.0), (-1.0, 7.0)]);
    assert_close(ray(&tilted, 53.130_102_354_155_98).reach, 10.0, 1.0e-14);
    assert_intervals(
        &ray(&tilted, 53.130_102_354_155_98).intervals,
        &[(5.0, 10.0)],
        1.0e-14,
    );
}

#[test]
fn ray_along_an_edge_operates_along_it() {
    // A square whose lower edge lies on the R axis from 1 to 3.
    let square = polygon(&[(1.0, 0.0), (3.0, 0.0), (3.0, 2.0), (1.0, 2.0)]);
    let t = ray(&square, 0.0);
    assert_eq!(t.intervals, vec![[1.0, 3.0]]);
    assert_eq!(t.reach, 3.0);
    assert!(ray(&square, 180.0).intervals.is_empty());
    // The same square entered clockwise, and the edge on the other side of
    // the ray.
    let clockwise = polygon(&[(1.0, 2.0), (3.0, 2.0), (3.0, 0.0), (1.0, 0.0)]);
    assert_eq!(ray(&clockwise, 0.0).intervals, vec![[1.0, 3.0]]);
    let below = polygon(&[(1.0, 0.0), (3.0, 0.0), (3.0, -2.0), (1.0, -2.0)]);
    assert_eq!(ray(&below, 0.0).intervals, vec![[1.0, 3.0]]);
    // An edge on the X axis, the ray straight up.
    let upright = polygon(&[(0.0, 1.0), (0.0, 3.0), (-2.0, 3.0), (-2.0, 1.0)]);
    assert_eq!(ray(&upright, 90.0).intervals, vec![[1.0, 3.0]]);
    // Along an edge and then on through the inside: the edge from (1, 0) to
    // (2, 0), then the part of the polygon that extends below the axis.
    let step = polygon(&[
        (1.0, 0.0),
        (2.0, 0.0),
        (2.0, -1.0),
        (4.0, -1.0),
        (4.0, 1.0),
        (1.0, 1.0),
    ]);
    assert_eq!(ray(&step, 0.0).intervals, vec![[1.0, 4.0]]);
    // Quadrilateral without reverse reactive reach: its lower edge is the R
    // axis from -3 to 3.
    let q = quad(8.0, 0.0, 3.0, 70.0);
    assert_intervals(&ray(&q, 0.0).intervals, &[(0.0, 3.0)], 1.0e-15);
    assert_intervals(&ray(&q, 180.0).intervals, &[(0.0, 3.0)], 1.0e-15);
    // Just above the axis the reach is the same; just below there is none.
    assert_close(ray(&q, 1.0e-6).reach, 3.0, 1.0e-6);
    assert_eq!(ray(&q, -1.0e-6).reach, 0.0);
    assert!(ray(&q, -1.0e-6).intervals.is_empty());
    // A ray along a blinder: mho 10 ohm at 90 degrees, vertical blinders at
    // +-2; the ray straight up is between them all the way.
    let s = with_blinders(
        mho(10.0, 0.0, 90.0),
        2.0,
        90.0,
        BlinderMeasure::RAxisIntercept,
    );
    assert_eq!(ray(&s, 90.0).intervals, vec![[0.0, 10.0]]);
}

#[test]
fn ray_on_an_angle_limit_of_the_load_region_is_not_blocked() {
    // Architecture 12.1 step 2: the load region is `|Z| > reach` and
    // `negativeAngleDeg < arg(Z) < positiveAngleDeg`. No limit of it
    // belongs to it: a boundary counts on the side that cannot make a
    // setting pass, and on an angle limit the element operates as if the
    // load region were not there.
    //
    // Mho 10 ohm at 85 degrees, load region beyond 4 ohm from -20 to +40
    // degrees. At 40 degrees the circle decides, 10 cos 45 =
    // 7.0710678118654755; the next angle below it is blocked at 4 ohm.
    let s = with_arc(mho(10.0, 0.0, 85.0), 4.0, 40.0, -20.0);
    let on_the_limit = ray(&s, 40.0);
    assert_eq!(on_the_limit.intervals.len(), 1);
    assert_close(on_the_limit.reach, 7.071_067_811_865_475_5, 1.0e-12);
    assert_eq!(ray(&s, 40.0 - 1.0e-9).reach, 4.0);
    assert_eq!(ray(&s, 39.999_999_999_999_99).reach, 4.0);
    assert_close(
        ray(&s, 40.000_000_000_000_01).reach,
        7.071_067_811_865_475_5,
        1.0e-12,
    );
    // The same angle given as 400 degrees.
    assert_close(ray(&s, 400.0).reach, 7.071_067_811_865_475_5, 1.0e-12);
    // The lower limit: at -20 degrees the circle does not operate at all.
    assert_eq!(ray(&s, -20.0).reach, 0.0);

    // The example of architecture 12.1 and of the methods document, section
    // 3.6: mho 12 ohm at 80 degrees, load region beyond 4 ohm from -30 to
    // 30 degrees. At 29 degrees the element reaches 4 ohm; at 30 degrees
    // the circle decides, 12 cos 50 = 7.71345131623847 ohm (own
    // calculation).
    let example = with_arc(mho(12.0, 0.0, 80.0), 4.0, 30.0, -30.0);
    assert_eq!(ray(&example, 29.0).reach, 4.0);
    assert_close(ray(&example, 30.0).reach, 7.713_451_316_238_47, 1.0e-12);

    // The inputs of the review: mho 12 / 1 / 80, load region beyond 4 ohm
    // from 0 to 30 degrees, limit 6 ohm at 30 degrees. The ray lies on the
    // upper limit and is not blocked: rho is the positive root of
    // rho^2 - 11 cos 50 rho - 12 = 0, 8.484935000275499 ohm; not met,
    // margin 100 (6 - 8.484935000275499) / 6 = -41.415583337924986 % (own
    // calculation, 60 digits). One billionth of a degree inside the region
    // the ray is blocked at 4 ohm and the limit is met with
    // 100 (6 - 4) / 6 = 33.33 %.
    let s = with_arc(mho(12.0, 1.0, 80.0), 4.0, 30.0, 0.0);
    let cmp = built(&s).compare_with_limit(at(30.0), 6.0).unwrap();
    assert_intervals(&cmp.ray.intervals, &[(0.0, 8.484_935_000_275_499)], 1.0e-12);
    assert!(!cmp.met);
    assert!(cmp.operates_at_limit);
    assert_close(cmp.margin_percent, -41.415_583_337_924_986, 1.0e-10);
    let inside = built(&s)
        .compare_with_limit(at(29.999_999_999), 6.0)
        .unwrap();
    assert_eq!(inside.ray.reach, 4.0);
    assert!(inside.met);
    assert_close(inside.margin_percent, 33.333_333_333_333_336, 1.0e-12);
    assert_close(ray(&s, 30.000_000_001).reach, 8.484_935_000_275_499, 1.0e-8);
    // The lower limit at 0 degrees, the ray along the +R axis: mho
    // 8 / 1 / 85 reaches the positive root of rho^2 - 7 cos 85 rho - 8 = 0,
    // 3.1498741828483827 ohm, although the load region begins at 0.5 ohm
    // just above the axis.
    let s = with_arc(mho(8.0, 1.0, 85.0), 0.5, 40.0, 0.0);
    assert_close(ray(&s, 0.0).reach, 3.149_874_182_848_382_7, 1.0e-13);
    assert_eq!(ray(&s, 1.0e-9).reach, 0.5);

    // The upper limit equal to the load angle of Option 1a (58.700602135
    // degrees, limit 6.9865445856 ohm, `spec/examples`): mho 8 / 1 / 85
    // with a load region beyond 4 ohm. The circle decides: the positive
    // root of rho^2 - 7 cos 26.299397865 rho - 8 = 0, 7.3620861274664335
    // ohm; not met, margin -5.375211411954119 %.
    let (theta, z) = (58.700_602_135, 6.986_544_585_6);
    let s = with_arc(mho(8.0, 1.0, 85.0), 4.0, theta, -10.0);
    let cmp = built(&s).compare_with_limit(at(theta), z).unwrap();
    assert_close(cmp.ray.reach, 7.362_086_127_466_433_5, 1.0e-12);
    assert!(!cmp.met);
    assert_close(cmp.margin_percent, -5.375_211_411_954_119, 1.0e-10);

    // `resistiveReach`: `R > resistiveReach` and `|arg(Z)| < angleDeg`.
    // On the limit the circle decides again; one billionth of a degree
    // inside, the ray is blocked at resistiveReach / cos(theta):
    // 2 / cos(58.700602135) = 3.849780545691989.
    let s = with_resistive(mho(8.0, 1.0, 85.0), 2.0, theta);
    assert_close(ray(&s, theta).reach, 7.362_086_127_466_433_5, 1.0e-12);
    assert_close(ray(&s, theta - 1.0e-9).reach, 3.849_780_545_691_989, 1.0e-8);
    // Below the R axis the circle ends before the load region begins: the
    // positive root of rho^2 - 7 cos(85 + theta) rho - 8 = 0, 1.1738 ohm.
    let b = 7.0 * math::cos((85.0 + theta).to_radians());
    assert_close(
        ray(&s, -theta).reach,
        0.5 * (b + (b * b + 32.0).sqrt()),
        1.0e-13,
    );
    // Mho 10 / 2 / 85, R > 3 within +-35 degrees: at 35 degrees the circle,
    // 7.729717543928037; just inside, 3 / cos 35 = 3.662323766284368. At
    // -35 degrees the circle ends at 2.898979485566356 ohm, before the
    // load region begins.
    let s = with_resistive(mho(10.0, 2.0, 85.0), 3.0, 35.0);
    assert_close(ray(&s, 35.0).reach, 7.729_717_543_928_037, 1.0e-12);
    assert_close(ray(&s, 35.000_000_001).reach, 7.729_717_543_928_037, 1.0e-8);
    assert_close(ray(&s, 34.999_999_999).reach, 3.662_323_766_284_368, 1.0e-8);
    assert_close(ray(&s, -35.0).reach, 2.898_979_485_566_356, 1.0e-12);
}

#[test]
fn point_on_an_angle_limit_is_not_in_the_load_region() {
    // Architecture 12.1: negativeAngleDeg < arg(Z) < positiveAngleDeg.
    // The outline is traced with the test of a point, where a ray on a
    // limit never comes by; the limits do not belong to the region there
    // either.
    let direction = |deg: f64| {
        let (sin, cos) = sin_cos_deg(deg);
        Point { r: cos, x: sin }
    };
    for (negative, inside, outside) in [
        (-10.0, [0.0, 29.0, -9.0], [31.0, -11.0, 180.0, -90.0]),
        (0.0, [1.0e-9, 15.0, 29.0], [31.0, -1.0e-9, 180.0, -90.0]),
        // The lowest limit of architecture 19.3 item 10.
        (-90.0, [0.0, 29.0, -89.0], [31.0, 91.0, 180.0, -91.0]),
    ] {
        let region = built(&with_arc(mho(8.0, 1.0, 85.0), 4.0, 30.0, negative))
            .load
            .unwrap();
        assert!(!region.between_limits(region.up), "{negative}");
        assert!(!region.between_limits(region.down), "{negative}");
        for deg in inside {
            assert!(region.between_limits(direction(deg)), "{negative}: {deg}");
        }
        for deg in outside {
            assert!(!region.between_limits(direction(deg)), "{negative}: {deg}");
        }
    }
    // Where the direction of a limit is exact in double precision the
    // limit itself is exact: the +R axis for a lower limit of 0 degrees,
    // the -X axis for one of -90 degrees.
    let at = |r: f64, x: f64| Point { r, x };
    let region = built(&with_arc(mho(8.0, 1.0, 85.0), 4.0, 30.0, 0.0))
        .load
        .unwrap();
    assert!(!region.between_limits(at(5.0, 0.0)));
    assert!(region.between_limits(at(5.0, 1.0e-12)));
    assert!(!region.between_limits(at(5.0, -1.0e-12)));
    let region = built(&with_arc(mho(8.0, 1.0, 85.0), 4.0, 30.0, -90.0))
        .load
        .unwrap();
    assert!(!region.between_limits(at(0.0, -5.0)));
    assert!(region.between_limits(at(1.0e-12, -5.0)));
    assert!(!region.between_limits(at(-1.0e-12, -5.0)));
    // The origin is on both limits.
    assert!(!region.between_limits(Point::ORIGIN));
    // `resistiveReach`: |arg(Z)| < angleDeg.
    let region = built(&with_resistive(mho(8.0, 1.0, 85.0), 3.0, 35.0))
        .load
        .unwrap();
    assert!(!region.between_limits(region.up));
    assert!(!region.between_limits(region.down));
    for deg in [0.0, 34.0, -34.0] {
        assert!(region.between_limits(direction(deg)), "{deg}");
    }
    for deg in [36.0, -36.0, 180.0] {
        assert!(!region.between_limits(direction(deg)), "{deg}");
    }
}

#[test]
fn point_on_the_near_boundary_is_not_in_the_load_region() {
    // Architecture 12.1 step 2: `|Z| > reach` and `R > resistiveReach`. A
    // point at the reach itself is not in the load region.
    let at = |r: f64, x: f64| Point { r, x };
    let arc = built(&with_arc(mho(10.0, 0.0, 85.0), 4.0, 30.0, -20.0))
        .load
        .unwrap();
    for on in [at(4.0, 0.0), at(0.0, 4.0), at(-4.0, 0.0), at(0.0, -4.0)] {
        assert!(!arc.beyond_front(on), "{on:?}");
    }
    assert!(arc.beyond_front(at(4.000_000_000_000_001, 0.0)));
    assert!(!arc.beyond_front(at(3.999_999_999_999_999_6, 0.0)));
    assert!(!arc.beyond_front(Point::ORIGIN));
    let line = built(&with_resistive(mho(10.0, 0.0, 85.0), 3.0, 30.0))
        .load
        .unwrap();
    for on in [at(3.0, 0.0), at(3.0, 0.5), at(3.0, -7.0)] {
        assert!(!line.beyond_front(on), "{on:?}");
    }
    assert!(line.beyond_front(at(3.000_000_000_000_000_4, 0.5)));
    assert!(!line.beyond_front(at(2.999_999_999_999_999_6, 0.5)));
    assert!(!line.beyond_front(at(-3.5, 0.0)));
}

#[test]
fn load_region_down_to_minus_90_degrees() {
    // The catalogue admits a `negativeAngleDeg` from -90 to 0 degrees
    // (architecture 19.3 item 10). With -90 degrees the region takes the
    // rays below the upper limit down to the -X axis, which is not part of
    // it. Mho 8 ohm with 6 ohm reverse offset at 85 degrees reaches the
    // positive root of rho^2 - 2 cos(85 - theta) rho - 48 = 0:
    // 7.525481925376136 ohm at 30 degrees and 6.003262700628966 ohm at
    // -90 degrees (own calculation, 60 digits).
    let s = with_arc(mho(8.0, 6.0, 85.0), 2.0, 30.0, -90.0);
    for theta in [29.999, 0.0, -45.0, -89.999, 270.001] {
        assert_eq!(ray(&s, theta).reach, 2.0, "theta {theta}");
    }
    for theta in [30.001, 90.0, 180.0, -90.001, 269.999] {
        assert!(ray(&s, theta).reach > 2.0, "theta {theta}");
    }
    assert_close(ray(&s, 30.0).reach, 7.525_481_925_376_136, 1.0e-12);
    assert_close(ray(&s, -90.0).reach, 6.003_262_700_628_966, 1.0e-12);
    assert_close(ray(&s, 270.0).reach, 6.003_262_700_628_966, 1.0e-12);
    // A lower limit below -90 degrees is outside the range: a load region
    // that reaches behind the element is no load region.
    for negative in [-90.001, -120.0, -180.0] {
        assert_eq!(
            invalid_reason(
                &with_arc(mho(8.0, 6.0, 85.0), 2.0, 30.0, negative),
                DistanceField::LoadEncroachmentNegativeAngleDeg
            ),
            out_of(-90.0, true, 0.0, true),
            "{negative}"
        );
    }
}

// ---------------------------------------------------------------------------
// The reverse direction
// ---------------------------------------------------------------------------

#[test]
fn reverse_direction_is_the_mirrored_characteristic() {
    // Turning the ray by 180 degrees is the same as exchanging forward
    // reach and reverse offset.
    let mut theta = -175.0;
    while theta < 180.0 {
        let a = ray(&mho(20.0, 8.0, 85.0), theta + 180.0);
        let b = ray(&mho(8.0, 20.0, 85.0), theta);
        assert_close(a.reach, b.reach, 1.0e-12 * 20.0);
        let a = ray(&lens(10.0, 2.0, 75.0, 60.0), theta + 180.0);
        let b = ray(&lens(2.0, 10.0, 75.0, 60.0), theta);
        assert_close(a.reach, b.reach, 1.0e-12 * 10.0);
        let a = ray(&quad(8.0, 1.5, 3.0, 70.0), theta + 180.0);
        let b = ray(&quad(1.5, 8.0, 3.0, 70.0), theta);
        assert_close(a.reach, b.reach, 1.0e-12 * 10.0);
        theta += 11.0;
    }
    // A mho through the origin does not operate in its reverse direction.
    let c = built(&mho(20.0, 0.0, 85.0));
    for theta in [30.0, 58.7, 85.0, 120.0] {
        assert_eq!(c.ray_test(at(theta + 180.0)).unwrap().reach, 0.0);
    }
    // The fixture of architecture 12.1 (v07) at the full-precision load
    // angle of Option 1a, 58.700602135 degrees: reference 6.069447401181
    // as entered and 7.414184031193 reversed.
    let s = mho(6.0, 7.5, 85.0);
    assert_close(ray(&s, 58.700_602_135).reach, 6.069_447_401_181, 1.0e-10);
    assert_close(
        ray(&s, 58.700_602_135 + 180.0).reach,
        7.414_184_031_193,
        1.0e-10,
    );
}

// ---------------------------------------------------------------------------
// The limit comparison and the margin (architecture 10.2)
// ---------------------------------------------------------------------------

#[test]
fn limit_comparison_is_strict_and_the_margin_follows_section_10_2() {
    // A mho of 5 ohm at 90 degrees reaches exactly 5 ohm straight up.
    let c = built(&mho(5.0, 0.0, 90.0));
    let cmp = c.compare_with_limit(at(90.0), 5.0).unwrap();
    assert_eq!(cmp.ray.reach, 5.0);
    assert!(!cmp.met, "a reach equal to the limit does not pass");
    assert_eq!(cmp.margin_percent, 0.0);
    assert!(cmp.operates_at_limit);
    // Limit 8 ohm: margin 100 (8 - 5) / 8 = 37.5 %, with the reach at the
    // upper end of its rounding (16 units in the last place of 5 ohm,
    // 1.8e-14 ohm): 2.2e-13 % less.
    let cmp = c.compare_with_limit(at(90.0), 8.0).unwrap();
    assert!(cmp.met);
    assert_eq!(cmp.margin_percent, margin_at_upper_end(&c, 5.0, 8.0));
    assert_eq!(cmp.margin_percent, 37.499_999_999_999_78);
    assert!(!cmp.operates_at_limit);
    // Limit 4 ohm: margin 100 (4 - 5) / 4 = -25 %.
    let cmp = c.compare_with_limit(at(90.0), 4.0).unwrap();
    assert!(!cmp.met);
    assert_eq!(cmp.margin_percent, margin_at_upper_end(&c, 5.0, 4.0));
    assert_close(cmp.margin_percent, -25.0, 1.0e-11);
    assert!(cmp.operates_at_limit);
    // No operation on the ray: rho_max = 0, margin 100 % less the same
    // rounding of the shape.
    let cmp = c.compare_with_limit(at(-90.0), 4.0).unwrap();
    assert!(cmp.met);
    assert_eq!(cmp.ray.reach, 0.0);
    assert_eq!(cmp.margin_percent, margin_at_upper_end(&c, 0.0, 4.0));
    assert_close(cmp.margin_percent, 100.0, 1.0e-11);
    assert!(!cmp.operates_at_limit);

    // The element does not operate at the limit point but beyond it: a
    // circle from 2 to 8 ohm tested at 1 ohm. Not met, margin -700 %.
    let c = built(&mho_diameter(6.0, 2.0, 80.0));
    let cmp = c.compare_with_limit(at(80.0), 1.0).unwrap();
    assert!(!cmp.met);
    assert!(!cmp.operates_at_limit);
    assert_close(cmp.margin_percent, -700.0, 1.0e-9);
    // At the near end of the interval, 2 ohm, it operates.
    let cmp = c.compare_with_limit(at(80.0), 2.0).unwrap();
    assert!(!cmp.met && cmp.operates_at_limit);
}

#[test]
fn margin_smaller_than_1e_10_percent_is_zero() {
    // Architecture 10.2: "A margin whose magnitude is smaller than 1e-10 %
    // ... is 0: the setting equals its limit and the option is not met."
    // The one function every comparison of the engine goes through,
    // `calc::compare::compare`, for a reach that must be below its limit.
    let margin_percent = |limit: f64, reach: f64| {
        compare(Requirement::Below, reach, limit).map(|outcome| outcome.margin_percent)
    };
    assert_eq!(margin_percent(1.0, 1.0).unwrap(), 0.0);
    // 100 x 0.9e-12 = 0.9e-10: equal. 100 x 1.1e-12 = 1.1e-10: not equal.
    assert_eq!(margin_percent(1.0, 1.0 - 0.9e-12).unwrap(), 0.0);
    assert_eq!(margin_percent(1.0, 1.0 + 0.9e-12).unwrap(), 0.0);
    assert_close(
        margin_percent(1.0, 1.0 - 1.1e-12).unwrap(),
        1.1e-10,
        1.0e-13,
    );
    assert_close(
        margin_percent(1.0, 1.0 + 1.1e-12).unwrap(),
        -1.1e-10,
        1.0e-13,
    );
    assert_eq!(margin_percent(8.0, 5.0).unwrap(), 37.5);
    assert_eq!(margin_percent(4.0, 0.0).unwrap(), 100.0);
    // The same through the comparison: a mho of 5 ohm at 90 degrees
    // against limits either side of 5 ohm.
    let c = built(&mho(5.0, 0.0, 90.0));
    for (limit, met, zero) in [
        (5.0 * (1.0 + 2.0e-12), true, false),
        (5.0 * (1.0 + 0.5e-12), false, true),
        (5.0 * (1.0 - 0.5e-12), false, true),
        (5.0 * (1.0 - 2.0e-12), false, false),
    ] {
        let cmp = c.compare_with_limit(at(90.0), limit).unwrap();
        assert_eq!(cmp.met, met, "limit {limit:e}");
        assert_eq!(
            cmp.margin_percent == 0.0,
            zero,
            "limit {limit:e}: {}",
            cmp.margin_percent
        );
        // Equal or beyond: the element operates at the limit point.
        assert_eq!(cmp.operates_at_limit, !met, "limit {limit:e}");
    }
    // A margin that is not a number is refused, as an error about the
    // limit.
    assert_eq!(
        margin_percent(1.0e-300, 1.0e300).map_err(DistanceError::from),
        Err(DistanceError::Argument {
            argument: Argument::Limit,
            problem: ArgumentProblem::NotRepresentable
        })
    );
}

#[test]
fn reach_equal_to_the_limit_is_not_met_where_the_arithmetic_is_not_exact() {
    // Mho 10 ohm at 90 degrees, ray at 30 degrees: rho_max = 10 cos 60 = 5
    // exactly; in double precision 4.999999999999999. Against a limit of
    // 5 ohm the setting equals its limit: margin 0, not met.
    let c = built(&mho(10.0, 0.0, 90.0));
    let cmp = c.compare_with_limit(at(30.0), 5.0).unwrap();
    assert_close(cmp.ray.reach, 5.0, 1.0e-14);
    assert_eq!(cmp.margin_percent, 0.0);
    assert!(!cmp.met);
    assert!(cmp.operates_at_limit);
    // The plain circle of architecture 12.3 is this circle: the two
    // comparisons agree.
    assert!(c.is_reshaped(at(30.0), 5.0).unwrap());
    // And for every ray of a plain mho through the origin: reshaped exactly
    // when not met.
    let mut theta = -180.0;
    while theta <= 180.0 {
        let limit = 10.0 * math::cos((90.0_f64 - theta).to_radians()).abs().max(0.01);
        for limit in [limit, limit * 1.000_001, limit * 0.999_999] {
            let cmp = c.compare_with_limit(at(theta), limit).unwrap();
            assert_eq!(
                c.is_reshaped(at(theta), limit).unwrap(),
                !cmp.met,
                "theta {theta}"
            );
        }
        theta += 0.5;
    }

    // Reach set to Z_max of a worked example of the standard as the file
    // gives it (12 digits): the circle passes through the limit point. The
    // difference left by the 12 digits is below 1e-10 % for these seven
    // (own calculation with 60 digits: -1.6e-11, -2.8e-11, -7.3e-11, 9.7e-12,
    // -5.2e-11, 6.4e-11, 8.0e-12 %), so the reach equals the limit.
    for (id, z, theta, z_max) in WORKED_EXAMPLES {
        if id == "opt-1c-7c" || id == "opt-17" {
            continue;
        }
        let cmp = built(&mho(z_max, 0.0, 85.0))
            .compare_with_limit(at(theta), z)
            .unwrap();
        assert_eq!(cmp.margin_percent, 0.0, "{id}");
        assert!(!cmp.met, "{id}");
        assert!(cmp.operates_at_limit, "{id}");
    }
    // Option 1c: the 12 digits leave +3.6e-10 %, which is not equal.
    let (_, z, theta, z_max) = WORKED_EXAMPLES[2];
    let cmp = built(&mho(z_max, 0.0, 85.0))
        .compare_with_limit(at(theta), z)
        .unwrap();
    assert!(cmp.met);
    assert_close(cmp.margin_percent, 3.619e-10, 1.0e-12);
}

// ---------------------------------------------------------------------------
// Largest reach at the maximum torque angle
// ---------------------------------------------------------------------------

/// The largest forward reach for which the element still meets the limit,
/// found by bisection on the ray test.
fn searched_max_reach(offset: f64, mta: f64, theta: f64, limit: f64) -> f64 {
    let reach = |forward: f64| ray(&mho(forward, offset, mta), theta).reach;
    let (mut lo, mut hi) = (1.0e-6, 1.0e6);
    assert!(reach(lo) < limit && reach(hi) >= limit);
    for _ in 0..200 {
        let mid = 0.5 * (lo + hi);
        if reach(mid) < limit {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    lo
}

#[test]
fn max_reach_at_mta_matches_a_numerical_search() {
    // (limit, reverse offset, MTA, theta, formula value computed in Python)
    let cases = [
        (
            7.735_293_491_68,
            2.5,
            85.0,
            58.700_602_135,
            8.179_588_147_512_61,
        ),
        (5.0, 1.0, 75.0, 20.0, 7.204_945_981_345_505),
        (4.0, 3.0, 60.0, -10.0, 4.602_534_541_780_979),
        (
            6.986_544_585_6,
            0.0,
            85.0,
            58.700_602_135,
            7.793_211_432_269,
        ),
    ];
    for (z, o, mta, theta, expected) in cases {
        let c = built(&mho(1.0, o, mta));
        let reach = c
            .max_reach_at_mta(&[on_ray(theta, z)])
            .unwrap()
            .expect("a reach");
        assert_close(reach, expected, 1.0e-11 * expected);
        assert_close(
            reach,
            searched_max_reach(o, mta, theta, z),
            1.0e-9 * expected,
        );
        // The circle with exactly that forward reach passes through the
        // limit point; a little less meets the limit, a little more does not.
        assert!(
            built(&mho(reach * (1.0 - 1.0e-9), o, mta))
                .compare_with_limit(at(theta), z)
                .unwrap()
                .met
        );
        assert!(
            !built(&mho(reach * (1.0 + 1.0e-9), o, mta))
                .compare_with_limit(at(theta), z)
                .unwrap()
                .met
        );
    }
    // A sweep against the search.
    for o in [0.0, 0.5, 4.0] {
        for mta in [60.0, 85.0, 90.0] {
            for theta in [5.0, 31.8, 58.7] {
                for z in [3.0, 12.0] {
                    let c = built(&mho(1.0, o, mta));
                    let reach = c
                        .max_reach_at_mta(&[on_ray(theta, z)])
                        .unwrap()
                        .expect("a reach");
                    assert_close(reach, searched_max_reach(o, mta, theta, z), 1.0e-9 * reach);
                }
            }
        }
    }
}

#[test]
fn max_reach_at_mta_special_cases() {
    // The diameter form gives the same value as the forward form.
    let a = built(&mho(8.25, 2.5, 85.0))
        .max_reach_at_mta(&[on_ray(58.7, 7.0)])
        .unwrap();
    let b = built(&mho_diameter(10.75, -2.5, 85.0))
        .max_reach_at_mta(&[on_ray(58.7, 7.0)])
        .unwrap();
    assert!(a.is_some());
    assert_eq!(a, b);
    // The value belongs to the circle alone.
    let cut = with_arc(mho(8.25, 2.5, 85.0), 4.0, 70.0, -20.0);
    assert_eq!(
        built(&cut).max_reach_at_mta(&[on_ray(58.7, 7.0)]).unwrap(),
        a
    );

    // Ray opposite to the MTA (d = 180 degrees): the reach along it is the
    // reverse offset whatever the forward reach, the formula has no value
    // greater than zero and nothing is reported. Offset 1 ohm: with a limit
    // of 3 ohm z cos d + o = -2; with 0.5 ohm z + o cos d = -0.5; with
    // 1 ohm both are 0.
    let c = built(&mho(10.0, 1.0, 85.0));
    for limit in [3.0, 0.5, 1.0] {
        assert_eq!(
            c.max_reach_at_mta(&[on_ray(265.0, limit)]).unwrap(),
            None,
            "limit {limit}"
        );
    }
    assert_close(c.ray_test(at(265.0)).unwrap().reach, 1.0, 1.0e-12);
    // Reversed element of architecture 12.1 (forward 20, offset 8, MTA 85,
    // ray at 58.7 + 180): z cos d + o = 1.74 > 0 and z + o cos d = -0.19 <
    // 0, so the offset alone reaches the limit of Option 1a.
    let c = built(&mho(20.0, 8.0, 85.0));
    assert_eq!(
        c.max_reach_at_mta(&[on_ray(238.700_602_135, 6.986_544_585_6)])
            .unwrap(),
        None
    );
    assert!(ray(&mho(1.0e-6, 8.0, 85.0), 238.700_602_135).reach > 6.986_544_585_6);
    // A mho through the origin never reaches a ray at 90 degrees or more
    // from its MTA.
    let c = built(&mho(10.0, 0.0, 85.0));
    assert_eq!(c.max_reach_at_mta(&[on_ray(-5.0, 3.0)]).unwrap(), None);
    assert_eq!(c.max_reach_at_mta(&[on_ray(-30.0, 3.0)]).unwrap(), None);
    // With a reverse offset the ray at 90 degrees from the MTA has a
    // value: cos d = 0 and the formula is z^2 / o. Limit 1000000 ohm,
    // offset 1e-9 ohm: 1e12 / 1e-9 = 1e21 ohm. An offset next to the
    // smallest double takes the quotient beyond double precision: no reach
    // is the bound, and nothing is reported.
    let c = built(&mho(8.0, 1.0e-9, 90.0));
    let reach = c.max_reach_at_mta(&[on_ray(0.0, 1.0e6)]).unwrap().unwrap();
    assert_close(reach, 1.0e21, 1.0e6);
    let c = built(&mho(8.0, 5.0e-324, 90.0));
    assert_eq!(c.max_reach_at_mta(&[on_ray(0.0, 1.0e6)]).unwrap(), None);

    // "It is not reported for other shapes" (architecture 12.2), nor for a
    // circle that does not contain the origin.
    for s in [
        lens(10.0, 2.0, 75.0, 60.0),
        lens(10.0, 2.0, 75.0, 90.0),
        quad(8.0, 1.5, 3.0, 70.0),
        polygon(&P1),
        mho_diameter(6.0, 2.0, 80.0),
        mho_diameter(6.0, -8.0, 80.0),
    ] {
        assert_eq!(
            built(&s).max_reach_at_mta(&[on_ray(58.7, 7.0)]).unwrap(),
            None
        );
    }
    // A circle through the origin in the diameter form contains it.
    assert!(built(&mho_diameter(6.0, 0.0, 80.0))
        .max_reach_at_mta(&[on_ray(58.7, 7.0)])
        .unwrap()
        .is_some());
    // So does one that lies behind the origin and ends in it (Z_F = 0, Z_R
    // at 2.5 ohm behind): the origin is a point of the circle, as it is for
    // the mho "through the origin" of architecture 12.2, and o = 2.5 ohm.
    // Option 1a of the standard's example, limit 6.9865445856 ohm at
    // 58.700602135 degrees: z (z + o cos d) / (z cos d + o) with
    // cos d = cos(26.299397865 deg) = 0.89649...
    let behind = mho_diameter(2.5, -2.5, 85.0);
    assert_eq!(
        built(&behind)
            .max_reach_at_mta(&[on_ray(58.700_602_135, 6.986_544_585_6)])
            .unwrap(),
        Some(7.356_782_404_136_659)
    );
    // The setting of this form is the diameter: 2.5 + 7.3567 ohm, rounded
    // down to the three decimals of a relay ohm.
    assert_eq!(
        reach_bound(&behind, 1.0, 3, &[on_ray(58.700_602_135, 6.986_544_585_6)]).unwrap(),
        Some(9.856)
    );
    // One that ends before the origin does not contain it.
    let short = mho_diameter(2.5, -2.500_000_000_000_000_4, 85.0);
    assert_eq!(
        built(&short)
            .max_reach_at_mta(&[on_ray(58.7, 7.0)])
            .unwrap(),
        None
    );
    assert_eq!(
        reach_bound(&short, 1.0, 3, &[on_ray(58.7, 7.0)]).unwrap(),
        None
    );
}

#[test]
fn max_reach_at_mta_in_both_orientations() {
    // Architecture 12.2: an element tested in both orientations has two
    // rays, at theta as entered and the opposite ray reversed, and the
    // smaller value is reported; a ray on which every forward reach meets
    // the limit sets no bound; where the reverse reach alone reaches the
    // limit on a ray, nothing is reported.
    //
    // Expected values: own calculation, the formula of architecture 12.2
    // with 50 decimal digits, z (z + o cos d) / (z cos d + o) with
    // cos d = cos(85 - 58.700602135 deg) = 0.896491086674659 as entered and
    // its negative reversed. Limits of the standard's example: Option 1a
    // 6.9865445856 ohm, Option 1b 7.73529349168 ohm, both at
    // 58.700602135 degrees.
    let theta = 58.700_602_135;
    let (limit_1a, limit_1b) = (6.986_544_585_6, 7.735_293_491_68);
    let entered = |limit| on_ray(theta, limit);
    let reversed = |limit| on_reversed_ray(theta, limit);
    let value = |c: &Characteristic, limits: &[LimitOnRay]| c.max_reach_at_mta(limits).unwrap();

    // Reach 6 ohm, reverse offset 7.5 ohm, MTA 85 degrees (the element
    // without a stated direction of the fixture
    // v07-distance-toward-generation). Option 1b: 7.748344950415172 ohm as
    // entered, 13.840471857849645 ohm reversed.
    let c = built(&mho(6.0, 7.5, 85.0));
    let as_entered = value(&c, &[entered(limit_1b)]).unwrap();
    let turned = value(&c, &[reversed(limit_1b)]).unwrap();
    assert_close(as_entered, 7.748_344_950_415_172, 1.0e-13);
    assert_close(turned, 13.840_471_857_849_645, 1.0e-12);
    assert_eq!(
        value(&c, &[entered(limit_1b), reversed(limit_1b)]),
        Some(as_entered)
    );
    assert_eq!(
        value(&c, &[reversed(limit_1b), entered(limit_1b)]),
        Some(as_entered)
    );
    // Option 1a: 6.959566074330063 ohm as entered, 1.4850848571592455 ohm
    // reversed. The reversed orientation sets the bound: the fixture has
    // the reach of 6 ohm not meeting Option 1a and meeting Option 1b.
    let turned = value(&c, &[reversed(limit_1a)]).unwrap();
    assert_close(
        value(&c, &[entered(limit_1a)]).unwrap(),
        6.959_566_074_330_063,
        1.0e-13,
    );
    assert_close(turned, 1.485_084_857_159_245_5, 1.0e-13);
    assert_eq!(
        value(&c, &[entered(limit_1a), reversed(limit_1a)]),
        Some(turned)
    );
    // The two rays of the comparison agree with it: a forward reach just
    // below the value meets the limit in both orientations, one just above
    // does not.
    for (reach, met) in [
        (turned * (1.0 - 1.0e-9), true),
        (turned * (1.0 + 1.0e-9), false),
    ] {
        let c = built(&mho(reach, 7.5, 85.0));
        let both = c.compare_with_limit(at(theta), limit_1a).unwrap().met
            && c.compare_with_limit(TestRay::on_reversed(theta), limit_1a)
                .unwrap()
                .met;
        assert_eq!(both, met, "reach {reach}");
    }

    // A mho through the origin does not reach the reversed ray at all:
    // every forward reach meets the limit there, and the value is that of
    // the standard, 6.9865445856 / cos(26.299397865 deg) =
    // 7.793211432268763 ohm.
    let c = built(&mho(6.5, 0.0, 85.0));
    assert_eq!(value(&c, &[reversed(limit_1a)]), None);
    let both = value(&c, &[entered(limit_1a), reversed(limit_1a)]).unwrap();
    assert_close(both, 7.793_211_432_268_763, 1.0e-13);
    assert_eq!(Some(both), value(&c, &[entered(limit_1a)]));

    // Forward reach 20 ohm, reverse offset 8 ohm (architecture 12.1): as
    // entered 6.935161221718392 ohm; reversed the offset alone reaches the
    // limit (8 cos d = 7.17 ohm, beyond 6.987 ohm). Nothing is reported
    // for the two rays together, in either order.
    let c = built(&mho(20.0, 8.0, 85.0));
    assert_close(
        value(&c, &[entered(limit_1a)]).unwrap(),
        6.935_161_221_718_392,
        1.0e-13,
    );
    assert_eq!(value(&c, &[entered(limit_1a), reversed(limit_1a)]), None);
    assert_eq!(value(&c, &[reversed(limit_1a), entered(limit_1a)]), None);

    // No ray, no value.
    assert_eq!(value(&c, &[]), None);
    // An entry that cannot be used is an error whatever the other gives.
    assert_eq!(
        c.max_reach_at_mta(&[reversed(limit_1a), on_ray(f64::NAN, limit_1a)]),
        Err(DistanceError::Argument {
            argument: Argument::ThetaDeg,
            problem: ArgumentProblem::NotFinite,
        })
    );
}

// ---------------------------------------------------------------------------
// Limit.inSettingUnit: the largest reach that meets the limits
// ---------------------------------------------------------------------------

fn on_ray(theta_deg: f64, limit: f64) -> LimitOnRay {
    LimitOnRay {
        ray: at(theta_deg),
        limit,
    }
}

/// The limit on the ray of the orientation *reversed* (architecture 12.1).
fn on_reversed_ray(theta_deg: f64, limit: f64) -> LimitOnRay {
    LimitOnRay {
        ray: TestRay::on_reversed(theta_deg),
        limit,
    }
}

#[test]
fn reach_bound_of_the_worked_examples() {
    // Z_max of the standard at 3 decimals (architecture 17.4,
    // `secondaryOhms`): the largest reach in steps of 0.001 ohm that is
    // still below Z_max. The standard prints 7.793 for Option 1a; the case
    // fixture scope-a-single-unit has 7.793, 8.628 and 11.625 for 1a, 1b
    // and 1c. All nine by an own calculation: Z_max of the example with 60
    // digits, rounded down to 3 decimals.
    let expected = [
        7.793, 8.628, 11.625, 77.04, 7.176, 20.105, 15.283, 43.069, 29.925,
    ];
    for ((id, z, theta, _), bound) in WORKED_EXAMPLES.into_iter().zip(expected) {
        // The reach that is set does not matter.
        for reach in [6.5, 1.0e-3, 500.0] {
            let found = reach_bound(&mho(reach, 0.0, 85.0), 1.0, 3, &[on_ray(theta, z)]).unwrap();
            assert_eq!(found, Some(bound), "{id}");
        }
        // A reach equal to the bound meets the limit; one step more does
        // not.
        let step = 0.001;
        assert!(
            built(&mho(bound, 0.0, 85.0))
                .compare_with_limit(at(theta), z)
                .unwrap()
                .met,
            "{id}"
        );
        assert!(
            !built(&mho(bound + step, 0.0, 85.0))
                .compare_with_limit(at(theta), z)
                .unwrap()
                .met,
            "{id}"
        );
    }
}

#[test]
fn reach_bound_in_the_units_of_architecture_17_4() {
    // Option 1a: 6.9865445856 ohm secondary at 58.700602135 degrees, MTA 85.
    // Expected values: own calculation, Z_max = 7.793211432268763 ohm
    // rounded down to the decimals.
    let limit = [on_ray(58.700_602_135, 6.986_544_585_6)];
    let s = mho(6.5, 0.0, 85.0);
    for (decimals, bound) in [
        (0, 7.0),
        (1, 7.7),
        (2, 7.79),
        (3, 7.793),
        (4, 7.7932),
        (5, 7.79321),
        (6, 7.793_211),
    ] {
        assert_eq!(
            reach_bound(&s, 1.0, decimals, &limit).unwrap(),
            Some(bound),
            "{decimals} decimals"
        );
    }
    // The limit is in primary ohms (architecture 12.2) and the reach in
    // the unit of the setting; `factor` is what a length in that unit is
    // multiplied by. With the limit above as 6.9865445856 primary ohm:
    // a reach in relay ohms at 20/3 primary ohm per relay ohm (voltage
    // transformer 13800/115, current transformer 90/5), 3 decimals:
    // Z_max / (20/3) = 7.79321143227 x 0.15 = 1.16898...: 1.168.
    let factor = 20.0 / 3.0;
    assert_eq!(
        reach_bound(&mho(1.05, 0.0, 85.0), factor, 3, &limit).unwrap(),
        Some(1.168)
    );
    // The same reach at 4 decimals: 1.1689.
    assert_eq!(
        reach_bound(&mho(1.05, 0.0, 85.0), factor, 4, &limit).unwrap(),
        Some(1.1689)
    );
    // Reach in per unit of a base of 50/3 primary ohm, 5 decimals:
    // 7.79321143227 x 0.06 = 0.467592...: 0.46759. In percent of the same
    // base, 2 decimals: 46.75.
    let per_unit = DistanceSettings {
        unit: ImpedanceUnit::PerUnit,
        ..mho(0.45, 0.0, 85.0)
    };
    assert_eq!(
        reach_bound(&per_unit, 2.5 * 20.0 / 3.0, 5, &limit).unwrap(),
        Some(0.467_59)
    );
    let percent = DistanceSettings {
        unit: ImpedanceUnit::Percent,
        ..mho(45.0, 0.0, 85.0)
    };
    assert_eq!(
        reach_bound(&percent, 2.5 * 20.0 / 3.0 / 100.0, 2, &limit).unwrap(),
        Some(46.75)
    );

    // Case fixtures, whose limits and angles are rounded for print, within
    // that rounding: scope-b-1x1-shared-bus r-ctg-21 Option 1a, reach in
    // primary ohms, limit 1.1489 ohm primary at 57.45 degrees, MTA 80:
    // 1.2440. m14 r-ctg1-21 Option 1b, limit 10.209 ohm secondary at 57.26
    // degrees, MTA 80: 11.069.
    let found = reach_bound(&mho(1.05, 0.0, 80.0), 1.0, 4, &[on_ray(57.45, 1.1489)]).unwrap();
    assert_close(found.unwrap(), 1.2440, 1.5e-4);
    let found = reach_bound(&mho(12.3, 0.0, 80.0), 1.0, 3, &[on_ray(57.26, 10.209)]).unwrap();
    assert_close(found.unwrap(), 11.069, 1.5e-3);
}

#[test]
fn reach_bound_with_offset_several_limits_and_ties() {
    let theta = 58.700_602_135;
    // Reverse offset 2.5 ohm kept as set, limit of Option 1b: the formula
    // of architecture 12.2 gives 8.17958814751261, the bound is 8.179.
    let s = mho(6.0, 2.5, 85.0);
    let limit_1b = on_ray(theta, 7.735_293_491_68);
    assert_eq!(reach_bound(&s, 1.0, 3, &[limit_1b]).unwrap(), Some(8.179));
    // The diameter form with the same Z_R: the setting `reach` is the
    // diameter, 8.179 + 2.5.
    let d = mho_diameter(8.5, -2.5, 85.0);
    assert_eq!(reach_bound(&d, 1.0, 3, &[limit_1b]).unwrap(), Some(10.679));

    // "Met in every configuration" (architecture 10.2): the smallest bound
    // of the limits decides. Options 1a and 1c of the standard: 7.793.
    // Option 1c with a limit of 6.2 ohm at 70 degrees: 6.418
    // (own calculation: 6.2 / cos 15 = 6.4187).
    let limit_1a = on_ray(theta, 6.986_544_585_6);
    let limit_1c = on_ray(49.767_987_877_4, 9.495_915_100_61);
    let s = mho(6.5, 0.0, 85.0);
    assert_eq!(
        reach_bound(&s, 1.0, 3, &[limit_1a, limit_1c]).unwrap(),
        Some(7.793)
    );
    assert_eq!(
        reach_bound(&s, 1.0, 3, &[limit_1c, limit_1a]).unwrap(),
        Some(7.793)
    );
    assert_eq!(
        reach_bound(&s, 1.0, 3, &[limit_1c, on_ray(70.0, 6.2)]).unwrap(),
        Some(6.418)
    );

    // A step that lands on the limit does not meet it: mho at 90 degrees,
    // ray at 30 degrees, limit 5 ohm. A reach of 10.000 gives rho_max = 5,
    // equal to the limit; the bound is 9.999.
    let s = mho(10.0, 0.0, 90.0);
    assert_eq!(
        reach_bound(&s, 1.0, 3, &[on_ray(30.0, 5.0)]).unwrap(),
        Some(9.999)
    );

    // Blinders are kept as set: mho at 85 degrees with blinders that cross
    // the R axis at +-2 ohm, ray at 58.7 degrees. Beyond the blinder exit
    // at 2 sin 85 / sin 26.3 = 4.4968 ohm no reach reaches a limit of
    // 6 ohm: no bound. Against a limit of 4 ohm the circle decides:
    // 4 / cos 26.3 = 4.4618, bound 4.461.
    let s = with_blinders(
        mho(10.0, 0.0, 85.0),
        2.0,
        85.0,
        BlinderMeasure::RAxisIntercept,
    );
    assert_eq!(reach_bound(&s, 1.0, 3, &[on_ray(58.7, 6.0)]).unwrap(), None);
    assert_eq!(
        reach_bound(&s, 1.0, 3, &[on_ray(58.7, 4.0)]).unwrap(),
        Some(4.461)
    );
}

#[test]
fn reach_bound_is_empty_where_architecture_10_2_has_none() {
    let limit = [on_ray(58.7, 7.0)];
    // "empty for every other distance characteristic, including a mho that
    // does not contain the origin".
    for s in [
        lens(10.0, 2.0, 75.0, 60.0),
        quad(8.0, 1.5, 3.0, 70.0),
        polygon(&P1),
        mho_diameter(6.0, 2.0, 80.0),
    ] {
        assert_eq!(reach_bound(&s, 1.0, 3, &limit).unwrap(), None);
    }
    let s = mho(6.5, 0.0, 85.0);
    // No limit, no bound.
    assert_eq!(reach_bound(&s, 1.0, 3, &[]).unwrap(), None);
    // A ray the element never reaches: every reach meets the limit.
    assert_eq!(
        reach_bound(&s, 1.0, 3, &[on_ray(238.7, 7.0)]).unwrap(),
        None
    );
    // The reverse offset alone reaches the limit: no reach meets it.
    assert_eq!(
        reach_bound(&mho(20.0, 8.0, 85.0), 1.0, 3, &[on_ray(238.7, 7.0)]).unwrap(),
        None
    );

    // What cannot be used is an error that names it.
    let argument = |argument, problem| Err(DistanceError::Argument { argument, problem });
    // More than 6 decimals: a step below the smallest reach of
    // architecture 19.3.
    for decimals in [7, 16, u32::MAX] {
        assert_eq!(
            reach_bound(&s, 1.0, decimals, &limit),
            argument(Argument::Decimals, ArgumentProblem::NotRepresentable)
        );
    }
    assert_eq!(
        reach_bound(&s, 0.0, 3, &limit),
        argument(Argument::Factor, ArgumentProblem::NotPositive)
    );
    assert_eq!(
        reach_bound(&s, 1.0, 3, &[on_ray(f64::NAN, 7.0)]),
        argument(Argument::ThetaDeg, ArgumentProblem::NotFinite)
    );
    assert_eq!(
        reach_bound(&s, 1.0, 3, &[on_ray(58.7, 7.0), on_ray(58.7, -1.0)]),
        argument(Argument::Limit, ArgumentProblem::NotPositive)
    );
    // Also for a shape that has no bound: the element as entered is built
    // first.
    assert_eq!(
        reach_bound(&quad(8.0, 1.5, 3.0, 70.0), 1.0, 3, &[on_ray(58.7, 0.0)]),
        argument(Argument::Limit, ArgumentProblem::NotPositive)
    );
    let Err(DistanceError::Settings(problems)) = reach_bound(&mho(-1.0, 0.0, 85.0), 1.0, 3, &limit)
    else {
        panic!("the element as entered cannot be built");
    };
    assert_eq!(problems.invalid[0].field, DistanceField::Reach);
}

// ---------------------------------------------------------------------------
// Reshaped characteristics (architecture 12.3)
// ---------------------------------------------------------------------------

#[test]
fn reshaped_question_of_section_12_3() {
    let (theta, z) = (58.700_602_135, 7.735_293_491_68);
    // Plain mho 9.5 ohm at 85 degrees: 9.5 cos(26.2994) = 8.5167 > 7.7353,
    // it does not meet the limit of Option 1b.
    let plain = built(&mho(9.5, 0.0, 85.0));
    assert!(!plain.compare_with_limit(at(theta), z).unwrap().met);
    assert!(plain.is_reshaped(at(theta), z).unwrap());
    // With load encroachment (beyond 6 ohm, -30 to 70 degrees) the same
    // circle meets it: reshaped.
    let cut = built(&with_arc(mho(9.5, 0.0, 85.0), 6.0, 70.0, -30.0));
    let cmp = cut.compare_with_limit(at(theta), z).unwrap();
    assert!(cmp.met);
    assert_eq!(cmp.ray.reach, 6.0);
    assert!(cut.is_reshaped(at(theta), z).unwrap());

    // A lens with the same forward reach: the plain circle is the circle
    // through the origin with that reach, the reverse offset is dropped.
    assert!(built(&lens(9.5, 1.0, 85.0, 50.0))
        .is_reshaped(at(theta), z)
        .unwrap());
    // A reach whose plain circle meets the limit (8 cos 26.2994 = 7.172):
    // not reshaped, whatever else is set.
    let l = built(&with_arc(lens(8.0, 1.0, 85.0, 50.0), 6.0, 70.0, -30.0));
    assert!(!l.is_reshaped(at(theta), z).unwrap());
    // Diameter form: the forward reach is offset + diameter. 10 - 2 = 8
    // meets the limit, 11.5 - 2 = 9.5 does not.
    assert!(!built(&mho_diameter(10.0, -2.0, 85.0))
        .is_reshaped(at(theta), z)
        .unwrap());
    assert!(built(&mho_diameter(11.5, -2.0, 85.0))
        .is_reshaped(at(theta), z)
        .unwrap());
    // The plain circle does not operate at 90 degrees or more from the MTA.
    assert!(!plain.is_reshaped(at(theta + 180.0), z).unwrap());
    // A plain circle equal to the limit does not meet it (architecture
    // 10.2): 8 ohm at 90 degrees against 8 ohm straight up, and one part in
    // 10^13 either side of it.
    let upright = built(&mho(8.0, 0.0, 90.0));
    assert!(upright.is_reshaped(at(90.0), 8.0).unwrap());
    assert!(upright
        .is_reshaped(at(90.0), 8.0 * (1.0 + 1.0e-13))
        .unwrap());
    assert!(upright
        .is_reshaped(at(90.0), 8.0 * (1.0 - 1.0e-13))
        .unwrap());
    assert!(!upright
        .is_reshaped(at(90.0), 8.0 * (1.0 + 1.0e-11))
        .unwrap());

    // Quadrilateral and polygon are reshaped by definition.
    for s in [quad(8.0, 1.5, 3.0, 70.0), polygon(&P1)] {
        assert!(built(&s).is_reshaped(at(theta), z).unwrap());
        assert!(built(&s).is_reshaped(at(theta + 180.0), 1.0e6).unwrap());
    }
}

// ---------------------------------------------------------------------------
// Arbitrary inputs
// ---------------------------------------------------------------------------

/// A small deterministic generator for sample points (no dependency).
struct Lcg(u64);

impl Lcg {
    /// Uniform in [0, 1).
    fn next(&mut self) -> f64 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 11) as f64 / (1u64 << 53) as f64
    }

    fn pick<T: Copy>(&mut self, items: &[T]) -> T {
        items[(self.next() * items.len() as f64) as usize % items.len()]
    }

    /// A value from the awkward ones or a random one of a random magnitude.
    fn awkward(&mut self) -> f64 {
        const AWKWARD: [f64; 22] = [
            f64::NAN,
            f64::INFINITY,
            f64::NEG_INFINITY,
            0.0,
            -0.0,
            5.0e-324,
            -5.0e-324,
            1.0e-300,
            1.0e-9,
            1.0e-6,
            1.0,
            -1.0,
            45.0,
            90.0,
            -90.0,
            180.0,
            179.999_999_999_999_97,
            360.0,
            1.0e9,
            -1.0e9,
            1.0e300,
            f64::MAX,
        ];
        if self.next() < 0.45 {
            self.pick(&AWKWARD)
        } else {
            let magnitude = power(10.0_f64, 8.0 * self.next() - 4.0);
            if self.next() < 0.2 {
                -magnitude
            } else {
                magnitude
            }
        }
    }

    fn maybe(&mut self) -> Option<f64> {
        if self.next() < 0.07 {
            None
        } else {
            Some(self.awkward())
        }
    }
}

fn random_settings(rng: &mut Lcg) -> DistanceSettings {
    let shape = rng.pick(&[
        DistanceShape::Mho,
        DistanceShape::Lens,
        DistanceShape::Quadrilateral,
        DistanceShape::Polygon,
    ]);
    let corners = (rng.next() * 9.0) as usize;
    DistanceSettings {
        shape,
        offset_form: rng.pick(&[
            OffsetForm::ForwardReachAndReverseOffset,
            OffsetForm::DiameterAndOffset,
        ]),
        reach: rng.maybe(),
        offset: rng.maybe(),
        resistive_reach: rng.maybe(),
        unit: crate::model::ImpedanceUnit::SecondaryOhms,
        mta_deg: rng.maybe(),
        comparator_angle_deg: rng.maybe(),
        polygon: (0..corners)
            .map(|_| ImpedancePoint {
                r: rng.awkward(),
                x: rng.awkward(),
            })
            .collect(),
        load_encroachment: match (rng.next() * 3.0) as u32 {
            0 => None,
            1 => Some(LoadEncroachment::ImpedanceArc {
                reach: rng.maybe(),
                positive_angle_deg: rng.maybe(),
                negative_angle_deg: rng.maybe().map(|v| -v),
            }),
            _ => Some(LoadEncroachment::ResistiveReach {
                resistive_reach: rng.maybe(),
                angle_deg: rng.maybe(),
            }),
        },
        blinders: if rng.next() < 0.5 {
            None
        } else {
            Some(Blinders {
                resistive_reach: rng.maybe(),
                angle_deg: rng.maybe(),
                measure: rng.pick(&[
                    BlinderMeasure::RAxisIntercept,
                    BlinderMeasure::Perpendicular,
                ]),
            })
        },
    }
}

/// Settings that are valid more often than `random_settings`: lengths
/// between 1e-3 and 1e3, angles inside their ranges and at their ends.
fn random_valid_settings(rng: &mut Lcg) -> DistanceSettings {
    let length = |rng: &mut Lcg| power(10.0_f64, 6.0 * rng.next() - 3.0);
    let mut s = random_settings(rng);
    s.reach = Some(length(rng));
    s.offset = Some(if rng.next() < 0.3 { 0.0 } else { length(rng) });
    s.offset_form = OffsetForm::ForwardReachAndReverseOffset;
    s.resistive_reach = Some(length(rng));
    let any_mta = 30.0 + 60.0 * rng.next();
    s.mta_deg = Some(rng.pick(&[90.0, 85.0, 60.0, 1.0, any_mta]));
    let any_comparator = 1.0 + 178.0 * rng.next();
    s.comparator_angle_deg = Some(rng.pick(&[90.0, 1.0, 179.0, any_comparator]));
    let size = length(rng);
    let corners = 3 + (rng.next() * 6.0) as usize;
    // Corners in order of angle about a centre: no edge crosses another.
    let centre = (size * (rng.next() - 0.5), size * (rng.next() - 0.5));
    s.polygon = (0..corners)
        .map(|k| {
            let angle = (k as f64 + 0.8 * rng.next()) * std::f64::consts::TAU / corners as f64;
            let radius = size * (0.2 + rng.next());
            ImpedancePoint {
                r: centre.0 + radius * math::cos(angle),
                x: centre.1 + radius * math::sin(angle),
            }
        })
        .collect();
    if let Some(b) = &mut s.blinders {
        b.resistive_reach = Some(length(rng));
        let any_angle = 5.0 + 85.0 * rng.next();
        b.angle_deg = Some(rng.pick(&[90.0, 1.0, any_angle]));
    }
    match &mut s.load_encroachment {
        Some(LoadEncroachment::ImpedanceArc {
            reach,
            positive_angle_deg,
            negative_angle_deg,
        }) => {
            *reach = Some(length(rng));
            *positive_angle_deg = Some(1.0 + 88.0 * rng.next());
            *negative_angle_deg = Some(-90.0 * rng.next());
        }
        Some(LoadEncroachment::ResistiveReach {
            resistive_reach,
            angle_deg,
        }) => {
            *resistive_reach = Some(length(rng));
            *angle_deg = Some(1.0 + 88.0 * rng.next());
        }
        None => {}
    }
    s
}

#[track_caller]
fn assert_finite_ray(t: &RayTest) {
    for v in t.intervals.iter().flatten().chain([&t.reach]) {
        assert!(v.is_finite() && *v >= 0.0, "{t:?}");
    }
    // Sorted and apart from each other; the reach is the largest value.
    let mut last = -1.0;
    for i in &t.intervals {
        assert!(i[0] > last && i[1] >= i[0] && i[1] > 0.0, "{t:?}");
        last = i[1];
    }
    assert_eq!(t.reach, last.max(0.0));
}

fn assert_finite_plot(plot: &CharacteristicPlot) {
    let lines = plot
        .characteristic
        .iter()
        .chain(&plot.operating_region)
        .chain(&plot.blinders)
        .chain(&plot.load_encroachment)
        .chain(&plot.mta_line);
    for line in lines {
        for p in &line.points {
            assert!(p.r.is_finite() && p.x.is_finite());
        }
    }
    // No line of an outline is open.
    for line in plot.characteristic.iter().chain(&plot.operating_region) {
        assert_closed_line(line);
    }
    assert_eq!(plot.characteristic.len(), 1);
}

/// Every public function on a built characteristic, with awkward
/// arguments: no panic, and nothing in a result that is not finite.
fn exercise(c: &Characteristic, rng: &mut Lcg) {
    assert!(c.extent.is_finite() && c.extent > 0.0);
    for _ in 0..6 {
        let theta = if rng.next() < 0.5 {
            rng.awkward()
        } else {
            720.0 * rng.next() - 360.0
        };
        let limit = rng.awkward();
        match c.ray_test(at(theta)) {
            Ok(t) => {
                assert!(theta.is_finite());
                assert_finite_ray(&t);
            }
            // Only an angle that is not a finite number is refused: every
            // shape is bounded.
            Err(e) => assert!(!theta.is_finite(), "{e:?}: {c:?}"),
        }
        if let Ok(cmp) = c.compare_with_limit(at(theta), limit) {
            assert!(cmp.margin_percent.is_finite());
            assert_eq!(cmp.met, cmp.margin_percent > 0.0);
            assert!(!cmp.met || cmp.ray.reach < limit);
            assert!(!(cmp.met && cmp.operates_at_limit));
            assert_finite_ray(&cmp.ray);
        }
        if let Ok(Some(reach)) = c.max_reach_at_mta(&[on_ray(theta, limit)]) {
            assert!(reach.is_finite() && reach > 0.0);
        }
        let _ = c.is_reshaped(at(theta), limit);
        if let Ok(radius) = c.plot_clip_radius(&[limit, rng.awkward()]) {
            assert!(radius.is_finite() && radius > 0.0);
        }
        if let Ok(arc) = limit_arc(limit) {
            assert!(arc
                .points
                .iter()
                .all(|p| p.r.is_finite() && p.x.is_finite()));
        }
        if let Ok(p) = limit_point(theta, limit) {
            assert!(p.r.is_finite() && p.x.is_finite());
        }
        if let Ok(line) = load_ray(theta, limit, rng.awkward()) {
            assert!(line
                .points
                .iter()
                .all(|p| p.r.is_finite() && p.x.is_finite()));
        }
    }
    let _ = c.operates_for_export_when_reversed();
    for clip in [3.0 * c.extent, 0.5 * c.extent, rng.awkward()] {
        if let Ok(plot) = c.plot(clip) {
            assert_finite_plot(&plot);
            if let Ok(turned) = plot.turned(rng.awkward()) {
                assert_finite_plot(&turned);
            }
        }
    }
}

/// Rounds of the test of arbitrary inputs: about ten seconds in a build
/// without optimisation.
const ROUNDS_OF_ARBITRARY_INPUTS: usize = 60_000;

#[test]
fn no_input_makes_a_function_panic_or_return_a_non_finite_number() {
    let mut rng = Lcg(31689);
    let (mut built_count, mut refused, mut bounds) = (0, 0, 0);
    for round in 0..ROUNDS_OF_ARBITRARY_INPUTS {
        let s = if round % 2 == 0 {
            random_settings(&mut rng)
        } else {
            random_valid_settings(&mut rng)
        };
        match characteristic(&s, 1.0) {
            Ok(c) => {
                built_count += 1;
                exercise(&c, &mut rng);
            }
            Err(DistanceError::Settings(problems)) => {
                refused += 1;
                assert!(!(problems.missing.is_empty() && problems.invalid.is_empty()));
                for field in problems
                    .missing
                    .iter()
                    .chain(problems.invalid.iter().map(|i| &i.field))
                {
                    assert!(field.path().starts_with("function."));
                }
            }
            Err(other) => panic!("unexpected error {other:?}"),
        }
        // The same settings with a factor of any kind: built only with a
        // factor from 1e-50 to 1e50, and then as large as the factor
        // makes it.
        let factor = rng.awkward();
        match characteristic(&s, factor) {
            Ok(c) => {
                assert!((1.0e-50..=1.0e50).contains(&factor), "{factor}");
                assert!(c.extent.is_finite() && c.extent > 0.0);
                assert_finite_ray(&c.ray_test(at(360.0 * rng.next())).unwrap());
            }
            Err(DistanceError::Argument { argument, .. }) => {
                assert_eq!(argument, Argument::Factor);
                assert!(!(1.0e-50..=1.0e50).contains(&factor), "{factor}");
            }
            Err(DistanceError::Settings(_)) => {}
        }
        if round % 16 == 1 {
            let limits = [
                on_ray(360.0 * rng.next(), rng.awkward()),
                on_ray(rng.awkward(), 20.0 * rng.next()),
            ];
            let count = 1 + (rng.next() * 2.0) as usize;
            if let Ok(Some(bound)) = reach_bound(
                &s,
                rng.awkward(),
                (rng.next() * 18.0) as u32,
                &limits[..count],
            ) {
                bounds += 1;
                assert!(bound.is_finite() && bound > 0.0);
            }
        }
    }
    // Every branch was exercised.
    assert!(
        built_count > ROUNDS_OF_ARBITRARY_INPUTS / 270,
        "built {built_count}"
    );
    assert!(
        refused > ROUNDS_OF_ARBITRARY_INPUTS / 270,
        "refused {refused}"
    );
    assert!(bounds > 0, "bounds {bounds}");
}

#[test]
fn random_valid_characteristics_agree_with_the_rule_as_written() {
    // Sample points on random rays: the analytic intervals contain exactly
    // the distances at which the rule as written says "operates". Points
    // next to an end of an interval are left out: the sample point is
    // computed with the sine and cosine of the platform, the interval is
    // not.
    let mut rng = Lcg(418921);
    let mut tested = 0;
    for _ in 0..60000 {
        let s = random_valid_settings(&mut rng);
        // Comparator angles and inclinations at the edge of their ranges are
        // covered by the closed-form tests; here they would need a wider
        // margin at the ends of the intervals.
        if s.mta_deg.unwrap() <= 1.0
            || s.comparator_angle_deg.unwrap() <= 1.0
            || s.blinders
                .as_ref()
                .is_some_and(|b| b.angle_deg.unwrap() <= 1.0)
        {
            continue;
        }
        let Ok(c) = characteristic(&s, 1.0) else {
            continue;
        };
        tested += 1;
        for _ in 0..8 {
            let theta = 360.0 * rng.next() - 180.0;
            let t = c.ray_test(at(theta)).unwrap();
            let (sin, cos) = sin_cos(theta.to_radians());
            let margin = 1.0e-7 * c.extent;
            for _ in 0..40 {
                let rho = 1.1 * c.extent * rng.next();
                if t.intervals
                    .iter()
                    .flatten()
                    .any(|e| (rho - e).abs() <= margin)
                {
                    continue;
                }
                let analytic = t.intervals.iter().any(|i| i[0] <= rho && rho <= i[1]);
                assert_eq!(
                    analytic,
                    as_written(&s, rho * cos, rho * sin),
                    "{s:?} theta {theta} rho {rho}: {t:?}"
                );
            }
        }
    }
    assert!(tested > 700, "tested {tested}");
}

// ---------------------------------------------------------------------------
// The question of architecture 12.1 for elements toward generation
// ---------------------------------------------------------------------------

#[test]
fn question_for_elements_toward_generation() {
    let reversed_operates = |s: &DistanceSettings| built(s).operates_for_export_when_reversed();
    // Architecture 12.1: a mho through the origin, turned by 180 degrees,
    // has no point with R > 0 and X >= 0; with a reverse offset it has
    // (fixture v07). The region is taken with its boundary: of the circle
    // through the origin only the origin itself lies behind the element,
    // and the origin has R = 0.
    assert!(!reversed_operates(&mho(20.0, 0.0, 85.0)));
    assert!(reversed_operates(&mho(20.0, 8.0, 85.0)));
    assert!(reversed_operates(&mho(6.0, 7.5, 85.0)));
    for mta in [90.0, 60.0, 30.0, 5.0, 1.0] {
        // The circle through the origin lies within 90 degrees of its MTA.
        assert!(!reversed_operates(&mho(20.0, 0.0, mta)), "MTA {mta}");
        assert!(
            !reversed_operates(&mho_diameter(20.0, 0.0, mta)),
            "MTA {mta}"
        );
        // The smallest reverse offset puts the origin inside the circle.
        assert!(reversed_operates(&mho(8.0, 8.0e-14, mta)), "MTA {mta}");
        assert!(reversed_operates(&mho(20.0, 1.0e-7, mta)), "MTA {mta}");
    }
    // A circle away from the origin, from 2 to 8 ohm at 80 degrees, and the
    // same circle behind the origin.
    assert!(!reversed_operates(&mho_diameter(6.0, 2.0, 80.0)));
    assert!(reversed_operates(&mho_diameter(6.0, -8.0, 80.0)));

    // A lens through the origin spans MTA -+ comparator angle at the
    // origin: 75 -+ 60 degrees does not reach beyond 180 degrees, 75 -+ 120
    // degrees (a tomato) does, to 195 degrees.
    assert!(!reversed_operates(&lens(10.0, 0.0, 75.0, 60.0)));
    assert!(reversed_operates(&lens(10.0, 0.0, 75.0, 120.0)));
    assert!(!reversed_operates(&lens(10.0, 0.0, 75.0, 104.999)));
    assert!(reversed_operates(&lens(10.0, 0.0, 75.0, 105.001)));
    assert!(reversed_operates(&lens(10.0, 0.5, 75.0, 20.0)));

    // A quadrilateral without reverse reactive reach is `0 <= X <= reach`
    // between its sides: its lower edge lies on the R axis from
    // -resistiveReach to +resistiveReach and is part of the region, a
    // boundary counts (architecture 12.1). Turned, the edge has the
    // points with 0 < R <= resistiveReach and X = 0: the element is
    // evaluated, and an option whose load ray lies on the R axis sees it
    // reach its resistive reach.
    for mta in [70.0, 90.0, 20.0] {
        assert!(reversed_operates(&quad(8.0, 0.0, 3.0, mta)), "MTA {mta}");
        assert!(reversed_operates(&quad(8.0, 0.001, 3.0, mta)), "MTA {mta}");
        assert!(reversed_operates(&quad(8.0, 1.0e-9, 3.0, mta)), "MTA {mta}");
        // The reversed element along the +R axis, the ray at 180 degrees
        // in the plane as entered: from 0 to the resistive reach, 3 ohm.
        let t = ray(&quad(8.0, 0.0, 3.0, mta), 180.0);
        assert_intervals(&t.intervals, &[(0.0, 3.0)], 1.0e-15);
        // Any angle above the axis in the reversed plane: nothing.
        assert!(ray(&quad(8.0, 0.0, 3.0, mta), 180.001).intervals.is_empty());
    }
    // The same for a polygon with an edge on the R axis behind the origin:
    // the edge is part of it, whichever side of the axis the polygon is
    // on.
    assert!(reversed_operates(&polygon(&[
        (-3.0, 0.0),
        (-1.0, 0.0),
        (-1.0, 2.0),
        (-3.0, 2.0)
    ])));
    assert!(reversed_operates(&polygon(&[
        (-3.0, 0.0),
        (-1.0, 0.0),
        (-1.0, -2.0),
        (-3.0, -2.0)
    ])));
    assert!(reversed_operates(&polygon(&[
        (-3.0, -1.0e-9),
        (-1.0, -1.0e-9),
        (-1.0, 2.0),
        (-3.0, 2.0)
    ])));
    // A diamond with two corners on the axis: the axis between them is
    // inside. Cut off at the axis, the axis between them is its edge.
    assert!(reversed_operates(&polygon(&[
        (-1.0, 0.0),
        (-2.0, 1.0),
        (-3.0, 0.0),
        (-2.0, -1.0)
    ])));
    assert!(reversed_operates(&polygon(&[
        (-1.0, 0.0),
        (-2.0, 1.0),
        (-3.0, 0.0)
    ])));
    // A corner alone on the axis behind the origin is a point of the
    // region too; a polygon that stays above the axis has none.
    assert!(reversed_operates(&polygon(&[
        (-2.0, 0.0),
        (-1.0, 2.0),
        (-3.0, 2.0)
    ])));
    assert!(!reversed_operates(&polygon(&[
        (-2.0, 1.0e-9),
        (-1.0, 2.0),
        (-3.0, 2.0)
    ])));
    // The negative X axis has R = 0, not R < 0: a polygon right of it has
    // no such point, one across it has.
    assert!(!reversed_operates(&polygon(&[
        (0.0, -1.0),
        (2.0, -1.0),
        (2.0, -3.0),
        (0.0, -3.0)
    ])));
    assert!(reversed_operates(&polygon(&[
        (-1.0e-9, -1.0),
        (2.0, -1.0),
        (2.0, -3.0),
        (-1.0e-9, -3.0)
    ])));
    assert!(!reversed_operates(&polygon(&P1[1..4])));
    assert!(reversed_operates(&polygon(&P1)));

    // A sliver one hundredth of a degree wide at 211 degrees is found; the
    // same sliver at 31 degrees is not in that quarter. Slivers of 1e-5
    // and 1e-7 of their length in width.
    let sliver = |at: f64, width: f64| {
        let (a, b) = ((at).to_radians(), (at + width).to_radians());
        polygon(&[
            (5.0 * math::cos(a), 5.0 * math::sin(a)),
            (9.0 * math::cos(a), 9.0 * math::sin(a)),
            (9.0 * math::cos(b), 9.0 * math::sin(b)),
        ])
    };
    assert!(reversed_operates(&sliver(211.0, 0.01)));
    assert!(!reversed_operates(&sliver(31.0, 0.01)));
    assert!(reversed_operates(&sliver(211.0, 6.0e-4)));
    assert!(reversed_operates(&sliver(211.0, 6.0e-6)));
    assert!(!reversed_operates(&sliver(175.0, 4.0)));
    assert!(reversed_operates(&sliver(177.0, 4.0)));

    // Blinders and load encroachment. Blinders leave the part of the circle
    // behind the origin that lies between them.
    let s = with_blinders(
        mho(20.0, 8.0, 85.0),
        1.0e-5,
        85.0,
        BlinderMeasure::RAxisIntercept,
    );
    assert!(reversed_operates(&s));
    // Load encroachment lies toward +R, within 90 degrees of the R axis
    // (architecture 19.3 item 10): it takes nothing from behind the
    // origin.
    assert!(reversed_operates(&with_arc(
        mho(10.0, 3.0, 85.0),
        0.5,
        40.0,
        -20.0
    )));
    // A square about (-5, 0) and the widest load regions.
    let square = [(-6.0, -1.0), (-4.0, -1.0), (-4.0, 1.0), (-6.0, 1.0)];
    assert!(reversed_operates(&with_arc(
        polygon(&square),
        2.0,
        89.999,
        -90.0
    )));
    assert!(reversed_operates(&with_resistive(
        polygon(&square),
        2.0,
        89.999
    )));
    // A square with its lower edge on the axis keeps the edge.
    let upper = [(-6.0, 0.0), (-4.0, 0.0), (-4.0, 1.0), (-6.0, 1.0)];
    assert!(reversed_operates(&with_arc(
        polygon(&upper),
        2.0,
        30.0,
        -90.0
    )));
}

// ---------------------------------------------------------------------------
// Plot geometry (architecture 17.5)
// ---------------------------------------------------------------------------

/// Twice the signed area of a closed loop (positive counter-clockwise).
fn twice_loop_area(line: &Polyline) -> f64 {
    line.points
        .windows(2)
        .map(|w| w[0].r * w[1].x - w[0].x * w[1].r)
        .sum()
}

/// A line of an outline: closed, back at its first point, of finite
/// numbers. A loop too thin for the points of its arcs is a line there and
/// back, three points.
#[track_caller]
fn assert_closed_line(line: &Polyline) {
    assert!(line.closed && !line.open_ended, "{line:?}");
    assert!(line.points.len() >= 3, "{line:?}");
    assert_eq!(line.points.first(), line.points.last(), "{line:?}");
    assert!(line
        .points
        .iter()
        .all(|p| p.r.is_finite() && p.x.is_finite()));
}

#[track_caller]
fn assert_closed_loop(line: &Polyline) {
    assert!(line.closed, "the loop is closed");
    assert!(!line.open_ended);
    assert!(line.points.len() >= 4);
    assert_eq!(
        line.points.first(),
        line.points.last(),
        "first point repeated at the end"
    );
    assert!(
        twice_loop_area(line) > 0.0,
        "the region lies to the left of the outline"
    );
}

#[test]
fn outline_of_a_mho_is_a_circle_of_73_points() {
    let c = built(&mho(10.0, 2.0, 75.0));
    let plot = c.plot(30.0).unwrap();
    assert_eq!(plot.characteristic.len(), 1);
    assert_eq!(plot.operating_region, plot.characteristic);
    let circle = &plot.characteristic[0];
    assert_closed_loop(circle);
    assert_eq!(circle.points.len(), 73);
    // Centre at 4 ohm along 75 degrees, radius 6; points 5 degrees apart.
    let (cr, cx) = (
        4.0 * math::cos(75.0_f64.to_radians()),
        4.0 * math::sin(75.0_f64.to_radians()),
    );
    for pair in circle.points.windows(2) {
        assert_close(math::hypot(pair[0].r - cr, pair[0].x - cx), 6.0, 1.0e-12);
        let chord = math::hypot(pair[1].r - pair[0].r, pair[1].x - pair[0].x);
        assert_close(chord, 12.0 * math::sin(2.5_f64.to_radians()), 1.0e-12);
    }
    // Area of the regular 72-gon: 36 r^2 sin(5 deg).
    assert_close(
        0.5 * twice_loop_area(circle),
        36.0 * 36.0 * math::sin(5.0_f64.to_radians()),
        1.0e-10,
    );
    // The MTA line is the diameter from Z_R to Z_F.
    let mta = plot.mta_line.unwrap();
    assert!(!mta.closed && !mta.open_ended);
    assert_close(math::hypot(mta.points[0].r, mta.points[0].x), 2.0, 1.0e-13);
    assert_close(math::hypot(mta.points[1].r, mta.points[1].x), 10.0, 1.0e-13);
    assert_close(atan2_deg(mta.points[1].x, mta.points[1].r), 75.0, 1.0e-12);
    assert_close(atan2_deg(mta.points[0].x, mta.points[0].r), -105.0, 1.0e-12);
    assert!(plot.blinders.is_empty() && plot.load_encroachment.is_empty());
}

#[test]
fn outline_of_lens_and_tomato() {
    // Chord 12 ohm from Z_R (2 ohm at 255 degrees) to Z_F (10 ohm at 75
    // degrees). The two arcs have the radius 12 / (2 sin(angle)) =
    // 6.92820323 and their centres 6 cot(angle) = 3.46410162 either side of
    // the middle of the chord (4 ohm along 75 degrees), perpendicular to
    // it. Exact areas R^2 (2a - sin 2a): 58.9617 and 242.6311
    // (own calculation); the chords of 5 degrees take up to 0.2 % off.
    let (sin, cos) = sin_cos(75.0_f64.to_radians());
    let middle = (4.0 * cos, 4.0 * sin);
    let centres = [
        (
            middle.0 - 3.464_101_615_137_754 * sin,
            middle.1 + 3.464_101_615_137_754 * cos,
        ),
        (
            middle.0 + 3.464_101_615_137_754 * sin,
            middle.1 - 3.464_101_615_137_754 * cos,
        ),
    ];
    for (comparator, area, most_points) in [
        (60.0, 58.961_745_533, 2 * 24 + 4),
        (120.0, 242.631_149_211, 2 * 48 + 4),
    ] {
        let s = lens(10.0, 2.0, 75.0, comparator);
        let plot = built(&s).plot(30.0).unwrap();
        assert_eq!(plot.characteristic.len(), 1, "comparator {comparator}");
        assert_eq!(plot.operating_region, plot.characteristic);
        let outline = &plot.characteristic[0];
        assert_closed_loop(outline);
        // Each arc subtends twice the comparator angle: its ends and the
        // multiples of 5 degrees between them.
        assert!(outline.points.len() <= most_points && outline.points.len() >= most_points - 4);
        let polygon_area = 0.5 * twice_loop_area(outline);
        assert!(
            polygon_area < area && polygon_area > 0.997 * area,
            "area {polygon_area}"
        );
        // The two tips are points of the outline.
        let tips = [(10.0 * cos, 10.0 * sin), (-2.0 * cos, -2.0 * sin)];
        for tip in tips {
            assert!(
                outline
                    .points
                    .iter()
                    .any(|p| math::hypot(p.r - tip.0, p.x - tip.1) < 1.0e-9),
                "tip {tip:?}"
            );
        }
        for p in &outline.points {
            // Every point lies on one of the two circles ...
            let on = centres.iter().find(|c| {
                (math::hypot(p.r - c.0, p.x - c.1) - 6.928_203_230_275_509).abs() < 1.0e-12
            });
            let centre = on.unwrap_or_else(|| panic!("{p:?} is on no arc"));
            // ... and, unless it is a tip, at a whole multiple of 5 degrees
            // about the centre of its circle.
            if tips
                .iter()
                .all(|tip| math::hypot(p.r - tip.0, p.x - tip.1) > 1.0e-9)
            {
                let steps = atan2_deg(p.x - centre.1, p.r - centre.0) / 5.0;
                assert_close(steps, steps.round(), 1.0e-9);
            }
        }
        // Neighbouring points are at most 5 degrees apart on their arc.
        for pair in outline.points.windows(2) {
            let chord = math::hypot(pair[1].r - pair[0].r, pair[1].x - pair[0].x);
            assert!(
                chord <= 2.0 * 6.928_203_230_275_509 * math::sin(2.5_f64.to_radians()) + 1.0e-12
            );
        }
    }
}

#[test]
fn outline_of_quadrilateral_and_polygon() {
    let c = built(&quad(8.0, 1.5, 3.0, 70.0));
    let plot = c.plot(30.0).unwrap();
    assert_eq!(plot.characteristic.len(), 1);
    let outline = &plot.characteristic[0];
    assert_closed_loop(outline);
    assert_eq!(outline.points.len(), 5);
    // Parallelogram: width 2 x 3 along R, height 8 + 1.5.
    assert_close(0.5 * twice_loop_area(outline), 57.0, 1.0e-12);
    let mta = plot.mta_line.unwrap();
    let cot = 1.0 / tan(70.0_f64.to_radians());
    assert_close(mta.points[0].r, -1.5 * cot, 1.0e-13);
    assert_eq!(mta.points[0].x, -1.5);
    assert_close(mta.points[1].r, 8.0 * cot, 1.0e-13);
    assert_eq!(mta.points[1].x, 8.0);

    let c = built(&polygon(&P3));
    let plot = c.plot(30.0).unwrap();
    assert_eq!(plot.characteristic.len(), 1);
    let outline = &plot.characteristic[0];
    assert_closed_loop(outline);
    assert_eq!(outline.points.len(), 9);
    // 7 x 7 square less the 4 x 1 notch.
    assert_close(0.5 * twice_loop_area(outline), 45.0, 1.0e-12);
    assert_eq!(plot.mta_line, None);
    for corner in P3 {
        assert!(outline.points.iter().any(|p| (p.r, p.x) == corner));
    }
}

#[test]
fn outline_of_cut_regions_has_the_area_of_the_region() {
    // Areas by a midpoint grid of 1400 x 1400 cells over the membership
    // written from the rule (Python reference): 67.772, 106.119, 49.742.
    // The outline replaces arcs by chords of 5 degrees, which changes the
    // area by about 0.1 %.
    let a1 = with_arc(
        with_blinders(
            mho(10.0, 2.0, 80.0),
            3.0,
            80.0,
            BlinderMeasure::RAxisIntercept,
        ),
        4.0,
        40.0,
        -20.0,
    );
    let a2 = with_resistive(
        with_blinders(
            lens(12.0, 1.0, 80.0, 115.0),
            4.0,
            80.0,
            BlinderMeasure::RAxisIntercept,
        ),
        3.0,
        30.0,
    );
    let a3 = with_arc(quad(8.0, 1.5, 3.0, 70.0), 2.5, 50.0, -30.0);
    for (s, area) in [(a1, 67.772_45), (a2, 106.119_26), (a3, 49.742_25)] {
        let c = built(&s);
        let plot = c.plot(40.0).unwrap();
        assert_eq!(plot.operating_region.len(), 1, "{s:?}");
        let outline = &plot.operating_region[0];
        assert_closed_loop(outline);
        assert_close(0.5 * twice_loop_area(outline), area, 0.004 * area);
        // The middle of every edge of the outline has the region on its left
        // and not on its right.
        let reach = 1.0e-4 * c.extent;
        for pair in outline.points.windows(2) {
            let (dr, dx) = (pair[1].r - pair[0].r, pair[1].x - pair[0].x);
            let len = math::hypot(dr, dx);
            if len < 100.0 * reach {
                continue;
            }
            let (mr, mx) = (0.5 * (pair[0].r + pair[1].r), 0.5 * (pair[0].x + pair[1].x));
            let (nr, nx) = (-dx / len, dr / len);
            // A chord of an arc lies up to r (1 - cos 2.5 deg) = 0.001 r off
            // the arc; probe farther than that.
            let off = 0.003 * c.extent;
            assert!(
                as_written(&s, mr + off * nr, mx + off * nx),
                "left of {pair:?}"
            );
            assert!(
                !as_written(&s, mr - off * nr, mx - off * nx),
                "right of {pair:?}"
            );
        }
        // The characteristic as set is still the full shape.
        assert_eq!(plot.characteristic.len(), 1);
        assert!(twice_loop_area(&plot.characteristic[0]) > twice_loop_area(outline));
    }
}

#[test]
fn outline_of_a_polygon_cut_by_blinders_and_split_by_load_encroachment() {
    // M-shaped polygon between vertical blinders at +-3: by hand
    // 2 x (1.5 x 3 + 0.625 x 4.5) = 14.625.
    let m = with_blinders(
        polygon(&[
            (-4.0, -1.0),
            (4.0, -1.0),
            (4.0, 3.0),
            (0.0, 0.5),
            (-4.0, 3.0),
        ]),
        3.0,
        90.0,
        BlinderMeasure::RAxisIntercept,
    );
    let plot = built(&m).plot(20.0).unwrap();
    assert_eq!(plot.operating_region.len(), 1);
    assert_closed_loop(&plot.operating_region[0]);
    assert_close(
        0.5 * twice_loop_area(&plot.operating_region[0]),
        14.625,
        1.0e-12,
    );
    // Corners: the four cuts at R = +-3 (X = -1 and X = 0.5 + 2.5 x 3/4 =
    // 2.375) and the inner corner (0, 0.5).
    for corner in [
        (3.0, -1.0),
        (3.0, 2.375),
        (0.0, 0.5),
        (-3.0, 2.375),
        (-3.0, -1.0),
    ] {
        assert!(
            plot.operating_region[0]
                .points
                .iter()
                .any(|p| math::hypot(p.r - corner.0, p.x - corner.1) < 1.0e-9),
            "corner {corner:?}"
        );
    }
    assert_eq!(plot.operating_region[0].points.len(), 6);
    // The shape as set is the whole polygon: 8 x 4 less the triangle of the
    // notch, 8 x 2.5 / 2 = 10.
    assert_close(
        0.5 * twice_loop_area(&plot.characteristic[0]),
        22.0,
        1.0e-12,
    );

    // A rectangle from R = 5 to 7 and X = -3 to 3; the load region beyond
    // 2 ohm between -20 and +20 degrees removes its middle and leaves two
    // pieces of (12 - 24 tan 20) / 2 = 1.6323572 each.
    let split = with_arc(
        polygon(&[(5.0, -3.0), (7.0, -3.0), (7.0, 3.0), (5.0, 3.0)]),
        2.0,
        20.0,
        -20.0,
    );
    let c = built(&split);
    let plot = c.plot(30.0).unwrap();
    assert_eq!(plot.operating_region.len(), 2);
    let piece = (12.0 - 24.0 * tan(20.0_f64.to_radians())) / 2.0;
    for outline in &plot.operating_region {
        assert_closed_loop(outline);
        assert_eq!(outline.points.len(), 5);
        assert_close(0.5 * twice_loop_area(outline), piece, 1.0e-12);
    }
    // Nothing is left of a shape that lies wholly in the load region.
    let gone = with_arc(
        polygon(&[(5.0, -1.0), (7.0, -1.0), (7.0, 1.0), (5.0, 1.0)]),
        2.0,
        20.0,
        -20.0,
    );
    let plot = built(&gone).plot(30.0).unwrap();
    assert!(plot.operating_region.is_empty());
    assert_eq!(plot.characteristic.len(), 1);
    assert_eq!(built(&gone).ray_test(at(0.0)).unwrap().reach, 0.0);
}

#[test]
fn blinders_and_load_region_lines_are_clipped() {
    let s = with_arc(
        with_blinders(
            mho(10.0, 0.0, 85.0),
            2.0,
            85.0,
            BlinderMeasure::RAxisIntercept,
        ),
        4.0,
        40.0,
        -20.0,
    );
    let plot = built(&s).plot(30.0).unwrap();
    assert_eq!(plot.blinders.len(), 2);
    let d = 2.0 * math::sin(85.0_f64.to_radians());
    let (nr, nx) = (
        math::sin(85.0_f64.to_radians()),
        -(math::cos(85.0_f64.to_radians())),
    );
    for (line, side) in plot.blinders.iter().zip([1.0, -1.0]) {
        assert!(line.open_ended && !line.closed);
        assert_eq!(line.points.len(), 2);
        for p in &line.points {
            // On the blinder and on the clip circle.
            assert_close(nr * p.r + nx * p.x, side * d, 1.0e-12);
            assert_close(math::hypot(p.r, p.x), 30.0, 1.0e-12);
        }
    }
    assert_eq!(plot.load_encroachment.len(), 1);
    let boundary = &plot.load_encroachment[0];
    assert!(boundary.open_ended && !boundary.closed);
    // Ray at +40 from the clip radius in, the arc of 4 ohm from +40 down to
    // -20 degrees in 12 steps of 5 degrees, ray at -20 out to the clip
    // radius: 1 + 13 + 1 points.
    assert_eq!(boundary.points.len(), 15);
    let polar = |p: &Point| (math::hypot(p.r, p.x), atan2_deg(p.x, p.r));
    let (mag, deg) = polar(&boundary.points[0]);
    assert_close(mag, 30.0, 1.0e-12);
    assert_close(deg, 40.0, 1.0e-12);
    for (k, p) in boundary.points[1..14].iter().enumerate() {
        let (mag, deg) = polar(p);
        assert_close(mag, 4.0, 1.0e-12);
        assert_close(deg, 40.0 - 5.0 * k as f64, 1.0e-12);
    }
    let (mag, deg) = polar(&boundary.points[14]);
    assert_close(mag, 30.0, 1.0e-12);
    assert_close(deg, -20.0, 1.0e-12);
    // Beyond the clip radius nothing is drawn.
    let plot = built(&s).plot(1.5).unwrap();
    assert!(plot.blinders.is_empty() && plot.load_encroachment.is_empty());
    // Blinders anywhere inside the clip radius are drawn: 20 ohm from the
    // origin with a clip radius of 30, each a chord of the clip circle of
    // 2 sqrt(30^2 - 20^2) = 44.72 ohm.
    let wide = |distance: f64| {
        let s = with_blinders(
            mho(10.0, 0.0, 85.0),
            distance,
            85.0,
            BlinderMeasure::Perpendicular,
        );
        built(&s).plot(30.0).unwrap().blinders
    };
    let lines = wide(20.0);
    assert_eq!(lines.len(), 2);
    for (line, side) in lines.iter().zip([1.0, -1.0]) {
        assert!(line.open_ended && !line.closed);
        assert_eq!(line.points.len(), 2);
        for p in &line.points {
            assert_close(nr * p.r + nx * p.x, side * 20.0, 1.0e-12);
            assert_close(math::hypot(p.r, p.x), 30.0, 1.0e-12);
        }
        let (a, b) = (line.points[0], line.points[1]);
        assert_close(
            math::hypot(b.r - a.r, b.x - a.x),
            2.0 * 500.0_f64.sqrt(),
            1.0e-12,
        );
    }
    assert_eq!(wide(29.999).len(), 2);
    // At the clip radius the line only touches the circle, and beyond it
    // there is nothing to draw.
    assert!(wide(30.0).is_empty());
    assert!(wide(31.0).is_empty());

    // resistiveReach: R = 3 between -35 and +35 degrees, then the two rays.
    let s = with_resistive(mho(10.0, 2.0, 85.0), 3.0, 35.0);
    let plot = built(&s).plot(30.0).unwrap();
    let boundary = &plot.load_encroachment[0];
    assert_eq!(boundary.points.len(), 4);
    let height = 3.0 * tan(35.0_f64.to_radians());
    assert_close(boundary.points[1].r, 3.0, 1.0e-13);
    assert_close(boundary.points[1].x, height, 1.0e-13);
    assert_close(boundary.points[2].r, 3.0, 1.0e-13);
    assert_close(boundary.points[2].x, -height, 1.0e-13);
    assert_close(polar(&boundary.points[0]).1, 35.0, 1.0e-12);
    assert_close(polar(&boundary.points[3]).1, -35.0, 1.0e-12);
    assert_close(polar(&boundary.points[0]).0, 30.0, 1.0e-12);
    // Clip radius between the reach and the corners (3 / cos 35 = 3.66):
    // only the vertical line, clipped.
    let plot = built(&s).plot(3.5).unwrap();
    let boundary = &plot.load_encroachment[0];
    assert_eq!(boundary.points.len(), 2);
    for p in &boundary.points {
        assert_eq!(p.r, 3.0);
        assert_close(math::hypot(p.r, p.x), 3.5, 1.0e-12);
    }
}

#[test]
fn limit_arc_load_ray_and_clip_radius() {
    // Architecture 17.5: the arc from -30 to +120 degrees, 31 points.
    let arc = limit_arc(6.9865).unwrap();
    assert_eq!(arc.points.len(), 31);
    assert!(!arc.closed && !arc.open_ended);
    for (k, p) in arc.points.iter().enumerate() {
        assert_close(math::hypot(p.r, p.x), 6.9865, 1.0e-12);
        assert_close(atan2_deg(p.x, p.r), -30.0 + 5.0 * k as f64, 1.0e-12);
    }
    // Three times the largest of the limits and the largest distance of a
    // point of the shape as set from the origin (architecture 17.5). For
    // a mho and a lens that is the larger of |Z_F| and |Z_R|.
    let clip = |s: &DistanceSettings, limits: &[f64]| built(s).plot_clip_radius(limits).unwrap();
    assert_eq!(clip(&mho(7.0, 0.0, 85.0), &[6.9865, 7.7353]), 3.0 * 7.7353);
    assert_eq!(clip(&mho(20.0, 0.0, 85.0), &[6.9865, 7.7353]), 60.0);
    assert_eq!(clip(&mho(20.0, 0.0, 85.0), &[]), 60.0);
    assert_eq!(clip(&mho(20.0, 8.0, 85.0), &[6.9865]), 60.0);
    assert_eq!(clip(&mho(8.0, 20.0, 85.0), &[6.9865]), 60.0);
    assert_eq!(clip(&mho_diameter(28.0, -8.0, 85.0), &[6.9865]), 60.0);
    assert_eq!(clip(&lens(20.0, 8.0, 85.0, 60.0), &[6.9865]), 60.0);
    // A tomato reaches beyond Z_F: its two circles of radius
    // 28 / (2 sin 120) = 28 / sqrt 3 have their centres at
    // |(6, 14 / sqrt 3)| from the origin; 3 x 26.232253451003853.
    assert_close(
        clip(&lens(20.0, 8.0, 85.0, 120.0), &[6.9865]),
        78.696_760_353_011_57,
        1.0e-12,
    );
    // A quadrilateral: its far corner (3 + 8 cot 70, 8), 9.947307598361103
    // ohm from the origin.
    assert_close(
        clip(&quad(8.0, 1.5, 3.0, 70.0), &[2.0]),
        29.841_922_795_083_31,
        1.0e-12,
    );
    assert_close(
        clip(&quad(8.0, 1.5, 3.0, 70.0), &[2.0, 9.0, 4.0]),
        29.841_922_795_083_31,
        1.0e-12,
    );
    assert_eq!(clip(&quad(8.0, 1.5, 3.0, 70.0), &[2.0, 11.0, 4.0]), 33.0);
    // A polygon: the largest distance of a corner from the origin, here
    // |(-1, 7)|.
    assert_close(clip(&polygon(&P1), &[2.0]), 3.0 * 50.0_f64.sqrt(), 1.0e-12);
    assert_eq!(clip(&polygon(&P1), &[2.0, 8.0]), 24.0);
    // A circle behind the origin, from -8 to -2 ohm along 80 degrees: the
    // largest distance of the circle from the origin is 8 ohm.
    assert_eq!(clip(&mho_diameter(6.0, -8.0, 80.0), &[]), 24.0);
    assert_eq!(clip(&mho_diameter(6.0, -8.0, 80.0), &[2.0]), 24.0);
    assert_eq!(clip(&mho_diameter(6.0, -8.0, 80.0), &[10.0]), 30.0);
    assert_eq!(clip(&mho_diameter(6.0, -6.0, 80.0), &[1.0]), 18.0);
    // The limit point (`RxLoadPoint`).
    let p = limit_point(58.7, 6.9865).unwrap();
    assert_close(p.r, 6.9865 * math::cos(58.7_f64.to_radians()), 1.0e-13);
    assert_close(p.x, 6.9865 * math::sin(58.7_f64.to_radians()), 1.0e-13);
    assert_eq!(
        limit_point(58.75 + 720.0, 6.9865).unwrap(),
        limit_point(58.75, 6.9865).unwrap()
    );
    assert_eq!(limit_point(90.0, 5.0).unwrap(), Point { r: 0.0, x: 5.0 });
    // The load ray from the limit point outward.
    let line = load_ray(58.7, 6.9865, 23.0).unwrap();
    assert!(line.open_ended && !line.closed);
    assert_eq!(line.points.len(), 2);
    assert_eq!(line.points[0], limit_point(58.7, 6.9865).unwrap());
    assert_close(
        line.points[0].r,
        6.9865 * math::cos(58.7_f64.to_radians()),
        1.0e-13,
    );
    assert_close(
        line.points[0].x,
        6.9865 * math::sin(58.7_f64.to_radians()),
        1.0e-13,
    );
    assert_close(
        line.points[1].r,
        23.0 * math::cos(58.7_f64.to_radians()),
        1.0e-13,
    );
    assert_close(
        line.points[1].x,
        23.0 * math::sin(58.7_f64.to_radians()),
        1.0e-13,
    );
}

#[test]
fn plot_geometry_is_turned() {
    let s = with_arc(
        with_blinders(
            mho(10.0, 2.0, 80.0),
            3.0,
            80.0,
            BlinderMeasure::RAxisIntercept,
        ),
        4.0,
        40.0,
        -20.0,
    );
    let plot = built(&s).plot(30.0).unwrap();
    // Reversed orientation: every point through the origin.
    let turned = plot.turned(180.0).unwrap();
    let pairs = plot
        .operating_region
        .iter()
        .chain(&plot.characteristic)
        .chain(&plot.blinders)
        .chain(&plot.load_encroachment)
        .chain(&plot.mta_line)
        .zip(
            turned
                .operating_region
                .iter()
                .chain(&turned.characteristic)
                .chain(&turned.blinders)
                .chain(&turned.load_encroachment)
                .chain(&turned.mta_line),
        );
    let mut lines = 0;
    for (before, after) in pairs {
        lines += 1;
        assert_eq!(
            (before.closed, before.open_ended),
            (after.closed, after.open_ended)
        );
        assert_eq!(before.points.len(), after.points.len());
        for (p, q) in before.points.iter().zip(&after.points) {
            assert_eq!((q.r, q.x), (-p.r, -p.x));
        }
    }
    assert_eq!(lines, 6);
    // A quarter turn: (r, x) becomes (-x, r).
    let quarter = plot.turned(90.0).unwrap();
    for (p, q) in plot.operating_region[0]
        .points
        .iter()
        .zip(&quarter.operating_region[0].points)
    {
        assert_eq!((q.r, q.x), (-p.x, p.r));
    }
    // No turn: the same plot.
    assert_eq!(plot.turned(0.0).unwrap(), plot);
    assert_eq!(plot.turned(360.0).unwrap(), plot);
    // 30 degrees.
    let turned = plot.turned(30.0).unwrap();
    let (sin, cos) = sin_cos(30.0_f64.to_radians());
    for (p, q) in plot.operating_region[0]
        .points
        .iter()
        .zip(&turned.operating_region[0].points)
    {
        assert_close(q.r, p.r * cos - p.x * sin, 1.0e-12);
        assert_close(q.x, p.r * sin + p.x * cos, 1.0e-12);
    }
    // The factor to primary ohms is applied when the characteristic is
    // built: the plot of the characteristic built with 0.04 primary ohm
    // per relay ohm is the plot above with every coordinate times 0.04
    // (a product with the same rounding in every point, so to 1e-12 of the
    // 30 ohm of the clip radius).
    let primary = characteristic(&s, 0.04).unwrap().plot(30.0 * 0.04).unwrap();
    assert_eq!(primary.operating_region.len(), plot.operating_region.len());
    for (before, after) in plot.operating_region.iter().zip(&primary.operating_region) {
        assert_eq!(before.points.len(), after.points.len());
        for (p, q) in before.points.iter().zip(&after.points) {
            assert_close(q.r, 0.04 * p.r, 1.0e-12);
            assert_close(q.x, 0.04 * p.x, 1.0e-12);
        }
    }
}

#[test]
fn outline_of_a_strip_far_thinner_than_the_shape() {
    // Mho 10 ohm at 85 degrees between blinders that cross the R axis at
    // +-4e-6 ohm: a strip 8e-7 of the size of the circle wide. The outline
    // is one closed loop through the four corners where the blinders meet
    // the circle; its area is that of the strip, 7.96955758e-05
    // (own calculation: corners and area).
    let s = with_blinders(
        mho(10.0, 0.0, 85.0),
        4.0e-6,
        85.0,
        BlinderMeasure::RAxisIntercept,
    );
    let plot = built(&s).plot(30.0).unwrap();
    assert_eq!(
        plot.operating_region.len(),
        1,
        "{:?}",
        plot.operating_region
    );
    let outline = &plot.operating_region[0];
    assert_closed_loop(outline);
    assert_close(
        0.5 * twice_loop_area(outline),
        7.969_557_584_733e-5,
        1.0e-12,
    );
    for corner in [
        (0.871_561_397_091_949_4, 9.961_946_633_619_519),
        (0.871_553_457_860_937_3, 9.961_947_328_212_23),
        (3.969_615_644_414_331e-6, -3.472_947_735_298_924_7e-7),
        (-3.969_615_367_634_501e-6, 3.472_979_371_378_289e-7),
    ] {
        assert!(
            outline
                .points
                .iter()
                .any(|p| math::hypot(p.r - corner.0, p.x - corner.1) < 1.0e-12),
            "corner {corner:?} in {outline:?}"
        );
    }
    // Ten times thinner, 8e-8 of the size of the circle: the same
    // blinders about a mho of 100 ohm. The figure is the one above with
    // the circle ten times larger, its area ten times the one above.
    let s = with_blinders(
        mho(100.0, 0.0, 85.0),
        4.0e-6,
        85.0,
        BlinderMeasure::RAxisIntercept,
    );
    let plot = built(&s).plot(300.0).unwrap();
    assert_eq!(plot.operating_region.len(), 1);
    assert_closed_loop(&plot.operating_region[0]);
    assert_close(
        0.5 * twice_loop_area(&plot.operating_region[0]),
        7.969_557_584_733e-4,
        1.0e-11,
    );

    // A polygon 640 ohm across between blinders that cross the R axis at
    // +-0.00239 ohm, inclined at 5.06 degrees: the strip is 7e-7 of the
    // size of the polygon wide. Area between the blinders:
    // 0.307225205964942 (own calculation, the polygon cut by the two
    // lines in 60-digit arithmetic).
    let s = with_blinders(
        polygon(&[
            (340.480_570_263_161_9, 467.160_943_893_880_64),
            (-51.772_748_936_247_69, 283.305_279_441_836_94),
            (-388.803_211_482_478_33, 607.575_344_621_898_9),
            (-563.495_673_018_365, -295.510_851_303_439_15),
            (-20.409_198_711_943_17, -399.970_884_513_854_9),
            (172.305_772_409_302_62, -117.817_059_318_366_7),
        ]),
        0.002_388_568_093_270_542,
        5.057_321_769_559_253,
        BlinderMeasure::RAxisIntercept,
    );
    let c = built(&s);
    let plot = c.plot(3.0 * c.extent).unwrap();
    assert!(!plot.operating_region.is_empty());
    let mut area = 0.0;
    for outline in &plot.operating_region {
        assert_closed_loop(outline);
        area += 0.5 * twice_loop_area(outline);
    }
    assert_close(area, 0.307_225_205_964_942, 1.0e-9);
}

#[test]
fn no_line_of_an_outline_is_open_however_thin_the_region() {
    // Parts of the plot that are 1e-8, 1e-9 and 1e-12 of the size of the
    // shape wide. The outline of the shape as set is one closed loop
    // whatever its proportions; the outline of a cut region is made of
    // closed loops, and what is too thin for it is left out.
    for width in [1.0e-8, 1.0e-9, 1.0e-12] {
        // A strip between blinders through a mho of 1000000 ohm, the
        // largest reach: with the smallest reach of the blinders the strip
        // is 1e-12 of the circle wide (architecture 19.3 item 10).
        let size = 1.0e6;
        for (angle, measure) in [
            (85.0, BlinderMeasure::RAxisIntercept),
            (90.0, BlinderMeasure::Perpendicular),
            (40.0, BlinderMeasure::RAxisIntercept),
        ] {
            let s = with_blinders(mho(size, 0.0, 85.0), size * width, angle, measure);
            let c = built(&s);
            let plot = c.plot(3.0 * size).unwrap();
            assert_eq!(plot.characteristic.len(), 1);
            assert_closed_loop(&plot.characteristic[0]);
            assert_eq!(plot.characteristic[0].points.len(), 73);
            for line in &plot.operating_region {
                assert_closed_line(line);
            }
            // The test along a ray does not read the outline: along the
            // strip the element reaches the circle.
            assert_close(
                c.ray_test(at(angle)).unwrap().reach,
                size * sin_cos_deg(85.0 - angle).1,
                1.0e-12 * size,
            );
        }

        // A quadrilateral that thin: its four corners, 2 x resistiveReach
        // wide and 800000 + 100000 ohm high.
        let half = size * width;
        let plot = built(&quad(8.0e5, 1.0e5, half, 70.0))
            .plot(3.0 * size)
            .unwrap();
        assert_eq!(plot.characteristic.len(), 1, "width {width}");
        assert_eq!(plot.operating_region, plot.characteristic);
        let outline = &plot.characteristic[0];
        assert_closed_loop(outline);
        assert_eq!(outline.points.len(), 5);
        assert_close(0.5 * twice_loop_area(outline), 1.8e6 * half, 1.8e3 * half);
        // Cut by a load region it runs through.
        let cut = with_arc(quad(8.0e5, 1.0e5, half, 70.0), 2.0e5, 80.0, -20.0);
        let plot = built(&cut).plot(3.0 * size).unwrap();
        assert_closed_loop(&plot.characteristic[0]);
        for line in &plot.operating_region {
            assert_closed_line(line);
        }

        // A polygon that thin: a bar along the R axis.
        let bar = [
            (-1.0, 0.0),
            (9.0, 0.0),
            (9.0, 10.0 * width),
            (-1.0, 10.0 * width),
        ];
        let plot = built(&polygon(&bar)).plot(30.0).unwrap();
        assert_eq!(plot.characteristic.len(), 1, "width {width}");
        let outline = &plot.characteristic[0];
        assert_closed_loop(outline);
        assert_eq!(outline.points.len(), 5);
        assert_close(
            0.5 * twice_loop_area(outline),
            100.0 * width,
            1.0e-9 * width,
        );
        // Entered clockwise it is the same loop, the inside on its left.
        let mut clockwise = bar;
        clockwise.reverse();
        let plot = built(&polygon(&clockwise)).plot(30.0).unwrap();
        assert_closed_loop(&plot.characteristic[0]);
        assert_close(
            0.5 * twice_loop_area(&plot.characteristic[0]),
            100.0 * width,
            1.0e-9 * width,
        );
        let cut = with_blinders(polygon(&bar), 3.0, 90.0, BlinderMeasure::Perpendicular);
        let plot = built(&cut).plot(30.0).unwrap();
        assert_closed_loop(&plot.characteristic[0]);
        for line in &plot.operating_region {
            assert_closed_line(line);
        }
    }

    // The thinnest lens: 12 ohm long between Z_R and Z_F with a comparator
    // angle of 1 degree, the lower end of its range. Its two arcs lie
    // 6 tan 0.5 deg = 0.0524 ohm either side of the chord. The outline
    // runs from Z_R along one arc to Z_F and along the other back.
    let comparator = 1.0;
    let plot = built(&lens(10.0, 2.0, 75.0, comparator))
        .plot(30.0)
        .unwrap();
    assert_eq!(plot.characteristic.len(), 1);
    assert_eq!(plot.operating_region, plot.characteristic);
    let outline = &plot.characteristic[0];
    assert_closed_line(outline);
    let (sin, cos) = sin_cos_deg(75.0);
    let tip = |z: f64| Point {
        r: cos * z,
        x: sin * z,
    };
    assert_eq!(outline.points[0], tip(-2.0));
    assert!(outline.points.contains(&tip(10.0)), "{outline:?}");
    let farthest = 6.0 * tan((0.5 * comparator).to_radians());
    for p in &outline.points {
        let off_the_chord = (p.x * cos - p.r * sin).abs();
        assert!(
            off_the_chord <= farthest * (1.0 + 1.0e-12),
            "{p:?} is {off_the_chord} ohm off the chord"
        );
    }
    // The middle of each arc is drawn: the outline is not the chord.
    assert!(outline
        .points
        .iter()
        .any(|p| (p.x * cos - p.r * sin).abs() > 0.99 * farthest));
}

#[test]
fn parts_joined_by_a_neck_too_narrow_for_the_drawing_are_two_loops() {
    // Two squares of 4 x 4 ohm joined by a neck 2 ohm long and 1e-9 ohm
    // wide, a tenth of the resolution of the drawing. Blinders far outside
    // cut nothing off; with them the outline is put together from pieces.
    let neck = 1.0e-9;
    let dumbbell = [
        (0.0, 0.0),
        (4.0, 0.0),
        (4.0, 2.0),
        (6.0, 2.0),
        (6.0, 0.0),
        (10.0, 0.0),
        (10.0, 4.0),
        (6.0, 4.0),
        (6.0, 2.0 + neck),
        (4.0, 2.0 + neck),
        (4.0, 4.0),
        (0.0, 4.0),
    ];
    let s = with_blinders(
        polygon(&dumbbell),
        20.0,
        90.0,
        BlinderMeasure::Perpendicular,
    );
    let c = built(&s);
    let plot = c.plot(30.0).unwrap();
    // The shape as set is the polygon as entered, neck included.
    assert_eq!(plot.characteristic.len(), 1);
    assert_closed_loop(&plot.characteristic[0]);
    assert_eq!(plot.characteristic[0].points.len(), 13);
    assert_close(
        0.5 * twice_loop_area(&plot.characteristic[0]),
        32.0 + 2.0 * neck,
        1.0e-13,
    );
    // The outline of the region: the two squares, each a closed loop; the
    // neck is left out, and nothing of it remains as a line.
    assert_eq!(
        plot.operating_region.len(),
        2,
        "{:?}",
        plot.operating_region
    );
    for outline in &plot.operating_region {
        assert_closed_loop(outline);
        assert_close(0.5 * twice_loop_area(outline), 16.0, 1.0e-7);
    }
    // The test along a ray does not read the outline and sees the neck:
    // the ray through (5, 2) leaves the first square at R = 4, crosses the
    // neck over 1e-9 / sin(21.8 deg) = 2.7e-9 ohm and runs through the
    // second square to its corner (10, 4).
    let t = c.ray_test(at(21.801_409_486_351_81)).unwrap();
    assert_eq!(t.intervals.len(), 3, "{t:?}");
    assert_close(t.intervals[1][0], 29.0_f64.sqrt(), 1.0e-12);
    assert_close(
        t.intervals[1][1] - t.intervals[1][0],
        2.692_582_4e-9,
        1.0e-13,
    );
    assert_close(t.reach, 116.0_f64.sqrt(), 1.0e-12);
}

#[test]
fn corner_of_load_region_and_blinder_next_to_the_origin() {
    // A lens 172 ohm long, a load region R > 0.00186 ohm within 43.857
    // degrees and blinders at 0.00375 ohm: the corner where the angle limit
    // meets the blinder lies 0.0029 ohm from the origin, 1.7e-5 of the
    // size of the lens. On the limit the ray is not blocked (architecture
    // 12.1) and reaches the blinder at 0.0028990834211394018, as at the
    // next angle above; at the next angle below it is blocked at
    // resistiveReach / cos(theta) = 0.0025794753609264197
    // (own calculation).
    let theta = 43.857_252_247_377_32;
    let s = with_blinders(
        with_resistive(
            lens(
                172.173_922_225_283_6,
                0.0,
                79.917_085_305_378_44,
                50.976_239_192_288_155,
            ),
            0.001_859_977_785_926_686_9,
            theta,
        ),
        0.003_754_977_715_311_907,
        18.964_353_254_648_508,
        BlinderMeasure::RAxisIntercept,
    );
    let c = built(&s);
    assert_close(
        c.ray_test(at(f64::from_bits(theta.to_bits() - 1)))
            .unwrap()
            .reach,
        0.002_579_475_360_926_419_7,
        1.0e-17,
    );
    assert_close(
        c.ray_test(at(theta)).unwrap().reach,
        0.002_899_083_421_139_401_8,
        1.0e-17,
    );
    assert_close(
        c.ray_test(at(43.857_252_247_377_325)).unwrap().reach,
        0.002_899_083_421_139_401_8,
        1.0e-17,
    );
    // The outline has that corner, and every loop is closed.
    let plot = c.plot(3.0 * c.extent).unwrap();
    let corner = (
        0.002_899_083_421_139_401_8 * math::cos(theta.to_radians()),
        0.002_899_083_421_139_401_8 * math::sin(theta.to_radians()),
    );
    let mut found = false;
    for outline in &plot.operating_region {
        assert_closed_loop(outline);
        found |= outline
            .points
            .iter()
            .any(|p| math::hypot(p.r - corner.0, p.x - corner.1) < 1.0e-12);
    }
    assert!(found, "corner {corner:?}");
}

// ---------------------------------------------------------------------------
// Missing and invalid settings, arguments
// ---------------------------------------------------------------------------

fn problems(s: &DistanceSettings) -> SettingsProblems {
    match characteristic(s, 1.0) {
        Err(DistanceError::Settings(p)) => p,
        other => panic!("settings problems expected, got {other:?}"),
    }
}

const fn point_field(index: usize, coordinate: Coordinate) -> DistanceField {
    DistanceField::PolygonPoint { index, coordinate }
}

fn invalid_reason(s: &DistanceSettings, field: DistanceField) -> Option<InvalidReason> {
    invalid_reason_with(s, 1.0, field)
}

/// The reason for which `field` is refused when the characteristic is built
/// with the factor `factor` to primary ohms.
fn invalid_reason_with(
    s: &DistanceSettings,
    factor: f64,
    field: DistanceField,
) -> Option<InvalidReason> {
    match characteristic(s, factor) {
        Err(DistanceError::Settings(p)) => p
            .invalid
            .iter()
            .find(|i| i.field == field)
            .map(|i| i.reason),
        _ => None,
    }
}

/// A hard range of architecture 19.3 item 10 as the kernel reports it.
fn out_of(min: f64, min_inclusive: bool, max: f64, max_inclusive: bool) -> Option<InvalidReason> {
    Some(InvalidReason::OutOfRange {
        min: Some(min),
        min_inclusive,
        max: Some(max),
        max_inclusive,
    })
}

/// The range of every reach: 0.000001 to 1000000 ohm.
fn reach_range() -> Option<InvalidReason> {
    out_of(1.0e-6, true, 1.0e6, true)
}

#[test]
fn settings_not_entered_are_missing_inputs() {
    use DistanceField as F;
    // Default settings: a mho with nothing entered.
    let p = problems(&DistanceSettings::default());
    assert_eq!(p.missing, vec![F::Reach, F::Offset, F::MtaDeg]);
    assert!(p.invalid.is_empty());
    // The offset is required and never read as 0 (architecture 12.1).
    let mut s = mho(8.3, 0.0, 85.0);
    s.offset = None;
    assert_eq!(problems(&s).missing, vec![F::Offset]);
    s.offset_form = OffsetForm::DiameterAndOffset;
    assert_eq!(problems(&s).missing, vec![F::Offset]);
    let mut s = quad(8.0, 1.5, 3.0, 70.0);
    s.offset = None;
    s.resistive_reach = None;
    assert_eq!(problems(&s).missing, vec![F::Offset, F::ResistiveReach]);
    // Lens: the comparator angle.
    let mut s = lens(10.0, 2.0, 75.0, 60.0);
    s.comparator_angle_deg = None;
    assert_eq!(problems(&s).missing, vec![F::ComparatorAngleDeg]);
    // A mho does not read it.
    let mut s = mho(10.0, 2.0, 75.0);
    s.comparator_angle_deg = Some(f64::NAN);
    s.resistive_reach = Some(-1.0);
    s.polygon = vec![ImpedancePoint {
        r: f64::NAN,
        x: 0.0,
    }];
    assert!(characteristic(&s, 1.0).is_ok());
    // Polygon: no corners entered. Nothing else is needed.
    let p = problems(&polygon(&[]));
    assert_eq!(p.missing, vec![F::Polygon]);
    assert!(characteristic(&polygon(&P1), 1.0).is_ok());
    // Blinders and load encroachment that are present must be complete.
    let mut s = mho(10.0, 2.0, 75.0);
    s.blinders = Some(Blinders::default());
    s.load_encroachment = Some(LoadEncroachment::ImpedanceArc {
        reach: None,
        positive_angle_deg: None,
        negative_angle_deg: None,
    });
    assert_eq!(
        problems(&s).missing,
        vec![
            F::BlindersResistiveReach,
            F::BlindersAngleDeg,
            F::LoadEncroachmentReach,
            F::LoadEncroachmentPositiveAngleDeg,
            F::LoadEncroachmentNegativeAngleDeg
        ]
    );
    s.blinders = None;
    s.load_encroachment = Some(LoadEncroachment::ResistiveReach {
        resistive_reach: None,
        angle_deg: None,
    });
    assert_eq!(
        problems(&s).missing,
        vec![
            F::LoadEncroachmentResistiveReach,
            F::LoadEncroachmentAngleDeg
        ]
    );
    // Missing and invalid together are both reported.
    let mut s = mho(-1.0, 0.0, 85.0);
    s.mta_deg = None;
    let p = problems(&s);
    assert_eq!(p.missing, vec![F::MtaDeg]);
    assert_eq!(p.invalid.len(), 1);
    assert_eq!(p.invalid[0].field, F::Reach);
}

#[test]
fn settings_out_of_range_are_invalid_inputs() {
    use DistanceField as F;
    // The hard ranges of architecture 19.3 item 10, as the catalogue has
    // them (`hard_ranges_agree_with_the_catalogue`), with both ends.
    // Reach: 0.000001 to 1000000 ohm.
    for reach in [0.0, -1.0, 9.99e-7, 1.000_001e6, 5.0e-324, 1.0e151, f64::MAX] {
        assert_eq!(
            invalid_reason(&mho(reach, 0.0, 85.0), F::Reach),
            reach_range(),
            "{reach}"
        );
        assert_eq!(
            invalid_reason(&quad(reach, 0.0, 3.0, 85.0), F::Reach),
            reach_range(),
            "{reach}"
        );
    }
    assert_eq!(
        invalid_reason(&mho(f64::NAN, 0.0, 85.0), F::Reach),
        Some(InvalidReason::NotFinite)
    );
    assert_eq!(
        invalid_reason(&mho(f64::INFINITY, 0.0, 85.0), F::Reach),
        Some(InvalidReason::NotFinite)
    );
    // Offset: 0 to 1000000 ohm where it is a reverse reach (the forward
    // form and the quadrilateral), -1000000 to 1000000 ohm in the diameter
    // form (rule between fields, architecture 19.3 item 4).
    let reverse_reach = out_of(0.0, true, 1.0e6, true);
    for offset in [-0.1, -1.0e-300, 1.000_001e6] {
        assert_eq!(
            invalid_reason(&mho(8.0, offset, 85.0), F::Offset),
            reverse_reach,
            "{offset}"
        );
        assert_eq!(
            invalid_reason(&quad(8.0, offset, 3.0, 85.0), F::Offset),
            reverse_reach,
            "{offset}"
        );
        assert_eq!(
            invalid_reason(&lens(8.0, offset, 85.0, 60.0), F::Offset),
            reverse_reach,
            "{offset}"
        );
    }
    for offset in [-1.000_001e6, 1.000_001e6, -2.0e9] {
        assert_eq!(
            invalid_reason(&mho_diameter(8.0, offset, 85.0), F::Offset),
            out_of(-1.0e6, true, 1.0e6, true),
            "{offset}"
        );
    }
    assert!(characteristic(&mho_diameter(8.0, -0.1, 85.0), 1.0).is_ok());
    assert!(characteristic(&mho_diameter(8.0, 0.1, 85.0), 1.0).is_ok());
    assert!(characteristic(&lens_diameter(8.0, -0.1, 85.0, 60.0), 1.0).is_ok());
    assert_eq!(
        invalid_reason(&mho_diameter(8.0, f64::NAN, 85.0), F::Offset),
        Some(InvalidReason::NotFinite)
    );
    // MTA: 1 to 90 degrees.
    for mta in [0.0, -5.0, 0.999, 1.0e-7, 90.000_001, 180.0] {
        assert_eq!(
            invalid_reason(&mho(8.0, 0.0, mta), F::MtaDeg),
            out_of(1.0, true, 90.0, true),
            "{mta}"
        );
        assert_eq!(
            invalid_reason(&quad(8.0, 0.0, 3.0, mta), F::MtaDeg),
            out_of(1.0, true, 90.0, true),
            "{mta}"
        );
    }
    assert!(characteristic(&mho(8.0, 0.0, 90.0), 1.0).is_ok());
    assert!(characteristic(&mho(8.0, 0.0, 1.0), 1.0).is_ok());
    // Comparator angle: 1 to 179 degrees.
    for angle in [0.0, 0.999, 1.0e-7, 179.001, 180.0, -60.0, 200.0] {
        assert_eq!(
            invalid_reason(&lens(8.0, 0.0, 85.0, angle), F::ComparatorAngleDeg),
            out_of(1.0, true, 179.0, true),
            "{angle}"
        );
    }
    // Quadrilateral: resistive reach 0.000001 to 1000000 ohm.
    for reach in [0.0, 9.99e-7, 1.000_001e6] {
        assert_eq!(
            invalid_reason(&quad(8.0, 0.0, reach, 85.0), F::ResistiveReach),
            reach_range(),
            "{reach}"
        );
    }
    // Blinders: the same reach, and an angle of 1 to 90 degrees.
    let b = |reach: f64, angle: f64| {
        with_blinders(
            mho(8.0, 0.0, 85.0),
            reach,
            angle,
            BlinderMeasure::RAxisIntercept,
        )
    };
    for reach in [0.0, 9.99e-7, 1.000_001e6] {
        assert_eq!(
            invalid_reason(&b(reach, 85.0), F::BlindersResistiveReach),
            reach_range(),
            "{reach}"
        );
    }
    for angle in [0.0, 0.999, 90.5] {
        assert_eq!(
            invalid_reason(&b(2.0, angle), F::BlindersAngleDeg),
            out_of(1.0, true, 90.0, true),
            "{angle}"
        );
    }
    assert!(characteristic(&b(2.0, 90.0), 1.0).is_ok());
    assert!(characteristic(&b(2.0, 1.0), 1.0).is_ok());
    // Load encroachment: the reach as every reach; the positive angle
    // above 0 and at most 90 degrees; the negative angle -90 to 0 degrees.
    let arc = |reach: f64, pos: f64, neg: f64| with_arc(mho(8.0, 0.0, 85.0), reach, pos, neg);
    for reach in [0.0, 9.99e-7, 1.000_001e6, 1.0e200] {
        assert_eq!(
            invalid_reason(&arc(reach, 30.0, -10.0), F::LoadEncroachmentReach),
            reach_range(),
            "{reach}"
        );
    }
    for positive in [0.0, 90.000_000_000_000_01, -5.0, 120.0] {
        assert_eq!(
            invalid_reason(
                &arc(4.0, positive, -10.0),
                F::LoadEncroachmentPositiveAngleDeg
            ),
            out_of(0.0, false, 90.0, true),
            "{positive}"
        );
    }
    for negative in [0.5, -90.5, -120.0, -180.0, -1.0e6] {
        assert_eq!(
            invalid_reason(
                &arc(4.0, 30.0, negative),
                F::LoadEncroachmentNegativeAngleDeg
            ),
            out_of(-90.0, true, 0.0, true),
            "{negative}"
        );
    }
    for negative in [0.0, -0.001, -45.0, -90.0] {
        assert!(
            characteristic(&arc(4.0, 30.0, negative), 1.0).is_ok(),
            "negativeAngleDeg {negative}"
        );
    }
    let rr = |reach: f64, angle: f64| with_resistive(mho(8.0, 0.0, 85.0), reach, angle);
    for reach in [-3.0, 0.0, 9.99e-7, 1.000_001e6] {
        assert_eq!(
            invalid_reason(&rr(reach, 30.0), F::LoadEncroachmentResistiveReach),
            reach_range(),
            "{reach}"
        );
    }
    for angle in [0.0, 90.000_000_000_000_01, -30.0] {
        assert_eq!(
            invalid_reason(&rr(3.0, angle), F::LoadEncroachmentAngleDeg),
            out_of(0.0, false, 90.0, true),
            "{angle}"
        );
    }
    // The ranges are those of the values as entered: a reach of 2000000
    // ohm is refused whatever the factor to primary ohms, and a reach of
    // 0.0000005 ohm too.
    assert_eq!(
        invalid_reason_with(&mho(2.0e6, 0.0, 85.0), 1.0e-3, F::Reach),
        reach_range()
    );
    assert_eq!(
        invalid_reason_with(&mho(5.0e-7, 0.0, 85.0), 10.0, F::Reach),
        reach_range()
    );
    // Every problem of one element is reported at once, in field order.
    let mut s = with_blinders(
        lens(-8.0, -1.0, 0.0, 180.0),
        -2.0,
        0.0,
        BlinderMeasure::Perpendicular,
    );
    s.load_encroachment = Some(LoadEncroachment::ResistiveReach {
        resistive_reach: Some(0.0),
        angle_deg: Some(95.0),
    });
    let fields: Vec<F> = problems(&s).invalid.iter().map(|i| i.field).collect();
    assert_eq!(
        fields,
        vec![
            F::Reach,
            F::Offset,
            F::MtaDeg,
            F::ComparatorAngleDeg,
            F::BlindersResistiveReach,
            F::BlindersAngleDeg,
            F::LoadEncroachmentResistiveReach,
            F::LoadEncroachmentAngleDeg
        ]
    );
}

#[test]
fn every_value_the_catalogue_admits_is_evaluated() {
    // The ends of the hard ranges of architecture 19.3 item 10 are
    // evaluated as they are. A mho through the origin reaches
    // reach x cos(MTA - theta); with MTA 85 and theta 55 degrees that is
    // reach x cos 30 = reach x 0.8660254037844386, and against a limit
    // equal to the reach the margin is 100 (1 - cos 30) =
    // 13.397459621556136 % (own calculation, 60 digits).
    for reach in [1.0e-6, 1.0e-3, 999_999.999_999, 1.0e6] {
        let t = ray(&mho(reach, 0.0, 85.0), 55.0);
        assert_close(t.reach, reach * 0.866_025_403_784_438_6, 4.0e-16 * reach);
        let cmp = built(&mho(reach, 0.0, 85.0))
            .compare_with_limit(at(55.0), reach)
            .unwrap();
        assert!(cmp.met);
        assert_close(cmp.margin_percent, 13.397_459_621_556_136, 1.0e-12);
    }
    // The largest offsets, with the smallest reach too.
    assert!(characteristic(&mho(8.0, 1.0e6, 85.0), 1.0).is_ok());
    assert!(characteristic(&mho(1.0e-6, 1.0e6, 85.0), 1.0).is_ok());
    assert!(characteristic(&mho_diameter(8.0, -1.0e6, 85.0), 1.0).is_ok());
    // A circle of 0.000001 ohm that begins 1000000 ohm from the origin:
    // along its diameter the ray is in it from 1000000 to 1000000.000001
    // ohm. Double precision cannot tell this ray from a tangent, and the
    // rule of architecture 12.2 takes the side that cannot make a setting
    // pass: the reach reported is never below the exact one, and here at
    // most 1e-7 of the distance of the circle above it.
    let far = ray(&mho_diameter(1.0e-6, 1.0e6, 85.0), 85.0);
    assert!(far.reach >= 1_000_000.000_001, "{far:?}");
    assert!(far.reach <= 1_000_000.1, "{far:?}");
    // One degree to the side the ray passes 1000000 sin 1 deg = 17452 ohm
    // from the circle.
    assert!(ray(&mho_diameter(1.0e-6, 1.0e6, 85.0), 84.0)
        .intervals
        .is_empty());

    // A limit from 1e-50 to 1e50 ohm.
    let c = built(&mho(8.0, 0.0, 85.0));
    assert!(c.compare_with_limit(at(55.0), 1.0e12).unwrap().met);
    assert!(c.compare_with_limit(at(55.0), 1.0e50).unwrap().met);
    assert!(!c.compare_with_limit(at(55.0), 1.0e-12).unwrap().met);
    assert!(!c.compare_with_limit(at(55.0), 1.0e-50).unwrap().met);
    assert_eq!(limit_arc(1.0e12).unwrap().points.len(), 31);
    let argument = |argument, problem| Err(DistanceError::Argument { argument, problem });
    for limit in [5.0e-324, 1.0e-151, 9.9e-51, 1.1e50, 1.0e151, f64::MAX] {
        assert_eq!(
            c.compare_with_limit(at(55.0), limit).map(|cmp| cmp.met),
            argument(Argument::Limit, ArgumentProblem::NotRepresentable),
            "{limit}"
        );
    }

    // Comparator angles at the ends of their range, 1 and 179 degrees.
    // Through the origin the boundary is rho = F sin(a - |d|) / sin(a) at
    // the angle d from the MTA; on the MTA itself the reach is F.
    for comparator in [1.0, 179.0] {
        let c = built(&lens(8.0, 0.0, 85.0, comparator));
        assert_close(c.ray_test(at(85.0)).unwrap().reach, 8.0, 1.0e-12);
    }
    // Half way to the edge of a lens of 1 degree:
    // 8 sin 0.5 / sin 1 = 4.000152313542948 (own calculation, 60 digits).
    let t = built(&lens(8.0, 0.0, 85.0, 1.0))
        .ray_test(at(85.5))
        .unwrap();
    assert_close(t.reach, 4.000_152_313_542_948, 1.0e-12);
    // A tomato of 179 degrees, 100 degrees from the MTA:
    // 8 sin 79 / sin 179 = 449.967601648615.
    let t = built(&lens(8.0, 0.0, 85.0, 179.0))
        .ray_test(at(185.0))
        .unwrap();
    assert_close(t.reach, 449.967_601_648_615, 1.0e-10);

    // Sides of a quadrilateral and blinders inclined by 1 degree, the
    // lower end of their range. The strip between the sides of the
    // quadrilateral lies 3 sin 1 deg either side of a line at 1 degree;
    // straight up the ray leaves it at
    // 3 sin 1 / sin 89 = 0.052365194784652756.
    let t = ray(&quad(8.0, 0.0, 3.0, 1.0), 90.0);
    assert_close(t.reach, 0.052_365_194_784_652_756, 1.0e-16);
    for measure in [
        BlinderMeasure::RAxisIntercept,
        BlinderMeasure::Perpendicular,
    ] {
        let s = with_blinders(mho(8.0, 0.0, 85.0), 2.0, 1.0, measure);
        let t = ray(&s, 90.0);
        let expected = match measure {
            // 2 sin 1 / sin 89, and 2 / sin 89.
            BlinderMeasure::RAxisIntercept => 0.034_910_129_856_435_17,
            BlinderMeasure::Perpendicular => 2.000_304_656_087_815_5,
        };
        assert_close(t.reach, expected, 1.0e-14 * expected);
    }

    // Nothing inside the ranges is refused for a reason of double
    // precision: the smallest and the largest values together, as entered
    // and with the smallest and the largest factor to primary ohms.
    let smallest = with_resistive(
        with_blinders(
            quad(1.0e-6, 0.0, 1.0e-6, 1.0),
            1.0e-6,
            1.0,
            BlinderMeasure::RAxisIntercept,
        ),
        1.0e-6,
        0.001,
    );
    let largest = with_arc(
        with_blinders(
            quad(1.0e6, 1.0e6, 1.0e6, 1.0),
            1.0e6,
            1.0,
            BlinderMeasure::Perpendicular,
        ),
        1.0e6,
        89.999,
        -90.0,
    );
    let mut tiny_corners = polygon(&[(1.0e-6, 0.0), (0.0, 1.0e-6), (-1.0e-6, -1.0e-6)]);
    tiny_corners.polygon[0].x = 5.0e-324;
    let wide_corners = polygon(&[(1.0e6, -1.0e6), (1.0e6, 1.0e6), (-1.0e6, 0.5)]);
    for s in [
        smallest,
        largest,
        lens(1.0e-6, 0.0, 1.0, 1.0),
        lens(1.0e6, 1.0e6, 90.0, 179.0),
        lens_diameter(1.0e6, -1.0e6, 90.0, 1.0),
        tiny_corners,
        wide_corners,
    ] {
        for factor in [1.0e-50, 1.0, 1.0e50] {
            let c = characteristic(&s, factor)
                .unwrap_or_else(|e| panic!("factor {factor}, {s:?}: {e:?}"));
            assert!(c.extent.is_finite() && c.extent > 0.0);
            for theta in [0.0, 1.0, 45.0, 90.0, 181.0, 270.0] {
                assert_finite_ray(&c.ray_test(at(theta)).unwrap());
            }
            // The largest and the smallest limit give a margin that is a
            // finite number.
            for limit in [1.0e-50, 1.0e50] {
                let cmp = c.compare_with_limit(at(30.0), limit).unwrap();
                assert!(cmp.margin_percent.is_finite(), "{cmp:?}");
            }
            // Nothing operates beyond the largest distance of the shape.
            let beyond = 2.0 * c.extent;
            if (1.0e-50..=1.0e50).contains(&beyond) {
                let cmp = c.compare_with_limit(at(30.0), beyond).unwrap();
                assert!(cmp.met, "factor {factor}, {s:?}: {cmp:?}");
            }
            // The plot at the clip radius of the kernel.
            let clip = c.plot_clip_radius(&[]).unwrap();
            assert_eq!(clip, 3.0 * c.extent);
            assert_finite_plot(&c.plot(clip).unwrap());
        }
    }
}

#[test]
fn shape_far_larger_than_the_limit() {
    // Quadrilateral with a reactive reach of 1000000 ohm, a resistive
    // reach of 1000 ohm and sides inclined by 1 degree, the ends of their
    // ranges: the strip between the sides lies 1000 sin 1 deg = 17.4524
    // ohm either side of a line at 1 degree. The ray at 58.7 degrees
    // leaves it at 1000 sin 1 / sin 57.7 = 20.64733760752069 ohm, the ray
    // at 30 degrees at 1000 sin 1 / sin 29 = 35.998473851273324 ohm (own
    // calculation, 60 digits). The shape is 5.7e7 ohm long; no part of
    // the ray is dropped for being short against that.
    let c = built(&quad(1.0e6, 0.0, 1000.0, 1.0));
    let t = c.ray_test(at(58.7)).unwrap();
    assert_intervals(&t.intervals, &[(0.0, 20.647_337_607_520_69)], 1.0e-12);
    assert_close(
        c.ray_test(at(30.0)).unwrap().reach,
        35.998_473_851_273_324,
        1.0e-12,
    );
    // Against a limit of 10 ohm: not met, margin
    // 100 (10 - 20.64733760752069) / 10 = -106.47 %. The reach is compared
    // at the upper end of its rounding, 16 units in the last place of the
    // largest distance of the shape (5.7e7 ohm): 2.0e-7 ohm, which a shape
    // of these proportions shows in the eighth digit of the margin.
    let cmp = c.compare_with_limit(at(58.7), 10.0).unwrap();
    assert!(!cmp.met);
    assert_close(c.extent, 57_299_688.0, 1.0);
    assert_close(
        cmp.margin_percent,
        margin_at_upper_end(&c, 20.647_337_607_520_69, 10.0),
        1.0e-10,
    );
    assert_close(cmp.margin_percent, -106.473_376_075_206_9, 3.0e-6);
    assert!(cmp.operates_at_limit);
    // A thousand times smaller in every length.
    let c = built(&quad(1.0e3, 0.0, 1.0, 1.0));
    let cmp = c.compare_with_limit(at(58.7), 0.01).unwrap();
    assert_close(cmp.ray.reach, 0.020_647_337_607_520_69, 1.0e-15);
    assert!(!cmp.met);

    // A polygon with a part 1e-12 of its size: a bar 2e-9 ohm high along
    // the R axis from -1e-9 to 1000 ohm with an upright bar at its far
    // end. Next to the origin the element operates within 1e-9 ohm.
    let s = polygon(&[
        (-1.0e-9, -1.0e-9),
        (1000.0, -1.0e-9),
        (1000.0, 1000.0),
        (999.0, 1000.0),
        (999.0, 1.0e-9),
        (-1.0e-9, 1.0e-9),
    ]);
    assert_eq!(ray(&s, 90.0).intervals, vec![[0.0, 1.0e-9]]);
    assert_eq!(ray(&s, 180.0).intervals, vec![[0.0, 1.0e-9]]);
    assert_eq!(ray(&s, 270.0).intervals, vec![[0.0, 1.0e-9]]);
    assert_eq!(ray(&s, 0.0).intervals, vec![[0.0, 1000.0]]);
    // Turned by 180 degrees it has points with R > 0 and X >= 0.
    assert!(built(&s).operates_for_export_when_reversed());
}

/// The polygons of the case `v21-polygon-that-encloses-no-area` are
/// refused at the field of the polygon, every one.
#[test]
fn polygons_of_the_case_file_are_refused() {
    let case: serde_json::Value = serde_json::from_str(include_str!(
        "../../../tests/fixtures/cases/v21-polygon-that-encloses-no-area.json"
    ))
    .unwrap();
    let mut refused = 0;
    for node in case["project"]["nodes"].as_array().unwrap() {
        let Some(elements) = node["component"]["elements"].as_array() else {
            continue;
        };
        for element in elements {
            let function = serde_json::from_value(element["function"].clone()).unwrap();
            let crate::model::ElementFunction::Distance(settings) = function else {
                panic!("{element} is no distance element");
            };
            assert!(
                invalid_reason(&settings, DistanceField::Polygon).is_some(),
                "{}",
                element["id"]
            );
            refused += 1;
        }
    }
    assert_eq!(refused, 5);
}

#[test]
fn polygons_that_cannot_be_used_are_invalid_inputs() {
    let reason = |pts: &[(f64, f64)]| invalid_reason(&polygon(pts), DistanceField::Polygon);
    // "at least three points" (architecture 19.3).
    assert_eq!(
        reason(&[(1.0, 1.0)]),
        Some(InvalidReason::PolygonTooFewPoints { entered: 1 })
    );
    assert_eq!(
        reason(&[(1.0, 1.0), (2.0, 2.0)]),
        Some(InvalidReason::PolygonTooFewPoints { entered: 2 })
    );
    // "no edge crossing another": a bow tie, the edges 0 and 2 cross.
    assert_eq!(
        reason(&[(0.0, 0.0), (2.0, 2.0), (2.0, 0.0), (0.0, 2.0)]),
        Some(InvalidReason::PolygonEdgesCross {
            first_edge: 0,
            second_edge: 2
        })
    );
    // The closing edge crosses the edge 1.
    assert_eq!(
        reason(&[(0.0, 0.0), (4.0, 0.0), (4.0, 4.0), (5.0, 1.0)]),
        Some(InvalidReason::PolygonEdgesCross {
            first_edge: 1,
            second_edge: 3
        })
    );
    // Points that enclose no area: on one line, or the same point again.
    assert_eq!(
        reason(&[(0.0, 0.0), (4.0, 4.0), (8.0, 8.0)]),
        Some(InvalidReason::PolygonHasNoArea)
    );
    assert_eq!(
        reason(&[(0.0, 0.0), (1.0, 1.0), (3.0, 3.0), (2.0, 2.0)]),
        Some(InvalidReason::PolygonHasNoArea)
    );
    assert_eq!(
        reason(&[(1.0, 1.0), (1.0, 1.0), (2.0, 2.0), (1.0, 1.0)]),
        Some(InvalidReason::PolygonHasNoArea)
    );
    assert_eq!(
        reason(&[(0.0, 0.0), (0.0, 0.0), (0.0, 0.0)]),
        Some(InvalidReason::PolygonHasNoArea)
    );
    // Points on one line as they are entered are not on one line as
    // doubles: 0.1 x 0.6 and 0.2 x 0.3 differ in the last place, and the
    // first three points below enclose 7e-18 square ohm. An area that
    // double precision cannot tell from zero is none: such an element
    // would operate nowhere and meet every option.
    for on_one_line in [
        [(0.1, 0.3), (0.2, 0.6), (0.3, 0.9)],
        [(2.1, 0.7), (4.2, 1.4), (6.3, 2.1)],
        [(0.3, 0.9), (0.1, 0.3), (0.2, 0.6)],
        [(-0.1, -0.3), (0.7, 2.1), (0.3, 0.9)],
        [(1.1, 1.21), (2.3, 2.53), (3.4, 3.74)],
        [(110.7, 36.9), (221.4, 73.8), (332.1, 110.7)],
    ] {
        assert_eq!(
            reason(&on_one_line),
            Some(InvalidReason::PolygonHasNoArea),
            "{on_one_line:?}"
        );
        // In primary ohms too.
        assert_eq!(
            invalid_reason_with(&polygon(&on_one_line), 20.0 / 3.0, DistanceField::Polygon),
            Some(InvalidReason::PolygonHasNoArea),
            "{on_one_line:?}"
        );
    }
    // More points on one line are refused too, with one of the reasons of a
    // polygon: which one, the last places of the doubles decide.
    for on_one_line in [
        vec![(0.1, 0.3), (0.2, 0.6), (0.3, 0.9), (0.7, 2.1)],
        vec![(0.1, 0.3), (0.3, 0.9), (0.2, 0.6), (0.4, 1.2)],
        vec![(2.1, 0.7), (4.2, 1.4), (6.3, 2.1), (0.3, 0.1), (0.9, 0.3)],
    ] {
        assert!(reason(&on_one_line).is_some(), "{on_one_line:?}");
    }
    // What encloses an area, however thin, is a polygon: a bar 1e-10 ohm
    // high, with a reach along the R axis of 9 ohm, and a triangle whose
    // third point lies 1e-7 ohm off the line through the other two.
    let bar = polygon(&[(-1.0, 0.0), (9.0, 0.0), (9.0, 1.0e-10), (-1.0, 1.0e-10)]);
    assert_eq!(ray(&bar, 0.0).reach, 9.0);
    let thin = polygon(&[(1.1, 0.7), (2.3, 1.9), (3.4, 3.000_000_1)]);
    assert!(ray(&thin, 40.0).reach > 2.9);
    // The bound is the rounding of the area and no more: with the third
    // point 1e-13 ohm off the line the triangle encloses 6e-14 square ohm,
    // six times what the rounding of its 2e1 square ohm of products can
    // hide, and it is a polygon.
    for off_the_line in [1.0e-13, 1.0e-12, 1.0e-10] {
        let third = (3.4, 3.0 + off_the_line);
        assert!(
            characteristic(&polygon(&[(1.1, 0.7), (2.3, 1.9), third]), 1.0).is_ok(),
            "{off_the_line}"
        );
    }

    // Edges that touch without crossing are not reported as crossing: what
    // is inside such a polygon depends on a convention the rules do not
    // give, and it is refused with a reason of its own. A corner on
    // another edge: the triangles (0,0) (2,0) (0,4) and (2,0) (4,0) (4,4)
    // joined in the point (2, 0).
    let touch = |first_edge, second_edge| {
        Some(InvalidReason::PolygonEdgesTouch {
            first_edge,
            second_edge,
        })
    };
    assert_eq!(
        reason(&[(0.0, 0.0), (4.0, 0.0), (4.0, 4.0), (2.0, 0.0), (0.0, 4.0)]),
        touch(0, 2)
    );
    // The same corner entered twice, not one after the other.
    assert_eq!(
        reason(&[
            (0.0, 0.0),
            (2.0, 0.0),
            (1.0, 1.0),
            (2.0, 2.0),
            (0.0, 2.0),
            (1.0, 1.0)
        ]),
        touch(1, 4)
    );
    // An edge that runs back along the one before it.
    assert_eq!(
        reason(&[(0.0, 0.0), (4.0, 0.0), (2.0, 0.0), (2.0, 3.0)]),
        touch(0, 1)
    );
    // A square entered twice round: by the even-odd convention nothing is
    // inside it and the element would meet every option.
    let square = [(0.0, 0.0), (4.0, 0.0), (4.0, 4.0), (0.0, 4.0)];
    assert_eq!(reason(&[square, square].concat()), touch(0, 3));
    // Entered there and back, it encloses no area.
    let mut back = square.to_vec();
    back.reverse();
    assert_eq!(
        reason(&[square.to_vec(), back].concat()),
        Some(InvalidReason::PolygonHasNoArea)
    );
    // An L-shaped polygon whose arms are 0.001 ohm wide and 1000000 ohm
    // long, the largest coordinate: neighbouring edges share their corner
    // and nothing else.
    let l_shape = [
        (0.0, 0.0),
        (1.0e6, 0.0),
        (1.0e6, 0.001),
        (0.001, 0.001),
        (0.001, 1.0e6),
        (0.0, 1.0e6),
    ];
    assert_eq!(ray(&polygon(&l_shape), 45.0).intervals.len(), 1);
    assert_close(
        ray(&polygon(&l_shape), 45.0).reach,
        0.001 * 2.0_f64.sqrt(),
        1.0e-17,
    );
    assert_close(ray(&polygon(&l_shape), 90.0).reach, 1.0e6, 0.0);
    // The ray at 30 degrees leaves through the edge at X = 0.001 ohm, one
    // end of which is 1000000 ohm away: rho = 0.001 / sin 30 deg = 0.002.
    // The far end does not blur the crossing next to the origin.
    assert_close(ray(&polygon(&l_shape), 30.0).reach, 0.002, 1.0e-17);
    // At 60 degrees through the edge at R = 0.001 ohm: 0.001 / cos 60 deg.
    assert_close(ray(&polygon(&l_shape), 60.0).reach, 0.002, 1.0e-17);
    // Collinear corners along an edge, a corner entered twice and the
    // first corner entered again at the end are harmless.
    assert!(characteristic(
        &polygon(&[(0.0, 0.0), (1.0, 0.0), (2.0, 0.0), (2.0, 2.0), (0.0, 2.0)]),
        1.0
    )
    .is_ok());
    let mut repeated = P3.to_vec();
    repeated.insert(3, P3[3]);
    repeated.push(P3[0]);
    for theta in [20.0, 30.0, 40.0, 200.0] {
        assert_eq!(ray(&polygon(&repeated), theta), ray(&polygon(&P3), theta));
    }

    // A coordinate that cannot be used is reported at its own path
    // (architecture 19.1: `function.polygon[1].x`): what is not a number,
    // and what is outside -1000000 to 1000000 ohm (architecture 19.3
    // item 10).
    let p = problems(&polygon(&[
        (0.0, 0.0),
        (1.0, f64::NAN),
        (f64::INFINITY, 3.0),
        (0.0, 2.0e200),
        (-1.000_001e6, 1.0e6),
    ]));
    assert!(p.missing.is_empty());
    let found: Vec<(String, InvalidReason)> = p
        .invalid
        .iter()
        .map(|i| (i.field.path(), i.reason))
        .collect();
    assert_eq!(
        found,
        vec![
            ("function.polygon[1].x".to_owned(), InvalidReason::NotFinite),
            ("function.polygon[2].r".to_owned(), InvalidReason::NotFinite),
            (
                "function.polygon[3].x".to_owned(),
                out_of(-1.0e6, true, 1.0e6, true).unwrap()
            ),
            (
                "function.polygon[4].r".to_owned(),
                out_of(-1.0e6, true, 1.0e6, true).unwrap()
            ),
        ]
    );
    assert_eq!(
        point_field(0, Coordinate::R).path(),
        "function.polygon[0].r"
    );
    assert_eq!(
        point_field(12, Coordinate::X).path(),
        "function.polygon[12].x"
    );
    assert_eq!(DistanceField::Polygon.path(), "function.polygon");
}

#[test]
fn arguments_that_cannot_be_used_are_typed_errors() {
    let c = built(&mho(10.0, 2.0, 85.0));
    let argument = |e: DistanceError| match e {
        DistanceError::Argument { argument, problem } => (argument, problem),
        other => panic!("argument error expected, got {other:?}"),
    };
    use Argument as A;
    use ArgumentProblem as P;
    for theta in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        assert_eq!(
            argument(c.ray_test(at(theta)).unwrap_err()),
            (A::ThetaDeg, P::NotFinite)
        );
        assert_eq!(
            argument(c.compare_with_limit(at(theta), 5.0).unwrap_err()),
            (A::ThetaDeg, P::NotFinite)
        );
        assert_eq!(
            argument(c.max_reach_at_mta(&[on_ray(theta, 5.0)]).unwrap_err()),
            (A::ThetaDeg, P::NotFinite)
        );
        assert_eq!(
            argument(c.is_reshaped(at(theta), 5.0).unwrap_err()),
            (A::ThetaDeg, P::NotFinite)
        );
        assert_eq!(
            argument(limit_point(theta, 5.0).unwrap_err()),
            (A::ThetaDeg, P::NotFinite)
        );
        assert_eq!(
            argument(load_ray(theta, 5.0, 30.0).unwrap_err()),
            (A::ThetaDeg, P::NotFinite)
        );
    }
    for (limit, problem) in [
        (f64::NAN, P::NotFinite),
        (f64::INFINITY, P::NotFinite),
        (0.0, P::NotPositive),
        (-3.0, P::NotPositive),
        (1.0e-200, P::NotRepresentable),
        (9.9e-51, P::NotRepresentable),
        (1.1e50, P::NotRepresentable),
        (1.0e200, P::NotRepresentable),
    ] {
        assert_eq!(
            argument(c.compare_with_limit(at(58.7), limit).unwrap_err()),
            (A::Limit, problem)
        );
        assert_eq!(
            argument(c.max_reach_at_mta(&[on_ray(58.7, limit)]).unwrap_err()),
            (A::Limit, problem)
        );
        assert_eq!(
            argument(c.is_reshaped(at(58.7), limit).unwrap_err()),
            (A::Limit, problem)
        );
        assert_eq!(argument(limit_arc(limit).unwrap_err()), (A::Limit, problem));
        assert_eq!(
            argument(limit_point(58.7, limit).unwrap_err()),
            (A::Limit, problem)
        );
        assert_eq!(
            argument(load_ray(58.7, limit, 30.0).unwrap_err()),
            (A::Limit, problem)
        );
        assert_eq!(
            argument(c.plot_clip_radius(&[5.0, limit]).unwrap_err()),
            (A::Limit, problem)
        );
    }
    // The clip radius: a finite number greater than zero, from 1e-150 to
    // 1e150, which holds three times the largest limit and three times the
    // largest shape.
    for (clip, problem) in [
        (f64::NAN, P::NotFinite),
        (f64::INFINITY, P::NotFinite),
        (0.0, P::NotPositive),
        (-3.0, P::NotPositive),
        (1.0e-200, P::NotRepresentable),
        (9.9e-151, P::NotRepresentable),
        (1.1e150, P::NotRepresentable),
        (1.0e200, P::NotRepresentable),
    ] {
        assert_eq!(
            argument(c.plot(clip).unwrap_err()),
            (A::ClipRadius, problem),
            "{clip}"
        );
        assert_eq!(
            argument(load_ray(58.7, 5.0, clip).unwrap_err()),
            (A::ClipRadius, problem),
            "{clip}"
        );
    }
    assert!(c.plot(3.0e100).is_ok());
    assert!(load_ray(58.7, 1.0e50, 3.0e50).is_ok());
    // The load ray starts at the limit: the clip radius must lie beyond it.
    assert_eq!(
        argument(load_ray(58.7, 7.0, 7.0).unwrap_err()),
        (A::ClipRadius, P::NotBeyondLimit)
    );
    assert_eq!(
        argument(load_ray(58.7, 7.0, 6.0).unwrap_err()),
        (A::ClipRadius, P::NotBeyondLimit)
    );
    let plot = c.plot(30.0).unwrap();
    for rotation in [f64::NAN, f64::INFINITY] {
        assert_eq!(
            argument(plot.turned(rotation).unwrap_err()),
            (A::RotationDeg, P::NotFinite)
        );
    }
    // The factor to primary ohms: a finite number greater than zero, from
    // 1e-50 to 1e50.
    for (factor, problem) in [
        (0.0, P::NotPositive),
        (-2.0, P::NotPositive),
        (f64::NAN, P::NotFinite),
        (f64::INFINITY, P::NotFinite),
        (5.0e-324, P::NotRepresentable),
        (9.9e-51, P::NotRepresentable),
        (1.1e50, P::NotRepresentable),
        (f64::MAX, P::NotRepresentable),
    ] {
        assert_eq!(
            argument(characteristic(&mho(1.0, 0.0, 85.0), factor).unwrap_err()),
            (A::Factor, problem),
            "{factor}"
        );
        // It is checked first: settings that cannot be used do not hide it.
        assert_eq!(
            argument(characteristic(&DistanceSettings::default(), factor).unwrap_err()),
            (A::Factor, problem),
            "{factor}"
        );
    }
    for factor in [1.0e-50, 1.0e50] {
        assert!(characteristic(&mho(1.0, 0.0, 85.0), factor).is_ok());
    }
    assert_eq!(MAGNITUDE_RANGE, (1.0e-50, 1.0e50));
    // Angles of any size are accepted and reduced.
    assert_eq!(c.ray_test(at(58.7 + 3600.0)).unwrap().intervals.len(), 1);
    assert_close(
        c.ray_test(at(58.7 + 3600.0)).unwrap().reach,
        c.ray_test(at(58.7)).unwrap().reach,
        1.0e-10,
    );
    assert_eq!(
        c.ray_test(at(55.0 - 360.0e6)).unwrap(),
        c.ray_test(at(55.0)).unwrap()
    );
    // The error has a readable text.
    let text = characteristic(&DistanceSettings::default(), 1.0)
        .unwrap_err()
        .to_string();
    assert!(text.contains("3 setting(s) not entered"), "{text}");
}

#[test]
fn the_factor_multiplies_every_length_and_no_angle() {
    // Relay ohms to primary ohms with CTR 800 and VTR 200 (architecture
    // 11.2): factor 200 / 800 = 0.25, a product without rounding. The
    // characteristic built from the settings in relay ohms with the factor
    // is the characteristic built from the same settings entered in
    // primary ohms: every length times 0.25, every angle as it is.
    let relay = with_arc(
        with_blinders(
            quad(8.0, 1.5, 3.0, 70.0),
            2.0,
            85.0,
            BlinderMeasure::RAxisIntercept,
        ),
        4.0,
        40.0,
        -20.0,
    );
    let primary = with_arc(
        with_blinders(
            quad(2.0, 0.375, 0.75, 70.0),
            0.5,
            85.0,
            BlinderMeasure::RAxisIntercept,
        ),
        1.0,
        40.0,
        -20.0,
    );
    assert_eq!(characteristic(&relay, 0.25), characteristic(&primary, 1.0));
    // The same for the lens with its comparator angle, the diameter form,
    // the other load region and the other measure of the blinders.
    let relay = with_resistive(
        with_blinders(
            lens_diameter(8.0, -1.5, 75.0, 60.0),
            2.0,
            85.0,
            BlinderMeasure::Perpendicular,
        ),
        3.0,
        35.0,
    );
    let primary = with_resistive(
        with_blinders(
            lens_diameter(2.0, -0.375, 75.0, 60.0),
            0.5,
            85.0,
            BlinderMeasure::Perpendicular,
        ),
        0.75,
        35.0,
    );
    assert_eq!(characteristic(&relay, 0.25), characteristic(&primary, 1.0));
    // And for the corners of a polygon.
    let quarter: Vec<(f64, f64)> = P1.iter().map(|p| (0.25 * p.0, 0.25 * p.1)).collect();
    assert_eq!(
        characteristic(&polygon(&P1), 0.25),
        characteristic(&polygon(&quarter), 1.0)
    );
    // A factor that is not a power of two: CTR 5000 and VTR 200 give
    // 0.04 primary ohm per relay ohm. Mho 8.3 ohm with 2.5 ohm reverse
    // offset at 85 degrees on the ray at 58.7 degrees: rho is the positive
    // root of rho^2 - 5.8 cos 26.3 rho - 20.75 = 0, 7.844714403762449 relay
    // ohm, which is 0.31378857615049793 primary ohm (own calculation, 60
    // digits).
    let small = mho(8.3, 2.5, 85.0);
    assert_close(ray(&small, 58.7).reach, 7.844_714_403_762_449, 1.0e-13);
    let in_primary = characteristic(&small, 0.04).unwrap();
    assert_close(
        in_primary.ray_test(at(58.7)).unwrap().reach,
        0.313_788_576_150_497_93,
        1.0e-14,
    );
}

#[test]
fn the_test_is_made_in_primary_ohms() {
    // Architecture 12.2: the limit is in primary ohms and the lengths of
    // the settings are taken there before the test. Mho 0.3 relay ohm at
    // 90 degrees with 3 primary ohm per relay ohm reaches 0.9 primary ohm
    // straight up; the limit of 0.9 primary ohm is not met, a setting
    // equal to its limit fails (architecture 10.2). In double precision
    // 0.3 x 3 is 0.8999999999999999: the rule on equality decides, the
    // last place of the product does not.
    let c = characteristic(&mho(0.3, 0.0, 90.0), 3.0).unwrap();
    let cmp = c.compare_with_limit(at(90.0), 0.9).unwrap();
    assert!(!cmp.met);
    assert_eq!(cmp.margin_percent, 0.0);
    assert!(cmp.operates_at_limit);
    // One part in a million either side of it: 0.9000009 primary ohm is
    // met with a margin of 100 x 0.0000009 / 0.9000009 = 0.0001 %,
    // 0.8999991 primary ohm is not met.
    let cmp = c.compare_with_limit(at(90.0), 0.900_000_9).unwrap();
    assert!(cmp.met);
    assert_close(cmp.margin_percent, 9.999_990_000_01e-5, 1.0e-12);
    assert!(!c.compare_with_limit(at(90.0), 0.899_999_1).unwrap().met);
    // The reach that just meets a limit is searched in the unit of the
    // setting and tested in primary ohms: with 3 primary ohm per relay ohm
    // and a limit of 0.9 primary ohm straight up, the largest reach on a
    // step of 0.001 relay ohm that is met is 0.299 (0.3 is equal to the
    // limit and fails).
    let bound = reach_bound(&mho(0.2, 0.0, 90.0), 3.0, 3, &[on_ray(90.0, 0.9)]).unwrap();
    assert_eq!(bound, Some(0.299));
}

// ---------------------------------------------------------------------------
// Agreement with the catalogue
// ---------------------------------------------------------------------------

/// Every field of the kernel, the two coordinates of a polygon point with
/// the index 1.
const ALL_FIELDS: [DistanceField; 15] = [
    DistanceField::Reach,
    DistanceField::Offset,
    DistanceField::ResistiveReach,
    DistanceField::MtaDeg,
    DistanceField::ComparatorAngleDeg,
    DistanceField::Polygon,
    point_field(1, Coordinate::R),
    point_field(1, Coordinate::X),
    DistanceField::BlindersResistiveReach,
    DistanceField::BlindersAngleDeg,
    DistanceField::LoadEncroachmentReach,
    DistanceField::LoadEncroachmentPositiveAngleDeg,
    DistanceField::LoadEncroachmentNegativeAngleDeg,
    DistanceField::LoadEncroachmentResistiveReach,
    DistanceField::LoadEncroachmentAngleDeg,
];

/// Settings that use `field`, with `value` in it and every other setting
/// valid. The offset is tried in the form `diameterAndOffset`, where the
/// rule between fields on its sign does not apply.
fn settings_with(field: DistanceField, value: f64) -> DistanceSettings {
    use DistanceField as F;
    let mut s = with_blinders(
        lens_diameter(8.0, 1.0, 80.0, 70.0),
        3.0,
        80.0,
        BlinderMeasure::RAxisIntercept,
    );
    s.resistive_reach = Some(3.0);
    s = match field {
        F::LoadEncroachmentResistiveReach | F::LoadEncroachmentAngleDeg => {
            with_resistive(s, 3.0, 30.0)
        }
        _ => with_arc(s, 4.0, 30.0, -10.0),
    };
    match field {
        F::ResistiveReach => s.shape = DistanceShape::Quadrilateral,
        F::Polygon | F::PolygonPoint { .. } => {
            s.shape = DistanceShape::Polygon;
            s.polygon = vec![
                ImpedancePoint {
                    r: -500.0,
                    x: -500.0,
                },
                ImpedancePoint {
                    r: 500.0,
                    x: -400.0,
                },
                ImpedancePoint { r: 0.0, x: 500.0 },
            ];
        }
        _ => {}
    }
    match field {
        F::Reach => s.reach = Some(value),
        F::Offset => s.offset = Some(value),
        F::ResistiveReach => s.resistive_reach = Some(value),
        F::MtaDeg => s.mta_deg = Some(value),
        F::ComparatorAngleDeg => s.comparator_angle_deg = Some(value),
        F::Polygon => {}
        F::PolygonPoint {
            index,
            coordinate: Coordinate::R,
        } => s.polygon[index].r = value,
        F::PolygonPoint {
            index,
            coordinate: Coordinate::X,
        } => s.polygon[index].x = value,
        F::BlindersResistiveReach => s.blinders.as_mut().unwrap().resistive_reach = Some(value),
        F::BlindersAngleDeg => s.blinders.as_mut().unwrap().angle_deg = Some(value),
        F::LoadEncroachmentReach => s = with_arc(s, value, 30.0, -10.0),
        F::LoadEncroachmentPositiveAngleDeg => s = with_arc(s, 4.0, value, -10.0),
        F::LoadEncroachmentNegativeAngleDeg => s = with_arc(s, 4.0, 30.0, value),
        F::LoadEncroachmentResistiveReach => s = with_resistive(s, value, 30.0),
        F::LoadEncroachmentAngleDeg => s = with_resistive(s, 3.0, value),
    }
    s
}

#[test]
fn hard_ranges_agree_with_the_catalogue() {
    let catalog = crate::catalog::catalog();
    let specs: Vec<_> = catalog
        .fields
        .iter()
        .filter(|f| f.kind == "distance" && f.scope == crate::catalog::FieldScope::Element)
        .collect();
    // Every distance field of the catalogue is a field of the kernel. The
    // catalogue writes `[]` for every index of a list.
    assert_eq!(specs.len(), 14);
    let catalogue_path = |field: &DistanceField| field.path().replace("[1]", "[]");
    for spec in &specs {
        let field = *ALL_FIELDS
            .iter()
            .find(|f| catalogue_path(f) == spec.path)
            .unwrap_or_else(|| panic!("no kernel field for {}", spec.path));
        let mut probes = vec![1.0, 30.0, -30.0, -150.0, 1.0e-7, 1.0e7, -1.0e7];
        for bound in [spec.min, spec.max].into_iter().flatten() {
            probes.extend([bound, bound - 1.0e-3, bound + 1.0e-3]);
        }
        for value in probes {
            let allowed_by_catalogue = spec
                .min
                .is_none_or(|m| value > m || (spec.min_inclusive && value == m))
                && spec
                    .max
                    .is_none_or(|m| value < m || (spec.max_inclusive && value == m));
            // The kernel refuses exactly what the catalogue refuses, and
            // with the bounds of the catalogue.
            match characteristic(&settings_with(field, value), 1.0) {
                Ok(_) => assert!(allowed_by_catalogue, "{} = {value} is evaluated", spec.path),
                Err(DistanceError::Settings(p)) => {
                    assert!(
                        !allowed_by_catalogue,
                        "{} = {value} is refused: {p:?}",
                        spec.path
                    );
                    assert!(p.missing.is_empty());
                    assert_eq!(p.invalid.len(), 1);
                    assert_eq!(p.invalid[0].field, field);
                    assert_eq!(
                        p.invalid[0].reason,
                        InvalidReason::OutOfRange {
                            min: spec.min,
                            min_inclusive: spec.min_inclusive,
                            max: spec.max,
                            max_inclusive: spec.max_inclusive
                        },
                        "{} = {value}",
                        spec.path
                    );
                }
                Err(other) => panic!("{other:?}"),
            }
        }
    }
    // Every field of the kernel but `function.polygon`, where the rule
    // between fields on the polygon is reported, is a field of the
    // catalogue.
    for field in ALL_FIELDS {
        let known = specs.iter().any(|spec| spec.path == catalogue_path(&field));
        assert_eq!(known, field != DistanceField::Polygon, "{}", field.path());
    }
    // The paths are those of architecture 19.1 and are all different.
    for (i, a) in ALL_FIELDS.iter().enumerate() {
        assert!(a.path().starts_with("function."));
        for b in &ALL_FIELDS[i + 1..] {
            assert_ne!(a.path(), b.path());
        }
    }
    assert_ne!(
        point_field(1, Coordinate::R).path(),
        point_field(2, Coordinate::R).path()
    );
}

// ---------------------------------------------------------------------------
// Outline of random characteristics
// ---------------------------------------------------------------------------

/// Even-odd membership in a set of closed loops (first point repeated at
/// the end).
fn in_loops(loops: &[Polyline], r: f64, x: f64) -> bool {
    let mut inside = false;
    for line in loops {
        for w in line.points.windows(2) {
            let (p, q) = (w[0], w[1]);
            if (p.x > x) != (q.x > x) && p.r + (x - p.x) * (q.r - p.r) / (q.x - p.x) > r {
                inside = !inside;
            }
        }
    }
    inside
}

fn distance_to_segment(p: Point, a: Point, b: Point) -> f64 {
    let (dr, dx) = (b.r - a.r, b.x - a.x);
    let len2 = dr * dr + dx * dx;
    let t = if len2 == 0.0 {
        0.0
    } else {
        (((p.r - a.r) * dr + (p.x - a.x) * dx) / len2).clamp(0.0, 1.0)
    };
    math::hypot(p.r - (a.r + t * dr), p.x - (a.x + t * dx))
}

fn distance_to_loops(loops: &[Polyline], p: Point) -> f64 {
    loops
        .iter()
        .flat_map(|line| line.points.windows(2))
        .map(|w| distance_to_segment(p, w[0], w[1]))
        .fold(f64::INFINITY, f64::min)
}

#[test]
fn outline_of_random_characteristics_encloses_the_operating_region() {
    // The outline is traced from the pieces of the boundary curves. A point
    // is inside the loops exactly when the rule as written says "operates",
    // except within the distance by which a chord of 5 degrees lies inside
    // its arc: r (1 - cos 2.5 deg) = 9.6e-4 r.
    let mut rng = Lcg(407382);
    let (mut tested, mut points, mut operating) = (0, 0, 0);
    for _ in 0..30000 {
        let s = random_valid_settings(&mut rng);
        if s.mta_deg.unwrap() <= 1.0
            || !(20.0..=160.0).contains(&s.comparator_angle_deg.unwrap())
            || s.blinders
                .as_ref()
                .is_some_and(|b| b.angle_deg.unwrap() <= 1.0)
        {
            continue;
        }
        let Ok(c) = characteristic(&s, 1.0) else {
            continue;
        };
        let plot = c.plot(3.0 * c.extent).unwrap();
        let loops = &plot.operating_region;
        for line in loops {
            assert!(
                line.closed && !line.open_ended && line.points.len() >= 4,
                "{line:?} of {s:?}"
            );
            assert_eq!(line.points.first(), line.points.last());
        }
        let shape_radius = match &c.shape {
            Shape::Round { discs, .. } => discs.iter().map(|d| d.radius()).fold(0.0, f64::max),
            Shape::Quadrilateral { .. } | Shape::Polygon(_) => 0.0,
        };
        let load_radius = match c.load.map(|load| load.front) {
            Some(super::build::Front::Arc(reach)) => reach,
            _ => 0.0,
        };
        let margin = 1.0e-7 * c.extent + 1.0e-3 * shape_radius.max(load_radius);
        // Box around the outline, a little larger.
        let all = || loops.iter().flat_map(|l| l.points.iter());
        let (mut lo, mut hi) = (
            Point {
                r: -c.extent,
                x: -c.extent,
            },
            Point {
                r: c.extent,
                x: c.extent,
            },
        );
        if loops.iter().any(|l| !l.points.is_empty()) {
            lo = Point {
                r: all().map(|p| p.r).fold(f64::INFINITY, f64::min),
                x: all().map(|p| p.x).fold(f64::INFINITY, f64::min),
            };
            hi = Point {
                r: all().map(|p| p.r).fold(f64::NEG_INFINITY, f64::max),
                x: all().map(|p| p.x).fold(f64::NEG_INFINITY, f64::max),
            };
        }
        let (wr, wx) = (hi.r - lo.r, hi.x - lo.x);
        tested += 1;
        for _ in 0..150 {
            let r = lo.r - 0.1 * wr + 1.2 * wr * rng.next();
            let x = lo.x - 0.1 * wx + 1.2 * wx * rng.next();
            if distance_to_loops(loops, Point { r, x }) <= margin {
                continue;
            }
            points += 1;
            let expected = as_written(&s, r, x);
            operating += usize::from(expected);
            assert_eq!(in_loops(loops, r, x), expected, "({r}, {x}) for {s:?}");
        }
    }
    // The comparison had something to compare.
    assert!(tested > 600, "tested {tested}");
    assert!(
        points > 80_000 && operating > 30_000,
        "points {points}, operating {operating}"
    );
}

// ---------------------------------------------------------------------------
// The same result on every platform
// ---------------------------------------------------------------------------

#[test]
fn sine_and_cosine_agree_with_the_reference() {
    // (degrees, sine, cosine): 60-digit values rounded to double
    // (own calculation). The kernel is within
    // 2 units in the last place.
    let reference = [
        (
            26.299_397_865,
            0.443_061_769_410_190_6,
            0.896_491_086_674_659,
        ),
        (
            58.700_602_135,
            0.854_464_289_835_766,
            0.519_510_132_139_364_6,
        ),
        (58.7, 0.854_458_830_132_807_4, 0.519_519_111_879_509_3),
        (85.0, 0.996_194_698_091_745_5, 0.087_155_742_747_658_18),
        (123.456, 0.834_309_433_314_806_6, -0.551_296_444_285_582_4),
        (-200.25, 0.346_117_057_077_492_96, -0.938_191_335_922_484_2),
        (1.0e-6, 1.745_329_251_994_329_5e-8, 0.999_999_999_999_999_9),
        (1.0e-3, 1.745_329_251_905_72e-5, 0.999_999_999_847_691_3),
        (
            179.999_999,
            1.745_329_247_587_796_7e-8,
            -0.999_999_999_999_999_9,
        ),
        (359.5, -0.008_726_535_498_373_935, 0.999_961_923_064_171_3),
        (
            1_000_000.25,
            -0.984_040_697_646_290_9,
            0.177_943_545_473_841_75,
        ),
        (
            4_000_000_000_000_001.0,
            0.656_059_028_990_507_3,
            0.754_709_580_222_772,
        ),
    ];
    for (deg, sin, cos) in reference {
        let (s, c) = sin_cos_deg(deg);
        assert_close(s, sin, 2.0 * f64::EPSILON * sin.abs());
        assert_close(c, cos, 2.0 * f64::EPSILON * cos.abs());
    }
    // The multiples of 90 degrees are exact, with no negative zero.
    for (deg, expected) in [
        (0.0, (0.0, 1.0)),
        (90.0, (1.0, 0.0)),
        (180.0, (0.0, -1.0)),
        (270.0, (-1.0, 0.0)),
        (360.0, (0.0, 1.0)),
        (-90.0, (-1.0, 0.0)),
        (-180.0, (0.0, -1.0)),
        (720.0, (0.0, 1.0)),
        (-0.0, (0.0, 1.0)),
    ] {
        let (s, c) = sin_cos_deg(deg);
        assert_eq!(
            (s.to_bits(), c.to_bits()),
            (f64::to_bits(expected.0), f64::to_bits(expected.1)),
            "{deg}"
        );
    }
    // Symmetries hold to the bit: sin(-a) = -sin(a), cos(-a) = cos(a),
    // sin(90 - a) = cos(a), a turn of 180 degrees changes both signs, and a
    // full turn changes nothing.
    let mut a = 0.0;
    while a < 90.0 {
        let (s, c) = sin_cos_deg(a);
        assert_eq!(sin_cos_deg(-a), (-s + 0.0, c));
        assert_eq!(sin_cos_deg(a + 180.0), (-s + 0.0, -c + 0.0));
        assert_eq!(sin_cos_deg(a + 360.0), (s, c));
        assert_eq!(sin_cos_deg(90.0 - a), (c, s));
        assert!((s * s + c * c - 1.0).abs() < 4.0 * f64::EPSILON);
        a += 0.125;
    }
}

#[test]
fn results_are_the_same_bits_on_every_platform() {
    // The bits below are those of the sine and cosine of `calc::math` (the
    // crate `libm` at the version pinned in `Cargo.lock`) at the angle
    // reduced in degrees. Each is the correctly rounded value of a
    // calculation with 60-digit decimals or the double next to it. Until
    // the kernel took its functions from `calc::math` it summed a series
    // of its own: of these sixteen patterns one differs from that series,
    // the sine of 44.99999999999999 degrees, which is now the correctly
    // rounded value (it was the double below it). Where the sine of the
    // platform's library is used instead, the last places differ between
    // the native build and the WebAssembly build.
    for (deg, sin_bits, cos_bits) in [
        (
            26.299_397_865_f64,
            0x3fdc_5b1f_c06e_60db_u64,
            0x3fec_b00e_134d_8a8b_u64,
        ),
        (58.700_602_135, 0x3feb_57c5_7e8e_392f, 0x3fe0_9fd3_b66f_55af),
        (85.0, 0x3fef_e0d3_b418_15a2, 0x3fb6_4fd6_b8c2_8102),
        (30.0, 0x3fdf_ffff_ffff_ffff, 0x3feb_b67a_e858_4cab),
        (45.0, 0x3fe6_a09e_667f_3bcd, 0x3fe6_a09e_667f_3bcd),
        (
            44.999_999_999_999_99,
            0x3fe6_a09e_667f_3bcc,
            0x3fe6_a09e_667f_3bce,
        ),
        (1.0e-3, 0x3ef2_4d15_2115_36db, 0x3fef_ffff_ffeb_111d),
        (1_000_000.25, 0xbfef_7d42_eaca_5ced, 0x3fc6_c6da_a62c_1695),
    ] {
        let (s, c) = sin_cos_deg(deg);
        assert_eq!(
            (s.to_bits(), c.to_bits()),
            (sin_bits, cos_bits),
            "{deg}: {s:e} {c:e}"
        );
    }
    // The standard's Option 1a example: mho 7.793 ohm at 85 degrees, limit
    // 6.9865445856 ohm at 58.700602135 degrees. reach x cos(MTA - theta)
    // with the cosine above (own calculation). The margin is formed with
    // the reach at the upper end of its rounding, 16 units in the last
    // place of 7.793 ohm above it (6.986355038455645 ohm): the pattern
    // below is 100 x (limit - that) / limit in the operations of
    // `calc::compare`, recalculated outside the kernel. With the reach as
    // computed it was 0x3f66_39a3_9c7b_b8aa, 4e-13 % more.
    let cmp = built(&mho(7.793, 0.0, 85.0))
        .compare_with_limit(at(58.700_602_135), 6.986_544_585_6)
        .unwrap();
    assert_eq!(
        cmp.ray.reach.to_bits(),
        0x401b_f207_0e21_a595,
        "{:?}",
        cmp.ray.reach
    );
    assert_eq!(
        cmp.margin_percent.to_bits(),
        0x3f66_39a3_9c6d_dafb,
        "{:?}",
        cmp.margin_percent
    );
    assert_eq!(cmp.ray.reach, 6.986_355_038_455_618);
    assert_eq!(cmp.margin_percent, 0.002_713_031_342_348_568_6);
    assert_eq!(
        cmp.margin_percent,
        margin_at_upper_end(
            &built(&mho(7.793, 0.0, 85.0)),
            cmp.ray.reach,
            6.986_544_585_6
        )
    );
    assert!(cmp.met);
    // Plot points are part of the evaluation too: the limit point.
    let p = limit_point(58.700_602_135, 6.986_544_585_6).unwrap();
    assert_eq!(p.r, 6.986_544_585_6 * f64::from_bits(0x3fe0_9fd3_b66f_55af));
    assert_eq!(p.x, 6.986_544_585_6 * f64::from_bits(0x3feb_57c5_7e8e_392f));
    // The ray of a reversed and of a turned characteristic is formed with
    // additions, multiplications and the same sine and cosine (the
    // examples of `ray_of_a_turned_characteristic_keeps_its_angle`). The
    // patterns are the doubles nearest to the reaches of a calculation
    // with 100-digit decimals, 572961.41174590432710 ohm and
    // 572957.79513082324691 ohm.
    let c = built(&with_blinders(
        mho(900_000.0, 0.0, 30.0),
        0.001,
        30.0,
        BlinderMeasure::Perpendicular,
    ));
    let reversed = c
        .ray_test(TestRay::on_reversed(-149.999_999_900_000_63))
        .unwrap();
    assert_eq!(reversed.reach.to_bits(), 0x4121_7c42_d2d0_5bf3);
    let turned = c.ray_test(at(1.0e-7).turned_by(-30.0)).unwrap();
    assert_eq!(turned.reach.to_bits(), 0x4121_7c3b_971b_6324);
}

// ---------------------------------------------------------------------------
// Accuracy
// ---------------------------------------------------------------------------

#[test]
fn accuracy_of_the_crossings() {
    // Lens 8 / 1 at 85 degrees, comparator angles at the ends of their
    // range, 1 and 179 degrees, where the circles are 29 times larger than
    // the lens. Reference: the rule as written,
    // |arg((Z_F - Z) / (Z - Z_R))| < comparator angle, bisected in
    // 60-digit arithmetic on the ray at the double nearest to the angle
    // (own calculation; it gives the two older rows too).
    for (comparator, theta, expected) in [
        (179.0, 58.7, 234.761_265_882_638_2),
        (1.0, 85.0, 8.0),
        (1.0, 85.3, 5.702_968_710_688_624),
        (60.0, 30.0, 2.710_299_491_874_91),
        (120.0, 30.0, 9.146_158_132_909_674),
    ] {
        let t = ray(&lens(8.0, 1.0, 85.0, comparator), theta);
        assert_close(t.reach, expected, 4.0 * f64::EPSILON * expected);
    }

    // A ray next to a tangent of a circle: the circle from 2 to 8 ohm at
    // 80 degrees (centre at 5 ohm, radius r = 3 ohm), which the ray from
    // the origin touches at 80 - asin(3/5) = 43.13010235415598 degrees.
    // Reference: rho = 5 cos p -+ sqrt(9 - 25 sin^2 p) with p = 80 - theta
    // in 60-digit arithmetic (expected.log, last section). The crossings
    // depend on the last place of the angle itself, and the chord is taken
    // with the rounding of the kernel on its long side (architecture
    // 12.2): with the half chord h the far crossing lies up to
    // 6e-14 ohm^2 / h beyond the exact one, at most 1e-7 of the distance
    // of the centre (5 ohm), and is never nearer.
    let c = built(&mho_diameter(6.0, 2.0, 80.0));
    for (theta, from, to) in [
        (43.131, 3.980_656_195_777_277_3, 4.019_437_804_493_885),
        (43.130_102_4, 3.999_861_427_157_072_5, 4.000_138_577_643_702),
        (
            43.130_102_354_158,
            3.999_999_080_308_648_5,
            4.000_000_919_691_563,
        ),
        (
            43.130_102_354_156_06,
            3.999_999_817_521_153,
            4.000_000_182_478_855,
        ),
        (
            43.130_102_354_155_98,
            3.999_999_976_355_293,
            4.000_000_023_644_707_5,
        ),
    ] {
        let t = c.ray_test(at(theta)).unwrap();
        assert_eq!(t.intervals.len(), 1, "{theta}: {t:?}");
        let half_chord: f64 = 0.5 * (to - from);
        let tolerance = (6.0e-14 / half_chord).min(1.0e-7 * 5.0);
        assert_close(t.intervals[0][0], from, tolerance);
        assert_close(t.reach, to, tolerance);
        assert!(t.intervals[0][0] <= from && to <= t.reach, "{theta}: {t:?}");
    }
    // A ray that passes the circle does not touch it: from 3e-13 degree
    // outside the tangent, where the ray passes the circle by more than the
    // rounding of its distance from the centre. (Nearer than that it cannot
    // be told from the tangent:
    // `ray_that_cannot_be_told_from_a_tangent_meets_the_circle`.)
    for theta in [
        43.130_102_354_155_7,
        43.130_102_354_154,
        43.130_102_3,
        43.13,
    ] {
        assert_eq!(c.ray_test(at(theta)).unwrap().reach, 0.0, "{theta}");
    }
}

// ---------------------------------------------------------------------------
// The question for elements toward generation, against a scan
// ---------------------------------------------------------------------------

#[test]
fn export_question_agrees_with_a_scan_of_the_quarter_plane() {
    // One direction is exact. A sampled point with R < 0 and X <= 0 at
    // which the rule as written says "operates" is, turned by 180 degrees,
    // a point with R > 0 and X >= 0: the answer has to be true, or an
    // element that can operate for exported power would leave the study.
    // The other direction is counted: a region too thin for the scan to
    // find is rare.
    let mut rng = Lcg(77003);
    let (mut yes, mut found_for_yes, mut no) = (0, 0, 0);
    for _ in 0..6000 {
        let s = random_valid_settings(&mut rng);
        let Ok(c) = characteristic(&s, 1.0) else {
            continue;
        };
        let answer = c.operates_for_export_when_reversed();
        let mut found = false;
        for i in 0..48 {
            // Distances from a billionth of the size of the shape to all
            // of it: the part behind the origin is often small.
            let rho = 1.05 * c.extent * power(10.0_f64, -(f64::from(i) + rng.next()) / 5.0);
            for j in 0..40 {
                // The first direction is the negative R axis itself.
                let (r, x) = if j == 0 {
                    (-rho, 0.0)
                } else {
                    let (sin, cos) =
                        sin_cos((90.0 * (f64::from(j) - rng.next()) / 39.0).to_radians());
                    (-rho * cos, -rho * sin)
                };
                found |= r < 0.0 && as_written(&s, r, x);
            }
        }
        assert!(answer || !found, "{s:?}");
        // A quadrilateral without reverse reactive reach has, behind the
        // origin, its edge on the R axis and nothing else: the answer is
        // yes by a boundary (architecture 12.1), on which no sample point
        // lies. It is left out of the count below.
        let by_its_edge = s.shape == DistanceShape::Quadrilateral && s.offset == Some(0.0);
        if answer && by_its_edge {
            assert!(!found, "{s:?}");
        } else if answer {
            yes += 1;
            found_for_yes += usize::from(found);
        } else {
            assert!(!by_its_edge, "{s:?}");
            no += 1;
        }
    }
    assert!(yes > 500 && no > 500, "yes {yes}, no {no}");
    // 4603 of 4654 when this was written; the other 51 were looked at one
    // by one: strips of blinders a few millionths of a degree wide.
    assert!(found_for_yes * 100 >= yes * 97, "{found_for_yes} of {yes}");
}

// ---------------------------------------------------------------------------
// What double precision cannot tell: the reach (architecture 12.2)
// ---------------------------------------------------------------------------

#[test]
fn reach_far_smaller_than_the_shape_is_compared_at_the_upper_end_of_its_rounding() {
    // A polygon 100000 ohm long and 1.4e-6 ohm wide through the origin. The
    // ray at 90 degrees crosses it within 1.2e-6 ohm; the crossing is
    // formed from corners of 50000 ohm, whose last place is 7e-12 ohm. In
    // exact arithmetic on the doubles of the corners (Python fractions)
    // the ray leaves at 1.1666670616222707e-6 ohm; the kernel computes
    // 1.1666655540271863e-6 ohm, 1.3 parts in a million less. A limit
    // between the two was met with a margin of +4.8e-5 % while the reach
    // of the element as entered is above it.
    let sliver = polygon(&[
        (-30_000.0, -40_000.000_001),
        (30_000.000_001, 40_000.0),
        (30_000.0, 40_000.000_001),
        (-30_000.000_001, -40_000.0),
    ]);
    let c = built(&sliver);
    let exact = 1.166_667_061_622_270_7e-6;
    let limit = 1.166_666_110_345_537_6e-6;
    let cmp = c.compare_with_limit(at(90.0), limit).unwrap();
    assert!(cmp.ray.reach < limit && limit < exact, "{cmp:?}");
    assert!(!cmp.met, "{cmp:?}");
    assert!(cmp.margin_percent < 0.0, "{cmp:?}");
    assert!(cmp.operates_at_limit, "{cmp:?}");
    // The reach at the upper end of its rounding is not below the reach
    // of exact arithmetic, and the margin is formed with it: 16 units in
    // the last place of 50000 ohm are 1.8e-10 ohm, and the ray meets the
    // long side, which rises 4 in 5, at an angle whose sine is 0.6:
    // 3.0e-10 ohm, 0.025 % of this limit.
    assert_close(c.extent, 50_000.0, 1.0e-5);
    assert!(cmp.ray.reach + 16.0 * f64::EPSILON * c.extent >= exact);
    assert_close(
        cmp.margin_percent,
        margin_over_sine(&c, cmp.ray.reach, limit, 1.0 / 0.6),
        1.0e-9,
    );
    assert_close(cmp.margin_percent, -0.025_329, 1.0e-5);
    // A limit clear of the rounding is met.
    assert!(c.compare_with_limit(at(90.0), 1.2e-6).unwrap().met);

    // A lens of 416907 ohm with a comparator angle of 1 degree, the
    // smallest: its two circles have a radius of 11.9 million ohm, and
    // the ray at 89 degrees leaves it at 0.8137823279883450 ohm (own
    // calculation with 70-digit decimals from the sentence of
    // architecture 12.1). The kernel computes 0.8137823279729739 ohm,
    // 1.9e-11 of it less, and a limit of 0.8137823279806594 ohm was met
    // with a margin of +9.4e-10 %.
    let thin = lens(416_907.0, 1.588_47e-6, 90.0, 1.0);
    let c = built(&thin);
    let exact = 0.813_782_327_988_345;
    let limit = 0.813_782_327_980_659_4;
    let cmp = c.compare_with_limit(at(89.0), limit).unwrap();
    assert!(cmp.ray.reach < limit && limit < exact, "{cmp:?}");
    assert!(!cmp.met, "{cmp:?}");
    assert!(cmp.margin_percent < 0.0, "{cmp:?}");
    // The bound of a lens is taken of its circles, which reach
    // 416907 x (1 + 1 / sin 1 deg) / 2 ... 2.4e7 ohm from the origin: 16
    // units in the last place of that are 8.5e-8 ohm.
    let pad = (limit - cmp.ray.reach) - cmp.margin_percent / 100.0 * limit;
    assert!(pad > 16.0 * f64::EPSILON * 2.3e7 && pad < 16.0 * f64::EPSILON * 2.5e7);
    assert!(cmp.ray.reach + pad >= exact);

    // A shape of ordinary proportions: the upper end of the rounding is
    // 16 units in the last place of its size, and a margin that is not 0
    // moves by less than one part in 10^12 of the limit.
    let c = built(&mho(7.793, 0.0, 85.0));
    let cmp = c
        .compare_with_limit(at(58.700_602_135), 6.986_544_585_6)
        .unwrap();
    assert!(cmp.met);
    let plain = compare(Requirement::Below, cmp.ray.reach, 6.986_544_585_6).unwrap();
    assert!(plain.margin_percent > cmp.margin_percent);
    assert!(plain.margin_percent - cmp.margin_percent < 1.0e-10);
}

#[test]
fn edge_of_a_polygon_met_at_a_small_angle_is_compared_at_the_upper_end_of_its_rounding() {
    // The crossing of the ray with an edge is (a x b) / (u x (b - a)); the
    // divisor is the length of the edge times the sine of the angle
    // between ray and edge, and the rounding of the sine and cosine of the
    // ray is that much of it divided by this sine. 16 units in the last
    // place of the shape hold a crossing at a right angle and not one at
    // a fraction of a degree. Exact values: own calculation with 80-digit
    // decimals on the doubles of the corners and of the angle.
    //
    // The polygon of the test before, 100000 ohm long and 1.4e-6 ohm wide,
    // on a ray 0.19 degrees from its long side: exact reach
    // 2.0804314027843957e-4 ohm, computed 2.0804257803937255e-4 ohm, 2.7
    // parts in a million less. A limit one unit in the last place below
    // the exact reach was met with a margin of +1.8e-4 %.
    let sliver = polygon(&[
        (-30_000.0, -40_000.000_001),
        (30_000.000_001, 40_000.0),
        (30_000.0, 40_000.000_001),
        (-30_000.000_001, -40_000.0),
    ]);
    let c = built(&sliver);
    let exact = 2.080_431_402_784_395_7e-4;
    let limit = 2.080_431_402_784_395_4e-4;
    let cmp = c.compare_with_limit(at(53.322_885_133_9), limit).unwrap();
    assert!(cmp.ray.reach < limit && limit < exact, "{cmp:?}");
    assert!(!cmp.met && cmp.operates_at_limit, "{cmp:?}");
    // The long side lies at atan(4 / 3) = 53.1301 degrees, 0.1928 degrees
    // from the ray: 16 units in the last place of 50000 ohm, 1.8e-10 ohm,
    // over sin(0.1928 deg) = 0.003365 are 5.3e-8 ohm.
    assert!(cmp.reach_compared >= exact, "{cmp:?}");
    assert_close(bound_added(&cmp), 5.28e-8, 0.02e-8);
    // A limit clear of that bound is met.
    assert!(
        c.compare_with_limit(at(53.322_885_133_9), 2.09e-4)
            .unwrap()
            .met
    );

    // A rectangle 20 ohm long and 0.2 milliohm wide, the ray 0.3 degrees
    // from its long side: exact reach 0.017970602425610712 ohm, computed
    // 0.01797060242555425 ohm; a limit at the exact reach was met with a
    // margin of +1.2e-10 %.
    let rectangle = polygon(&[
        (8.182_762_197_05, 5.748_252_154_92),
        (-8.182_877_160_46, -5.748_088_498_52),
        (-8.182_762_197_05, -5.748_252_154_92),
        (8.182_877_160_46, 5.748_088_498_52),
    ]);
    let exact = 0.017_970_602_425_610_712;
    let cmp = built(&rectangle)
        .compare_with_limit(at(35.405_652_145_988), exact)
        .unwrap();
    assert!(cmp.ray.reach < exact, "{cmp:?}");
    assert!(!cmp.met && cmp.margin_percent < 0.0, "{cmp:?}");
    assert!(cmp.reach_compared >= exact, "{cmp:?}");

    // Three points next to one line through the origin, the ray along
    // them: the triangle is 2.5 ohm long on the ray, from 778.861 to
    // 781.40982629335 ohm in exact arithmetic. The kernel finds one point
    // at 780.766 ohm. Limits of 781.0 and 780.8 ohm were met.
    let triangle = polygon(&[
        (123.45, 370.349_999_999_999_97),
        (246.9, 740.700_000_000_012_3),
        (370.349_999_999_999_97, 1_111.05),
    ]);
    let c = built(&triangle);
    let exact = 781.409_826_293_350_8;
    for limit in [781.0, 780.8, exact] {
        let cmp = c
            .compare_with_limit(at(71.565_051_177_078_27), limit)
            .unwrap();
        assert!(cmp.ray.reach < exact, "{cmp:?}");
        assert!(!cmp.met, "limit {limit}: {cmp:?}");
        assert!(cmp.reach_compared >= exact, "{cmp:?}");
    }
    // No point of the triangle lies farther out than its last corner, at
    // 1171.15 ohm: a limit beyond it is met.
    assert!(
        c.compare_with_limit(at(71.565_051_177_078_27), 1_172.0)
            .unwrap()
            .met
    );
}

#[test]
fn bound_of_a_crossing_follows_the_angle_between_ray_and_edge() {
    // The rule (architecture 12.2) and the methods document state the
    // bound that the kernel applies.
    assert_eq!(super::ray::REACH_ROUNDING, 16.0 * f64::EPSILON);
    let flat = |text: &str| text.split_whitespace().collect::<Vec<_>>().join(" ");
    let rules = flat(include_str!("../../../../../docs/architecture.md"));
    for sentence in [
        "The bound of a crossing is 16 units in the last place of the largest distance from \
         the origin of what the shape is drawn from",
        "For the crossing with an edge of a polygon the bound is divided by the sine of the \
         angle between the ray and the edge, and it ends at the end of the edge",
        "The comparison is made on the set `O` with every crossing moved outward by the bound \
         on its rounding",
        "two intervals of `O` that lie in one interval of it are one interval",
    ] {
        assert!(rules.contains(sentence), "architecture 12.2: {sentence}");
    }
    let methods = flat(include_str!("../../../../../docs/calculation-basis.md"));
    assert!(methods.contains(
        "For the crossing with an edge of a polygon the 16 units are divided by the sine of \
         the angle between the ray and the edge, up to the end of the edge"
    ));

    // A rectangle from -1 to 100 ohm along R and from -1 to 1 ohm along X.
    // The ray along the X axis leaves through the side at X = 1 at a
    // right angle: the bound is the plain one, 16 units in the last place
    // of the farthest corner.
    let rectangle = [(-1.0, -1.0), (100.0, -1.0), (100.0, 1.0), (-1.0, 1.0)];
    let c = built(&polygon(&rectangle));
    let cmp = c.compare_with_limit(at(90.0), 0.9).unwrap();
    assert_eq!(cmp.ray.reach, 1.0);
    assert_eq!(cmp.margin_percent, margin_at_upper_end(&c, 1.0, 0.9));
    // The set a comparison reads, for rays that meet the same side at 90,
    // 30, 5 and 1 degrees: the reach moved outward by the plain bound
    // over the sine of that angle, 1, 2, 11.5 and 57.3 times the plain
    // bound. (The difference of the two ends is read to one unit in the
    // last place of the reach, 0.1 % of the plain bound.)
    let corners: Vec<Point> = rectangle.iter().map(|&(r, x)| Point::new(r, x)).collect();
    let plain = 16.0 * f64::EPSILON * c.extent;
    for angle in [90.0_f64, 30.0, 5.0, 1.0] {
        let sine = sin_cos(angle.to_radians()).0;
        let on_ray = super::geom::polygon_on_ray(&corners, super::geom::unit(angle), plain);
        let ([span], [outer]) = (&on_ray.spans[..], &on_ray.outer[..]) else {
            panic!("{on_ray:?}");
        };
        assert_eq!((span.0, outer.0), (0.0, 0.0));
        assert_close(span.1, 1.0 / sine, 1.0e-12);
        assert_close((outer.1 - span.1) / plain * sine, 1.0, 2.0e-3);
    }
    // The comparison adds what that set adds.
    let cmp = c.compare_with_limit(at(1.0), 50.0).unwrap();
    assert_close(
        bound_added(&cmp) / plain,
        1.0 / sin_cos(1.0_f64.to_radians()).0,
        0.1,
    );

    // The bound never goes beyond the end of the edge. The edge from
    // (1, 1e-15) to (3, -1e-15) crosses the R axis at 2 ohm at an angle of
    // 1e-15 radian: the bound over that sine would be 11 ohm, and no
    // crossing with this edge lies beyond its end at 3 ohm. The region is
    // below the edge, so the ray along the axis is in it from 1 to 2 ohm.
    let c = built(&polygon(&[
        (1.0, 1.0e-15),
        (3.0, -1.0e-15),
        (3.0, -2.0),
        (1.0, -2.0),
    ]));
    let t = c.ray_test(at(0.0)).unwrap();
    assert_eq!(t.intervals, vec![[1.0, 2.0]]);
    let cmp = c.compare_with_limit(at(0.0), 2.5).unwrap();
    assert!(!cmp.met && cmp.operates_at_limit, "{cmp:?}");
    assert_close(bound_added(&cmp), 1.0, 1.0e-13);
    assert!(c.compare_with_limit(at(0.0), 3.1).unwrap().met);
    // The distance toward the origin is bounded in the same way, by the
    // near end of the edge at 1 ohm: the element may operate at a limit
    // of 1.5 ohm, and does not at 0.9 ohm.
    assert!(
        c.compare_with_limit(at(0.0), 1.5)
            .unwrap()
            .operates_at_limit
    );
    assert!(
        !c.compare_with_limit(at(0.0), 0.9)
            .unwrap()
            .operates_at_limit
    );
}

#[test]
fn ray_next_to_a_side_of_a_quadrilateral_or_a_blinder_keeps_its_digits() {
    // The distance at which a ray runs into a line inclined at `a` degrees
    // is the distance of the line from the origin over sin(a - theta).
    // Formed from the two unit vectors that sine is all rounding where the
    // ray is next to the direction of the line; it is taken of the
    // difference of the two angles, which is exact there. Exact values:
    // own calculation with 80-digit decimals.
    //
    // A quadrilateral 229.508 ohm high with sides 0.000864 ohm from the
    // origin at 45 degrees, the ray 0.00066 degrees from them: exact reach
    // 53.236870007435634 ohm; the kernel computed 53.23687000695163 ohm,
    // 9 parts in 10^12 less, and a limit at the exact reach was met.
    let c = built(&quad(229.508, 0.0, 0.000_864_037, 45.0));
    let exact = 53.236_870_007_435_634;
    let cmp = c.compare_with_limit(at(45.000_657_548), exact).unwrap();
    assert_close(cmp.ray.reach, exact, 8.0 * f64::EPSILON * exact);
    assert!(!cmp.met && cmp.operates_at_limit, "{cmp:?}");
    assert_eq!(cmp.margin_percent, 0.0);
    // Behind the origin, with a conversion factor: exact reach
    // 14.875992616078781 ohm, computed 14.87599261596402 ohm before.
    let s = quad(0.000_725_468, 181.124, 7.690_66e-5, 5.0);
    let c = characteristic(&s, 1.102_29).unwrap();
    let exact = 14.875_992_616_078_781;
    let cmp = c.compare_with_limit(at(185.000_028_457_2), exact).unwrap();
    assert_close(cmp.ray.reach, exact, 8.0 * f64::EPSILON * exact);
    assert!(!cmp.met, "{cmp:?}");

    // Blinders at 30 degrees, 0.0000584 ohm from the origin, around a
    // polygon of some 100 ohm; the ray 0.0034 degrees from them, behind
    // the origin. Exact reach 0.976453715730911 ohm, computed
    // 0.9764537157289682 ohm before, 2 parts in 10^12 less: met.
    let s = with_blinders(
        polygon(&[
            (-39.445_8, 92.913_7),
            (-24.008_1, -114.614),
            (-12.852_2, -112.793),
            (127.814, 35.555_6),
        ]),
        0.000_116_740_658_104,
        30.0,
        BlinderMeasure::RAxisIntercept,
    );
    let exact = 0.976_453_715_730_911;
    let cmp = built(&s)
        .compare_with_limit(at(210.003_425_02), exact)
        .unwrap();
    assert_close(cmp.ray.reach, exact, 8.0 * f64::EPSILON * exact);
    assert!(!cmp.met, "{cmp:?}");

    // The sine itself. The ray one step of its angle beside the line
    // (2^-45 degree, the last place of 150 degrees) has the sine of that
    // step in radians, and the ray turned by half a turn the same; along
    // the line the ray never meets it.
    let strip = super::geom::Strip::inclined(30.0, 1.0);
    let step = 128.0 * f64::EPSILON;
    let radians_per_degree = 0.017_453_292_519_943_295;
    for theta in [30.0 + step, 30.0 - step, -150.0 + step, -150.0 - step] {
        let end = strip.on_ray(&super::geom::Ray::of(theta, 0.0, false)).1;
        let expected = 1.0 / (step * radians_per_degree);
        assert_close(end, expected, 4.0 * f64::EPSILON * expected);
    }
    for theta in [30.0, -150.0, 390.0] {
        assert_eq!(
            strip.on_ray(&super::geom::Ray::of(theta, 0.0, false)).1,
            f64::INFINITY,
            "{theta}"
        );
    }
    // At a right angle to the line the ray meets it at its distance from
    // the origin.
    for theta in [120.0, -60.0] {
        assert_eq!(
            strip.on_ray(&super::geom::Ray::of(theta, 0.0, false)).1,
            1.0
        );
    }
}

#[test]
fn forward_end_next_to_the_origin_is_formed_from_the_entered_sum() {
    // Architecture 12.1 and 12.2: in the form `diameterAndOffset` the
    // forward end Z_F is the sum of the two entered numbers, converted
    // once. Where the offset nearly cancels the diameter, Z_F lies next to
    // the origin, and a ray that leaves the circle there has a reach of
    // sqrt(Z_F x |Z_R|) and less. Formed as the sum of the two converted
    // lengths, Z_F carried their rounding, some `1e-9` of itself in these
    // examples, and the reach half of it: more than the one part in
    // `10^12` of architecture 10.2, with no bound of the kernel over it.
    //
    // Expected values: own calculation with 100-digit decimals on the
    // entered doubles (the doubles as they are, the factor included).
    let flat = |text: &str| text.split_whitespace().collect::<Vec<_>>().join(" ");
    assert!(
        flat(include_str!("../../../../../docs/architecture.md")).contains(
            "`Z_F` is the sum of `offset` and `reach` as entered, converted to primary ohms once; \
         it is not the sum of the two converted lengths"
        )
    );
    assert!(
        flat(include_str!("../../../../../docs/calculation-basis.md")).contains(
            "the forward end of the diameter is the sum of the two entered numbers, converted \
             once"
        )
    );

    // A mho of 12.000001 with the offset -12 and the factor 1/3: Z_F is
    // 3.3333333308386650e-7 ohm in front of the origin. Along the line at
    // the maximum torque angle the reach is Z_F itself; the sum of the two
    // converted lengths gave 3.3333333249174757e-7.
    let s = mho_diameter(12.000_001, -12.0, 85.0);
    let c = characteristic(&s, 0.333_333_333_333_333_3).unwrap();
    let zf = 3.333_333_330_838_665e-7;
    assert_close(c.ray_test(at(85.0)).unwrap().reach, zf, 2.0e-22);
    // At -5 degrees, a right angle to that line: exact reach
    // 0.001154700537947162 ohm. 0.001154700536921582 was computed, and the
    // limit 0.0011547005375 ohm, below the exact reach, was met.
    let exact = 1.154_700_537_947_162e-3;
    let cmp = c.compare_with_limit(at(-5.0), 1.154_700_537_5e-3).unwrap();
    assert_close(cmp.ray.reach, exact, 4.0 * f64::EPSILON * 4.0);
    assert!(!cmp.met && cmp.operates_at_limit, "{cmp:?}");
    assert!(cmp.margin_percent < -3.0e-8, "{cmp:?}");
    // The plain circle of architecture 12.3 is drawn from the same Z_F: a
    // limit 4 parts in 10^10 below Z_F is not met by it, one as far above
    // is.
    assert!(c.is_reshaped(at(85.0), zf * (1.0 - 4.0e-10)).unwrap());
    assert!(!c.is_reshaped(at(85.0), zf * (1.0 + 4.0e-10)).unwrap());

    // A lens with its tip next to the origin: diameter 3.20005, offset
    // -3.2, comparator angle 45 degrees, factor 1.5. Exact reach at -150
    // degrees 0.018920707068137202 ohm; 0.018920707068025483 was computed
    // and the limit 0.0189207070681372 ohm met.
    let s = lens_diameter(3.200_05, -3.2, 75.0, 45.0);
    let c = characteristic(&s, 1.5).unwrap();
    let cmp = c
        .compare_with_limit(at(-150.0), 0.018_920_707_068_137_2)
        .unwrap();
    assert_close(cmp.ray.reach, 0.018_920_707_068_137_202, 2.0e-15);
    assert!(!cmp.met && cmp.operates_at_limit, "{cmp:?}");

    // Z_F just behind the origin: diameter 351.590915193916, offset
    // -351.59091519687996, factor 0.3, with the load region beyond R =
    // 2.845e-6 x 0.3 ohm. On the ray at -0.0597 degrees the element
    // operates, in exact arithmetic, from 8.5348611750e-7 ohm to the
    // front of the load region at 8.5348622739e-7 ohm. With the rounded
    // Z_F the circle ended before the front, no interval was found, the
    // reach was 0 and the limit 8.534862273900316e-7 ohm, one part in
    // 10^12 above the exact reach, was met with a margin of 100 %.
    let s = with_resistive(
        mho_diameter(351.590_915_193_916, -351.590_915_196_879_96, 90.0),
        2.844_952_547_272_973_5e-6,
        34.737_2,
    );
    let c = characteristic(&s, 0.3).unwrap();
    let cmp = c
        .compare_with_limit(at(-0.059_693_505_332_688_8), 8.534_862_273_900_316e-7)
        .unwrap();
    assert_eq!(cmp.ray.intervals.len(), 1, "{cmp:?}");
    // The near end is a crossing with the circle, right to the bound of
    // 16 units in the last place of the 105.5 ohm of the diameter; the far
    // end is the front of the load region.
    let bound = 16.0 * f64::EPSILON * 105.477_274_558_174_8;
    assert_close(cmp.ray.intervals[0][0], 8.534_861_174_995_953e-7, bound);
    assert_close(cmp.ray.reach, 8.534_862_273_891_784e-7, 1.0e-21);
    assert!(!cmp.met && cmp.operates_at_limit, "{cmp:?}");

    // The form with the forward reach has no such sum: Z_F is the reach.
    // Both forms of one circle still agree where the entered numbers are
    // the same circle exactly.
    let forward = characteristic(&mho(0.25, 1.75, 85.0), 3.0).unwrap();
    let diameter = characteristic(&mho_diameter(2.0, -1.75, 85.0), 3.0).unwrap();
    for theta in [-5.0, 0.0, 58.7, 85.0, 170.0, -95.0] {
        assert_eq!(
            forward.ray_test(at(theta)).unwrap(),
            diameter.ray_test(at(theta)).unwrap(),
            "{theta}"
        );
    }
}

#[test]
fn ray_of_a_turned_characteristic_keeps_its_angle() {
    // Architecture 12.2, "The angle of that ray is not rounded": the
    // kernel is given the angle of the limit, the orientation and the
    // angle of the delta CTs and forms the ray on the characteristic as
    // entered itself, with nothing of its angle rounded away. A caller
    // that formed `theta - 180` rounded the angle by up to 3e-14
    // degree; next to the
    // direction of a blinder or of a side of a quadrilateral the distance
    // to that line moves by the rounding over the angle between the two,
    // and no bound of the kernel covers what its caller rounded.
    //
    // Expected values: own calculation with 100-digit decimals on the
    // entered doubles; the ray is the angle of the limit as a double,
    // minus the turn as a double, and half a turn, all exact.
    let flat = |text: &str| text.split_whitespace().collect::<Vec<_>>().join(" ");
    let rules = flat(include_str!("../../../../../docs/architecture.md"));
    for sentence in [
        "The part of the engine that makes the test therefore subtracts no angle",
        "to the distance calculation, which forms the ray itself: the opposite ray is the same \
         direction with the other sign, and the difference of two angles is held as the double \
         nearest to it together with what the difference is more than that double",
    ] {
        assert!(rules.contains(sentence), "architecture 12.2: {sentence}");
    }
    assert!(
        flat(include_str!("../../../../../docs/calculation-basis.md"))
            .contains("the tool forms the ray from the load angle, the orientation and that angle")
    );

    // Blinders 0.001 ohm on either side of the origin at 30 degrees,
    // around a mho of 900 000 ohm. Reversed, with the limit at
    // -149.99999990000063 degrees: the ray lies 1e-7 degree from the blinders
    // and runs into one at 572 961.4117459043 ohm. The angle
    // -149.99999990000063 - 180 is no double; rounded, it gives
    // 572 961.2489 ohm, 2.8 parts in 10^7 less.
    let s = with_blinders(
        mho(900_000.0, 0.0, 30.0),
        0.001,
        30.0,
        BlinderMeasure::Perpendicular,
    );
    let c = built(&s);
    let theta = -149.999_999_900_000_63;
    let exact = 572_961.411_745_904_3;
    let reversed = TestRay::on_reversed(theta);
    assert_close(c.ray_test(reversed).unwrap().reach, exact, 1.0e-9);
    let cmp = c
        .compare_with_limit(reversed, exact * (1.0 - 1.0e-9))
        .unwrap();
    assert!(!cmp.met && cmp.operates_at_limit, "{cmp:?}");
    assert!(
        c.compare_with_limit(reversed, exact * (1.0 + 1.0e-9))
            .unwrap()
            .met
    );
    // The ray at the rounded angle is another ray.
    let rounded = c.ray_test(at(theta - 180.0)).unwrap().reach;
    assert!(rounded < exact * (1.0 - 2.0e-7), "{rounded}");
    // The same blinders under a turn of -30 degrees (delta CTs,
    // architecture 11.2), as entered, the limit at 1e-7 degree: the ray
    // at 1e-7 + 30 degrees, exact reach 572 957.7951308232 ohm. The
    // rounded sum of the two angles gives 572 957.7884 ohm.
    let theta = 1.0e-7;
    let exact = 572_957.795_130_823_2;
    let turned = TestRay::as_entered(theta).turned_by(-30.0);
    assert_close(c.ray_test(turned).unwrap().reach, exact, 1.0e-9);
    let cmp = c
        .compare_with_limit(turned, exact * (1.0 - 1.0e-9))
        .unwrap();
    assert!(!cmp.met && cmp.operates_at_limit, "{cmp:?}");
    let rounded = c.ray_test(at(theta + 30.0)).unwrap().reach;
    assert!(rounded < exact * (1.0 - 1.0e-8), "{rounded}");

    // A quadrilateral with sides inclined at 5 degrees, 0.001 ohm of
    // resistive reach, 8000 ohm of reverse reactive reach. Reversed, with
    // the limit at 5.0000001 degrees, the ray runs 1e-7 degree from the
    // sides into the third quadrant and leaves through a side at
    // 49 936.55806591812 ohm; with the rounded angle 49 936.55097 ohm,
    // 1.4 parts in 10^7 less.
    let c = built(&quad(2.0, 8000.0, 0.001, 5.0));
    let theta = 5.000_000_100_000_008;
    let exact = 49_936.558_065_918_12;
    let reversed = TestRay::on_reversed(theta);
    assert_close(c.ray_test(reversed).unwrap().reach, exact, 1.0e-10);
    let cmp = c
        .compare_with_limit(reversed, exact * (1.0 - 1.0e-9))
        .unwrap();
    assert!(!cmp.met && cmp.operates_at_limit, "{cmp:?}");
    assert!(
        c.compare_with_limit(reversed, exact * (1.0 + 1.0e-9))
            .unwrap()
            .met
    );
    let rounded = c.ray_test(at(theta - 180.0)).unwrap().reach;
    assert!(rounded < exact * (1.0 - 1.0e-7), "{rounded}");
    // Reversed and turned by 30 degrees, the limit at 35.0000001
    // degrees: exact reach 49 936.64322299689 ohm; 49 936.63613 ohm with
    // the angle formed in double precision.
    let theta = 35.000_000_099_999_84;
    let exact = 49_936.643_222_996_89;
    let both = TestRay::on_reversed(theta).turned_by(30.0);
    assert_close(c.ray_test(both).unwrap().reach, exact, 1.0e-10);
    let cmp = c.compare_with_limit(both, exact * (1.0 - 1.0e-9)).unwrap();
    assert!(!cmp.met && cmp.operates_at_limit, "{cmp:?}");
    let rounded = c.ray_test(at(theta - 30.0 - 180.0)).unwrap().reach;
    assert!(rounded < exact * (1.0 - 1.0e-7), "{rounded}");

    // The angle as the kernel holds it: the double nearest to the
    // difference, what the difference is more than that double, and the
    // half turn as a fact. 1e-7 + 30 is no double; the two parts give it
    // back exactly.
    let ray = super::geom::Ray::of(1.0e-7, -30.0, false);
    let angle = ray.angle.unwrap();
    assert_eq!(angle.deg, 30.000_000_1);
    assert!(angle.rest != 0.0 && angle.rest.abs() <= 16.0 * f64::EPSILON);
    assert_eq!((angle.deg - 30.0) + angle.rest, 1.0e-7);
    // Without a turn nothing is left over, and the opposite ray is the
    // same vector with the other sign.
    for theta in [58.7, -149.999_999_9, 5.000_000_1, 180.0, 0.0, -90.0, 725.3] {
        let entered = super::geom::Ray::of(theta, 0.0, false);
        let opposite = super::geom::Ray::of(theta, 0.0, true);
        assert_eq!(entered.angle.unwrap().rest, 0.0);
        assert_eq!(opposite.angle.unwrap().deg, entered.angle.unwrap().deg);
        assert_eq!(opposite.u.r, -entered.u.r + 0.0, "{theta}");
        assert_eq!(opposite.u.x, -entered.u.x + 0.0, "{theta}");
    }
    // A difference beyond half a turn comes back into (-180, 180].
    for (theta, turn, expected) in [
        (170.0, -30.0, -160.0),
        (-170.0, 30.0, 160.0),
        (180.0, 180.0, 0.0),
        (-10.0, 170.0, 180.0),
        (540.0, -90.0, -90.0),
    ] {
        let angle = super::geom::Ray::of(theta, turn, false).angle.unwrap();
        assert_eq!((angle.deg, angle.rest), (expected, 0.0), "{theta} {turn}");
    }

    // An angle that is not finite is an error that names it.
    let not_finite = |argument| DistanceError::Argument {
        argument,
        problem: ArgumentProblem::NotFinite,
    };
    assert_eq!(
        c.ray_test(at(f64::NAN)).unwrap_err(),
        not_finite(Argument::ThetaDeg)
    );
    assert_eq!(
        c.ray_test(at(10.0).turned_by(f64::INFINITY)).unwrap_err(),
        not_finite(Argument::RotationDeg)
    );
    assert_eq!(
        c.is_reshaped(TestRay::on_reversed(10.0).turned_by(f64::NAN), 1.0)
            .unwrap_err(),
        not_finite(Argument::RotationDeg)
    );
    assert_eq!(
        c.compare_with_limit(TestRay::on_reversed(f64::NEG_INFINITY), 1.0)
            .unwrap_err(),
        not_finite(Argument::ThetaDeg)
    );
}

#[test]
fn reversed_and_turned_rays_agree_with_the_rule_as_written() {
    // Architecture 12.1, 11.2 and 12.2: a characteristic turned by the
    // angle of delta CTs (counter-clockwise) and, reversed, by half a turn
    // operates at a point of the plane of the test where the
    // characteristic as entered operates at that point turned back.
    // Sample points on random rays, as in
    // `random_valid_characteristics_agree_with_the_rule_as_written`; the
    // point is turned back here with the sine and cosine of the platform.
    let mut rng = Lcg(77123);
    let mut tested = 0;
    for _ in 0..30000 {
        let s = random_valid_settings(&mut rng);
        if s.mta_deg.unwrap() <= 1.0
            || s.comparator_angle_deg.unwrap() <= 1.0
            || s.blinders
                .as_ref()
                .is_some_and(|b| b.angle_deg.unwrap() <= 1.0)
        {
            continue;
        }
        let Ok(c) = characteristic(&s, 1.0) else {
            continue;
        };
        tested += 1;
        for round in 0..8 {
            let theta = 360.0 * rng.next() - 180.0;
            let turn_deg = match round % 4 {
                0 => 0.0,
                1 => 30.0,
                2 => -30.0,
                _ => 360.0 * rng.next() - 180.0,
            };
            let reversed = round >= 4;
            let t = c
                .ray_test(TestRay {
                    theta_deg: theta,
                    reversed,
                    turn_deg,
                })
                .unwrap();
            let back = theta - turn_deg - if reversed { 180.0 } else { 0.0 };
            let (sin, cos) = sin_cos(back.to_radians());
            let margin = 1.0e-7 * c.extent;
            for _ in 0..40 {
                let rho = 1.1 * c.extent * rng.next();
                if t.intervals
                    .iter()
                    .flatten()
                    .any(|e| (rho - e).abs() <= margin)
                {
                    continue;
                }
                let analytic = t.intervals.iter().any(|i| i[0] <= rho && rho <= i[1]);
                assert_eq!(
                    analytic,
                    as_written(&s, rho * cos, rho * sin),
                    "{s:?} theta {theta} turn {turn_deg} reversed {reversed} rho {rho}: {t:?}"
                );
            }
        }
    }
    assert!(tested > 350, "tested {tested}");
}

#[test]
fn measured_shortfalls_read_the_same_in_the_rule_and_in_the_kernel() {
    // Architecture 12.2 and the comment of `REACH_ROUNDING` state what a
    // comparison with exact arithmetic found. The figures are those of
    // the comparison made for this kernel (30 million rays, 100-digit
    // decimals); they are written once here and must stand in both.
    let flat = |text: &str| text.split_whitespace().collect::<Vec<_>>().join(" ");
    let rules = flat(include_str!("../../../../../docs/architecture.md"));
    let kernel = flat(&include_str!("ray.rs").replace("///", ""));
    for figures in [
        "30 million rays as entered, reversed, turned by the angle of",
        "2.6 for a mho, 2.6 for the lines of a quadrilateral, 1.7 for blinders, 1.1 for the \
         front of the load region and 2.1",
    ] {
        assert!(rules.contains(figures), "architecture 12.2: {figures}");
        assert!(kernel.contains(figures), "ray.rs: {figures}");
    }
    assert!(rules.contains("was 3.8 of these units for the circles of a lens"));
    assert!(kernel
        .contains("was 3.8 units in the last place of that distance for the circles of a lens"));
    assert!(rules.contains("below 4 units against the 16 taken"));
    assert!(kernel.contains("below 4 units, and 16 are taken"));
}

#[test]
fn export_question_is_not_for_a_characteristic_that_delta_cts_turn() {
    // Architecture 12.1: the question whether a reversed characteristic
    // can operate for exported load is answered for the region turned by
    // 180 degrees and by nothing else. A mho through the origin has,
    // reversed, no point with R > 0 and X >= 0. Turned by 30 degrees as
    // well, its diameter lies at 85 + 180 + 30 = 295 degrees, and along
    // the ray at 10 degrees it reaches 10 x cos(75 degrees) =
    // 2.5881904510252076 ohm (own calculation: (sqrt(6) - sqrt(2)) / 4 =
    // 0.25881904510252076): it operates for exported load at a lagging
    // power factor. The answer for the region that is not turned must not
    // take such an element out of the study.
    let c = built(&mho(10.0, 0.0, 85.0));
    assert!(!c.operates_for_export_when_reversed());
    assert_eq!(
        c.ray_test(TestRay::on_reversed(10.0)).unwrap().reach,
        0.0,
        "reversed and not turned, nothing lies on the ray"
    );
    let turned = c
        .ray_test(TestRay::on_reversed(10.0).turned_by(30.0))
        .unwrap();
    assert_close(turned.reach, 2.588_190_451_025_207_6, 1e-14);
    assert!(
        !c.compare_with_limit(TestRay::on_reversed(10.0).turned_by(30.0), 2.5)
            .unwrap()
            .met
    );
    let flat = |text: &str| text.split_whitespace().collect::<Vec<_>>().join(" ");
    let rules = flat(include_str!("../../../../../docs/architecture.md"));
    for sentence in [
        "The question is asked only of a characteristic that no delta CT conversion turns",
        "the element stays in the study and is tested reversed and turned",
    ] {
        assert!(rules.contains(sentence), "architecture 12.1: {sentence}");
    }
}

#[test]
fn ray_on_a_limit_of_the_load_region_in_every_orientation() {
    // Architecture 12.1 and 12.2: a ray on an angle limit of the load
    // region is not in it, and the load region turns with the
    // characteristic. The kernel holds the angle of the ray without
    // rounding, so the question is answered for the ray itself.
    let flat = |text: &str| text.split_whitespace().collect::<Vec<_>>().join(" ");
    let rules = flat(include_str!("../../../../../docs/architecture.md"));
    for sentence in [
        "an angle that rounds onto a limit is on it, and the ray is not blocked",
        "For the orientation *reversed* the ray must also be clear of a limit by more than \
         twice what the difference is more than that double",
        "Without a delta CT conversion the comparison is exact in both orientations",
    ] {
        assert!(rules.contains(sentence), "architecture 12.2: {sentence}");
    }
    //
    // A mho of 10 ohm with 2 ohm of reverse offset at 85 degrees, the
    // load region beyond 3 ohm between -20 and 30 degrees. Along the ray
    // at 30 degrees, 55 degrees from the line of the diameter, the circle
    // reaches 4 cos(55 deg) + sqrt(16 cos^2(55 deg) + 20) = 7.32 ohm.
    // Blocked, the reach is 3 ohm.
    let c = built(&with_arc(mho(10.0, 2.0, 85.0), 3.0, 30.0, -20.0));
    let open = c.ray_test(at(30.0)).unwrap().reach;
    assert_close(open, 7.320_62, 1.0e-5);
    let step = 128.0 * f64::EPSILON; // the last place of 150 degrees
    let reach = |ray: TestRay| c.ray_test(ray).unwrap().reach;
    // Reversed: the limit at -150 degrees is on the ray at 30 degrees.
    assert_eq!(reach(TestRay::on_reversed(-150.0)), open);
    // One step of the angle outside the limit the ray is not blocked, one
    // step inside it is. `theta - 180` is no double for either.
    assert_close(reach(TestRay::on_reversed(-150.0 + step)), open, 1.0e-12);
    assert_eq!(reach(TestRay::on_reversed(-150.0 - step)), 3.0);
    // The other limit, at -20 degrees: 160 degrees reversed. The circle
    // reaches 3.555 ohm there.
    assert!(reach(TestRay::on_reversed(160.0)) > 3.5);
    assert!(reach(TestRay::on_reversed(160.0 - step)) > 3.5);
    assert_eq!(reach(TestRay::on_reversed(160.0 + step)), 3.0);

    // Turned by the angle of delta CTs. 60 - 30 is the limit.
    assert_eq!(reach(at(60.0).turned_by(30.0)), open);
    assert_eq!(reach(at(59.0).turned_by(30.0)), 3.0);
    // 30.1 - 0.1 in doubles is 1.4e-15 degree beyond the limit: not
    // blocked.
    assert_close(reach(at(30.1).turned_by(0.1)), open, 1.0e-12);
    // 29.9 + 0.1 in doubles is 1.4e-15 degree inside the limit, less than
    // half a unit in the last place of 30 degrees: the angle rounds onto
    // the limit and is read as on it, the side that cannot make a setting
    // pass.
    assert_close(reach(at(29.9).turned_by(-0.1)), open, 1.0e-12);
    // Clearly inside, it is blocked.
    assert_eq!(reach(at(29.9).turned_by(-0.099_999_9)), 3.0);

    // Reversed and turned: -150.1 + 0.1 in doubles is 5.7e-15 degree
    // beyond the limit, -149.9 - 0.1 as much inside it. Reversed, the
    // rest of the angle is not below the last place of the direction of
    // the ray, and a ray that is not clear of a limit by more than that
    // rest is read as on it.
    assert!(reach(TestRay::on_reversed(-150.1).turned_by(-0.1)) > 6.5);
    assert!(reach(TestRay::on_reversed(-149.9).turned_by(0.1)) > 6.5);
    assert_eq!(
        reach(TestRay::on_reversed(-149.9).turned_by(0.100_000_1)),
        3.0
    );
    // With the limit one step of its own angle above 30 degrees (3.6e-15
    // degree), the double the angle of the ray rounds to, turned by half
    // a turn, is 30 degrees and lies below the limit; the ray itself, at
    // 30 degrees and 5.7e-15 more, lies beyond it and is not blocked.
    let above = 30.0 + 16.0 * f64::EPSILON;
    let c = built(&with_arc(mho(10.0, 2.0, 85.0), 3.0, above, -20.0));
    let beyond = c
        .ray_test(TestRay::on_reversed(-150.1).turned_by(-0.1))
        .unwrap();
    assert_close(beyond.reach, open, 1.0e-12);
    // As entered that double is the nearest to the angle of the ray, and
    // the two doubles are compared as they are: 29.9 + 0.1 rounds to 30
    // degrees, below this limit, and the ray, 1.4e-15 degree below 30
    // degrees, is blocked as it is in exact arithmetic.
    assert_eq!(c.ray_test(at(29.9).turned_by(-0.1)).unwrap().reach, 3.0);

    // The front of a region with a resistive reach is met at
    // `resistiveReach / cos(angle)` in every orientation: 4 / cos(20 deg).
    let c = built(&with_resistive(mho(10.0, 2.0, 85.0), 4.0, 30.0));
    let front = 4.256_711_089_903_648;
    assert_close(c.ray_test(at(20.0)).unwrap().reach, front, 1.0e-12);
    assert_close(
        c.ray_test(TestRay::on_reversed(-160.0)).unwrap().reach,
        front,
        1.0e-12,
    );
    assert_close(
        c.ray_test(TestRay::on_reversed(-130.0).turned_by(30.0))
            .unwrap()
            .reach,
        front,
        1.0e-12,
    );
}

#[test]
fn end_that_a_blinder_or_the_load_region_cuts_is_compared_at_its_outer_end() {
    // Architecture 12.2, "What double precision cannot tell": every
    // crossing is moved outward by the bound on its rounding, the end at
    // which a blinder or the front of the load region cuts the ray
    // included. A mho of 1 000 000 ohm at 85 degrees: the bound is 16
    // units in the last place of 1 000 000 ohm, 3.55e-9 ohm, whatever the
    // reach on the ray.
    let bound = 16.0 * f64::EPSILON * 1.0e6;
    let circle = mho(1.0e6, 0.0, 85.0);
    let cut_at_a_thousandth = [
        // Blinders upright, 0.001 ohm on either side, the ray along +R.
        (
            with_blinders(circle.clone(), 0.001, 90.0, BlinderMeasure::RAxisIntercept),
            0.0,
        ),
        // The load region beyond 0.001 ohm, the ray between its limits.
        (with_arc(circle.clone(), 0.001, 30.0, -30.0), 10.0),
        // The load region beyond R = 0.001 ohm, the ray along +R.
        (with_resistive(circle.clone(), 0.001, 30.0), 0.0),
    ];
    for (s, theta) in cut_at_a_thousandth {
        let c = built(&s);
        // A limit between the cut as computed and the cut with its bound:
        // not met, and the element operates at the limit.
        let cmp = c
            .compare_with_limit(at(theta), 0.001 + 0.5 * bound)
            .unwrap();
        assert_eq!(cmp.ray.reach, 0.001, "{s:?}");
        assert_eq!(cmp.ray.intervals, vec![[0.0, 0.001]]);
        assert_eq!(cmp.reach_compared, 0.001 + bound);
        assert!(!cmp.met && cmp.operates_at_limit, "{s:?} {cmp:?}");
        assert!(cmp.margin_percent < -1.0e-4, "{cmp:?}");
        // A limit beyond the bound is met, and the element does not
        // operate there.
        let cmp = c
            .compare_with_limit(at(theta), 0.001 + 3.0 * bound)
            .unwrap();
        assert!(cmp.met && !cmp.operates_at_limit, "{s:?} {cmp:?}");
    }
}

#[test]
fn ray_that_meets_nothing_is_compared_at_the_bound_of_a_crossing() {
    // Architecture 12.2: the reach is compared at the upper end of its
    // rounding also where the ray meets nothing and `rho_max` is 0. A
    // circle from 100 000 to 1 000 000 ohm along the line at 85 degrees
    // and the ray away from it: no interval, and a limit below the 16
    // units in the last place of 1 000 000 ohm is not met.
    let bound = 16.0 * f64::EPSILON * 1.0e6;
    let c = built(&mho_diameter(900_000.0, 100_000.0, 85.0));
    let cmp = c.compare_with_limit(at(-95.0), 0.5 * bound).unwrap();
    assert!(cmp.ray.intervals.is_empty() && cmp.ray.reach == 0.0);
    assert_eq!(cmp.reach_compared, bound);
    assert!(!cmp.met, "{cmp:?}");
    assert_eq!(cmp.margin_percent, -100.0);
    // No part of the ray is in the set the comparison is made on: the
    // element does not operate at the limit.
    assert!(!cmp.operates_at_limit, "{cmp:?}");
    let cmp = c.compare_with_limit(at(-95.0), 3.0 * bound).unwrap();
    assert!(cmp.met && !cmp.operates_at_limit, "{cmp:?}");
    assert_eq!(cmp.reach_compared, bound);

    // The same for a quadrilateral and a polygon that the ray misses.
    for s in [
        quad(1.0e6, 0.0, 10.0, 90.0),
        polygon(&[(-10.0, 0.0), (10.0, 0.0), (0.0, 1.0e6)]),
    ] {
        let c = built(&s);
        let bound = 16.0 * f64::EPSILON * c.extent;
        let cmp = c.compare_with_limit(at(-90.0), 0.5 * bound).unwrap();
        assert!(cmp.ray.intervals.is_empty(), "{s:?} {cmp:?}");
        assert!(!cmp.met && cmp.reach_compared >= bound, "{s:?} {cmp:?}");
        assert!(
            c.compare_with_limit(at(-90.0), 1.0e-3).unwrap().met,
            "{s:?}"
        );
    }
}

#[test]
fn limit_within_the_rounding_of_an_end_is_one_at_which_the_element_operates() {
    // Architecture 12.2 and 17.5: the comparison and `RxLoadPoint.operates`
    // read the set of distances with every crossing moved outward by the
    // bound on its rounding. A limit just beyond the end of an interval
    // as computed, within that bound, is not met, and the element
    // operates at it.
    //
    // The end of a part of the ray in a circle: a mho of 1 000 000 ohm at
    // 85 degrees and the ray 0.00001 degree from a right angle to it.
    // Exact reach 0.17453292519 ohm; the bound is 3.55e-9 ohm.
    let c = built(&mho(1.0e6, 0.0, 85.0));
    let bound = 16.0 * f64::EPSILON * 1.0e6;
    let reach = c.ray_test(at(-4.999_99)).unwrap().reach;
    assert_close(reach, 0.174_532_925_192_824_65, 0.1 * bound);
    let cmp = c
        .compare_with_limit(at(-4.999_99), reach + 0.5 * bound)
        .unwrap();
    assert_eq!(cmp.reach_compared, reach + bound);
    assert!(!cmp.met && cmp.operates_at_limit, "{cmp:?}");
    let cmp = c
        .compare_with_limit(at(-4.999_99), reach + 3.0 * bound)
        .unwrap();
    assert!(cmp.met && !cmp.operates_at_limit, "{cmp:?}");

    // The end at a side of a quadrilateral: sides upright, 0.001 ohm on
    // either side, 1000 ohm high, the ray along +R.
    let c = built(&quad(1000.0, 0.0, 0.001, 90.0));
    let bound = 16.0 * f64::EPSILON * c.extent;
    let cmp = c.compare_with_limit(at(0.0), 0.001 + 0.5 * bound).unwrap();
    assert_eq!(cmp.ray.reach, 0.001);
    assert_eq!(cmp.reach_compared, 0.001 + bound);
    assert!(!cmp.met && cmp.operates_at_limit, "{cmp:?}");
    let cmp = c.compare_with_limit(at(0.0), 0.001 + 3.0 * bound).unwrap();
    assert!(cmp.met && !cmp.operates_at_limit, "{cmp:?}");
}

#[test]
fn part_of_a_ray_that_only_rounding_cuts_off_counts_against_the_limit() {
    // A polygon of some 10 ohm that the ray at -14.4044 degrees leaves at
    // 3.0000 ohm and enters again through an edge it meets at 0.003
    // degrees. In exact arithmetic (80-digit decimals on the doubles) it
    // enters at 7.5777123669145 ohm; the kernel computes 7.5777123676426
    // ohm, 7e-10 ohm farther out.
    let points = [
        (-2.185_89, -0.471_035),
        (2.656_93, -1.714_86),
        (3.154_46, 0.222_271),
        (4.842_82, -1.243_82),
        (8.717_08, -2.238_88),
        (9.463_37, 0.666_813),
        (-1.190_83, 3.403_22),
    ];
    let theta = -14.404_4;
    let t = ray(&polygon(&points), theta);
    assert_intervals(
        &t.intervals,
        &[
            (0.0, 3.000_003_152_291),
            (7.577_712_367_642_6, 9.000_003_743_376),
        ],
        1.0e-12,
    );
    // A load region that begins at 7.577712367 ohm, between the two: in
    // exact arithmetic the element operates from 7.5777123669145 ohm to
    // that front, and its reach is 7.577712367 ohm. As computed, the
    // second part of the ray begins beyond the front and is dropped: the
    // reach is 3.0000 ohm, and a limit of 5 ohm was met with a margin of
    // +40 %. The comparison is made on the set with every crossing moved
    // outward by the bound on its rounding, in which the entry lies
    // before the front.
    let c = built(&with_arc(polygon(&points), 7.577_712_367, 90.0, -90.0));
    let t = c.ray_test(at(theta)).unwrap();
    assert_intervals(&t.intervals, &[(0.0, 3.000_003_152_291)], 1.0e-12);
    for limit in [5.0, 7.5, 7.577_712_367] {
        let cmp = c.compare_with_limit(at(theta), limit).unwrap();
        assert!(!cmp.met, "limit {limit}: {cmp:?}");
        assert!(cmp.reach_compared >= 7.577_712_367, "{cmp:?}");
    }
    // Nothing lies beyond the front: a limit beyond it is met.
    let cmp = c.compare_with_limit(at(theta), 7.6).unwrap();
    assert!(cmp.met, "{cmp:?}");
    assert_close(
        cmp.margin_percent,
        100.0 * (7.6 - 7.577_712_367) / 7.6,
        1.0e-9,
    );
    // The element may operate at a limit on the front, and does not at a
    // limit between the two parts.
    assert!(
        c.compare_with_limit(at(theta), 7.577_712_367)
            .unwrap()
            .operates_at_limit
    );
    assert!(
        !c.compare_with_limit(at(theta), 5.0)
            .unwrap()
            .operates_at_limit
    );
}

#[test]
fn ray_through_a_corner_of_a_convex_polygon_has_one_interval() {
    // Architecture 12.2 step 1: where the ray leaves a convex polygon
    // through a corner there is one interval. The corner and the crossing
    // of the edge that ends there are computed a few units in the last
    // place apart ([0, 9.638464608017191] and the point 9.638464608017193
    // for the first polygon); two intervals that the rounding of their
    // ends cannot tell apart are one. The angles are those of the corners
    // (own calculation, atan2 in Python).
    for (points, theta, corner) in [
        (
            [(4.3, 5.1), (-1.7, 4.9), (-4.9, -8.3), (2.2, -6.8)],
            -120.555_964_275_507_76,
            (-4.9, -8.3),
        ),
        (
            [(2.8, 4.4), (-1.4, 6.0), (-3.1, -7.4), (2.9, -2.0)],
            103.134_022_306_396_33,
            (-1.4, 6.0),
        ),
        (
            [(2.8, 4.4), (-1.4, 6.0), (-3.1, -7.4), (2.9, -2.0)],
            -112.729_732_079_944_7,
            (-3.1, -7.4),
        ),
        (
            [(6.4, 2.3), (-8.3, 7.4), (-3.1, -3.2), (6.7, -2.8)],
            138.280_880_772_609_4,
            (-8.3, 7.4),
        ),
    ] {
        let t = ray(&polygon(&points), theta);
        let distance = Point::new(corner.0, corner.1).norm();
        assert_eq!(t.intervals.len(), 1, "{points:?}: {t:?}");
        assert_eq!(t.intervals[0][0], 0.0);
        assert_close(t.reach, distance, 4.0 * f64::EPSILON * distance);
    }
    // The edge beyond the corner can lie at a small angle to the ray: the
    // crossing with it is then computed farther from the corner, as far as
    // the rounding of a crossing at that angle goes, and is still the
    // same point. Corner (-0.287989, -0.31757), next edge at 5 degrees to
    // the ray: [0, 0.42870545718593084] and the point 0.4287054571859332,
    // 2.4e-15 apart where 16 units in the last place are 1.5e-15. The
    // triangle after it: 4.4e-14 apart at 1.9 degrees. The last one, with
    // a conversion factor, has its corner where two edges meet at 1.0 and
    // 3.2 degrees to the ray: [0, 6.413265760143902] and the point
    // 6.41326576014406, 1.6e-13 apart, seven times those 16 units.
    for (points, factor, theta, corner) in [
        (
            &[
                (0.428_15, 0.021_836_4),
                (0.424_717, 0.058_343_8),
                (0.226_507, 0.363_983),
                (-0.287_989, -0.317_57),
                (-0.010_045_4, -0.428_588),
            ][..],
            1.0,
            -132.203_376_936_943_47,
            (-0.287_989, -0.317_57),
        ),
        (
            &[
                (1.632_97, -11.263_1),
                (6.010_45, -9.264_03),
                (-2.630_89, 11.487_9),
            ][..],
            1.0,
            102.899_098_024_289_24,
            (-2.630_89, 11.487_9),
        ),
        (
            &[
                (0.080_958_7, 0.084_401_7),
                (-0.085_763, -0.083_499_2),
                (0.088_617_9, 0.068_049_1),
            ][..],
            53.579_1,
            -135.766_257_632_504_85,
            (-0.085_763, -0.083_499_2),
        ),
    ] {
        let c = characteristic(&polygon(points), factor).unwrap();
        let t = c.ray_test(at(theta)).unwrap();
        let distance = factor * Point::new(corner.0, corner.1).norm();
        assert_eq!(t.intervals.len(), 1, "{points:?}: {t:?}");
        assert_eq!(t.intervals[0][0], 0.0);
        assert_close(t.reach, distance, 1.0e-13 * distance);
    }
    // Intervals that are apart stay apart: the tooth of
    // `ray_through_a_corner_of_a_polygon`, whose tip the ray touches 3 ohm
    // beyond the body, and a gap of a millionth of the size of the shape.
    let t = ray(&polygon(&TOOTH), 0.0);
    assert_eq!(t.intervals, vec![[0.0, 2.0], [5.0, 5.0]]);
    let notched = polygon(&[
        (-1.0, -1.0),
        (10.0, -1.0),
        (10.0, 1.0),
        (5.000_005, 1.0),
        (5.000_005, -0.5),
        (5.0, -0.5),
        (5.0, 1.0),
        (-1.0, 1.0),
    ]);
    let t = ray(&notched, 0.0);
    assert_intervals(&t.intervals, &[(0.0, 5.0), (5.000_005, 10.0)], 1.0e-12);
}

#[test]
fn export_question_is_the_same_with_every_factor_the_kernel_accepts() {
    // Whether an element operates for exported power when it is reversed
    // is a property of the shape and not of the ratios of the plant. A
    // circle wholly behind the relay (diameter 2, from 6 to 4 behind the
    // origin on the line at 70 degrees) does; the kernel formed a length
    // to the fourth power on the way, which left double precision for a
    // factor below 1e-81 or above 1e76 and turned the answer to "no".
    // Every factor the kernel accepts gives the answer of the factor 1.
    let behind = [
        mho_diameter(2.0, -6.0, 70.0),
        lens_diameter(2.0, -6.0, 70.0, 60.0),
        lens_diameter(2.0, -6.0, 70.0, 120.0),
        polygon(&[(-1.0, -1.0), (-3.0, -1.0), (-2.0, -4.0)]),
        quad(1.0, 3.0, 2.0, 80.0),
    ];
    let ahead = [
        mho_diameter(2.0, 4.0, 70.0),
        lens_diameter(2.0, 4.0, 70.0, 60.0),
        polygon(&[(1.0, 1.0), (3.0, 1.0), (2.0, 4.0)]),
    ];
    let mut accepted = 0;
    // Every power of ten that is a double greater than zero.
    for exponent in -323..=308 {
        let factor: f64 = format!("1e{exponent}").parse().unwrap();
        for (shapes, expected) in [(&behind[..], true), (&ahead[..], false)] {
            for s in shapes {
                assert_eq!(built(s).operates_for_export_when_reversed(), expected);
                match characteristic(s, factor) {
                    Ok(c) => {
                        accepted += 1;
                        assert_eq!(
                            c.operates_for_export_when_reversed(),
                            expected,
                            "factor {factor:e}, {s:?}"
                        );
                    }
                    Err(DistanceError::Argument { argument, problem }) => {
                        assert_eq!(argument, Argument::Factor, "factor {factor:e}");
                        assert_eq!(problem, ArgumentProblem::NotRepresentable);
                        assert!(!(1.0e-50..=1.0e50).contains(&factor), "{factor:e}");
                    }
                    Err(other) => panic!("factor {factor:e}: {other:?}"),
                }
            }
        }
    }
    // The factors from 1e-50 to 1e50, eight shapes each.
    assert_eq!(accepted, 101 * 8);
    // The circle behind the relay is reached along the ray at 250 degrees
    // at the ends of the range too: 6 ohm times the factor.
    for factor in [1.0e-50, 1.0e50] {
        let c = characteristic(&behind[0], factor).unwrap();
        assert_close(c.ray_test(at(250.0)).unwrap().reach / factor, 6.0, 1.0e-12);
    }
}

#[test]
fn polygon_rule_is_decided_on_the_points_as_entered_whatever_the_factor() {
    // Architecture 19.3 item 4 is a rule on the polygon as it is entered.
    // The corner (0.2, 0.6) lies on the edge from (0, 0) to (0.3, 0.9) as
    // entered; as doubles it lies 1e-17 ohm beside it, on one side with
    // one factor to primary ohms and on the other with another, and the
    // same polygon was built with the factors 1, 0.1 and 0.04, refused as
    // touching with 25 and as crossing with others. The side of an edge
    // on which a corner lies is now decided on the entered points with
    // the bound of the area (architecture 12.2).
    let factors = [
        1.0,
        0.1,
        0.04,
        25.0,
        7.0,
        20.0 / 3.0,
        137.035_999,
        1.0e-50,
        1.0e50,
    ];
    let touching: [&[(f64, f64)]; 4] = [
        &[(0.0, 0.0), (0.3, 0.9), (1.0, 0.0), (0.2, 0.6)],
        &[
            (0.125, 0.175),
            (0.125, 0.075),
            (-0.075, 0.275),
            (0.225, -0.025),
        ],
        &[
            (1.0, -3.3),
            (8.2, 12.0),
            (10.0, 10.5),
            (1.8, -1.6),
            (5.9, -5.0),
        ],
        // The first of them 1000 ohm away from the origin.
        &[
            (1000.0, 1000.0),
            (1000.3, 1000.9),
            (1001.0, 1000.0),
            (1000.2, 1000.6),
        ],
    ];
    for points in touching {
        for factor in factors {
            assert_eq!(
                invalid_reason_with(&polygon(points), factor, DistanceField::Polygon),
                Some(InvalidReason::PolygonEdgesTouch {
                    first_edge: 0,
                    second_edge: 2
                }),
                "{points:?} with the factor {factor:e}"
            );
        }
    }
    // A polygon whose corners are clear of its edges is built with every
    // factor, and its corners are the entered ones times the factor.
    let simple = [
        (0.0, 0.0),
        (0.7, 0.0),
        (0.7, 0.7),
        (0.1, 0.3),
        (0.3, 0.9),
        (0.0, 0.9),
    ];
    for factor in factors {
        let c = characteristic(&polygon(&simple), factor)
            .unwrap_or_else(|e| panic!("factor {factor:e}: {e:?}"));
        let Shape::Polygon(corners) = &c.shape else {
            panic!("no polygon");
        };
        assert_eq!(corners.len(), 6);
        for (corner, entered) in corners.iter().zip(simple) {
            assert_eq!(
                (corner.r, corner.x),
                (entered.0 * factor, entered.1 * factor)
            );
        }
    }
    // The edges of the reason are counted by the points as entered, also
    // where a point is entered twice: the corner (0.2, 0.6) is the point 4.
    assert_eq!(
        invalid_reason(
            &polygon(&[(0.0, 0.0), (0.3, 0.9), (0.3, 0.9), (1.0, 0.0), (0.2, 0.6)]),
            DistanceField::Polygon
        ),
        Some(InvalidReason::PolygonEdgesTouch {
            first_edge: 0,
            second_edge: 3
        })
    );
    // Edges on one line that do not reach each other do not touch: a
    // comb whose two teeth end on the line X = 2.
    let comb = [
        (0.0, 0.0),
        (5.0, 0.0),
        (5.0, 2.0),
        (4.0, 2.0),
        (4.0, 1.0),
        (1.0, 1.0),
        (1.0, 2.0),
        (0.0, 2.0),
    ];
    for factor in factors {
        assert!(
            characteristic(&polygon(&comb), factor).is_ok(),
            "{factor:e}"
        );
    }
    // Coordinates whose products leave double precision when they are
    // multiplied by the smallest factor (4e-190 ohm, 1.6e-379 square ohm):
    // no area is left, and the polygon is refused.
    let tiny = [(0.0, 0.0), (4.0e-140, 0.0), (0.0, 4.0e-140)];
    assert!(characteristic(&polygon(&tiny), 1.0).is_ok());
    assert_eq!(
        invalid_reason_with(&polygon(&tiny), 1.0e-50, DistanceField::Polygon),
        Some(InvalidReason::PolygonHasNoArea)
    );
}

#[test]
fn area_that_cannot_be_told_from_zero_is_bounded_by_n_plus_1_units() {
    // Architecture 12.2: the area counts as none when its magnitude is at
    // most (n + 1) units in the last place of the sum of the magnitudes
    // of its products. The triangle (0.1, 0.3), (0.2, x), (0.3, 0.9) in
    // the operations of the kernel (own calculation in Python, the same
    // doubles): with x = 0.600000000000003 the area is 3.88 units of that
    // sum and with x = 0.6000000000000031 it is 4.03 units; n + 1 = 4.
    let triangle = |x: f64| polygon(&[(0.1, 0.3), (0.2, x), (0.3, 0.9)]);
    for x in [0.6, 0.600_000_000_000_002_5, 0.600_000_000_000_003] {
        assert_eq!(
            invalid_reason(&triangle(x), DistanceField::Polygon),
            Some(InvalidReason::PolygonHasNoArea),
            "{x}"
        );
    }
    for x in [0.600_000_000_000_003_1, 0.600_000_000_000_005, 0.61] {
        assert!(characteristic(&triangle(x), 1.0).is_ok(), "{x}");
    }
}

#[test]
fn max_reach_at_mta_is_none_where_the_reverse_reach_equals_a_limit() {
    // Architecture 12.2, case 3 at zero: mho 6 ohm with a reverse reach of
    // 7.5 ohm at 85 degrees. On the ray at 265 degrees (d = 180 degrees) a
    // limit of 7.5 ohm gives z + o cos d = 0: the reverse reach alone
    // reaches the limit and no forward reach meets it, whatever the other
    // ray would allow (20 ohm at 85 degrees: the formula gives 20).
    let c = built(&mho(6.0, 7.5, 85.0));
    assert_eq!(
        c.max_reach_at_mta(&[on_ray(265.0, 7.5), on_ray(85.0, 20.0)])
            .unwrap(),
        None
    );
    assert_eq!(
        c.max_reach_at_mta(&[on_ray(85.0, 20.0), on_ray(265.0, 7.5)])
            .unwrap(),
        None
    );
    // The comparison agrees: the reach along that ray equals the limit.
    let cmp = c.compare_with_limit(at(265.0), 7.5).unwrap();
    assert!(!cmp.met);
    assert_eq!(cmp.margin_percent, 0.0);
    // A limit above the reverse reach on that ray sets no bound, and the
    // other ray gives its value.
    assert_eq!(
        c.max_reach_at_mta(&[on_ray(265.0, 7.6), on_ray(85.0, 20.0)])
            .unwrap(),
        Some(20.0)
    );
}

#[test]
fn ray_at_the_very_end_of_the_tangent_rounding_meets_the_circle() {
    // A ray along the unit vector e of the axis and a circle
    // |P|^2 + across (w . P) + c <= 0 with w at a right angle to e: twice
    // the distance of the centre from the line of the ray is k = across,
    // and the ray meets the circle when g - k + rounding is not below 0,
    // rounding being 10 units in the last place of |along| + |across|
    // (the tangent question of architecture 12.2). With across = 1 and
    // g = 1 - 10 units the sum is exactly 0: the ray meets the circle, in
    // the one point at the distance 0 that the roots of this form give.
    use super::geom::Disc;
    let e = Point::new(1.0, 0.0);
    let at_the_end = Disc::new(1.0, 0.0, 1.0, 0.25, 1.0 - 10.0 * f64::EPSILON, e);
    assert_eq!(at_the_end.on_ray(0.0, 1.0), Some((0.0, 0.0)));
    // Half a unit less and it does not.
    let beyond = Disc::new(1.0, 0.0, 1.0, 0.25, 1.0 - 10.5 * f64::EPSILON, e);
    assert_eq!(beyond.on_ray(0.0, 1.0), None);
}

// ---------------------------------------------------------------------------
// A load region up to the X axis
// ---------------------------------------------------------------------------

#[test]
fn load_region_up_to_90_degrees() {
    // The catalogue admits a `positiveAngleDeg` and an `angleDeg` above 0
    // and up to 90 degrees (architecture 19.3 item 10): 90 degrees is a
    // setting of relays, and the region then takes the rays below the
    // +X axis, which is not part of it. Mho 8 ohm with 6 ohm reverse
    // offset at 85 degrees reaches the positive root of
    // rho^2 - 2 cos(85 - theta) rho - 48 = 0: 7.995652096812457 ohm at 90
    // degrees (own calculation, 50 digits).
    let s = with_arc(mho(8.0, 6.0, 85.0), 2.0, 90.0, -30.0);
    for theta in [89.999, 45.0, 0.0, -29.999] {
        assert_eq!(ray(&s, theta).reach, 2.0, "theta {theta}");
    }
    for theta in [90.0, 90.001, 180.0, -30.0, -30.001] {
        assert!(ray(&s, theta).reach > 2.0, "theta {theta}");
    }
    assert_close(ray(&s, 90.0).reach, 7.995_652_096_812_457, 1.0e-12);
    // From -90 to 90 degrees the region is everything to the right of the
    // X axis beyond the arc.
    let s = with_arc(mho(8.0, 6.0, 85.0), 2.0, 90.0, -90.0);
    for theta in [89.999, 0.0, -89.999] {
        assert_eq!(ray(&s, theta).reach, 2.0, "theta {theta}");
    }
    assert_close(ray(&s, 90.0).reach, 7.995_652_096_812_457, 1.0e-12);
    assert_close(ray(&s, -90.0).reach, 6.003_262_700_628_966, 1.0e-12);
    let c = built(&s);
    assert_finite_plot(&c.plot(c.plot_clip_radius(&[]).unwrap()).unwrap());

    // The resistive reach with an angle of 90 degrees: the region is
    // R > 3 ohm, whatever X. A ray leaves the operating region where it
    // crosses that line, at 3 / cos(theta): 3 ohm at 0 degrees, 6 ohm at
    // 60 degrees; at 80 degrees the line lies at 17.3 ohm, beyond the
    // circle (7.995652096812457 ohm), and the rays along the X axis are
    // not blocked anywhere.
    let s = with_resistive(mho(8.0, 6.0, 85.0), 3.0, 90.0);
    assert_eq!(ray(&s, 0.0).reach, 3.0);
    assert_close(ray(&s, 60.0).reach, 6.0, 1.0e-12);
    assert_close(ray(&s, -60.0).reach, 6.0, 1.0e-12);
    assert_close(ray(&s, 80.0).reach, 7.995_652_096_812_457, 1.0e-12);
    assert_close(ray(&s, 90.0).reach, 7.995_652_096_812_457, 1.0e-12);
    assert_close(ray(&s, -90.0).reach, 6.003_262_700_628_966, 1.0e-12);
    // The plot: the near boundary is the line R = 3 ohm from one end of
    // the clip circle to the other, and nothing in it is infinite.
    let c = built(&s);
    let clip = c.plot_clip_radius(&[]).unwrap();
    let plot = c.plot(clip).unwrap();
    assert_finite_plot(&plot);
    assert_eq!(plot.load_encroachment.len(), 1);
    let line = &plot.load_encroachment[0].points;
    assert_eq!(line.len(), 2);
    for p in line {
        assert_eq!(p.r, 3.0);
        assert_close(p.norm(), clip, 1.0e-12);
    }
    // No point of the operating region lies beyond the line.
    for outline in &plot.operating_region {
        for p in &outline.points {
            assert!(p.r <= 3.0 + 1.0e-9, "{p:?}");
        }
    }
    // Above 90 degrees the setting is outside its range.
    for (settings, field) in [
        (
            with_arc(mho(8.0, 6.0, 85.0), 2.0, 90.000_000_000_001, -30.0),
            DistanceField::LoadEncroachmentPositiveAngleDeg,
        ),
        (
            with_resistive(mho(8.0, 6.0, 85.0), 3.0, 90.000_000_000_001),
            DistanceField::LoadEncroachmentAngleDeg,
        ),
    ] {
        assert_eq!(
            invalid_reason(&settings, field),
            out_of(0.0, false, 90.0, true)
        );
    }
}
