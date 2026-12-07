//! Tests of the distance kernel.
//!
//! Expected numbers were computed before the code was run, by means that do
//! not share code with the kernel:
//! - the worked examples of the standard from `spec/examples/S1..S4.json`
//!   (the full-precision recomputation of each step);
//! - closed forms worked out by hand and stated at the test;
//! - a reference written in Python directly from the sentences of
//!   architecture 12.1 (membership by the comparator angle with complex
//!   numbers, lines by their R-axis intercepts), scanned along the ray at
//!   200 000 steps with every transition refined by bisection; its results
//!   are the constants marked "reference";
//! - a brute-force scan in this file, at steps of 1e-6 ohm, of a membership
//!   function (`as_written`) that is also written from the sentences of
//!   architecture 12.1 and uses nothing of the kernel.

use super::*;
use crate::model::{
    BlinderMeasure, Blinders, DistanceSettings, DistanceShape, ImpedancePoint, LoadEncroachment,
    OffsetForm,
};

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

fn with_blinders(mut s: DistanceSettings, reach: f64, angle: f64, measure: BlinderMeasure) -> DistanceSettings {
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

fn built(s: &DistanceSettings) -> Characteristic {
    characteristic(s).expect("the settings of this test are complete and valid")
}

fn ray(s: &DistanceSettings, theta: f64) -> RayTest {
    built(s).ray_test(theta).expect("finite angle")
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
    ((zf * m.cos(), zf * m.sin()), (zr * m.cos(), zr * m.sin()))
}

/// R of the line inclined at `angle_deg` through `(intercept, 0)` at the
/// height `x`.
fn line_r(intercept: f64, angle_deg: f64, x: f64) -> f64 {
    if angle_deg == 90.0 {
        intercept
    } else {
        intercept + x / angle_deg.to_radians().tan()
    }
}

fn as_written(s: &DistanceSettings, r: f64, x: f64) -> bool {
    let in_shape = match s.shape {
        DistanceShape::Mho => {
            // Inside the circle whose diameter runs from Z_R to Z_F.
            let (f, b) = ends(s);
            let (cr, cx) = ((f.0 + b.0) / 2.0, (f.1 + b.1) / 2.0);
            let radius = (f.0 - b.0).hypot(f.1 - b.1) / 2.0;
            (r - cr).hypot(x - cx) < radius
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
                im.atan2(re).to_degrees().abs() < s.comparator_angle_deg.unwrap()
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
                    b.resistive_reach.unwrap() / angle.to_radians().sin()
                }
            };
            line_r(-intercept, angle, x) < r && r < line_r(intercept, angle, x)
        }
    };
    let arg = x.atan2(r).to_degrees();
    let in_load_region = match &s.load_encroachment {
        None => false,
        Some(LoadEncroachment::ImpedanceArc {
            reach,
            positive_angle_deg,
            negative_angle_deg,
        }) => {
            r.hypot(x) > reach.unwrap()
                && negative_angle_deg.unwrap() <= arg
                && arg <= positive_angle_deg.unwrap()
        }
        Some(LoadEncroachment::ResistiveReach {
            resistive_reach,
            angle_deg,
        }) => r > resistive_reach.unwrap() && arg.abs() <= angle_deg.unwrap(),
    };
    in_shape && between_blinders && !in_load_region
}

/// Operating intervals on the ray at `theta` from a scan of `as_written` at
/// steps of `step` ohm from 0 to `to`. An interval that starts at the first
/// sample is reported from 0.
fn scan(s: &DistanceSettings, theta: f64, to: f64, step: f64) -> Vec<(f64, f64)> {
    let (sin, cos) = theta.to_radians().sin_cos();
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
    let t = c.ray_test(theta).unwrap();
    let scanned = scan(s, theta, c.extent() * 1.05 + 0.01, STEP);
    assert_intervals(&t.intervals, &scanned, STEP * 1.000_001);
    assert!(t.touch_points.is_empty(), "touch points {:?}", t.touch_points);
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
        let c = built(&mho(1.0, 0.0, 85.0));
        match c.max_reach_at_mta(theta, z).unwrap() {
            MaxReachAtMta::Reach {
                reach,
                reverse_reach,
                delta_deg,
            } => {
                // The file gives 12 significant digits.
                assert_close(reach, z_max, 1.0e-10 * z_max);
                assert_eq!(reverse_reach, 0.0, "{id}");
                assert_close(delta_deg, 85.0 - theta, 1.0e-12);
            }
            other => panic!("{id}: {other:?}"),
        }
    }
}

#[test]
fn worked_examples_reach_just_below_passes_just_above_fails() {
    for (id, z, theta, z_max) in WORKED_EXAMPLES {
        for (factor, expect_met) in [(0.999, true), (1.001, false)] {
            let reach = z_max * factor;
            let c = built(&mho(reach, 0.0, 85.0));
            let cmp = c.compare_with_limit(theta, z).unwrap();
            assert_eq!(cmp.met, expect_met, "{id} at {factor} of the limit");
            // rho_max = reach x cos(MTA - theta) = factor x z
            assert_close(cmp.ray.reach, factor * z, 1.0e-9 * z);
            assert_intervals(&cmp.ray.intervals, &[(0.0, factor * z)], 1.0e-9 * z);
            // margin = 100 (z - rho_max) / z = 100 (1 - factor)
            assert_close(cmp.margin_percent, 100.0 * (1.0 - factor), 1.0e-7);
            assert_eq!(cmp.operates_at_limit, !expect_met, "{id}");
            // A plain mho is not reshaped when it meets the limit.
            let reshaped = c.reshaped_comparison(theta, z).unwrap();
            assert_eq!(reshaped.reshaped, !expect_met, "{id}");
            assert_close(
                reshaped.plain_mho.unwrap().reach_at_load_angle,
                cmp.ray.reach,
                1.0e-12 * z,
            );
        }
    }
}

#[test]
fn option_1a_example_printed_values() {
    // Option 1a as printed: 6.9873 ohm at 58.7 deg, MTA 85 deg,
    // cos(26.3 deg) = 0.896486, reach limit 7.794 from the printed operands
    // (the standard prints 7.793 from unrounded operands).
    let c = built(&mho(7.0, 0.0, 85.0));
    let MaxReachAtMta::Reach { reach, .. } = c.max_reach_at_mta(58.7, 6.9873).unwrap() else {
        panic!("a reach is expected");
    };
    assert_close(reach, 6.9873 / (26.3_f64).to_radians().cos(), 1.0e-12);
    assert_close(reach, 7.794, 5.0e-4);
    // A relay set to 7.0 ohm at 85 deg reaches 7.0 x cos(26.3 deg) =
    // 7.0 x 0.896486430383 = 6.275405012684 ohm along the load ray; the
    // margin is 100 x (6.9873 - 6.275405) / 6.9873 = 10.188413 %.
    let cmp = c.compare_with_limit(58.7, 6.9873).unwrap();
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
            let t = c.ray_test(theta).unwrap();
            // rho_max = reach x cos(MTA - theta), 0 when the cosine is not
            // positive (architecture 12.2).
            let expected = (reach * (mta - theta).to_radians().cos()).max(0.0);
            assert_close(t.reach, expected, 1.0e-12 * reach);
            if expected > 1.0e-9 * reach {
                assert_intervals(&t.intervals, &[(0.0, expected)], 1.0e-12 * reach);
                assert_eq!(t.intervals[0][0], 0.0);
            } else {
                assert!(t.intervals.is_empty(), "theta {theta}: {:?}", t.intervals);
            }
            assert!(t.touch_points.is_empty());
            assert_eq!(t.shape_intervals, t.intervals);
            assert_eq!(t.blinder_exit, None);
            assert_eq!(t.load_region_from, None);
            theta += 0.25;
        }
    }
}

#[test]
fn offset_mho_matches_closed_form() {
    // Circle on the diameter from -o to F along MTA; the ray at d = MTA -
    // theta leaves it at the positive root of
    // rho^2 - rho (F - o) cos d - F o = 0.
    for (f, o, mta) in [(8.3, 2.5, 85.0), (20.0, 8.0, 85.0), (6.0, 7.5, 85.0), (10.0, 0.01, 30.0)] {
        let c = built(&mho(f, o, mta));
        let mut theta = -180.0;
        while theta < 180.0 {
            let b = (f - o) * (mta - theta).to_radians().cos();
            let expected = 0.5 * (b + (b * b + 4.0 * f * o).sqrt());
            let t = c.ray_test(theta).unwrap();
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
    assert_close(ray(&mho(20.0, 8.0, 85.0), 58.7 + 180.0).reach, 8.366_362_975_929, 1.0e-11);
    // "with reach 8.3 ohm and MTA 85 degrees a reverse offset of 2.5 ohm
    // reaches 7.845 ohm along the ray at 58.7 degrees, the same element
    // without offset 7.441 ohm". Reference: 7.844714403762, 7.440837372183.
    assert_close(ray(&mho(8.3, 2.5, 85.0), 58.7).reach, 7.844_714_403_762, 1.0e-11);
    assert_close(ray(&mho(8.3, 0.0, 85.0), 58.7).reach, 7.440_837_372_183, 1.0e-11);
    // Fixture v07: reach 6, offset 7.5, MTA 85 at 58.7 degrees: 6.069 as
    // entered, 7.414 reversed. Reference: 6.069450545118, 7.414180190693.
    assert_close(ray(&mho(6.0, 7.5, 85.0), 58.7).reach, 6.069_450_545_118, 1.0e-11);
    assert_close(ray(&mho(6.0, 7.5, 85.0), 238.7).reach, 7.414_180_190_693, 1.0e-11);
}

#[test]
fn both_offset_forms_of_the_same_circle_agree() {
    // Values that are exact in binary: the two forms give the same bits.
    let forward = built(&mho(8.25, 2.5, 85.0));
    let diameter = built(&mho_diameter(10.75, -2.5, 85.0));
    assert_eq!(forward.shape(), diameter.shape());
    let mut theta = -180.0;
    while theta <= 180.0 {
        assert_eq!(forward.ray_test(theta).unwrap(), diameter.ray_test(theta).unwrap());
        theta += 7.3;
    }
    // Values that are not exact in binary (10.8 - 2.5 is not 8.3 to the last
    // bit): equal to rounding.
    let forward = built(&mho(8.3, 2.5, 85.0));
    let diameter = built(&mho_diameter(10.8, -2.5, 85.0));
    let mut theta = -180.0;
    while theta <= 180.0 {
        let (a, b) = (forward.ray_test(theta).unwrap(), diameter.ray_test(theta).unwrap());
        assert_close(a.reach, b.reach, 1.0e-13 * 10.8);
        assert_eq!(a.intervals.len(), b.intervals.len());
        theta += 7.3;
    }
    // The same for a lens.
    let forward = built(&lens(8.25, 2.5, 75.0, 70.0));
    let diameter = built(&lens_diameter(10.75, -2.5, 75.0, 70.0));
    let mut theta = -180.0;
    while theta <= 180.0 {
        assert_eq!(forward.ray_test(theta).unwrap(), diameter.ray_test(theta).unwrap());
        theta += 7.3;
    }
}

#[test]
fn mho_geometry_is_reported() {
    let c = built(&mho(8.3, 2.5, 85.0));
    let ShapeGeometry::Mho {
        mta_deg,
        forward_reach,
        reverse_reach,
        center,
        radius,
        contains_origin,
    } = c.shape().clone()
    else {
        panic!("mho expected");
    };
    assert_eq!((mta_deg, forward_reach, reverse_reach), (85.0, 8.3, 2.5));
    // centre at (8.3 - 2.5) / 2 = 2.9 along 85 degrees, radius 5.4
    assert_close(center.r, 2.9 * 85.0_f64.to_radians().cos(), 1.0e-14);
    assert_close(center.x, 2.9 * 85.0_f64.to_radians().sin(), 1.0e-14);
    assert_close(radius, 5.4, 1.0e-14);
    assert!(contains_origin);
    assert_close(c.extent(), 8.3, 1.0e-14);
    assert_eq!(c.forward_reach(), Some(8.3));
    assert!(!c.is_cut());

    // diameterAndOffset with a positive offset: the circle from 2 to 8 does
    // not contain the origin.
    let c = built(&mho_diameter(6.0, 2.0, 80.0));
    let ShapeGeometry::Mho {
        forward_reach,
        reverse_reach,
        contains_origin,
        radius,
        ..
    } = c.shape().clone()
    else {
        panic!("mho expected");
    };
    assert_eq!((forward_reach, reverse_reach, radius), (8.0, -2.0, 3.0));
    assert!(!contains_origin);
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
        let (a, b) = (circle.ray_test(theta).unwrap(), lens_90.ray_test(theta).unwrap());
        assert_eq!(a.intervals, b.intervals);
        theta += 3.1;
    }
    let ShapeGeometry::Lens { kind, arc_radius, .. } = lens_90.shape().clone() else {
        panic!("lens expected");
    };
    assert_eq!(kind, LensKind::Circle);
    assert_close(arc_radius, 6.0, 1.0e-14);
}

#[test]
fn lens_geometry_is_reported() {
    // Chord 12, comparator 60 degrees: radius 12 / (2 sin 60) = 6.92820323,
    // centres at 6 cot 60 = 3.46410162 either side of the middle of the
    // chord (4 ohm along 75 degrees), perpendicular to it.
    let c = built(&lens(10.0, 2.0, 75.0, 60.0));
    let ShapeGeometry::Lens {
        kind,
        arc_centers,
        arc_radius,
        forward_reach,
        reverse_reach,
        ..
    } = c.shape().clone()
    else {
        panic!("lens expected");
    };
    assert_eq!(kind, LensKind::Lens);
    assert_eq!((forward_reach, reverse_reach), (10.0, 2.0));
    assert_close(arc_radius, 6.928_203_230_275_509, 1.0e-13);
    let (sin, cos) = 75.0_f64.to_radians().sin_cos();
    let middle = (4.0 * cos, 4.0 * sin);
    let d = 3.464_101_615_137_754;
    let mut expected = [
        (middle.0 - d * sin, middle.1 + d * cos),
        (middle.0 + d * sin, middle.1 - d * cos),
    ];
    let mut actual = [(arc_centers[0].r, arc_centers[0].x), (arc_centers[1].r, arc_centers[1].x)];
    expected.sort_by(|a, b| a.0.total_cmp(&b.0));
    actual.sort_by(|a, b| a.0.total_cmp(&b.0));
    for (a, e) in actual.iter().zip(&expected) {
        assert_close(a.0, e.0, 1.0e-12);
        assert_close(a.1, e.1, 1.0e-12);
    }
    let ShapeGeometry::Lens { kind, .. } = built(&lens(10.0, 2.0, 75.0, 120.0)).shape().clone() else {
        panic!("lens expected");
    };
    assert_eq!(kind, LensKind::Tomato);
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

#[test]
fn lens_through_the_origin_matches_closed_form() {
    // With Z_R at the origin the boundary arg((Z_F - Z) / Z) = +-a gives,
    // for a ray at the angle d from the MTA,
    //   rho = F sin(a - |d|) / sin(a)   for |d| < a, no operation otherwise
    // (a = 90 degrees: F cos d).
    let f = 10.0;
    for comparator in [1.0e-6, 0.01, 5.0, 45.0, 60.0, 89.999, 90.0, 90.001, 120.0, 175.0, 179.999_999] {
        let c = built(&lens(f, 0.0, 75.0, comparator));
        for fraction in [-0.999, -0.75, -0.5, -0.1, 0.0, 0.3, 0.5, 0.9, 0.999] {
            let d: f64 = fraction * comparator;
            let expected = f * (comparator - d.abs()).to_radians().sin() / comparator.to_radians().sin();
            let t = c.ray_test(75.0 + d).unwrap();
            // d(rho)/d(theta) = F cos(a - |d|) / sin(a), at most F / sin(a).
            // The angle 75 + d is rounded to 1.4e-14 degree (2.5e-16 rad)
            // and the direction of the ray to about as much again, which
            // shows when the comparator angle is within 1e-6 degree of 0
            // or of 180 degrees: the term 1e-15 rad / sin(a).
            let tol = expected * 1.0e-11 + f * (1.0e-11 + 1.0e-15 / comparator.to_radians().sin());
            assert_close(t.reach, expected, tol);
            assert_intervals(&t.intervals, &[(0.0, expected)], tol);
        }
        for fraction in [1.001, 1.5, -1.001, -2.0] {
            let d: f64 = fraction * comparator;
            if d.abs() < 180.0 {
                let t = c.ray_test(75.0 + d).unwrap();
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
    assert_close(ray(&q, 70.0).reach, 8.0 / 70.0_f64.to_radians().sin(), 1.0e-12);
    assert_close(ray(&q, 90.0).reach, 8.0, 1.0e-12);
    assert_close(ray(&q, -90.0).reach, 1.5, 1.0e-12);
}

#[test]
fn quadrilateral_geometry_is_reported() {
    let c = built(&quad(8.0, 1.5, 3.0, 70.0));
    let ShapeGeometry::Quadrilateral { corners, .. } = c.shape().clone() else {
        panic!("quadrilateral expected");
    };
    let cot = 1.0 / 70.0_f64.to_radians().tan();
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
    assert_eq!(c.forward_reach(), Some(8.0));
    // The farthest corner is the upper right one.
    assert_close(c.extent(), (3.0 + 8.0 * cot).hypot(8.0), 1.0e-13);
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
    assert_intervals(&t.intervals, &[(0.0, 4.0), (6.0, 6.928_203_230_275_509)], 1.0e-12);
    assert_close(t.reach, 6.928_203_230_275_509, 1.0e-12);
    // Reference at 40 and 20 degrees.
    assert_intervals(
        &ray(&p3, 40.0).intervals,
        &[(0.0, 3.111_447_653_721), (4.667_171_480_581, 7.832_443_735_994)],
        1.0e-10,
    );
    assert_intervals(&ray(&p3, 20.0).intervals, &[(0.0, 5.847_608_800_326)], 1.0e-10);
    // The order of the corners does not matter.
    let mut reversed = P3;
    reversed.reverse();
    assert_eq!(ray(&polygon(&reversed), 40.0).intervals, ray(&p3, 40.0).intervals);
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
    let by_intercept = with_blinders(mho(10.0, 0.0, 85.0), 2.0, 85.0, BlinderMeasure::RAxisIntercept);
    // The same lines by their perpendicular distance, 2 sin 85.
    let by_distance = with_blinders(
        mho(10.0, 0.0, 85.0),
        2.0 * 85.0_f64.to_radians().sin(),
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
    let exit = 2.0 * 85.0_f64.to_radians().sin() / 26.3_f64.to_radians().sin();
    assert_close(t.blinder_exit.unwrap(), exit, 1.0e-12);
    assert_close(t.reach, exit, 1.0e-12);
    assert_intervals(&t.shape_intervals, &[(0.0, 10.0 * 26.3_f64.to_radians().cos())], 1.0e-12);
    // Along the blinders the ray never leaves them.
    let t = ray(&by_intercept, 85.0);
    assert_eq!(t.blinder_exit, None);
    assert_close(t.reach, 10.0, 1.0e-12);

    let g = built(&by_distance).blinders().unwrap();
    assert_close(g.r_axis_intercept, 2.0, 1.0e-13);
    assert_close(g.perpendicular_distance, 2.0 * 85.0_f64.to_radians().sin(), 1.0e-13);
    assert_eq!(g.angle_deg, 85.0);
    assert!(built(&by_distance).is_cut());

    // Offset mho 10 / 3 at 80 degrees, blinders at 60 degrees, 1.5 ohm
    // perpendicular. Reference values.
    let b3 = with_blinders(mho(10.0, 3.0, 80.0), 1.5, 60.0, BlinderMeasure::Perpendicular);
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
    let s = with_blinders(mho(1.0, 0.3, 80.0), 0.15, 60.0, BlinderMeasure::Perpendicular);
    for theta in [20.0, 80.0, 220.0] {
        assert_scan(&s, theta);
    }
    let s = with_blinders(mho(1.0, 0.0, 85.0), 0.2, 85.0, BlinderMeasure::RAxisIntercept);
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
    assert_intervals(&ray(&bar, 60.0).intervals, &[(1.154_700_538_379, 2.0)], 1.0e-10);
    assert_intervals(&ray(&bar, 120.0).intervals, &[(1.154_700_538_379, 2.0)], 1.0e-10);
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
    let t = ray(&s, 30.0);
    assert_eq!(t.load_region_from, Some(4.0));
    assert_eq!(t.reach, 4.0);
    assert_intervals(&t.shape_intervals, &[(0.0, 10.0 * 55.0_f64.to_radians().cos())], 1.0e-12);
    // Inside the angle limits but short of the load region: 10 cos 75 =
    // 2.588 < 4, the load region does not matter.
    let t = ray(&s, 10.0);
    assert_eq!(t.load_region_from, Some(4.0));
    assert_close(t.reach, 10.0 * 75.0_f64.to_radians().cos(), 1.0e-12);
    // Outside the angle limits.
    assert_eq!(ray(&s, 50.0).load_region_from, None);
    assert_eq!(
        built(&s).load_region(),
        Some(LoadRegionGeometry::ImpedanceArc {
            reach: 4.0,
            positive_angle_deg: 40.0,
            negative_angle_deg: -20.0
        })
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
    let t = ray(&s, 20.0);
    assert_close(t.load_region_from.unwrap(), 3.0 / 20.0_f64.to_radians().cos(), 1.0e-13);
    // At -34 degrees the circle ends before the load region begins
    // (3 / cos 34 = 3.6186 > 2.9353).
    let t = ray(&s, -34.0);
    assert_close(t.load_region_from.unwrap(), 3.0 / 34.0_f64.to_radians().cos(), 1.0e-13);
    assert_close(t.reach, 2.935_250_813_919, 1.0e-10);
    assert_eq!(ray(&s, 60.0).load_region_from, None);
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
        with_blinders(lens(12.0, 1.0, 80.0, 115.0), 4.0, 80.0, BlinderMeasure::RAxisIntercept),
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
        with_blinders(lens(1.2, 0.1, 80.0, 115.0), 0.4, 80.0, BlinderMeasure::RAxisIntercept),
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

#[test]
fn ray_tangent_to_a_circle_reaches_the_point_of_contact() {
    // Circle on the diameter from 2 to 8 ohm at 80 degrees (centre 5,
    // radius 3). The tangents from the origin make asin(3/5) = 36.8699
    // degrees with the diameter and touch at sqrt(5^2 - 3^2) = 4 ohm.
    let s = mho_diameter(6.0, 2.0, 80.0);
    let half_angle = 36.869_897_645_844_01;
    for theta in [80.0 + half_angle, 80.0 - half_angle] {
        let t = ray(&s, theta);
        // The tangent angle is not exact in binary: the ray either touches
        // (a touch point) or cuts by less than 1e-6 ohm (a short interval).
        assert_close(t.reach, 4.0, 1.0e-6);
        let reported = t.intervals.len() + t.touch_points.len();
        assert_eq!(reported, 1, "{t:?}");
        for i in &t.intervals {
            assert!(close(i[0], 4.0, 1.0e-6) && close(i[1], 4.0, 1.0e-6), "{t:?}");
        }
    }
    // A thousandth of a degree outside the tangent: nothing.
    let t = ray(&s, 80.0 + half_angle + 1.0e-3);
    assert!(t.intervals.is_empty() && t.touch_points.is_empty());
    assert_eq!(t.reach, 0.0);
    // One degree inside: the chord, 5 cos(35.87) -+ sqrt(9 - 25 sin^2(35.87)).
    let d = (half_angle - 1.0).to_radians();
    let half_chord = (9.0 - 25.0 * d.sin().powi(2)).sqrt();
    let t = ray(&s, 80.0 + half_angle - 1.0);
    assert_intervals(
        &t.intervals,
        &[(5.0 * d.cos() - half_chord, 5.0 * d.cos() + half_chord)],
        1.0e-11,
    );
}

#[test]
fn ray_perpendicular_to_a_mho_through_the_origin_does_not_operate() {
    // The ray is tangent at the origin itself: reach x cos(90) = 0.
    for mta in [85.0, 90.0, 60.0] {
        let c = built(&mho(10.0, 0.0, mta));
        for theta in [mta + 90.0, mta - 90.0, mta + 180.0] {
            let t = c.ray_test(theta).unwrap();
            assert!(t.intervals.is_empty(), "{t:?}");
            assert!(t.touch_points.is_empty(), "{t:?}");
            assert_eq!(t.reach, 0.0);
        }
    }
}

#[test]
fn ray_through_a_corner_of_a_polygon() {
    let triangle = polygon(&[(2.0, 1.0), (5.0, 1.0), (3.5, 4.0)]);
    // Through the corner (2, 1) and on into the triangle: it enters at
    // sqrt(5) and leaves through the side from (5, 1) to (3.5, 4), where
    // R = 5 - (X - 1) / 2 meets R = 2 X at X = 2.2, rho = 2.2 sqrt(5).
    let t = ray(&triangle, 26.565_051_177_077_99);
    assert_intervals(&t.intervals, &[(5.0_f64.sqrt(), 2.2 * 5.0_f64.sqrt())], 1.0e-12);
    assert!(t.touch_points.is_empty());
    // Through the apex (3.5, 4) from outside to outside: a touch point at
    // |(3.5, 4)| = 5.3150729.
    let t = ray(&triangle, 48.814_074_834_290_36);
    assert!(t.intervals.is_empty(), "{t:?}");
    assert_eq!(t.touch_points.len(), 1);
    assert_close(t.touch_points[0], 3.5_f64.hypot(4.0), 1.0e-12);
    assert_close(t.reach, 3.5_f64.hypot(4.0), 1.0e-12);
    // The notched square at atan(1/2): the ray leaves at (4, 2), crosses
    // the notch and passes exactly through its outer corner (6, 3) without
    // entering again: an interval to sqrt(20) and a touch point at sqrt(45),
    // which is the reach.
    let t = ray(&polygon(&P3), 26.565_051_177_077_99);
    assert_intervals(&t.intervals, &[(0.0, 20.0_f64.sqrt())], 1.0e-12);
    assert_eq!(t.touch_points.len(), 1);
    assert_close(t.touch_points[0], 45.0_f64.sqrt(), 1.0e-12);
    assert_close(t.reach, 45.0_f64.sqrt(), 1.0e-12);
    // The comparison uses the touch point: a limit of 6 ohm is not met, and
    // the element is on its boundary at a limit equal to the touch point.
    let c = built(&polygon(&P3));
    let cmp = c.compare_with_limit(26.565_051_177_077_99, 6.0).unwrap();
    assert!(!cmp.met);
    assert!(!cmp.operates_at_limit);
    let cmp = c.compare_with_limit(26.565_051_177_077_99, t.reach).unwrap();
    assert!(!cmp.met && cmp.operates_at_limit);
    assert_eq!(cmp.margin_percent, 0.0);
}

#[test]
fn ray_along_an_edge_operates_along_it() {
    // A square whose lower edge lies on the R axis from 1 to 3.
    let square = polygon(&[(1.0, 0.0), (3.0, 0.0), (3.0, 2.0), (1.0, 2.0)]);
    let t = ray(&square, 0.0);
    assert_eq!(t.intervals, vec![[1.0, 3.0]]);
    assert!(t.touch_points.is_empty());
    assert_eq!(t.reach, 3.0);
    assert!(ray(&square, 180.0).intervals.is_empty());
    // The same square entered clockwise, and the edge on the other side of
    // the ray.
    let clockwise = polygon(&[(1.0, 2.0), (3.0, 2.0), (3.0, 0.0), (1.0, 0.0)]);
    assert_eq!(ray(&clockwise, 0.0).intervals, vec![[1.0, 3.0]]);
    let below = polygon(&[(1.0, 0.0), (3.0, 0.0), (3.0, -2.0), (1.0, -2.0)]);
    assert_eq!(ray(&below, 0.0).intervals, vec![[1.0, 3.0]]);
    // An edge at 45 degrees from (1, 1) to (3, 3).
    let triangle = polygon(&[(1.0, 1.0), (3.0, 3.0), (3.0, 1.0)]);
    let t = ray(&triangle, 45.0);
    assert_intervals(&t.intervals, &[(2.0_f64.sqrt(), 3.0 * 2.0_f64.sqrt())], 1.0e-12);
    // Along an edge and then on through the inside: the edge from (1, 0) to
    // (2, 0), then the part of the polygon that extends below the axis.
    let step = polygon(&[(1.0, 0.0), (2.0, 0.0), (2.0, -1.0), (4.0, -1.0), (4.0, 1.0), (1.0, 1.0)]);
    assert_eq!(ray(&step, 0.0).intervals, vec![[1.0, 4.0]]);
    // Quadrilateral without reverse reactive reach: its lower edge is the R
    // axis from -3 to 3.
    let q = quad(8.0, 0.0, 3.0, 70.0);
    assert_eq!(ray(&q, 0.0).intervals, vec![[0.0, 3.0]]);
    assert_eq!(ray(&q, 180.0).intervals, vec![[0.0, 3.0]]);
    assert_eq!(ray(&q, 0.0).reach, 3.0);
    // Just above the axis the reach is the same; just below there is none.
    assert_close(ray(&q, 1.0e-6).reach, 3.0, 1.0e-6);
    assert_eq!(ray(&q, -1.0e-6).reach, 0.0);
    // A ray along a blinder: mho 10 ohm at 90 degrees, vertical blinders at
    // +-2; the ray straight up is between them all the way.
    let s = with_blinders(mho(10.0, 0.0, 90.0), 2.0, 90.0, BlinderMeasure::RAxisIntercept);
    assert_eq!(ray(&s, 90.0).intervals, vec![[0.0, 10.0]]);
    assert_eq!(ray(&s, 90.0).blinder_exit, None);
}

#[test]
fn ray_on_an_angle_limit_of_the_load_region_is_not_blocked() {
    // Mho 10 ohm at 85 degrees, load region beyond 4 ohm from -20 to +40
    // degrees. Exactly at 40 degrees the ray lies on the boundary of the
    // load region: the circle decides, 10 cos 45 = 7.0711 (RULE-GAP,
    // boundaries). A millionth of a degree inside it is blocked at 4 ohm.
    let s = with_arc(mho(10.0, 0.0, 85.0), 4.0, 40.0, -20.0);
    let t = ray(&s, 40.0);
    assert_eq!(t.load_region_from, None);
    assert_close(t.reach, 10.0 * 45.0_f64.to_radians().cos(), 1.0e-12);
    let t = ray(&s, 40.0 - 1.0e-6);
    assert_eq!(t.load_region_from, Some(4.0));
    assert_eq!(t.reach, 4.0);
    // The same angle given as 400 degrees.
    assert_eq!(ray(&s, 400.0).load_region_from, None);
    // The lower limit: at -20 degrees the circle does not operate at all.
    assert_eq!(ray(&s, -20.0).load_region_from, None);

    let s = with_resistive(mho(10.0, 2.0, 85.0), 3.0, 35.0);
    let free = 0.5 * (8.0 * 50.0_f64.to_radians().cos()
        + ((8.0 * 50.0_f64.to_radians().cos()).powi(2) + 80.0).sqrt());
    let t = ray(&s, 35.0);
    assert_eq!(t.load_region_from, None);
    assert_close(t.reach, free, 1.0e-12);
    let t = ray(&s, 35.0 - 1.0e-6);
    assert_close(t.reach, 3.0 / 35.0_f64.to_radians().cos(), 1.0e-6);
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
        assert_eq!(c.ray_test(theta + 180.0).unwrap().reach, 0.0);
    }
    // The fixture of architecture 12.1 (v07) at the full-precision load
    // angle of Option 1a, 58.700602135 degrees: reference 6.069447401181
    // as entered and 7.414184031193 reversed.
    let s = mho(6.0, 7.5, 85.0);
    assert_close(ray(&s, 58.700_602_135).reach, 6.069_447_401_181, 1.0e-10);
    assert_close(ray(&s, 58.700_602_135 + 180.0).reach, 7.414_184_031_193, 1.0e-10);
}

// ---------------------------------------------------------------------------
// The limit comparison and the margin
// ---------------------------------------------------------------------------

#[test]
fn limit_comparison_is_strict_and_the_margin_follows_section_10_2() {
    // A mho of 5 ohm at 90 degrees reaches exactly 5 ohm straight up.
    let c = built(&mho(5.0, 0.0, 90.0));
    let cmp = c.compare_with_limit(90.0, 5.0).unwrap();
    assert_eq!(cmp.ray.reach, 5.0);
    assert!(!cmp.met, "a reach equal to the limit does not pass");
    assert_eq!(cmp.margin_percent, 0.0);
    assert!(cmp.operates_at_limit);
    // Limit 8 ohm: margin 100 (8 - 5) / 8 = 37.5 %.
    let cmp = c.compare_with_limit(90.0, 8.0).unwrap();
    assert!(cmp.met);
    assert_eq!(cmp.margin_percent, 37.5);
    assert!(!cmp.operates_at_limit);
    // Limit 4 ohm: margin 100 (4 - 5) / 4 = -25 %.
    let cmp = c.compare_with_limit(90.0, 4.0).unwrap();
    assert!(!cmp.met);
    assert_eq!(cmp.margin_percent, -25.0);
    assert!(cmp.operates_at_limit);
    assert_eq!(cmp.limit, 4.0);
    // No operation on the ray: rho_max = 0, margin 100 %.
    let cmp = c.compare_with_limit(-90.0, 4.0).unwrap();
    assert!(cmp.met);
    assert_eq!(cmp.margin_percent, 100.0);

    // The element does not operate at the limit point but beyond it: a
    // circle from 2 to 8 ohm tested at 1 ohm. Not met, margin -700 %.
    let c = built(&mho_diameter(6.0, 2.0, 80.0));
    let cmp = c.compare_with_limit(80.0, 1.0).unwrap();
    assert!(!cmp.met);
    assert!(!cmp.operates_at_limit);
    assert_close(cmp.margin_percent, -700.0, 1.0e-9);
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
        (7.735_293_491_68, 2.5, 85.0, 58.700_602_135, 8.179_588_147_512_61),
        (5.0, 1.0, 75.0, 20.0, 7.204_945_981_345_505),
        (4.0, 3.0, 60.0, -10.0, 4.602_534_541_780_979),
        (6.986_544_585_6, 0.0, 85.0, 58.700_602_135, 7.793_211_432_269),
    ];
    for (z, o, mta, theta, expected) in cases {
        let c = built(&mho(1.0, o, mta));
        let MaxReachAtMta::Reach { reach, reverse_reach, .. } = c.max_reach_at_mta(theta, z).unwrap()
        else {
            panic!("a reach is expected");
        };
        assert_eq!(reverse_reach, o);
        assert_close(reach, expected, 1.0e-11 * expected);
        assert_close(reach, searched_max_reach(o, mta, theta, z), 1.0e-9 * expected);
        // The circle with exactly that forward reach passes through the
        // limit point; a little less meets the limit, a little more does not.
        assert!(built(&mho(reach * (1.0 - 1.0e-9), o, mta)).compare_with_limit(theta, z).unwrap().met);
        assert!(!built(&mho(reach * (1.0 + 1.0e-9), o, mta)).compare_with_limit(theta, z).unwrap().met);
    }
    // A sweep against the search.
    for o in [0.0, 0.5, 4.0] {
        for mta in [60.0, 85.0, 90.0] {
            for theta in [5.0, 31.8, 58.7] {
                for z in [3.0, 12.0] {
                    let c = built(&mho(1.0, o, mta));
                    let MaxReachAtMta::Reach { reach, .. } = c.max_reach_at_mta(theta, z).unwrap()
                    else {
                        panic!("a reach is expected");
                    };
                    assert_close(reach, searched_max_reach(o, mta, theta, z), 1.0e-9 * reach);
                }
            }
        }
    }
}

#[test]
fn max_reach_at_mta_special_cases() {
    // The diameter form gives the same value as the forward form.
    let a = built(&mho(8.25, 2.5, 85.0)).max_reach_at_mta(58.7, 7.0).unwrap();
    let b = built(&mho_diameter(10.75, -2.5, 85.0)).max_reach_at_mta(58.7, 7.0).unwrap();
    assert_eq!(a, b);
    // The value belongs to the circle alone.
    let cut = with_arc(mho(8.25, 2.5, 85.0), 4.0, 70.0, -20.0);
    assert_eq!(built(&cut).max_reach_at_mta(58.7, 7.0).unwrap(), a);
    assert!(built(&cut).is_cut());

    // Ray opposite to the MTA (d = 180 degrees): the reach along it is the
    // reverse offset whatever the forward reach. Offset 1 ohm: a limit of
    // 3 ohm is met by every forward reach, a limit of 0.5 ohm by none.
    let c = built(&mho(10.0, 1.0, 85.0));
    assert_eq!(c.max_reach_at_mta(265.0, 3.0).unwrap(), MaxReachAtMta::AnyReach);
    assert_eq!(c.max_reach_at_mta(265.0, 0.5).unwrap(), MaxReachAtMta::NoReach);
    assert_eq!(c.max_reach_at_mta(265.0, 1.0).unwrap(), MaxReachAtMta::NoReach);
    assert_close(c.ray_test(265.0).unwrap().reach, 1.0, 1.0e-12);
    // Reversed element of architecture 12.1 (forward 20, offset 8, MTA 85,
    // ray at 58.7 + 180): z cos d + o = 1.74 > 0 and z + o cos d = -0.19 <
    // 0, so the offset alone reaches the limit of Option 1a.
    let c = built(&mho(20.0, 8.0, 85.0));
    assert_eq!(c.max_reach_at_mta(238.700_602_135, 6.986_544_585_6).unwrap(), MaxReachAtMta::NoReach);
    assert!(ray(&mho(1.0e-6, 8.0, 85.0), 238.700_602_135).reach > 6.986_544_585_6);
    // A mho through the origin never reaches a ray at 90 degrees or more
    // from its MTA.
    let c = built(&mho(10.0, 0.0, 85.0));
    assert_eq!(c.max_reach_at_mta(-5.0, 3.0).unwrap(), MaxReachAtMta::AnyReach);
    assert_eq!(c.max_reach_at_mta(-30.0, 3.0).unwrap(), MaxReachAtMta::AnyReach);

    // Not reported for other shapes and for a circle away from the origin.
    for s in [
        lens(10.0, 2.0, 75.0, 60.0),
        quad(8.0, 1.5, 3.0, 70.0),
        polygon(&P1),
        mho_diameter(6.0, 2.0, 80.0),
    ] {
        assert_eq!(built(&s).max_reach_at_mta(58.7, 7.0).unwrap(), MaxReachAtMta::NotReported);
    }
}

// ---------------------------------------------------------------------------
// Reshaped characteristics
// ---------------------------------------------------------------------------

#[test]
fn reshaped_comparison_of_section_12_3() {
    let (theta, z) = (58.700_602_135, 7.735_293_491_68);
    // Plain mho 9.5 ohm at 85 degrees: 9.5 cos(26.2994) = 8.5167 > 7.7353,
    // it does not meet the limit of Option 1b.
    let plain_reach = 9.5 * (85.0_f64 - theta).to_radians().cos();
    assert_close(plain_reach, 8.516_665, 1.0e-6);
    let plain = built(&mho(9.5, 0.0, 85.0));
    assert!(!plain.compare_with_limit(theta, z).unwrap().met);
    // With load encroachment (beyond 6 ohm, -30 to 70 degrees) the same
    // circle meets it: reshaped.
    let cut = built(&with_arc(mho(9.5, 0.0, 85.0), 6.0, 70.0, -30.0));
    let cmp = cut.compare_with_limit(theta, z).unwrap();
    assert!(cmp.met);
    assert_eq!(cmp.ray.reach, 6.0);
    let r = cut.reshaped_comparison(theta, z).unwrap();
    assert!(r.reshaped);
    let p = r.plain_mho.unwrap();
    assert_eq!((p.forward_reach, p.mta_deg), (9.5, 85.0));
    assert_close(p.reach_at_load_angle, plain_reach, 1.0e-12);
    assert!(!p.met);
    assert_close(p.margin_percent, 100.0 * (z - plain_reach) / z, 1.0e-10);

    // A lens with the same forward reach: the plain circle is the circle
    // through the origin with that reach, the reverse offset is dropped.
    let l = built(&lens(9.5, 1.0, 85.0, 50.0));
    let r = l.reshaped_comparison(theta, z).unwrap();
    assert!(r.reshaped);
    assert_close(r.plain_mho.unwrap().reach_at_load_angle, plain_reach, 1.0e-12);
    // A reach whose plain circle meets the limit: not reshaped, whatever
    // else is set.
    let l = built(&with_arc(lens(8.0, 1.0, 85.0, 50.0), 6.0, 70.0, -30.0));
    let r = l.reshaped_comparison(theta, z).unwrap();
    assert!(!r.reshaped);
    assert!(r.plain_mho.unwrap().met);
    // Diameter form: the forward reach is offset + diameter = 8.
    let d = built(&mho_diameter(10.0, -2.0, 85.0));
    assert_eq!(d.reshaped_comparison(theta, z).unwrap().plain_mho.unwrap().forward_reach, 8.0);
    // The plain circle does not operate at 90 degrees or more from the MTA.
    let r = plain.reshaped_comparison(theta + 180.0, z).unwrap();
    assert_eq!(r.plain_mho.unwrap().reach_at_load_angle, 0.0);
    assert_eq!(r.plain_mho.unwrap().margin_percent, 100.0);
    assert!(!r.reshaped);

    // Quadrilateral and polygon are reshaped by definition.
    for s in [quad(8.0, 1.5, 3.0, 70.0), polygon(&P1)] {
        let r = built(&s).reshaped_comparison(theta, z).unwrap();
        assert!(r.reshaped);
        assert_eq!(r.plain_mho, None);
    }
}

// ---------------------------------------------------------------------------
// Membership of a point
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
            let magnitude = 10.0_f64.powf(8.0 * self.next() - 4.0);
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
        offset_form: rng.pick(&[OffsetForm::ForwardReachAndReverseOffset, OffsetForm::DiameterAndOffset]),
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
                measure: rng.pick(&[BlinderMeasure::RAxisIntercept, BlinderMeasure::Perpendicular]),
            })
        },
    }
}

/// Settings that are valid more often than `random_settings`: lengths
/// between 1e-3 and 1e3, angles inside their ranges.
fn random_valid_settings(rng: &mut Lcg) -> DistanceSettings {
    let length = |rng: &mut Lcg| 10.0_f64.powf(6.0 * rng.next() - 3.0);
    let mut s = random_settings(rng);
    s.reach = Some(length(rng));
    s.offset = Some(if rng.next() < 0.3 { 0.0 } else { length(rng) });
    s.offset_form = OffsetForm::ForwardReachAndReverseOffset;
    s.resistive_reach = Some(length(rng));
    let any_mta = 30.0 + 60.0 * rng.next();
    s.mta_deg = Some(rng.pick(&[90.0, 85.0, 60.0, 1.0e-3, any_mta]));
    let any_comparator = 1.0 + 178.0 * rng.next();
    s.comparator_angle_deg = Some(rng.pick(&[90.0, 1.0e-6, 179.0, any_comparator]));
    let size = length(rng);
    let corners = 3 + (rng.next() * 6.0) as usize;
    // Corners in order of angle about a centre: no edge crosses another.
    let centre = (size * (rng.next() - 0.5), size * (rng.next() - 0.5));
    s.polygon = (0..corners)
        .map(|k| {
            let angle = (k as f64 + 0.8 * rng.next()) * std::f64::consts::TAU / corners as f64;
            let radius = size * (0.2 + rng.next());
            ImpedancePoint {
                r: centre.0 + radius * angle.cos(),
                x: centre.1 + radius * angle.sin(),
            }
        })
        .collect();
    if let Some(b) = &mut s.blinders {
        b.resistive_reach = Some(length(rng));
        let any_angle = 5.0 + 85.0 * rng.next();
        b.angle_deg = Some(rng.pick(&[90.0, 1.0e-3, any_angle]));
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
    let all = t
        .intervals
        .iter()
        .chain(&t.shape_intervals)
        .flatten()
        .chain(&t.touch_points)
        .chain(&t.blinder_exit)
        .chain(&t.load_region_from)
        .chain([&t.reach]);
    for v in all {
        assert!(v.is_finite() && *v >= 0.0, "{t:?}");
    }
    // Sorted, disjoint, of positive length; the reach is the largest value.
    let mut last = -1.0;
    for i in &t.intervals {
        assert!(i[0] > last && i[1] > i[0], "{t:?}");
        last = i[1];
    }
    let largest = t.intervals.iter().map(|i| i[1]).chain(t.touch_points.iter().copied()).fold(0.0, f64::max);
    assert_eq!(t.reach, largest);
}

/// Every public function on a built characteristic, with awkward
/// arguments: no panic, and nothing in a result that is not finite.
fn exercise(c: &Characteristic, rng: &mut Lcg) {
    assert!(c.extent().is_finite() && c.extent() > 0.0);
    for _ in 0..6 {
        let theta = if rng.next() < 0.5 { rng.awkward() } else { 720.0 * rng.next() - 360.0 };
        let limit = rng.awkward();
        match c.ray_test(theta) {
            Ok(t) => {
                assert!(theta.is_finite());
                assert_finite_ray(&t);
            }
            Err(e) => assert!(!theta.is_finite(), "{e:?} for theta {theta}: {c:?}"),
        }
        if let Ok(cmp) = c.compare_with_limit(theta, limit) {
            assert!(cmp.margin_percent.is_finite() && cmp.limit.is_finite());
            assert_eq!(cmp.met, cmp.ray.reach < limit);
            assert!(!(cmp.met && cmp.operates_at_limit));
            assert_finite_ray(&cmp.ray);
        }
        if let Ok(MaxReachAtMta::Reach { reach, reverse_reach, delta_deg }) = c.max_reach_at_mta(theta, limit) {
            assert!(reach.is_finite() && reach > 0.0);
            assert!(reverse_reach.is_finite() && delta_deg.is_finite());
        }
        if let Ok(r) = c.reshaped_comparison(theta, limit) {
            if let Some(p) = r.plain_mho {
                assert!(p.reach_at_load_angle.is_finite() && p.margin_percent.is_finite());
                assert!(p.forward_reach.is_finite() && p.mta_deg.is_finite());
            }
        }
        let point = Point { r: rng.awkward(), x: rng.awkward() };
        assert_eq!(c.contains(point).is_ok(), point.r.is_finite() && point.x.is_finite());
        let _ = c.operates_in_sector(theta, theta + 360.0 * rng.next());
        let _ = c.operates_in_sector(rng.awkward(), rng.awkward());
        let _ = c.plot_clip_radius(&[limit, rng.awkward()]);
        let _ = limit_arc(limit);
        let _ = limit_point(theta, limit);
        let _ = load_ray(theta, limit, rng.awkward());
    }
    for clip in [3.0 * c.extent(), 0.5 * c.extent(), rng.awkward()] {
        if let Ok(plot) = c.plot(clip) {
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
            for line in plot.characteristic.iter().chain(&plot.operating_region) {
                if line.closed {
                    assert_eq!(line.points.first(), line.points.last());
                }
            }
            let _ = plot.transformed(rng.awkward(), rng.awkward());
        }
    }
}

#[test]
fn no_input_makes_a_function_panic_or_return_a_non_finite_number() {
    let mut rng = Lcg(31689);
    let (mut built_count, mut refused) = (0, 0);
    for round in 0..400000 {
        let s = if round % 2 == 0 { random_settings(&mut rng) } else { random_valid_settings(&mut rng) };
        match characteristic(&s) {
            Ok(c) => {
                built_count += 1;
                exercise(&c, &mut rng);
            }
            Err(DistanceError::Settings(problems)) => {
                refused += 1;
                assert!(!(problems.missing.is_empty() && problems.invalid.is_empty()));
            }
            Err(other) => panic!("unexpected error {other:?}"),
        }
        let _ = scaled_settings(&s, rng.awkward());
    }
    // Both branches were exercised.
    assert!(built_count > 1500, "built {built_count}");
    assert!(refused > 1500, "refused {refused}");
}

#[test]
fn random_valid_characteristics_agree_with_the_rule_as_written() {
    // Sample points on random rays: the analytic intervals contain exactly
    // the distances at which the rule as written says "operates", up to the
    // tolerance at the ends.
    let mut rng = Lcg(418921);
    let mut tested = 0;
    for _ in 0..60000 {
        let s = random_valid_settings(&mut rng);
        // Comparator angles and inclinations at the edge of their ranges are
        // covered by the closed-form tests; here they would need a wider
        // margin at the ends of the intervals.
        if s.mta_deg.unwrap() < 1.0
            || s.comparator_angle_deg.unwrap() < 1.0
            || s.blinders.as_ref().is_some_and(|b| b.angle_deg.unwrap() < 1.0)
        {
            continue;
        }
        let Ok(c) = characteristic(&s) else { continue };
        tested += 1;
        for _ in 0..8 {
            let theta = 360.0 * rng.next() - 180.0;
            let t = c.ray_test(theta).unwrap();
            let (sin, cos) = theta.to_radians().sin_cos();
            let margin = 1.0e-7 * c.extent();
            for _ in 0..40 {
                let rho = 1.1 * c.extent() * rng.next();
                let near_an_end = t
                    .intervals
                    .iter()
                    .flatten()
                    .chain(&t.touch_points)
                    .any(|e| (rho - e).abs() <= margin);
                if near_an_end {
                    continue;
                }
                let analytic = t.intervals.iter().any(|i| i[0] <= rho && rho <= i[1]);
                assert_eq!(analytic, as_written(&s, rho * cos, rho * sin), "{s:?} theta {theta} rho {rho}: {t:?}");
            }
        }
    }
    assert!(tested > 700, "tested {tested}");
}

fn sample_shapes() -> Vec<DistanceSettings> {
    vec![
        mho(10.0, 2.0, 80.0),
        mho_diameter(6.0, 2.0, 80.0),
        lens(10.0, 2.0, 75.0, 60.0),
        lens(10.0, 2.0, 75.0, 120.0),
        quad(8.0, 1.5, 3.0, 70.0),
        polygon(&P1),
        polygon(&P3),
        with_blinders(mho(10.0, 3.0, 80.0), 1.5, 60.0, BlinderMeasure::Perpendicular),
        with_arc(mho(10.0, 0.0, 85.0), 4.0, 40.0, -20.0),
        with_resistive(mho(10.0, 2.0, 85.0), 3.0, 35.0),
        with_arc(
            with_blinders(lens(12.0, 1.0, 80.0, 115.0), 4.0, 80.0, BlinderMeasure::RAxisIntercept),
            5.0,
            35.0,
            -15.0,
        ),
        with_resistive(quad(8.0, 1.5, 3.0, 70.0), 2.0, 40.0),
    ]
}

#[test]
fn contains_agrees_with_the_rule_as_written_and_with_the_ray_test() {
    let mut rng = Lcg(2025);
    for s in sample_shapes() {
        let c = built(&s);
        let span = 1.2 * c.extent();
        for _ in 0..4000 {
            let (r, x) = ((2.0 * rng.next() - 1.0) * span, (2.0 * rng.next() - 1.0) * span);
            let point = Point { r, x };
            // Random points do not fall on a boundary.
            assert_eq!(c.contains(point).unwrap(), as_written(&s, r, x), "{s:?} at ({r}, {x})");
            // The same answer from the ray through the point.
            let rho = r.hypot(x);
            let t = c.ray_test(x.atan2(r).to_degrees()).unwrap();
            let on_ray = t.intervals.iter().any(|i| i[0] <= rho && rho <= i[1]);
            assert_eq!(on_ray, as_written(&s, r, x), "{s:?} at ({r}, {x})");
        }
    }
}

#[test]
fn contains_counts_the_boundary() {
    // Z_F of a mho, a corner of a polygon, a point on a blinder and the
    // point where the load region begins.
    let c = built(&mho(10.0, 0.0, 90.0));
    assert!(c.contains(Point { r: 0.0, x: 10.0 }).unwrap());
    assert!(c.contains(Point { r: 0.0, x: 0.0 }).unwrap());
    assert!(!c.contains(Point { r: 0.0, x: 10.000_001 }).unwrap());
    let c = built(&polygon(&P3));
    assert!(c.contains(Point { r: 6.0, x: 3.0 }).unwrap());
    assert!(c.contains(Point { r: 4.0, x: 2.0 }).unwrap());
    assert!(!c.contains(Point { r: 4.0, x: 2.5 }).unwrap());
    let c = built(&with_blinders(mho(10.0, 0.0, 90.0), 2.0, 90.0, BlinderMeasure::RAxisIntercept));
    assert!(c.contains(Point { r: 2.0, x: 5.0 }).unwrap());
    assert!(!c.contains(Point { r: 2.000_001, x: 5.0 }).unwrap());
    let c = built(&with_arc(mho(10.0, 0.0, 85.0), 4.0, 40.0, -20.0));
    let on_arc = Point { r: 4.0 * 30.0_f64.to_radians().cos(), x: 4.0 * 30.0_f64.to_radians().sin() };
    assert!(c.contains(on_arc).unwrap());
    let beyond = Point { r: 4.5 * 30.0_f64.to_radians().cos(), x: 4.5 * 30.0_f64.to_radians().sin() };
    assert!(!c.contains(beyond).unwrap());
    // Far away, where squares would overflow.
    assert!(!c.contains(Point { r: 1.0e200, x: -1.0e200 }).unwrap());
}

// ---------------------------------------------------------------------------
// The sector question of architecture 12.1
// ---------------------------------------------------------------------------

#[test]
fn sector_question_for_elements_toward_generation() {
    // Fixture v07: a mho through the origin, turned by 180 degrees, has no
    // point at positive R and non-negative X; with a reverse offset it has.
    assert!(!built(&mho(20.0, 0.0, 85.0)).operates_in_sector(180.0, 270.0).unwrap());
    assert!(built(&mho(20.0, 8.0, 85.0)).operates_in_sector(180.0, 270.0).unwrap());
    assert!(built(&mho(6.0, 7.5, 85.0)).operates_in_sector(180.0, 270.0).unwrap());
    for mta in [90.0, 60.0, 30.0, 5.0] {
        // The circle through the origin lies within 90 degrees of its MTA:
        // from MTA - 90 to MTA + 90. Turned, from MTA + 90 to MTA + 270,
        // which meets 0..90 only for ... never, for 0 < MTA <= 90.
        let c = built(&mho(20.0, 0.0, mta));
        assert!(!c.operates_in_sector(180.0, 270.0).unwrap(), "MTA {mta}");
        // As entered it does operate at positive R and non-negative X.
        assert!(c.operates_in_sector(0.0, 90.0).unwrap(), "MTA {mta}");
    }
    // A circle away from the origin, from 2 to 8 ohm at 80 degrees: seen
    // from the origin it spans 80 -+ 36.87 degrees.
    let c = built(&mho_diameter(6.0, 2.0, 80.0));
    assert!(c.operates_in_sector(0.0, 90.0).unwrap());
    assert!(c.operates_in_sector(100.0, 110.0).unwrap());
    assert!(c.operates_in_sector(116.0, 180.0).unwrap());
    assert!(!c.operates_in_sector(117.0, 180.0).unwrap());
    assert!(!c.operates_in_sector(180.0, 270.0).unwrap());
    assert!(!c.operates_in_sector(-90.0, 43.0).unwrap());
    assert!(c.operates_in_sector(-90.0, 44.0).unwrap());
    assert!(c.operates_in_sector(0.0, 360.0).unwrap());
    // The start of the sector is included, the end is not: a square whose
    // lower edge lies on the R axis from 1 to 3.
    let square = built(&polygon(&[(1.0, 0.0), (3.0, 0.0), (3.0, 2.0), (1.0, 2.0)]));
    assert!(square.operates_in_sector(-90.0, 0.000_001).unwrap());
    assert!(!square.operates_in_sector(-90.0, 0.0).unwrap());
    assert!(square.operates_in_sector(0.0, 1.0).unwrap());
    // A sliver one hundredth of a degree wide at 211 degrees is found.
    let sliver = built(&polygon(&[
        (5.0 * 211.0_f64.to_radians().cos(), 5.0 * 211.0_f64.to_radians().sin()),
        (9.0 * 211.0_f64.to_radians().cos(), 9.0 * 211.0_f64.to_radians().sin()),
        (9.0 * 211.01_f64.to_radians().cos(), 9.0 * 211.01_f64.to_radians().sin()),
    ]));
    assert!(sliver.operates_in_sector(180.0, 270.0).unwrap());
    assert!(!sliver.operates_in_sector(0.0, 180.0).unwrap());
    assert!(!sliver.operates_in_sector(211.02, 270.0).unwrap());
    // Load encroachment removes everything of this circle beyond 0.5 ohm
    // between -20 and 40 degrees, but not the part nearer than that.
    let c = built(&with_arc(mho(10.0, 0.0, 85.0), 0.5, 40.0, -20.0));
    assert!(c.operates_in_sector(0.0, 30.0).unwrap());
    // Blinders: the turned quadrilateral without reverse reach has its edge
    // on the positive R axis, which counts (boundary).
    assert!(built(&quad(8.0, 0.0, 3.0, 70.0)).operates_in_sector(180.0, 270.0).unwrap());
    assert!(!built(&quad(8.0, 0.0, 3.0, 70.0)).operates_in_sector(181.0, 270.0).unwrap());
}

// ---------------------------------------------------------------------------
// Plot geometry
// ---------------------------------------------------------------------------

/// Twice the signed area of a closed loop (positive counter-clockwise).
fn twice_loop_area(line: &Polyline) -> f64 {
    line.points
        .windows(2)
        .map(|w| w[0].r * w[1].x - w[0].x * w[1].r)
        .sum()
}

#[track_caller]
fn assert_closed_loop(line: &Polyline) {
    assert!(line.closed, "the loop is closed");
    assert!(!line.open_ended);
    assert!(line.points.len() >= 4);
    assert_eq!(line.points.first(), line.points.last(), "first point repeated at the end");
    assert!(twice_loop_area(line) > 0.0, "the region lies to the left of the outline");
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
    let (cr, cx) = (4.0 * 75.0_f64.to_radians().cos(), 4.0 * 75.0_f64.to_radians().sin());
    for pair in circle.points.windows(2) {
        assert_close((pair[0].r - cr).hypot(pair[0].x - cx), 6.0, 1.0e-12);
        let chord = (pair[1].r - pair[0].r).hypot(pair[1].x - pair[0].x);
        assert_close(chord, 12.0 * 2.5_f64.to_radians().sin(), 1.0e-12);
    }
    // Area of the regular 72-gon: 36 r^2 sin(5 deg).
    assert_close(0.5 * twice_loop_area(circle), 36.0 * 36.0 * 5.0_f64.to_radians().sin(), 1.0e-10);
    // The MTA line is the diameter from Z_R to Z_F.
    let mta = plot.mta_line.unwrap();
    assert!(!mta.closed && !mta.open_ended);
    assert_close(mta.points[0].r.hypot(mta.points[0].x), 2.0, 1.0e-13);
    assert_close(mta.points[1].r.hypot(mta.points[1].x), 10.0, 1.0e-13);
    assert_close(mta.points[1].x.atan2(mta.points[1].r).to_degrees(), 75.0, 1.0e-12);
    assert_close(mta.points[0].x.atan2(mta.points[0].r).to_degrees(), -105.0, 1.0e-12);
    assert!(plot.blinders.is_empty() && plot.load_encroachment.is_empty());
}

#[test]
fn outline_of_lens_and_tomato() {
    // Chord 12 ohm. Each arc subtends twice the comparator angle at its
    // centre; radius 12 / (2 sin(angle)). With n chords per arc the area is
    // R^2 (n sin(2 angle / n) - sin(2 angle)).
    for (comparator, steps) in [(60.0_f64, 24.0), (120.0, 48.0)] {
        let c = built(&lens(10.0, 2.0, 75.0, comparator));
        let plot = c.plot(30.0).unwrap();
        assert_eq!(plot.characteristic.len(), 1, "comparator {comparator}");
        let outline = &plot.characteristic[0];
        assert_closed_loop(outline);
        assert_eq!(outline.points.len(), 2 * steps as usize + 1);
        let radius = 12.0 / (2.0 * comparator.to_radians().sin());
        let full = 2.0 * comparator.to_radians();
        let expected = radius * radius * (steps * (full / steps).sin() - full.sin());
        assert_close(0.5 * twice_loop_area(outline), expected, 1.0e-9 * expected);
        // The two tips Z_F (10 at 75 degrees) and Z_R (2 at 255 degrees) are
        // points of the outline.
        for (mag, deg) in [(10.0, 75.0_f64), (2.0, 255.0)] {
            let tip = (mag * deg.to_radians().cos(), mag * deg.to_radians().sin());
            assert!(
                outline.points.iter().any(|p| (p.r - tip.0).hypot(p.x - tip.1) < 1.0e-9),
                "tip at {deg} degrees"
            );
        }
        for p in &outline.points {
            assert!(c.contains(*p).unwrap());
        }
    }
    // The exact areas, for orientation: R^2 (2 a - sin 2a) = 58.9617 and
    // 242.6311; the polygons above are 0.2 % and 0.1 % smaller.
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
    let cot = 1.0 / 70.0_f64.to_radians().tan();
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
        with_blinders(mho(10.0, 2.0, 80.0), 3.0, 80.0, BlinderMeasure::RAxisIntercept),
        4.0,
        40.0,
        -20.0,
    );
    let a2 = with_resistive(
        with_blinders(lens(12.0, 1.0, 80.0, 115.0), 4.0, 80.0, BlinderMeasure::RAxisIntercept),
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
        for p in &outline.points {
            assert!(c.contains(*p).unwrap(), "outline point {p:?} is on the region");
        }
        // The middle of every edge of the outline has the region on its left
        // and not on its right.
        let reach = 1.0e-4 * c.extent();
        for pair in outline.points.windows(2) {
            let (dr, dx) = (pair[1].r - pair[0].r, pair[1].x - pair[0].x);
            let len = dr.hypot(dx);
            if len < 100.0 * reach {
                continue;
            }
            let (mr, mx) = (0.5 * (pair[0].r + pair[1].r), 0.5 * (pair[0].x + pair[1].x));
            let (nr, nx) = (-dx / len, dr / len);
            // A chord of an arc lies up to r (1 - cos 2.5 deg) = 0.001 r off
            // the arc; probe farther than that.
            let off = 0.003 * c.extent();
            assert!(as_written(&s, mr + off * nr, mx + off * nx), "left of {pair:?}");
            assert!(!as_written(&s, mr - off * nr, mx - off * nx), "right of {pair:?}");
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
        polygon(&[(-4.0, -1.0), (4.0, -1.0), (4.0, 3.0), (0.0, 0.5), (-4.0, 3.0)]),
        3.0,
        90.0,
        BlinderMeasure::RAxisIntercept,
    );
    let plot = built(&m).plot(20.0).unwrap();
    assert_eq!(plot.operating_region.len(), 1);
    assert_closed_loop(&plot.operating_region[0]);
    assert_close(0.5 * twice_loop_area(&plot.operating_region[0]), 14.625, 1.0e-12);
    // Corners: the four cuts at R = +-3 (X = -1 and X = 0.5 + 2.5 x 3/4 =
    // 2.375) and the inner corner (0, 0.5).
    for corner in [(3.0, -1.0), (3.0, 2.375), (0.0, 0.5), (-3.0, 2.375), (-3.0, -1.0)] {
        assert!(
            plot.operating_region[0]
                .points
                .iter()
                .any(|p| (p.r - corner.0).hypot(p.x - corner.1) < 1.0e-9),
            "corner {corner:?}"
        );
    }
    assert_eq!(plot.operating_region[0].points.len(), 6);
    // The shape as set is the whole polygon: 8 x 4 less the triangle of the
    // notch, 8 x 2.5 / 2 = 10.
    assert_close(0.5 * twice_loop_area(&plot.characteristic[0]), 22.0, 1.0e-12);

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
    let piece = (12.0 - 24.0 * 20.0_f64.to_radians().tan()) / 2.0;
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
    assert_eq!(built(&gone).ray_test(0.0).unwrap().reach, 0.0);
}

#[test]
fn blinders_and_load_region_lines_are_clipped() {
    let s = with_arc(
        with_blinders(mho(10.0, 0.0, 85.0), 2.0, 85.0, BlinderMeasure::RAxisIntercept),
        4.0,
        40.0,
        -20.0,
    );
    let plot = built(&s).plot(30.0).unwrap();
    assert_eq!(plot.blinders.len(), 2);
    let d = 2.0 * 85.0_f64.to_radians().sin();
    let (nr, nx) = (85.0_f64.to_radians().sin(), -(85.0_f64.to_radians().cos()));
    for (line, side) in plot.blinders.iter().zip([1.0, -1.0]) {
        assert!(line.open_ended && !line.closed);
        assert_eq!(line.points.len(), 2);
        for p in &line.points {
            // On the blinder and on the clip circle.
            assert_close(nr * p.r + nx * p.x, side * d, 1.0e-12);
            assert_close(p.r.hypot(p.x), 30.0, 1.0e-12);
        }
    }
    assert_eq!(plot.load_encroachment.len(), 1);
    let boundary = &plot.load_encroachment[0];
    assert!(boundary.open_ended && !boundary.closed);
    // Ray at +40 from the clip radius in, the arc of 4 ohm from +40 down to
    // -20 degrees in 12 steps of 5 degrees, ray at -20 out to the clip
    // radius: 1 + 13 + 1 points.
    assert_eq!(boundary.points.len(), 15);
    let polar = |p: &Point| (p.r.hypot(p.x), p.x.atan2(p.r).to_degrees());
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

    // resistiveReach: R = 3 between -35 and +35 degrees, then the two rays.
    let s = with_resistive(mho(10.0, 2.0, 85.0), 3.0, 35.0);
    let plot = built(&s).plot(30.0).unwrap();
    let boundary = &plot.load_encroachment[0];
    assert_eq!(boundary.points.len(), 4);
    let height = 3.0 * 35.0_f64.to_radians().tan();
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
        assert_close(p.r.hypot(p.x), 3.5, 1.0e-12);
    }
}

#[test]
fn limit_arc_load_ray_and_clip_radius() {
    // Architecture 17.5: the arc from -30 to +120 degrees, 31 points.
    let arc = limit_arc(6.9865).unwrap();
    assert_eq!(arc.points.len(), 31);
    assert!(!arc.closed && !arc.open_ended);
    for (k, p) in arc.points.iter().enumerate() {
        assert_close(p.r.hypot(p.x), 6.9865, 1.0e-12);
        assert_close(p.x.atan2(p.r).to_degrees(), -30.0 + 5.0 * k as f64, 1.0e-12);
    }
    // Three times the largest of the limits and the forward reach.
    assert_eq!(plot_clip_radius(&[6.9865, 7.7353], 7.0).unwrap(), 3.0 * 7.7353);
    assert_eq!(plot_clip_radius(&[6.9865, 7.7353], 20.0).unwrap(), 60.0);
    assert_eq!(plot_clip_radius(&[], 20.0).unwrap(), 60.0);
    assert_eq!(built(&mho(20.0, 8.0, 85.0)).plot_clip_radius(&[6.9865]).unwrap(), 60.0);
    assert_eq!(built(&quad(8.0, 1.5, 3.0, 70.0)).plot_clip_radius(&[2.0]).unwrap(), 24.0);
    // A polygon has no forward reach: its extent is used, here |(-1, 7)|.
    assert_close(
        built(&polygon(&P1)).plot_clip_radius(&[2.0]).unwrap(),
        3.0 * 50.0_f64.sqrt(),
        1.0e-12,
    );
    // The load ray from the limit point outward.
    let line = load_ray(58.7, 6.9865, 23.0).unwrap();
    assert!(line.open_ended && !line.closed);
    assert_eq!(line.points.len(), 2);
    assert_eq!(line.points[0], limit_point(58.7, 6.9865).unwrap());
    assert_close(line.points[0].r, 6.9865 * 58.7_f64.to_radians().cos(), 1.0e-13);
    assert_close(line.points[0].x, 6.9865 * 58.7_f64.to_radians().sin(), 1.0e-13);
    assert_close(line.points[1].r, 23.0 * 58.7_f64.to_radians().cos(), 1.0e-13);
    assert_close(line.points[1].x, 23.0 * 58.7_f64.to_radians().sin(), 1.0e-13);
}

#[test]
fn plot_geometry_is_turned_and_scaled() {
    let s = with_arc(
        with_blinders(mho(10.0, 2.0, 80.0), 3.0, 80.0, BlinderMeasure::RAxisIntercept),
        4.0,
        40.0,
        -20.0,
    );
    let plot = built(&s).plot(30.0).unwrap();
    // Reversed orientation and 0.04 primary ohm per relay ohm.
    let turned = plot.transformed(0.04, 180.0).unwrap();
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
        assert_eq!((before.closed, before.open_ended), (after.closed, after.open_ended));
        assert_eq!(before.points.len(), after.points.len());
        for (p, q) in before.points.iter().zip(&after.points) {
            assert_eq!((q.r, q.x), (0.04 * -p.r, 0.04 * -p.x));
        }
    }
    assert_eq!(lines, 6);
    // A quarter turn: (r, x) becomes (-x, r).
    let quarter = plot.operating_region[0].transformed(1.0, 90.0).unwrap();
    for (p, q) in plot.operating_region[0].points.iter().zip(&quarter.points) {
        assert_eq!((q.r, q.x), (-p.x, p.r));
    }
    // 30 degrees.
    let turned = plot.operating_region[0].transformed(2.0, 30.0).unwrap();
    let (sin, cos) = 30.0_f64.to_radians().sin_cos();
    for (p, q) in plot.operating_region[0].points.iter().zip(&turned.points) {
        assert_close(q.r, 2.0 * (p.r * cos - p.x * sin), 1.0e-12);
        assert_close(q.x, 2.0 * (p.r * sin + p.x * cos), 1.0e-12);
    }
}

// ---------------------------------------------------------------------------
// Missing and invalid settings, arguments
// ---------------------------------------------------------------------------

fn problems(s: &DistanceSettings) -> SettingsProblems {
    match characteristic(s) {
        Err(DistanceError::Settings(p)) => p,
        other => panic!("settings problems expected, got {other:?}"),
    }
}

fn invalid_reason(s: &DistanceSettings, field: DistanceField) -> Option<InvalidReason> {
    match characteristic(s) {
        Err(DistanceError::Settings(p)) => p.invalid.iter().find(|i| i.field == field).map(|i| i.reason),
        _ => None,
    }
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
    s.polygon = vec![ImpedancePoint { r: f64::NAN, x: 0.0 }];
    assert!(characteristic(&s).is_ok());
    // Polygon: no corners entered. Nothing else is needed.
    let p = problems(&polygon(&[]));
    assert_eq!(p.missing, vec![F::Polygon]);
    assert!(characteristic(&polygon(&P1)).is_ok());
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
        vec![F::LoadEncroachmentResistiveReach, F::LoadEncroachmentAngleDeg]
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
    let out_of_range = |r: Option<InvalidReason>| matches!(r, Some(InvalidReason::OutOfRange { .. }));
    // Reach: greater than 0.
    for reach in [0.0, -1.0] {
        assert!(out_of_range(invalid_reason(&mho(reach, 0.0, 85.0), F::Reach)));
        assert!(out_of_range(invalid_reason(&quad(reach, 0.0, 3.0, 85.0), F::Reach)));
    }
    assert_eq!(invalid_reason(&mho(f64::NAN, 0.0, 85.0), F::Reach), Some(InvalidReason::NotFinite));
    assert_eq!(invalid_reason(&mho(f64::INFINITY, 0.0, 85.0), F::Reach), Some(InvalidReason::NotFinite));
    assert_eq!(invalid_reason(&mho(1.0e10, 0.0, 85.0), F::Reach), Some(InvalidReason::OutOfSupportedRange));
    assert_eq!(invalid_reason(&mho(1.0e-10, 0.0, 85.0), F::Reach), Some(InvalidReason::OutOfSupportedRange));
    assert!(characteristic(&mho(MAX_OHMS, 0.0, 85.0)).is_ok());
    assert!(characteristic(&mho(MIN_OHMS, 0.0, 85.0)).is_ok());
    // Offset: not negative in the forward form and for the quadrilateral,
    // any sign in the diameter form.
    assert_eq!(
        invalid_reason(&mho(8.0, -0.1, 85.0), F::Offset),
        Some(InvalidReason::OutOfRange {
            min: Some(0.0),
            min_inclusive: true,
            max: None,
            max_inclusive: false
        })
    );
    assert!(out_of_range(invalid_reason(&quad(8.0, -0.1, 3.0, 85.0), F::Offset)));
    assert!(characteristic(&mho_diameter(8.0, -0.1, 85.0)).is_ok());
    assert!(characteristic(&mho_diameter(8.0, 0.1, 85.0)).is_ok());
    assert_eq!(invalid_reason(&mho_diameter(8.0, f64::NAN, 85.0), F::Offset), Some(InvalidReason::NotFinite));
    // MTA: greater than 0, at most 90.
    for mta in [0.0, -5.0, 90.000_001, 180.0] {
        assert_eq!(
            invalid_reason(&mho(8.0, 0.0, mta), F::MtaDeg),
            Some(InvalidReason::OutOfRange {
                min: Some(0.0),
                min_inclusive: false,
                max: Some(90.0),
                max_inclusive: true
            })
        );
    }
    assert!(characteristic(&mho(8.0, 0.0, 90.0)).is_ok());
    // Comparator angle: greater than 0 and less than 180; the kernel
    // evaluates 1e-6 to 180 - 1e-6.
    for angle in [0.0, 180.0, -60.0, 200.0] {
        assert!(out_of_range(invalid_reason(&lens(8.0, 0.0, 85.0, angle), F::ComparatorAngleDeg)));
    }
    for angle in [1.0e-7, 179.999_999_9] {
        assert_eq!(
            invalid_reason(&lens(8.0, 0.0, 85.0, angle), F::ComparatorAngleDeg),
            Some(InvalidReason::OutOfSupportedRange)
        );
    }
    assert!(characteristic(&lens(8.0, 0.0, 85.0, 1.0e-6)).is_ok());
    // Sides of a quadrilateral and blinders: at least 1e-6 degree from the
    // R axis. A mho may lie at any angle above 0.
    assert_eq!(
        invalid_reason(&quad(8.0, 0.0, 3.0, 1.0e-7), F::MtaDeg),
        Some(InvalidReason::OutOfSupportedRange)
    );
    assert!(characteristic(&quad(8.0, 0.0, 3.0, MIN_LINE_ANGLE_DEG)).is_ok());
    assert!(characteristic(&mho(8.0, 0.0, 1.0e-7)).is_ok());
    for measure in [BlinderMeasure::RAxisIntercept, BlinderMeasure::Perpendicular] {
        assert_eq!(
            invalid_reason(&with_blinders(mho(8.0, 0.0, 85.0), 2.0, 1.0e-7, measure), F::BlindersAngleDeg),
            Some(InvalidReason::OutOfSupportedRange)
        );
        assert!(characteristic(&with_blinders(mho(8.0, 0.0, 85.0), 2.0, MIN_LINE_ANGLE_DEG, measure)).is_ok());
    }
    // Quadrilateral: resistive reach greater than 0.
    assert!(out_of_range(invalid_reason(&quad(8.0, 0.0, 0.0, 85.0), F::ResistiveReach)));
    // Blinders.
    let b = |reach: f64, angle: f64| with_blinders(mho(8.0, 0.0, 85.0), reach, angle, BlinderMeasure::RAxisIntercept);
    assert!(out_of_range(invalid_reason(&b(0.0, 85.0), F::BlindersResistiveReach)));
    assert!(out_of_range(invalid_reason(&b(2.0, 0.0), F::BlindersAngleDeg)));
    assert!(out_of_range(invalid_reason(&b(2.0, 90.5), F::BlindersAngleDeg)));
    assert!(characteristic(&b(2.0, 90.0)).is_ok());
    // Load encroachment.
    let arc = |reach: f64, pos: f64, neg: f64| with_arc(mho(8.0, 0.0, 85.0), reach, pos, neg);
    assert!(out_of_range(invalid_reason(&arc(0.0, 30.0, -10.0), F::LoadEncroachmentReach)));
    assert!(out_of_range(invalid_reason(&arc(4.0, 0.0, -10.0), F::LoadEncroachmentPositiveAngleDeg)));
    assert!(out_of_range(invalid_reason(&arc(4.0, 90.0, -10.0), F::LoadEncroachmentPositiveAngleDeg)));
    assert!(out_of_range(invalid_reason(&arc(4.0, 30.0, 0.5), F::LoadEncroachmentNegativeAngleDeg)));
    assert!(out_of_range(invalid_reason(&arc(4.0, 30.0, -90.5), F::LoadEncroachmentNegativeAngleDeg)));
    assert!(characteristic(&arc(4.0, 30.0, 0.0)).is_ok());
    assert!(characteristic(&arc(4.0, 30.0, -90.0)).is_ok());
    let rr = |reach: f64, angle: f64| with_resistive(mho(8.0, 0.0, 85.0), reach, angle);
    assert!(out_of_range(invalid_reason(&rr(-3.0, 30.0), F::LoadEncroachmentResistiveReach)));
    assert!(out_of_range(invalid_reason(&rr(3.0, 0.0), F::LoadEncroachmentAngleDeg)));
    assert!(out_of_range(invalid_reason(&rr(3.0, 90.0), F::LoadEncroachmentAngleDeg)));
    // Every problem of one element is reported at once, in field order.
    let mut s = with_blinders(lens(-8.0, -1.0, 0.0, 180.0), -2.0, 0.0, BlinderMeasure::Perpendicular);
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
fn polygons_that_are_not_simple_are_invalid_inputs() {
    let reason = |pts: &[(f64, f64)]| invalid_reason(&polygon(pts), DistanceField::Polygon);
    // Fewer than three different corners.
    assert_eq!(reason(&[(1.0, 1.0)]), Some(InvalidReason::PolygonTooFewPoints { distinct: 1 }));
    assert_eq!(reason(&[(1.0, 1.0), (2.0, 2.0)]), Some(InvalidReason::PolygonTooFewPoints { distinct: 2 }));
    assert_eq!(
        reason(&[(1.0, 1.0), (1.0, 1.0), (2.0, 2.0), (1.0, 1.0)]),
        Some(InvalidReason::PolygonTooFewPoints { distinct: 2 })
    );
    // A bow tie: the edges 0 and 2 cross.
    assert_eq!(
        reason(&[(0.0, 0.0), (2.0, 2.0), (2.0, 0.0), (0.0, 2.0)]),
        Some(InvalidReason::PolygonEdgesCross {
            first_edge: 0,
            second_edge: 2
        })
    );
    // A corner that touches another edge.
    assert_eq!(
        reason(&[(0.0, 0.0), (4.0, 0.0), (4.0, 4.0), (2.0, 0.0), (0.0, 4.0)]),
        Some(InvalidReason::PolygonEdgesCross {
            first_edge: 0,
            second_edge: 2
        })
    );
    // An edge that folds back onto the one before.
    assert_eq!(
        reason(&[(0.0, 0.0), (4.0, 0.0), (2.0, 0.0), (2.0, 3.0)]),
        Some(InvalidReason::PolygonEdgesCross {
            first_edge: 0,
            second_edge: 1
        })
    );
    // Three corners on one line: the closing edge lies on the other two.
    assert!(matches!(
        reason(&[(0.0, 0.0), (1.0, 1.0), (3.0, 3.0)]),
        Some(InvalidReason::PolygonEdgesCross { .. }) | Some(InvalidReason::PolygonHasNoArea)
    ));
    // A coordinate that is not a number, with its index.
    assert_eq!(
        reason(&[(0.0, 0.0), (1.0, f64::NAN), (3.0, 3.0), (0.0, 2.0)]),
        Some(InvalidReason::PolygonPointInvalid { index: 1 })
    );
    assert_eq!(
        reason(&[(0.0, 0.0), (1.0, 0.0), (2.0e9, 3.0)]),
        Some(InvalidReason::PolygonPointInvalid { index: 2 })
    );
    // Collinear corners along an edge are harmless.
    assert!(characteristic(&polygon(&[(0.0, 0.0), (1.0, 0.0), (2.0, 0.0), (2.0, 2.0), (0.0, 2.0)])).is_ok());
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
        assert_eq!(argument(c.ray_test(theta).unwrap_err()), (A::ThetaDeg, P::NotFinite));
        assert_eq!(argument(c.compare_with_limit(theta, 5.0).unwrap_err()), (A::ThetaDeg, P::NotFinite));
        assert_eq!(argument(c.max_reach_at_mta(theta, 5.0).unwrap_err()), (A::ThetaDeg, P::NotFinite));
        assert_eq!(argument(c.reshaped_comparison(theta, 5.0).unwrap_err()), (A::ThetaDeg, P::NotFinite));
        assert_eq!(argument(limit_point(theta, 5.0).unwrap_err()), (A::ThetaDeg, P::NotFinite));
        assert_eq!(argument(c.operates_in_sector(theta, 90.0).unwrap_err()), (A::Sector, P::NotFinite));
    }
    for (limit, problem) in [
        (f64::NAN, P::NotFinite),
        (f64::INFINITY, P::NotFinite),
        (0.0, P::NotPositive),
        (-3.0, P::NotPositive),
        (1.0e-10, P::OutOfSupportedRange),
        (1.0e10, P::OutOfSupportedRange),
    ] {
        assert_eq!(argument(c.compare_with_limit(58.7, limit).unwrap_err()), (A::Limit, problem));
        assert_eq!(argument(c.max_reach_at_mta(58.7, limit).unwrap_err()), (A::Limit, problem));
        assert_eq!(argument(c.reshaped_comparison(58.7, limit).unwrap_err()), (A::Limit, problem));
        assert_eq!(argument(limit_arc(limit).unwrap_err()), (A::Limit, problem));
        assert_eq!(argument(load_ray(58.7, limit, 30.0).unwrap_err()), (A::Limit, problem));
        assert_eq!(argument(plot_clip_radius(&[limit], 5.0).unwrap_err()), (A::Limit, problem));
        assert_eq!(argument(plot_clip_radius(&[5.0], limit).unwrap_err()), (A::ForwardReach, problem));
    }
    assert_eq!(argument(c.contains(Point { r: f64::NAN, x: 0.0 }).unwrap_err()), (A::Point, P::NotFinite));
    assert_eq!(argument(c.contains(Point { r: 0.0, x: f64::INFINITY }).unwrap_err()), (A::Point, P::NotFinite));
    assert_eq!(argument(c.operates_in_sector(90.0, 90.0).unwrap_err()), (A::Sector, P::EmptySector));
    assert_eq!(argument(c.operates_in_sector(90.0, 0.0).unwrap_err()), (A::Sector, P::EmptySector));
    assert_eq!(argument(c.operates_in_sector(0.0, 360.5).unwrap_err()), (A::Sector, P::EmptySector));
    assert_eq!(argument(c.plot(f64::NAN).unwrap_err()), (A::ClipRadius, P::NotFinite));
    assert_eq!(argument(c.plot(0.0).unwrap_err()), (A::ClipRadius, P::NotPositive));
    assert_eq!(argument(c.plot(1.0e13).unwrap_err()), (A::ClipRadius, P::OutOfSupportedRange));
    // The load ray starts at the limit: the clip radius must lie beyond it.
    assert_eq!(argument(load_ray(58.7, 7.0, 7.0).unwrap_err()), (A::ClipRadius, P::OutOfSupportedRange));
    let plot = c.plot(30.0).unwrap();
    assert_eq!(argument(plot.transformed(0.0, 0.0).unwrap_err()), (A::Factor, P::NotPositive));
    assert_eq!(argument(plot.transformed(f64::NAN, 0.0).unwrap_err()), (A::Factor, P::NotFinite));
    assert_eq!(argument(plot.transformed(1.0, f64::NAN).unwrap_err()), (A::RotationDeg, P::NotFinite));
    // A factor that takes a coordinate (10 ohms here) past the largest f64.
    assert!(plot.transformed(1.0e305, 0.0).is_ok());
    assert_eq!(argument(plot.transformed(1.0e308, 0.0).unwrap_err()), (A::Factor, P::OutOfSupportedRange));
    assert_eq!(argument(scaled_settings(&mho(1.0, 0.0, 85.0), 0.0).unwrap_err()), (A::Factor, P::NotPositive));
    assert_eq!(argument(scaled_settings(&mho(1.0, 0.0, 85.0), f64::NAN).unwrap_err()), (A::Factor, P::NotFinite));
    // Angles of any size are accepted and reduced.
    assert_eq!(c.ray_test(58.7 + 3600.0).unwrap().intervals.len(), 1);
    assert_close(c.ray_test(58.7 + 3600.0).unwrap().reach, c.ray_test(58.7).unwrap().reach, 1.0e-10);
    // The error has a readable text.
    let text = characteristic(&DistanceSettings::default()).unwrap_err().to_string();
    assert!(text.contains("3 setting(s) not entered"), "{text}");
}

#[test]
fn scaled_settings_multiplies_every_length_and_no_angle() {
    // Primary ohms to relay ohms with CTR 5000 and VTR 200: factor 25.
    let mut s = with_arc(
        with_blinders(quad(0.32, 0.06, 0.12, 70.0), 0.08, 85.0, BlinderMeasure::RAxisIntercept),
        0.16,
        40.0,
        -20.0,
    );
    s.comparator_angle_deg = Some(60.0);
    s.polygon = vec![ImpedancePoint { r: 0.04, x: -0.08 }];
    let out = scaled_settings(&s, 25.0).unwrap();
    assert_eq!(out.reach, Some(0.32 * 25.0));
    assert_eq!(out.offset, Some(0.06 * 25.0));
    assert_eq!(out.resistive_reach, Some(0.12 * 25.0));
    assert_eq!(out.polygon, vec![ImpedancePoint { r: 0.04 * 25.0, x: -0.08 * 25.0 }]);
    assert_eq!(out.mta_deg, Some(70.0));
    assert_eq!(out.comparator_angle_deg, Some(60.0));
    assert_eq!(out.shape, s.shape);
    assert_eq!(out.offset_form, s.offset_form);
    assert_eq!(out.unit, s.unit);
    let b = out.blinders.unwrap();
    assert_eq!((b.resistive_reach, b.angle_deg, b.measure), (Some(2.0), Some(85.0), BlinderMeasure::RAxisIntercept));
    assert_eq!(
        out.load_encroachment,
        Some(LoadEncroachment::ImpedanceArc {
            reach: Some(4.0),
            positive_angle_deg: Some(40.0),
            negative_angle_deg: Some(-20.0)
        })
    );
    let out = scaled_settings(&with_resistive(mho(1.0, 0.0, 85.0), 0.12, 35.0), 25.0).unwrap();
    assert_eq!(
        out.load_encroachment,
        Some(LoadEncroachment::ResistiveReach {
            resistive_reach: Some(3.0),
            angle_deg: Some(35.0)
        })
    );
    // What is not entered stays not entered.
    let out = scaled_settings(&DistanceSettings::default(), 25.0).unwrap();
    assert_eq!(out, DistanceSettings::default());
    // The scaled characteristic is the characteristic scaled.
    let small = mho(0.332, 0.1, 85.0);
    let large = scaled_settings(&small, 25.0).unwrap();
    assert_close(ray(&large, 58.7).reach, 25.0 * ray(&small, 58.7).reach, 1.0e-12);
}

// ---------------------------------------------------------------------------
// Agreement with the catalogue
// ---------------------------------------------------------------------------

const ALL_FIELDS: [DistanceField; 13] = [
    DistanceField::Reach,
    DistanceField::Offset,
    DistanceField::ResistiveReach,
    DistanceField::MtaDeg,
    DistanceField::ComparatorAngleDeg,
    DistanceField::Polygon,
    DistanceField::BlindersResistiveReach,
    DistanceField::BlindersAngleDeg,
    DistanceField::LoadEncroachmentReach,
    DistanceField::LoadEncroachmentPositiveAngleDeg,
    DistanceField::LoadEncroachmentNegativeAngleDeg,
    DistanceField::LoadEncroachmentResistiveReach,
    DistanceField::LoadEncroachmentAngleDeg,
];

/// Settings that use `field`, with `value` in it and every other setting
/// valid.
fn settings_with(field: DistanceField, value: f64) -> DistanceSettings {
    use DistanceField as F;
    let mut s = with_blinders(lens(8.0, 1.0, 80.0, 70.0), 3.0, 80.0, BlinderMeasure::RAxisIntercept);
    s.resistive_reach = Some(3.0);
    s = match field {
        F::LoadEncroachmentResistiveReach | F::LoadEncroachmentAngleDeg => with_resistive(s, 3.0, 30.0),
        _ => with_arc(s, 4.0, 30.0, -10.0),
    };
    if field == F::ResistiveReach {
        s.shape = DistanceShape::Quadrilateral;
    }
    match field {
        F::Reach => s.reach = Some(value),
        F::Offset => s.offset = Some(value),
        F::ResistiveReach => s.resistive_reach = Some(value),
        F::MtaDeg => s.mta_deg = Some(value),
        F::ComparatorAngleDeg => s.comparator_angle_deg = Some(value),
        F::Polygon => {}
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
    // Every distance field of the catalogue is a field of the kernel.
    assert_eq!(specs.len(), 11);
    for spec in specs {
        let field = *ALL_FIELDS
            .iter()
            .find(|f| f.path() == spec.path)
            .unwrap_or_else(|| panic!("no kernel field for {}", spec.path));
        let mut probes = vec![1.0, 30.0, -30.0];
        for bound in [spec.min, spec.max].into_iter().flatten() {
            probes.extend([bound, bound - 1.0e-3, bound + 1.0e-3]);
        }
        for value in probes {
            let allowed_by_catalogue = spec.min.is_none_or(|m| value > m || (spec.min_inclusive && value == m))
                && spec.max.is_none_or(|m| value < m || (spec.max_inclusive && value == m));
            let refused = matches!(
                invalid_reason(&settings_with(field, value), field),
                Some(InvalidReason::OutOfRange { .. })
            );
            // The one place where the kernel is narrower than the
            // catalogue: negative load angles below -90 degrees (RULE-GAP).
            let narrower = field == DistanceField::LoadEncroachmentNegativeAngleDeg && value < -90.0;
            assert_eq!(refused, !allowed_by_catalogue || narrower, "{} = {value}", spec.path);
        }
    }
    // The paths are those of architecture 19.1 and are all different.
    for (i, a) in ALL_FIELDS.iter().enumerate() {
        assert!(a.path().starts_with("function."));
        for b in &ALL_FIELDS[i + 1..] {
            assert_ne!(a.path(), b.path());
        }
    }
    assert!(DistanceField::Reach.is_length() && !DistanceField::MtaDeg.is_length());
    assert_eq!(ALL_FIELDS.iter().filter(|f| f.is_length()).count(), 7);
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

fn distance_to_loops(loops: &[Polyline], p: Point) -> f64 {
    loops
        .iter()
        .flat_map(|line| line.points.windows(2))
        .map(|w| super::geom::distance_to_segment(p, w[0], w[1]))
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
        if s.mta_deg.unwrap() < 1.0
            || !(20.0..=160.0).contains(&s.comparator_angle_deg.unwrap())
            || s.blinders.as_ref().is_some_and(|b| b.angle_deg.unwrap() < 1.0)
        {
            continue;
        }
        let Ok(c) = characteristic(&s) else { continue };
        let plot = c.plot(3.0 * c.extent()).unwrap();
        let loops = &plot.operating_region;
        for line in loops {
            assert!(line.closed && !line.open_ended && line.points.len() >= 4, "{s:?}");
            assert_eq!(line.points.first(), line.points.last());
            // Every point of the outline is a point of the boundary.
            for p in &line.points {
                assert!(c.contains(*p).unwrap(), "{p:?} of the outline of {s:?}");
            }
        }
        let largest_radius = match c.shape() {
            ShapeGeometry::Mho { radius, .. } => *radius,
            ShapeGeometry::Lens { arc_radius, .. } => *arc_radius,
            _ => 0.0,
        }
        .max(match c.load_region() {
            Some(LoadRegionGeometry::ImpedanceArc { reach, .. }) => reach,
            _ => 0.0,
        });
        let margin = 1.0e-7 * c.extent() + 1.0e-3 * largest_radius;
        // Box around the outline, a little larger.
        let all = || loops.iter().flat_map(|l| l.points.iter());
        let (mut lo, mut hi) = (Point { r: -c.extent(), x: -c.extent() }, Point { r: c.extent(), x: c.extent() });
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
    // The comparison had something to compare.
    assert!(tested > 600, "tested {tested}");
    assert!(points > 80_000 && operating > 30_000, "points {points}, operating {operating}");
}

#[test]
fn dbg_case_1() {
    let mut s = polygon(&[
        (340.4805702631619, 467.16094389388064),
        (-51.77274893624769, 283.30527944183694),
        (-388.80321148247833, 607.5753446218989),
        (-563.495673018365, -295.51085130343915),
        (-20.40919871194317, -399.9708845138549),
        (172.30577240930262, -117.8170593183667),
    ]);
    s = with_blinders(s, 0.002388568093270542, 5.057321769559253, BlinderMeasure::RAxisIntercept);
    let c = built(&s);
    let plot = c.plot(3.0 * c.extent()).unwrap();
    eprintln!("extent {}", c.extent());
    for l in &plot.operating_region {
        eprintln!("loop closed {} open {} n {}: {:?}", l.closed, l.open_ended, l.points.len(), l.points);
    }
    eprintln!("ray 5.057: {:?}", c.ray_test(5.057321769559253).unwrap());
    eprintln!("ray 185.057: {:?}", c.ray_test(185.057321769559253).unwrap());
}
