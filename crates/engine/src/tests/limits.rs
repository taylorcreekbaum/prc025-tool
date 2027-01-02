//! The layers from the located element to the limit of every option
//! (architecture 8 to 10.1), on plants built here.
//!
//! - The worked examples of the standard: every value that
//!   `spec/examples/S1.json` to `S4.json` print and that these layers form
//!   is reproduced from a plant with the inputs of the examples, at the
//!   digits printed. What an example prints at the relay (secondary
//!   quantities, the reach at the maximum torque angle) is formed by the
//!   layers that read the setting and the ratios, and is named here as left
//!   to them.
//! - Every option of Table 1 is calculated by a plant of this file, and
//!   every diagnostic and every "not supported" reason that these layers
//!   raise is raised by one plant and absent from one that comes close.
//! - No default stands in for a value: over all cases, an input that an
//!   available option reads is taken out, and the option is then
//!   `missingInputs` at that input and has no limit, or the rule that gives
//!   the value a second source is named.
//! - More generation behind an element never makes a limit less
//!   restrictive, and a configuration that is de-selected changes the
//!   limit of no other.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::{json, Value};

use super::alterations::{case_projects, found, found_in, Prng};
use super::location::{
    bus, ct, e21, e51, e51vc, e67, grid, line, load, located, node, plant, relay, sync,
    transformer, vt,
};
use crate::catalog::{DiagnosticCode as D, NotSupportedCode as N};
use crate::configurations::rounded;
use crate::eval::options::{Detail, OptionLimits};
use crate::eval::{ElementFacts, Located};
use crate::result::{Availability, CalcStep, Diagnostic, MeasurementUse, RefTarget, Severity};

// ---------------------------------------------------------------------------
// What the layers returned
// ---------------------------------------------------------------------------

pub(super) fn element<'a>(found: &'a Located, id: &str) -> &'a ElementFacts {
    (found.elements.iter())
        .find(|element| element.element_id == id)
        .unwrap_or_else(|| panic!("no element {id}"))
}

pub(super) fn option<'a>(facts: &'a ElementFacts, id: &str) -> &'a OptionLimits {
    (facts.options.iter())
        .find(|option| option.result.option == id)
        .unwrap_or_else(|| {
            let cell: Vec<&str> = (facts.options.iter())
                .map(|option| option.result.option.as_str())
                .collect();
            panic!("{}: no option {id} among {cell:?}", facts.element_id)
        })
}

fn availability(found: &Located, element_id: &str, option_id: &str) -> Availability {
    option(element(found, element_id), option_id)
        .result
        .availability
}

/// The calculation of an available option: that of an option evaluated
/// once, otherwise that of the configuration with the most units in
/// service.
pub(super) fn calculation(found: &Located, element_id: &str, option_id: &str) -> Detail {
    let facts = element(found, element_id);
    let option = option(facts, option_id);
    let result = &option.result;
    assert_eq!(
        result.availability,
        Availability::Available,
        "{element_id}, option {option_id}: {}",
        result.availability_reason
    );
    // An option evaluated once has one calculation, with no configuration.
    if let [once] = option.details.as_slice() {
        if once.configuration_id.is_empty() {
            assert!(result.configurations.is_empty());
            assert_eq!(result.limit, once.limit);
            assert_eq!(result.voltage, once.voltage);
            return once.clone();
        }
    }
    let all = (facts.configurations.iter())
        .max_by_key(|configuration| configuration.summary.in_service.len())
        .expect("a configuration");
    (option.details.iter())
        .find(|detail| detail.configuration_id == all.summary.id)
        .expect("the configuration with every unit in service")
        .clone()
}

fn step<'a>(detail: &'a Detail, symbol: &str) -> &'a CalcStep {
    (detail.steps.iter())
        .find(|step| step.symbol == symbol)
        .unwrap_or_else(|| {
            let symbols: Vec<&str> = detail.steps.iter().map(|s| s.symbol.as_str()).collect();
            panic!("no step {symbol} among {symbols:?}")
        })
}

fn value(detail: &Detail, symbol: &str) -> f64 {
    step(detail, symbol).value.expect("a value")
}

fn angle(detail: &Detail, symbol: &str) -> f64 {
    step(detail, symbol).angle_deg.expect("an angle")
}

fn voltage(detail: &Detail) -> f64 {
    let basis = detail.voltage.as_ref().expect("a voltage");
    basis.voltage_kv.as_ref().expect("a voltage in kV").value
}

pub(super) fn limit(detail: &Detail) -> f64 {
    let limit = detail.limit.as_ref().expect("a limit");
    limit.primary.as_ref().expect("a primary limit").value
}

pub(super) fn load_angle(detail: &Detail) -> f64 {
    let limit = detail.limit.as_ref().expect("a limit");
    limit.load_angle_deg.as_ref().expect("a load angle").value
}

fn codes(facts: &ElementFacts) -> Vec<D> {
    facts.limit_diagnostics().iter().map(|d| d.code).collect()
}

fn raised(facts: &ElementFacts, code: D) -> Option<Diagnostic> {
    (facts.limit_diagnostics().into_iter()).find(|diagnostic| diagnostic.code == code)
}

/// The place of a diagnostic or of a missing input: the node or the
/// element, and the path.
pub(super) fn place(at: &crate::result::InputRef) -> (String, String) {
    let id = match at.target {
        RefTarget::Node => at.node_id.clone(),
        RefTarget::Element => at.element_id.clone(),
        _ => None,
    };
    (id.unwrap_or_default(), at.path.clone())
}

fn missing_places(facts: &ElementFacts) -> Vec<(String, String)> {
    (facts.limit_missing().iter())
        .map(|input| place(&input.at))
        .collect()
}

// ---------------------------------------------------------------------------
// The plants of the worked examples (PRC-025-2, pp. 57-58)
// ---------------------------------------------------------------------------

/// A simulation result, entered completely.
pub(super) fn simulated(mvar: f64, kv: f64, location: &str, mw: f64) -> Value {
    json!({ "maxMvar": mvar, "coincidentKv": kv, "location": location, "initialMw": mw,
        "reference": "Field-forcing study", "date": "2026-01-15",
        "case": "0.85 per unit at the high-voltage terminals before field-forcing" })
}

/// The synchronous unit of the examples: 903 MVA at 0.85, 22 kV, 700.0 MW
/// reported, with the simulated values of the "c" examples at its bus
/// (827.4 Mvar at 0.989 x 22 kV).
pub(super) fn example_unit(id: &str) -> Value {
    node(
        id,
        json!({ "type": "syncGenerator", "nameplateMva": 903.0, "ratedPf": 0.85, "ratedKv": 22.0,
            "grossMwReported": 700.0, "fieldForcing": simulated(827.4, 21.758, "generatorBus", 700.0) }),
    )
}

/// The GSU of the examples: 903 MVA, 12.14 % on its rating, 22 kV to
/// 346.5 kV in service on a 345 kV system.
pub(super) fn example_gsu(id: &str) -> Value {
    node(
        id,
        json!({ "type": "transformer2W", "role": "gsu", "maxMva": 903.0, "hvKv": 345.0, "lvKv": 22.0,
            "detc": { "type": "fitted", "winding": "hv", "inServiceKv": 346.5 },
            "impedance": { "baseMva": 903.0,
                "entry": { "type": "zOnly", "zPercent": 12.14, "resistance": { "type": "pureReactance" } } } }),
    )
}

/// One asynchronous unit of the examples: 40 MVA at 0.85.
pub(super) fn example_resource(id: &str) -> Value {
    node(
        id,
        json!({ "type": "asyncResource", "unitMva": 40.0, "unitCount": 1, "ratedPf": 0.85, "ratedKv": 22.0 }),
    )
}

pub(super) fn device(id: &str, mvar: f64) -> Value {
    node(id, json!({ "type": "reactiveDevice", "ratedMvar": mvar }))
}

/// A two-winding transformer of role `uat` with its rating.
pub(super) fn uat(id: &str, mva: f64, hv_kv: f64, lv_kv: f64) -> Value {
    node(
        id,
        json!({ "type": "transformer2W", "role": "uat", "maxMva": mva, "hvKv": hv_kv, "lvKv": lv_kv }),
    )
}

pub(super) fn with(mut value: Value, key: &str, entry: Value) -> Value {
    value[key] = entry;
    value
}

/// The element with the simulation result of the high side of the GSU of
/// the examples (440.7 Mvar at 1.02 x 345 kV).
fn with_high_side_result(element: Value) -> Value {
    with(
        element,
        "simulations",
        json!([simulated(440.7, 351.9, "gsuHighSide", 700.0)]),
    )
}

/// The synchronous unit of the examples behind its GSU, a line to the
/// grid, and a UAT at the generator bus.
///
/// ```text
/// grid - br - ctr - l1 - bh - cth - t1 - ctl - bg - ctg - g1
///                                               |  - ctu - tu - ba - la
/// ```
///
/// Relay `rg` at the unit (`g21`, `g51`, `g51vc`), `rl` toward the GSU
/// (`l21`, `l51`, `l67`), `rh` on its high side (`h21`, `h51`, `h67`) and
/// `rr` at the remote end of the line (`r21`, `r51`, `r67`).
pub(super) fn synchronous_plant() -> Value {
    plant(
        vec![
            grid("grid"),
            bus("br"),
            ct("ctr"),
            line("l1"),
            bus("bh"),
            ct("cth"),
            example_gsu("t1"),
            ct("ctl"),
            bus("bg"),
            ct("ctg"),
            example_unit("g1"),
            ct("ctu"),
            uat("tu", 60.0, 22.0, 6.9),
            bus("ba"),
            load("la"),
            vt("vtg"),
            vt("vth"),
            vt("vtr"),
            relay(
                "rg",
                &["i", "v"],
                vec![
                    e21("g21", &["i"], "v"),
                    e51("g51", &["i"]),
                    e51vc("g51vc", &["i"], "v"),
                ],
            ),
            relay(
                "rl",
                &["i", "v"],
                vec![
                    e21("l21", &["i"], "v"),
                    e51("l51", &["i"]),
                    with(e67("l67", &["i"]), "voltageInput", json!("v")),
                ],
            ),
            relay(
                "rh",
                &["i", "v"],
                vec![
                    with_high_side_result(e21("h21", &["i"], "v")),
                    with_high_side_result(e51("h51", &["i"])),
                    with_high_side_result(with(e67("h67", &["i"]), "voltageInput", json!("v"))),
                ],
            ),
            relay(
                "rr",
                &["i", "v"],
                vec![
                    e21("r21", &["i"], "v"),
                    e51("r51", &["i"]),
                    with(e67("r67", &["i"]), "voltageInput", json!("v")),
                ],
            ),
        ],
        "grid.t-br.p0 br.p1-ctr.a ctr.b-l1.a l1.b-bh.p0 bh.p1-cth.a cth.b-t1.hv t1.lv-ctl.a \
         ctl.b-bg.p0 bg.p1-ctg.a ctg.b-g1.t bg.p2-ctu.a ctu.b-tu.hv tu.lv-ba.p0 ba.p1-la.t \
         vtg.p-bg.p3 vth.p-bh.p2 vtr.p-br.p2 \
         ctg.s~rg.i vtg.s~rg.v ctl.s~rl.i vtg.s~rl.v cth.s~rh.i vth.s~rh.v ctr.s~rr.i vtr.s~rr.v",
    )
}

/// The three asynchronous units of the examples with their static
/// reactive devices (15 Mvar and 5 Mvar) behind the GSU of the examples.
///
/// ```text
/// grid - bh - cth - t1 - ctl - bc - a1, a2, a3, d1, d2
/// ```
///
/// Relay `rl` toward the GSU (`l21`, `l51`, `l67`) and `rh` on its high
/// side (`h21`, `h51`, `h67`).
pub(super) fn asynchronous_plant() -> Value {
    plant(
        vec![
            grid("grid"),
            bus("bh"),
            ct("cth"),
            example_gsu("t1"),
            ct("ctl"),
            bus("bc"),
            example_resource("a1"),
            example_resource("a2"),
            example_resource("a3"),
            device("d1", 15.0),
            device("d2", 5.0),
            vt("vtc"),
            vt("vth"),
            relay(
                "rl",
                &["i", "v"],
                vec![
                    e21("l21", &["i"], "v"),
                    e51("l51", &["i"]),
                    with(e67("l67", &["i"]), "voltageInput", json!("v")),
                ],
            ),
            relay(
                "rh",
                &["i", "v"],
                vec![
                    e21("h21", &["i"], "v"),
                    e51("h51", &["i"]),
                    with(e67("h67", &["i"]), "voltageInput", json!("v")),
                ],
            ),
        ],
        "grid.t-bh.p0 bh.p1-cth.a cth.b-t1.hv t1.lv-ctl.a ctl.b-bc.p0 bc.p1-a1.t bc.p2-a2.t \
         bc.p3-a3.t bc.p4-d1.t bc.p5-d2.t vtc.p-bc.p6 vth.p-bh.p2 \
         ctl.s~rl.i vtc.s~rl.v cth.s~rh.i vth.s~rh.v",
    )
}

/// The three asynchronous units with their devices on a feeder, and a
/// fourth unit of its own on the collector bus, so that each relay carries
/// less than the plant.
///
/// ```text
/// grid - t1 - bc - ctf - bf - a1, a2, a3, d1, d2
///              |  - ctu - a4
/// ```
///
/// Relay `rf` on the feeder (`f21`, `f51`, `f51vc`), `ru` at the fourth
/// unit (`u21`).
pub(super) fn feeder_plant() -> Value {
    plant(
        vec![
            grid("grid"),
            example_gsu("t1"),
            bus("bc"),
            ct("ctf"),
            bus("bf"),
            example_resource("a1"),
            example_resource("a2"),
            example_resource("a3"),
            device("d1", 15.0),
            device("d2", 5.0),
            ct("ctu"),
            example_resource("a4"),
            vt("vtc"),
            relay(
                "rf",
                &["i", "v"],
                vec![
                    e21("f21", &["i"], "v"),
                    e51("f51", &["i"]),
                    e51vc("f51vc", &["i"], "v"),
                ],
            ),
            relay("ru", &["i", "v"], vec![e21("u21", &["i"], "v")]),
        ],
        "grid.t-t1.hv t1.lv-bc.p0 bc.p1-ctf.a ctf.b-bf.p0 bf.p1-a1.t bf.p2-a2.t bf.p3-a3.t \
         bf.p4-d1.t bf.p5-d2.t bc.p2-ctu.a ctu.b-a4.t vtc.p-bc.p3 \
         ctf.s~rf.i vtc.s~rf.v ctu.s~ru.i vtc.s~ru.v",
    )
}

/// The synchronous unit and the three asynchronous units of the examples
/// on one bus behind the GSU.
///
/// ```text
/// grid - bh - cth - t1 - ctl - bg - g1, a1, a2, a3, d1, d2
/// ```
pub(super) fn hybrid_plant() -> Value {
    plant(
        vec![
            grid("grid"),
            bus("bh"),
            ct("cth"),
            example_gsu("t1"),
            ct("ctl"),
            bus("bg"),
            example_unit("g1"),
            example_resource("a1"),
            example_resource("a2"),
            example_resource("a3"),
            device("d1", 15.0),
            device("d2", 5.0),
            vt("vtg"),
            vt("vth"),
            relay(
                "rl",
                &["i", "v"],
                vec![
                    e21("l21", &["i"], "v"),
                    e51("l51", &["i"]),
                    with(e67("l67", &["i"]), "voltageInput", json!("v")),
                ],
            ),
            relay(
                "rh",
                &["i", "v"],
                vec![
                    with_high_side_result(e21("h21", &["i"], "v")),
                    with_high_side_result(e51("h51", &["i"])),
                    with_high_side_result(with(e67("h67", &["i"]), "voltageInput", json!("v"))),
                ],
            ),
        ],
        "grid.t-bh.p0 bh.p1-cth.a cth.b-t1.hv t1.lv-ctl.a ctl.b-bg.p0 bg.p1-g1.t bg.p2-a1.t \
         bg.p3-a2.t bg.p4-a3.t bg.p5-d1.t bg.p6-d2.t vtg.p-bg.p7 vth.p-bh.p2 \
         ctl.s~rl.i vtg.s~rl.v cth.s~rh.i vth.s~rh.v",
    )
}

/// A unit of 13.8 kV with the UAT of the examples (60 MVA, 13.8 kV) at
/// its bus, measured at 1 800 A with the unit at 80 MW.
///
/// ```text
/// grid - t1 - bg - g1
///              |  - ctu - tu - ba - la
/// ```
pub(super) fn uat_plant() -> Value {
    let mut transformer_json = uat("tu", 60.0, 13.8, 4.16);
    transformer_json["component"]["uatMeasurement"] = json!({ "currentA": 1800.0, "generatorMw": 80.0,
        "reference": "Plant historian", "date": "2026-02-01" });
    transformer_json["component"]["associatedUnits"] = json!(["g1"]);
    plant(
        vec![
            grid("grid"),
            transformer("t1", "gsu"),
            bus("bg"),
            sync("g1"),
            ct("ctu"),
            transformer_json,
            bus("ba"),
            load("la"),
            relay("ru", &["i"], vec![e51("u51", &["i"])]),
        ],
        "grid.t-t1.hv t1.lv-bg.p0 bg.p1-g1.t bg.p2-ctu.a ctu.b-tu.hv tu.lv-ba.p0 ba.p1-la.t ctu.s~ru.i",
    )
}

// ---------------------------------------------------------------------------
// The worked examples of the standard
// ---------------------------------------------------------------------------

/// The margin of a synchronous row and of an asynchronous row of Table 1.
/// An example prints its primary impedance and current before the margin;
/// the limit of the layers includes it.
const SYNCHRONOUS: f64 = 1.15;
const ASYNCHRONOUS: f64 = 1.30;

/// What the layers hold for one printed step: the equation, the symbol,
/// and the numbers in the order the step prints them.
type Held = (&'static str, &'static str, Vec<f64>);

/// The steps of an example that these layers form, from the calculation
/// of an option of the plant of the example. `remote` is the same option
/// at the remote end of the line, for the example that prints both.
fn held(example: &str, d: &Detail, remote: Option<&Detail>) -> Vec<Held> {
    let v = |symbol: &str| vec![value(d, symbol)];
    let s = |symbol: &str| vec![value(d, symbol), angle(d, symbol)];
    let volt = || vec![voltage(d)];
    let theta = || vec![load_angle(d)];
    // The primary impedance and current of an example, before the margin.
    let z = |margin: f64| vec![margin * limit(d), load_angle(d)];
    let i = |margin: f64| vec![limit(d) / margin];
    let i_at = |margin: f64, symbol: &str| vec![limit(d) / margin, -angle(d, symbol)];
    match example {
        "opt-1a" => vec![
            ("Eq. (1)", "P", v("MW_n")),
            ("Eq. (2)", "Q", v("Q_s")),
            ("Eq. (3)", "V_gen", volt()),
            ("Eq. (4)", "S", s("S_s")),
            ("Eq. (5)", "Z_pri", z(SYNCHRONOUS)),
            ("", "theta_transient_load_angle", theta()),
        ],
        "opt-1b-7b" => vec![
            ("Eq. (9)", "P", v("MW_n")),
            ("Eq. (10)", "Q", v("Q_s")),
            ("Eq. (17)", "|V_low-side|", v("V_ls")),
            ("Eq. (18)", "V_bus", volt()),
            ("Eq. (19)", "S", s("S_s")),
            ("Eq. (20)", "Z_pri", z(SYNCHRONOUS)),
            ("", "theta_transient_load_angle", theta()),
        ],
        "opt-1c-7c" => vec![
            ("", "Q", v("Q_s")),
            ("", "V_bus_simulated", volt()),
            ("", "P_Synch_reported", v("P_s")),
            ("Eq. (24)", "S", s("S_s")),
            ("Eq. (25)", "Z_pri", z(SYNCHRONOUS)),
            ("", "theta_transient_load_angle", theta()),
        ],
        "opt-2a" => vec![
            ("Eq. (29)", "P", v("MW_n")),
            ("Eq. (30)", "Q", v("Q_s")),
            ("Eq. (31)", "V_gen", volt()),
            ("Eq. (32)", "S", s("S_s")),
            ("Eq. (33)", "I_pri", i(SYNCHRONOUS)),
        ],
        "opt-2b" => vec![
            ("Eq. (36)", "P", v("MW_n")),
            ("Eq. (37)", "Q", v("Q_s")),
            ("Eq. (44)", "|V_low-side|", v("V_ls")),
            ("Eq. (45)", "V_bus", volt()),
            ("Eq. (46)", "S", s("S_s")),
            ("Eq. (47)", "I_pri", i(SYNCHRONOUS)),
        ],
        "opt-2c" => vec![
            ("", "Q", v("Q_s")),
            ("", "V_bus_simulated", volt()),
            ("", "P_Synch_reported", v("P_s")),
            ("Eq. (50)", "S", s("S_s")),
            ("Eq. (51)", "I_pri", i(SYNCHRONOUS)),
        ],
        "opt-3-6" => vec![
            ("Eq. (54)", "V_gen", volt()),
            ("Eq. (55)", "V_setting", vec![limit(d)]),
        ],
        "opt-4" => vec![
            ("Eq. (56)", "P", v("P_a")),
            ("Eq. (57)", "Q", v("Q_a")),
            ("Eq. (58)", "V_gen", volt()),
            ("Eq. (59)", "S", s("S_a")),
            ("Eq. (60)", "Z_pri", z(ASYNCHRONOUS)),
            ("", "theta_transient_load_angle", theta()),
        ],
        "opt-5a" => vec![
            ("Eq. (64)", "P", v("P_a")),
            ("Eq. (65)", "Q", v("Q_a")),
            ("Eq. (66)", "V_gen", volt()),
            ("Eq. (67)", "S", s("S_a")),
            ("Eq. (68)", "I_pri", i_at(ASYNCHRONOUS, "S_a")),
        ],
        "opt-5b" => vec![("Eq. (73)", "V_gen", volt())],
        "opt-7a-10" => vec![
            ("Eq. (77)", "P_Synch", v("MW_n")),
            ("Eq. (78)", "Q_Synch", v("Q_s")),
            (
                "Eq. (79)",
                "S_Synch",
                vec![value(d, "P_s"), value(d, "Q_s")],
            ),
            ("Eq. (80)", "P_Asynch", v("P_a")),
            ("Eq. (81)", "Q_Asynch", v("Q_a")),
            (
                "Eq. (82)",
                "S_Asynch",
                vec![value(d, "P_a"), value(d, "Q_a")],
            ),
            ("Eq. (83)", "V_gen", volt()),
            // The apparent power of this example includes both margins.
            ("Eq. (84)", "S", s("S_c")),
            ("Eq. (85)", "Z_pri", z(1.0)),
            ("", "theta_transient_load_angle", theta()),
        ],
        "opt-8a-9a" => vec![
            ("Eq. (89)", "P", v("MW_n")),
            ("Eq. (90)", "Q", v("Q_s")),
            ("Eq. (91)", "V_gen", volt()),
            ("Eq. (92)", "S", s("S_s")),
            ("Eq. (93)", "I_pri", i(SYNCHRONOUS)),
        ],
        "opt-8b-9b" => vec![
            ("Eq. (96)", "P", v("MW_n")),
            ("Eq. (97)", "Q", v("Q_s")),
            ("Eq. (104)", "|V_low-side|", v("V_ls")),
            ("Eq. (105)", "V_bus", volt()),
            ("Eq. (106)", "S", s("S_s")),
            ("Eq. (107)", "I_pri", i(SYNCHRONOUS)),
        ],
        "opt-8a-9a-11-12" => vec![
            ("Eq. (110)", "P_Synch", v("MW_n")),
            ("Eq. (111)", "Q_Synch", v("Q_s")),
            ("Eq. (112)", "S_Synch", s("S_s")),
            ("Eq. (113)", "V_gen", volt()),
            ("Eq. (115)", "P_Asynch", v("P_a")),
            ("Eq. (116)", "Q_Asynch", v("Q_a")),
            ("Eq. (117)", "V_gen", volt()),
            // Printed with the 130 % of the asynchronous row.
            (
                "Eq. (118)",
                "S_Asynch",
                vec![ASYNCHRONOUS * value(d, "S_a"), angle(d, "S_a")],
            ),
        ],
        "opt-8c-9c" => vec![
            ("", "Q", v("Q_s")),
            ("", "V_bus_simulated", volt()),
            ("", "P_reported", v("P_s")),
            ("Eq. (122)", "S", s("S_s")),
            ("Eq. (123)", "I_pri", i(SYNCHRONOUS)),
        ],
        "opt-10" => vec![
            ("Eq. (126)", "P", v("P_a")),
            ("Eq. (127)", "Q", v("Q_a")),
            ("Eq. (128)", "V_gen", volt()),
            ("Eq. (129)", "S", s("S_a")),
            ("Eq. (130)", "Z_pri", z(ASYNCHRONOUS)),
            ("", "theta_transient_load_angle", theta()),
        ],
        "opt-11-12" => vec![
            ("Eq. (134)", "P", v("P_a")),
            ("Eq. (135)", "Q", v("Q_a")),
            ("Eq. (136)", "V_gen", volt()),
            ("Eq. (137)", "S", s("S_a")),
            ("Eq. (138)", "I_pri", i_at(ASYNCHRONOUS, "S_a")),
        ],
        "opt-13a-13b" => vec![("Eq. (141)", "I_pri", v("I_r"))],
        "opt-14a" => vec![
            ("Eq. (144)", "P", v("MW_n")),
            ("Eq. (145)", "Q", v("Q_s")),
            ("Eq. (146)", "V_bus", volt()),
            ("Eq. (147)", "S", s("S_s")),
            ("", "theta_transient_load_angle", theta()),
            ("Eq. (148)", "Z_pri", z(SYNCHRONOUS)),
        ],
        "opt-14b" => vec![
            ("", "Q", v("Q_s")),
            ("", "V_bus_simulated", volt()),
            ("", "P_reported", v("P_s")),
            ("Eq. (152)", "S", s("S_s")),
            ("", "theta_transient_load_angle", theta()),
            ("Eq. (153)", "Z_pri", z(SYNCHRONOUS)),
        ],
        "opt-15a-16a" => {
            let r = remote.expect("the element at the remote end of the line");
            vec![
                ("Eq. (157)", "P", v("MW_n")),
                ("Eq. (158)", "Q", v("Q_s")),
                ("Eq. (159)", "V_bus", volt()),
                ("Eq. (160)", "S", s("S_s")),
                ("Eq. (161)", "I_pri", i_at(SYNCHRONOUS, "S_s")),
                ("Eq. (164)", "P", vec![value(r, "MW_n")]),
                ("Eq. (165)", "Q", vec![value(r, "Q_s")]),
                ("Eq. (166)", "V_bus_remote_substation", vec![voltage(r)]),
                ("Eq. (167)", "S", vec![value(r, "S_s"), angle(r, "S_s")]),
                (
                    "Eq. (168)",
                    "I_pri",
                    vec![limit(r) / SYNCHRONOUS, -angle(r, "S_s")],
                ),
            ]
        }
        "opt-15b-16b" => vec![
            ("", "Q", v("Q_s")),
            ("", "V_bus_simulated", volt()),
            ("", "P_reported", v("P_s")),
            ("Eq. (171)", "S", s("S_s")),
            ("Eq. (172)", "I_pri", i_at(SYNCHRONOUS, "S_s")),
        ],
        "opt-17" => vec![
            ("Eq. (175)", "P_Asynch", v("P_a")),
            ("Eq. (176)", "Q_Asynch", v("Q_a")),
            ("Eq. (177)", "V_bus", volt()),
            ("Eq. (178)", "S", s("S_a")),
            ("Eq. (179)", "Z_pri", z(ASYNCHRONOUS)),
            ("", "theta_transient_load_angle", theta()),
        ],
        "opt-18-19" => vec![
            ("Eq. (183)", "P", v("P_a")),
            ("Eq. (184)", "Q", v("Q_a")),
            ("Eq. (185)", "V_bus", volt()),
            ("Eq. (186)", "S", s("S_a")),
            ("Eq. (187)", "I_pri", i_at(ASYNCHRONOUS, "S_a")),
        ],
        other => panic!("no example {other}"),
    }
}

/// Why a printed step is not formed by these layers; `None` for a step
/// they form.
fn left_out(example: &str, step: &Value) -> Option<&'static str> {
    let symbol = step["symbol"].as_str().unwrap_or_default();
    let unit = step["unit"].as_str().unwrap_or_default();
    let eq = step["eq"].as_str().unwrap_or_default();
    const AT_THE_RELAY: &str =
        "at the relay: formed with the setting and the ratios (architecture 11 and 12)";
    const ITERATION: &str = "a pass of the iteration of the standard: the voltage is solved in closed form (architecture 8.5), and the kernel holds the passes (calc/xfmr/two_winding.rs)";
    if unit.contains("secondary")
        || symbol.contains("CT_")
        || symbol.starts_with("cos(theta_MTA")
        || symbol == "Z_max"
    {
        return Some(AT_THE_RELAY);
    }
    let pass = [
        "P_pu",
        "Q_pu",
        "X_pu",
        "theta_low-side",
        "cos(theta_low-side)",
        "|V_high-side|^2",
        "cos^2(theta_low-side)",
        "4*Q_pu*X_pu",
        "|V_high-side|*cos(theta_low-side)",
    ];
    let first_pass = ["Eq. (15)", "Eq. (42)", "Eq. (102)"];
    if pass.contains(&symbol)
        || symbol.starts_with("sqrt(")
        || (symbol == "|V_low-side|" && first_pass.contains(&eq))
    {
        return Some(ITERATION);
    }
    if symbol == "I_pri-sync" || symbol == "I_pri-async" {
        return Some("the current of one part of a hybrid criterion: the rules add the powers (architecture 9.4), not the currents");
    }
    if example == "opt-5b" && symbol != "V_gen" {
        return Some("the capability of Option 5b (architecture 14)");
    }
    None
}

/// The numbers that a printed result holds, each as printed: "1347.4
/// angle 58.7 deg MVA" holds "1347.4" and "58.7".
fn printed_numbers(text: &str) -> Vec<String> {
    (text.split_whitespace())
        .map(|token| token.trim_start_matches('j'))
        .filter(|token| {
            let digits = token.trim_start_matches('-');
            !digits.is_empty()
                && digits.starts_with(|c: char| c.is_ascii_digit())
                && digits.chars().all(|c| c.is_ascii_digit() || c == '.')
                && digits.matches('.').count() <= 1
        })
        .map(str::to_string)
        .collect()
}

fn decimals_printed(number: &str) -> usize {
    number
        .split_once('.')
        .map_or(0, |(_, fraction)| fraction.len())
}

/// Every value that the worked examples of the standard print and that
/// the layers of sections 8 and 9 form, from a plant with the inputs of
/// the examples (PRC-025-2, pp. 57-58), at the digits printed.
///
/// Where the standard carried a rounded intermediate value or wrote 1.73
/// for the square root of 3, the printed digits cannot be reached from
/// the inputs (`matches_printed` is false in the vectors; methods
/// document, section 12): the value is then held against the
/// full-precision value of the vectors, at the digits printed. For the
/// "b" examples that value is the second pass of the iteration of the
/// standard and the layers give the exact solution; the two agree at the
/// digits printed.
#[test]
fn the_worked_examples_of_the_standard() {
    let synchronous = located(&synchronous_plant());
    let asynchronous = located(&asynchronous_plant());
    let feeder = located(&feeder_plant());
    let hybrid = located(&hybrid_plant());
    let auxiliary = located(&uat_plant());
    // Example, plant, element, option; the element at the remote end.
    let plan: [(&str, &Located, &str, &str, Option<&str>); 31] = [
        ("opt-1a", &synchronous, "g21", "1a", None),
        ("opt-1b-7b", &synchronous, "g21", "1b", None),
        ("opt-1b-7b", &synchronous, "l21", "7b", None),
        ("opt-1c-7c", &synchronous, "g21", "1c", None),
        ("opt-1c-7c", &synchronous, "l21", "7c", None),
        ("opt-2a", &synchronous, "g51", "2a", None),
        ("opt-2b", &synchronous, "g51", "2b", None),
        ("opt-2c", &synchronous, "g51", "2c", None),
        ("opt-3-6", &synchronous, "g51vc", "3", None),
        ("opt-3-6", &feeder, "f51vc", "6", None),
        ("opt-4", &feeder, "u21", "4", None),
        ("opt-5a", &feeder, "f51", "5a", None),
        ("opt-5b", &feeder, "f51", "5b", None),
        ("opt-7a-10", &hybrid, "l21", "7a+10", None),
        ("opt-8a-9a", &synchronous, "l51", "8a", None),
        ("opt-8a-9a", &synchronous, "l67", "9a", None),
        ("opt-8b-9b", &synchronous, "l51", "8b", None),
        ("opt-8b-9b", &synchronous, "l67", "9b", None),
        ("opt-8a-9a-11-12", &hybrid, "l51", "8a+11", None),
        ("opt-8a-9a-11-12", &hybrid, "l67", "9a+12", None),
        ("opt-8c-9c", &synchronous, "l51", "8c", None),
        ("opt-8c-9c", &synchronous, "l67", "9c", None),
        ("opt-10", &asynchronous, "l21", "10", None),
        ("opt-11-12", &asynchronous, "l51", "11", None),
        ("opt-11-12", &asynchronous, "l67", "12", None),
        ("opt-13a-13b", &auxiliary, "u51", "13a", None),
        ("opt-14a", &synchronous, "h21", "14a", None),
        ("opt-14b", &synchronous, "h21", "14b", None),
        ("opt-15a-16a", &synchronous, "h51", "15a", Some("r51")),
        ("opt-15a-16a", &synchronous, "h67", "16a", Some("r67")),
        ("opt-15b-16b", &synchronous, "h51", "15b", None),
    ];
    let more: [(&str, &Located, &str, &str, Option<&str>); 4] = [
        ("opt-15b-16b", &synchronous, "h67", "16b", None),
        ("opt-17", &asynchronous, "h21", "17", None),
        ("opt-18-19", &asynchronous, "h51", "18", None),
        ("opt-18-19", &asynchronous, "h67", "19", None),
    ];
    let vectors: Vec<Value> = [
        include_str!("../../../../spec/examples/S1.json"),
        include_str!("../../../../spec/examples/S2.json"),
        include_str!("../../../../spec/examples/S3.json"),
        include_str!("../../../../spec/examples/S4.json"),
    ]
    .iter()
    .flat_map(|text| {
        let slice: Value = serde_json::from_str(text).unwrap();
        slice["examples"].as_array().unwrap().clone()
    })
    .collect();
    assert_eq!(vectors.len(), 24, "the worked examples of the standard");

    let mut reproduced: BTreeSet<&str> = BTreeSet::new();
    let (mut numbers, mut against_full_precision) = (0, 0);
    let mut left: BTreeMap<&'static str, usize> = BTreeMap::new();
    for (example, plant, element_id, option_id, remote) in plan.iter().chain(&more) {
        let vector = (vectors.iter())
            .find(|vector| vector["id"] == json!(example))
            .unwrap_or_else(|| panic!("no example {example}"));
        assert!(
            strings(&vector["options"])
                .iter()
                .any(|named| option_id.split('+').any(|row| row == named)),
            "{example} is no example of Option {option_id}"
        );
        let detail = calculation(plant, element_id, option_id);
        let remote = remote.map(|id| calculation(plant, id, option_id));
        let rows = held(example, &detail, remote.as_ref());
        let at = format!("{example}, {element_id}, Option {option_id}");
        // Every printed step is held or named as left to another layer.
        let mut used: BTreeSet<(&str, &str)> = BTreeSet::new();
        for printed in vector["steps"].as_array().unwrap() {
            let eq = printed["eq"].as_str().unwrap_or_default();
            let symbol = printed["symbol"].as_str().unwrap_or_default();
            let row = rows.iter().find(|(e, s, _)| *e == eq && *s == symbol);
            let reason = left_out(example, printed);
            let Some((row_eq, row_symbol, found)) = row else {
                let reason = reason
                    .unwrap_or_else(|| panic!("{at}: the step {eq} {symbol} is not reproduced"));
                // Counted once for an example, whatever the number of
                // options it is reproduced through.
                if !reproduced.contains(example) {
                    *left.entry(reason).or_default() += 1;
                }
                continue;
            };
            assert!(reason.is_none(), "{at}: {eq} {symbol} is held and left out");
            used.insert((row_eq, row_symbol));
            let text = printed["printed_result"].as_str().unwrap();
            let stated = printed_numbers(text);
            assert_eq!(
                stated.len(),
                found.len(),
                "{at}: {eq} {symbol} prints \"{text}\""
            );
            let matches = printed["matches_printed"] == json!(true);
            let full = [
                &printed["recomputed_value"],
                &printed["recomputed_angle_deg"],
            ];
            for (position, (stated, found)) in stated.iter().zip(found).enumerate() {
                let decimals = decimals_printed(stated);
                // The digits to reach: those printed, or those of the
                // full-precision value where the print cannot be reached.
                let target = match (matches, full.get(position).and_then(|v| v.as_f64())) {
                    (false, Some(full)) => {
                        against_full_precision += 1;
                        rounded(full, decimals)
                    }
                    _ => rounded(stated.parse::<f64>().unwrap(), decimals),
                };
                assert_eq!(
                    rounded(*found, decimals),
                    target,
                    "{at}: {eq} {symbol}: the standard prints \"{text}\", the layers give {found}"
                );
                numbers += 1;
            }
        }
        assert_eq!(
            used.len(),
            rows.iter()
                .map(|(e, s, _)| (*e, *s))
                .collect::<BTreeSet<_>>()
                .len(),
            "{at}: a row of the test names a step the example does not print"
        );
        reproduced.insert(example);
    }
    // Every example was reproduced through an option of a plant.
    for vector in &vectors {
        let id = vector["id"].as_str().unwrap();
        assert!(
            reproduced.contains(id),
            "the example {id} is not reproduced"
        );
    }
    println!(
        "worked examples: {} examples through {} options, {numbers} printed numbers reproduced \
         ({against_full_precision} of them against the full-precision value of the vectors)",
        reproduced.len(),
        plan.len() + more.len()
    );
    for (reason, count) in &left {
        println!("left out, {count} steps: {reason}");
    }
}

fn strings(value: &Value) -> Vec<String> {
    (value.as_array().into_iter().flatten())
        .map(|entry| entry.as_str().unwrap_or_default().to_string())
        .collect()
}

/// The limits of the examples in primary quantities, as the layers print
/// them (architecture 17.4): the exact values of the methods document
/// (section 12.2) referred to the primary side.
#[test]
fn the_limits_of_the_worked_examples_as_printed() {
    let synchronous = located(&synchronous_plant());
    let printed = |found: &Located, element_id: &str, option_id: &str| -> String {
        let detail = calculation(found, element_id, option_id);
        let limit = detail.limit.expect("a limit");
        limit.primary.expect("a primary limit").text
    };
    // 1a: 20.8095 kV squared over 1.15 x 1347.42 MVA.
    assert_eq!(printed(&synchronous, "g21", "1a"), "0.2795 ohm pri");
    assert_eq!(printed(&synchronous, "g51", "2a"), "42991 A");
    assert_eq!(printed(&synchronous, "g51vc", "3"), "16.429 kV");
    assert_eq!(printed(&synchronous, "h21", "14a"), "64.6388 ohm pri");
    assert_eq!(printed(&synchronous, "h51", "15b"), "1560.7 A");
    let auxiliary = located(&uat_plant());
    assert_eq!(printed(&auxiliary, "u51", "13a"), "3765.3 A");
    assert_eq!(printed(&auxiliary, "u51", "13b"), "2700.0 A");
    let uses = &element(&auxiliary, "u51").uat_uses;
    assert_eq!(uses.len(), 1);
    assert_eq!(uses[0].measurement, MeasurementUse::Usable);
    assert_eq!(uses[0].rated_current.as_ref().unwrap().text, "2510.2 A");
}

// ---------------------------------------------------------------------------
// Every option of Table 1
// ---------------------------------------------------------------------------

/// Every option of `spec/table1.json` is calculated by a plant of this
/// file: it is available in the cell of an element, with a voltage and,
/// Option 5b apart (whose test is that of section 14), a limit in primary
/// quantities.
#[test]
fn every_option_of_table_1_is_calculated() {
    let spec: Value = serde_json::from_str(include_str!("../../../../spec/table1.json")).unwrap();
    let rows: BTreeSet<String> = (spec["options"].as_array().unwrap().iter())
        .map(|row| row["id"].as_str().unwrap().to_string())
        .collect();
    assert_eq!(rows.len(), 34);
    let mut calculated: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for (name, plant_json) in [
        ("synchronous", synchronous_plant()),
        ("asynchronous", asynchronous_plant()),
        ("feeder", feeder_plant()),
        ("hybrid", hybrid_plant()),
        ("auxiliary", uat_plant()),
    ] {
        let found = located(&plant_json);
        for facts in &found.elements {
            for option in &facts.options {
                let result = &option.result;
                if result.availability != Availability::Available {
                    continue;
                }
                let once = result
                    .limit
                    .as_ref()
                    .and_then(|limit| limit.primary.as_ref());
                let with_limit = once.is_some()
                    || (!result.configurations.is_empty()
                        && result.configurations.iter().all(|c| c.limit.is_some()));
                let with_voltage = result.voltage.is_some()
                    || (!result.configurations.is_empty()
                        && result.configurations.iter().all(|c| c.voltage_kv.is_some()));
                assert!(
                    with_voltage,
                    "{name}, {}: {}",
                    facts.element_id, result.option
                );
                assert_eq!(
                    with_limit,
                    result.option != "5b",
                    "{name}, {}: {}",
                    facts.element_id,
                    result.option
                );
                assert_eq!(
                    result
                        .rows
                        .iter()
                        .map(|row| row.option.clone())
                        .collect::<Vec<_>>(),
                    result
                        .option
                        .split('+')
                        .map(str::to_string)
                        .collect::<Vec<_>>(),
                    "the rows of {}",
                    result.option
                );
                for row in result.option.split('+') {
                    calculated
                        .entry(row.to_string())
                        .or_default()
                        .push(format!("{name}/{}", facts.element_id));
                }
            }
        }
    }
    let found: BTreeSet<String> = calculated.keys().cloned().collect();
    assert_eq!(
        found, rows,
        "the options calculated and the rows of Table 1"
    );
    for (row, places) in &calculated {
        println!("Option {row}: {}", places.join(", "));
    }
}

// ---------------------------------------------------------------------------
// Every diagnostic and every reason that these layers raise
// ---------------------------------------------------------------------------

/// The plant with `value` at the keys below the node `id`.
pub(super) fn set(mut plant_json: Value, id: &str, keys: &[&str], value: Value) -> Value {
    let node = (plant_json["nodes"].as_array_mut().unwrap().iter_mut())
        .find(|node| node["id"] == json!(id))
        .unwrap_or_else(|| panic!("no node {id}"));
    let mut target = node;
    for key in keys {
        target = &mut target[*key];
    }
    *target = value;
    plant_json
}

/// The plant with `value` at the keys below the element `id`.
pub(super) fn set_element(mut plant_json: Value, id: &str, keys: &[&str], value: Value) -> Value {
    for node in plant_json["nodes"].as_array_mut().unwrap() {
        for element in (node["component"]["elements"].as_array_mut().into_iter()).flatten() {
            if element["id"] == json!(id) {
                let mut target = &mut *element;
                for key in keys {
                    target = &mut target[*key];
                }
                *target = value;
                return plant_json;
            }
        }
    }
    panic!("no element {id}")
}

/// The unit of the examples behind the GSU of the examples: element `low`
/// at the unit (Options 2a to 2c) and `high` on the high side of the GSU
/// (Options 15a and 15b).
///
/// ```text
/// grid - bh - cth - t1 - ctl - g1
/// ```
pub(super) fn unit_plant() -> Value {
    plant(
        vec![
            grid("grid"),
            bus("bh"),
            ct("cth"),
            example_gsu("t1"),
            ct("ctl"),
            example_unit("g1"),
            relay(
                "r",
                &["h", "l"],
                vec![
                    e51("low", &["l"]),
                    with_high_side_result(e51("high", &["h"])),
                ],
            ),
        ],
        "grid.t-bh.p0 bh.p1-cth.a cth.b-t1.hv t1.lv-ctl.a ctl.b-g1.t cth.s~r.h ctl.s~r.l",
    )
}

fn states(found: &Located, element_id: &str) -> Vec<(String, Availability)> {
    (element(found, element_id).options.iter())
        .map(|option| (option.result.option.clone(), option.result.availability))
        .collect()
}

/// The options at the unit of `unit_plant` where the ratio of the GSU is
/// not formed: Option 2c takes its voltage from the simulation at the
/// generator bus and reads no ratio.
fn without_a_ratio() -> Vec<(String, Availability)> {
    vec![
        ("2a".to_string(), Availability::InvalidInputs),
        ("2b".to_string(), Availability::InvalidInputs),
        ("2c".to_string(), Availability::Available),
    ]
}

fn all(found: &Located, element_id: &str, state: Availability) -> bool {
    let states = states(found, element_id);
    !states.is_empty() && states.iter().all(|(_, other)| *other == state)
}

/// The one diagnostic of a code on an element: its severity, its place and
/// the places of the inputs it names beside it.
fn diagnostic(
    found: &Located,
    element_id: &str,
    code: D,
) -> (Severity, (String, String), Vec<(String, String)>) {
    let facts = element(found, element_id);
    let raised = raised(facts, code)
        .unwrap_or_else(|| panic!("{element_id}: {code:?} is not raised: {:?}", codes(facts)));
    assert_eq!(
        codes(facts).iter().filter(|other| **other == code).count(),
        1,
        "{element_id}: {code:?} once: {:#?}",
        facts.limit_diagnostics()
    );
    // The text names the user, never another person at the keyboard.
    assert!(!raised.message.to_lowercase().contains("engineer"));
    (
        raised.severity,
        place(raised.at.as_ref().expect("a place")),
        raised.related.iter().map(place).collect(),
    )
}

pub(super) fn at(id: &str, path: &str) -> (String, String) {
    (id.to_string(), path.to_string())
}

/// The plain plants of this file raise none of the codes of these layers:
/// each test below shows its code against them.
#[test]
fn the_plants_of_the_examples_raise_nothing() {
    for (name, plant_json) in [
        ("unit", unit_plant()),
        ("synchronous", synchronous_plant()),
        ("asynchronous", asynchronous_plant()),
        ("feeder", feeder_plant()),
        ("hybrid", hybrid_plant()),
        ("auxiliary", uat_plant()),
    ] {
        let found = located(&plant_json);
        for facts in &found.elements {
            // With the synchronous unit alone in service the devices of the
            // hybrid plant are left out of the criterion (5.6, item 3).
            let expected = if name == "hybrid" {
                vec![D::ReactiveDeviceNotInSynchronousCriterion]
            } else {
                Vec::new()
            };
            assert_eq!(
                facts
                    .option_diagnostics
                    .iter()
                    .map(|d| d.code)
                    .collect::<Vec<_>>(),
                expected,
                "{name}, {}",
                facts.element_id
            );
        }
    }
}

/// `elected-below-reported` (architecture 4.1 and 18, scope rule 2): an
/// Error at the elected value; the options that read the Real Power basis
/// of the unit are `invalidInputs`, and neither value is used.
#[test]
fn elected_below_reported() {
    let found = located(&set(
        unit_plant(),
        "g1",
        &["component", "electedMw"],
        json!(650.0),
    ));
    for id in ["low", "high"] {
        assert_eq!(
            diagnostic(&found, id, D::ElectedBelowReported),
            (
                Severity::Error,
                at("g1", "component.electedMw"),
                vec![at("g1", "component.grossMwReported")]
            )
        );
        assert!(
            all(&found, id, Availability::InvalidInputs),
            "{:?}",
            states(&found, id)
        );
    }
    // An elected value above the reported one is the basis.
    let found = located(&set(
        unit_plant(),
        "g1",
        &["component", "electedMw"],
        json!(720.0),
    ));
    assert!(raised(element(&found, "low"), D::ElectedBelowReported).is_none());
    assert_eq!(value(&calculation(&found, "low", "2a"), "P_s"), 720.0);
    // Equal to it: no Error.
    let found = located(&set(
        unit_plant(),
        "g1",
        &["component", "electedMw"],
        json!(700.0),
    ));
    assert!(raised(element(&found, "low"), D::ElectedBelowReported).is_none());
    assert_eq!(value(&calculation(&found, "low", "2a"), "P_s"), 700.0);
}

/// An elected capability without the reported one (architecture 4.1, item
/// 2): the elected value cannot be held against the reported capability,
/// so it is not the basis. The reported value is a required missing input
/// of every option that reads the Real Power basis.
#[test]
fn elected_without_the_reported_capability() {
    let alone = set(
        set(
            unit_plant(),
            "g1",
            &["component", "electedMw"],
            json!(100.0),
        ),
        "g1",
        &["component", "grossMwReported"],
        Value::Null,
    );
    let found = located(&alone);
    for id in ["low", "high"] {
        assert!(
            all(&found, id, Availability::MissingInputs),
            "{id}: {:?}",
            states(&found, id)
        );
        let missing = element(&found, id).limit_missing();
        let input = (missing.iter())
            .find(|input| place(&input.at) == at("g1", "component.grossMwReported"))
            .unwrap_or_else(|| panic!("{id}: {:?}", missing_places(element(&found, id))));
        assert!(input.required, "{id}");
        assert!(raised(element(&found, id), D::ElectedBelowReported).is_none());
    }
    // The record of the generation shows no basis either.
    let generation = element(&found, "low").generation.as_ref().unwrap();
    assert!(generation.synchronous[0].mw_basis.is_none());
    assert!(generation.sync_mw.is_none());
}

/// `MissingInput.required` (architecture 10.3). No option is named: while
/// no option of the element is available, the inputs of its options of
/// the lowest precision rank are required, because those options ask for
/// the least; the inputs of the other options only keep further options
/// unavailable. Once an option is available, nothing is required.
#[test]
fn the_inputs_required_for_a_verdict() {
    let required = |found: &Located, id: &str| -> Vec<((String, String), Vec<String>, bool)> {
        (element(found, id).limit_missing().iter())
            .map(|input| (place(&input.at), input.needed_by.clone(), input.required))
            .collect()
    };
    let options = |ids: &[&str]| -> Vec<String> { ids.iter().map(|id| id.to_string()).collect() };
    // The tap changer of the GSU is not stated and no simulation is
    // entered: Options 2a and 2b lack the tap, Option 2c the simulation.
    let without_tap = set(unit_plant(), "t1", &["component", "detc"], Value::Null);
    let neither = set(
        without_tap.clone(),
        "g1",
        &["component", "fieldForcing"],
        Value::Null,
    );
    let found = located(&neither);
    assert!(all(&found, "low", Availability::MissingInputs));
    assert_eq!(
        required(&found, "low"),
        [
            (at("t1", "component.detc"), options(&["2a", "2b"]), true),
            (at("low", "simulations"), options(&["2c"]), false),
        ]
    );
    // With the simulation entered Option 2c gives a verdict: the tap only
    // keeps two further options unavailable.
    let found = located(&without_tap);
    assert_eq!(availability(&found, "low", "2c"), Availability::Available);
    assert_eq!(
        required(&found, "low"),
        [(at("t1", "component.detc"), options(&["2a", "2b"]), false)]
    );
    // An input that only an option of a higher rank needs is not required
    // while the option of the lowest rank lacks another: the impedance of
    // the GSU (Option 2b) beside the tap (Options 2a and 2b).
    let mut no_impedance = neither;
    for node in no_impedance["nodes"].as_array_mut().unwrap() {
        if node["id"] == json!("t1") {
            node["component"].as_object_mut().unwrap().remove("impedance");
        }
    }
    let found = located(&no_impedance);
    let listed = required(&found, "low");
    assert!(listed.len() > 2, "{listed:?}");
    assert!(listed.contains(&(at("t1", "component.detc"), options(&["2a", "2b"]), true)));
    for (place, needed_by, required) in &listed {
        assert_eq!(
            *required,
            needed_by.contains(&"2a".to_string()),
            "{place:?}: {needed_by:?}"
        );
    }
    // An election: the inputs of the elected option, and no other.
    let elected = set_element(
        set(
            unit_plant(),
            "g1",
            &["component", "fieldForcing"],
            Value::Null,
        ),
        "low",
        &["elementOverride"],
        json!({ "kind": "calculation", "option": "2c" }),
    );
    let found = located(&elected);
    assert_eq!(
        required(&found, "low"),
        [(at("low", "simulations"), options(&["2c"]), true)]
    );
}

/// The record of the generation behind an element (architecture 5.6 and
/// 17.1) holds the numbers the calculation uses, formed by the functions
/// of section 4.1, and no number where the rule refuses an entry.
#[test]
fn the_record_of_the_generation_behind() {
    let number = |quantity: &Option<crate::result::Quantity>| quantity.as_ref().map(|q| q.value);
    // An elected capability above the reported one is the basis.
    let found = located(&set(
        unit_plant(),
        "g1",
        &["component", "electedMw"],
        json!(720.0),
    ));
    let generation = element(&found, "low").generation.as_ref().unwrap();
    let unit = &generation.synchronous[0];
    assert_eq!(number(&unit.reported_mw), Some(700.0));
    assert_eq!(number(&unit.elected_mw), Some(720.0));
    assert_eq!(number(&unit.mw_basis), Some(720.0));
    assert_eq!(number(&unit.nameplate_mw), Some(903.0 * 0.85));
    assert_eq!(number(&generation.sync_mw), Some(720.0));
    assert_eq!(number(&generation.sync_nameplate_mw), Some(903.0 * 0.85));
    assert_eq!(
        value(&calculation(&found, "low", "2a"), "P_s"),
        number(&generation.sync_mw).unwrap()
    );
    // Below the reported one it is refused: the entries are shown, and no
    // basis.
    let found = located(&set(
        unit_plant(),
        "g1",
        &["component", "electedMw"],
        json!(650.0),
    ));
    let generation = element(&found, "low").generation.as_ref().unwrap();
    assert_eq!(number(&generation.synchronous[0].elected_mw), Some(650.0));
    assert_eq!(number(&generation.synchronous[0].mw_basis), None);
    assert_eq!(number(&generation.sync_mw), None);
    assert_eq!(number(&generation.sync_nameplate_mw), Some(903.0 * 0.85));
    // A power factor outside its range gives no nameplate Real Power, and
    // no number that is none.
    let found = located(&set(
        unit_plant(),
        "g1",
        &["component", "ratedPf"],
        json!(f64::MAX),
    ));
    let generation = element(&found, "low").generation.as_ref().unwrap();
    assert_eq!(number(&generation.synchronous[0].nameplate_mw), None);
    assert_eq!(number(&generation.sync_nameplate_mw), None);
    assert_eq!(number(&generation.sync_mw), Some(700.0));

    // A reported capability of a resource above its nameplate is its
    // basis; the devices are summed.
    let found = located(&set(
        asynchronous_plant(),
        "a1",
        &["component", "reportedMva"],
        json!(45.0),
    ));
    let generation = element(&found, "l51").generation.as_ref().unwrap();
    let resource = &generation.asynchronous[0];
    assert_eq!(number(&resource.nameplate_mva), Some(40.0));
    assert_eq!(number(&resource.reported_mva), Some(45.0));
    assert_eq!(number(&resource.mva_basis), Some(45.0));
    assert_eq!(number(&generation.async_mva), Some(125.0));
    assert_eq!(number(&generation.reactive_device_mvar), Some(20.0));
    // A unit rating outside its range: no nameplate, no basis, no sum.
    let found = located(&set(
        set(
            asynchronous_plant(),
            "a1",
            &["component", "unitMva"],
            json!(f64::MAX),
        ),
        "d1",
        &["component", "ratedMvar"],
        json!(f64::MAX),
    ));
    let generation = element(&found, "l51").generation.as_ref().unwrap();
    assert_eq!(number(&generation.asynchronous[0].nameplate_mva), None);
    assert_eq!(number(&generation.asynchronous[0].mva_basis), None);
    assert_eq!(number(&generation.asynchronous[1].mva_basis), Some(40.0));
    assert_eq!(number(&generation.async_mva), None);
    assert_eq!(number(&generation.reactive_device_mvar), None);
    for facts in &found.elements {
        check_the_form(facts, "a rating outside its range");
    }
}

/// Two UATs behind one element, the second with its own high-voltage
/// rating.
///
/// ```text
/// grid - t1 - bg - g1
///              |  - ctu - bf - tu - ba - la
///                          |  - tv - bb - lb
/// ```
fn two_uat_plant(second_hv_kv: f64) -> Value {
    plant(
        vec![
            grid("grid"),
            transformer("t1", "gsu"),
            bus("bg"),
            sync("g1"),
            ct("ctu"),
            bus("bf"),
            uat("tu", 60.0, 13.8, 4.16),
            uat("tv", 30.0, second_hv_kv, 4.16),
            bus("ba"),
            load("la"),
            bus("bb"),
            load("lb"),
            relay("ru", &["i"], vec![e51("u51", &["i"])]),
        ],
        "grid.t-t1.hv t1.lv-bg.p0 bg.p1-g1.t bg.p2-ctu.a ctu.b-bf.p0 bf.p1-tu.hv bf.p2-tv.hv \
         tu.lv-ba.p0 ba.p1-la.t tv.lv-bb.p0 bb.p1-lb.t ctu.s~ru.i",
    )
}

/// Option 13a with an entered criterion and no entered voltage
/// (architecture 9.4, "Entered by the user", item 4): the voltage is the
/// rated voltage of the high-voltage winding of the UATs of the element
/// where they have one in common. Where they differ, none is picked: the
/// voltage is a missing input at `elementOverride.voltageKv`.
#[test]
fn option_13a_with_an_entered_criterion_and_no_voltage() {
    let entered = |second_hv_kv: f64, voltage: Option<f64>| {
        let mut fields = json!({ "kind": "calculation", "option": "13a",
            "load": { "criterionMw": 50.0, "criterionMvar": 30.0 },
            "reason": "Auxiliary load study", "reference": "Study 12", "by": "A. Reviewer",
            "date": "2026-03-01" });
        if let Some(voltage) = voltage {
            fields["voltageKv"] = json!(voltage);
        }
        located(&set_element(
            two_uat_plant(second_hv_kv),
            "u51",
            &["elementOverride"],
            fields,
        ))
    };
    let amperes = |kv: f64| 1000.0 * (50.0_f64 * 50.0 + 30.0 * 30.0).sqrt() / (3.0_f64.sqrt() * kv);
    let close = |limit: f64, expected: f64| ((limit - expected) / expected).abs() < 1e-9;
    // One rated voltage in common: the limit is formed at it.
    let found = entered(13.8, None);
    let detail = calculation(&found, "u51", "13a");
    assert!(close(limit(&detail), amperes(13.8)), "{}", limit(&detail));
    assert_eq!(voltage(&detail), 13.8);
    // Two rated voltages: no limit at either.
    let found = entered(13.2, None);
    assert_eq!(
        availability(&found, "u51", "13a"),
        Availability::MissingInputs
    );
    let facts = element(&found, "u51");
    let lacking: Vec<_> = (option(facts, "13a").result.missing.iter())
        .map(|input| (place(&input.at), input.required))
        .collect();
    assert_eq!(lacking, [(at("u51", "elementOverride.voltageKv"), true)]);
    assert!(option(facts, "13a").result.limit.is_none());
    assert!(option(facts, "13a").details.is_empty());
    check_the_form(facts, "two rated voltages");
    // The entered voltage decides.
    let found = entered(13.2, Some(13.5));
    let detail = calculation(&found, "u51", "13a");
    assert!(close(limit(&detail), amperes(13.5)), "{}", limit(&detail));
}

/// Two units of the examples on one generator bus behind the GSU of the
/// examples, with a relay on each side of the transformer.
///
/// ```text
/// grid - bh - cth - t1 - ctl - bg - g1, g2
/// ```
fn two_unit_plant() -> Value {
    plant(
        vec![
            grid("grid"),
            bus("bh"),
            ct("cth"),
            example_gsu("t1"),
            ct("ctl"),
            bus("bg"),
            example_unit("g1"),
            example_unit("g2"),
            relay(
                "r",
                &["h", "l"],
                vec![e51("low", &["l"]), e51("high", &["h"])],
            ),
        ],
        "grid.t-bh.p0 bh.p1-cth.a cth.b-t1.hv t1.lv-ctl.a ctl.b-bg.p0 bg.p1-g1.t bg.p2-g2.t \
         cth.s~r.h ctl.s~r.l",
    )
}

/// A Real Power entered for a unit in a configuration, outside its range
/// (architecture 7, item 6, and 18, scope rule 2): the Error is on every
/// element with an option that reads the value, and on the study only
/// where none reads it.
#[test]
fn a_real_power_outside_its_range_is_on_the_elements_that_read_it() {
    let path = "operatingConfigurations.changes[0].realPower[0].mw";
    let entered = |evaluated: bool| {
        let mut plant_json = two_unit_plant();
        plant_json["operatingConfigurations"] = json!({ "changes": [{
            "inService": ["g1"], "evaluated": evaluated, "reason": "Outage plan",
            "realPower": [{ "unit": "g1", "mw": 800.0, "reference": "Dispatch record" }] }] });
        located(&plant_json)
    };
    let on_study = |found: &Located| {
        (found.diagnostics.iter())
            .filter(|d| d.code == D::ValueOutOfRange)
            .map(|d| place(d.at.as_ref().unwrap()))
            .collect::<Vec<_>>()
    };
    // The state is evaluated: both elements read the value.
    let found = entered(true);
    for id in ["low", "high"] {
        assert_eq!(
            diagnostic(&found, id, D::ValueOutOfRange),
            (Severity::Error, at("", path), vec![at("g1", "")]),
            "{id}"
        );
        assert_eq!(
            availability(&found, id, if id == "low" { "8a" } else { "15a" }),
            Availability::InvalidInputs
        );
    }
    assert!(on_study(&found).is_empty(), "{:?}", found.diagnostics);
    // The state is de-selected: no option reads the value, and the Error
    // is listed once for the study.
    let found = entered(false);
    for id in ["low", "high"] {
        assert!(raised(element(&found, id), D::ValueOutOfRange).is_none());
    }
    assert_eq!(on_study(&found), [at("", path)]);
}

/// `reported-below-nameplate` (architecture 4.1, item 3): an Info; the
/// aggregate nameplate is used.
#[test]
fn reported_below_nameplate() {
    let lower = set(
        asynchronous_plant(),
        "a1",
        &["component", "reportedMva"],
        json!(30.0),
    );
    let found = located(&lower);
    assert_eq!(
        diagnostic(&found, "l51", D::ReportedBelowNameplate),
        (Severity::Info, at("a1", "component.reportedMva"), vec![])
    );
    let plain = located(&asynchronous_plant());
    assert_eq!(
        calculation(&found, "l51", "11").limit,
        calculation(&plain, "l51", "11").limit
    );
    // A reported value above the nameplate is the basis: 50 + 40 + 40 MVA.
    let higher = set(
        asynchronous_plant(),
        "a1",
        &["component", "reportedMva"],
        json!(50.0),
    );
    let found = located(&higher);
    assert!(raised(element(&found, "l51"), D::ReportedBelowNameplate).is_none());
    let detail = calculation(&found, "l51", "11");
    assert!((value(&detail, "P_a") - 130.0 * 0.85).abs() < 1e-9);
}

/// `associated-unit-invalid` (architecture 9.4 and 18, scope rule 2): an
/// Error at the association of the transformer; Option 13b is
/// `invalidInputs`, and Option 13a, which reads no association, stands.
#[test]
fn associated_unit_invalid() {
    for association in [json!(["la"]), json!(["g1", "g1"]), json!(["nothing"])] {
        let found = located(&set(
            uat_plant(),
            "tu",
            &["component", "associatedUnits"],
            association.clone(),
        ));
        assert_eq!(
            diagnostic(&found, "u51", D::AssociatedUnitInvalid),
            (
                Severity::Error,
                at("tu", "component.associatedUnits"),
                vec![]
            ),
            "{association}"
        );
        assert_eq!(
            states(&found, "u51"),
            [
                ("13a".to_string(), Availability::Available),
                ("13b".to_string(), Availability::InvalidInputs)
            ]
        );
        assert_eq!(
            element(&found, "u51").uat_uses[0].measurement,
            MeasurementUse::NotUsable
        );
    }
    // No unit named: a missing input of Option 13b, and no Error.
    let found = located(&set(
        uat_plant(),
        "tu",
        &["component", "associatedUnits"],
        json!([]),
    ));
    assert!(raised(element(&found, "u51"), D::AssociatedUnitInvalid).is_none());
    assert_eq!(
        states(&found, "u51")[1],
        ("13b".to_string(), Availability::MissingInputs)
    );
    assert_eq!(
        missing_places(element(&found, "u51")),
        [at("tu", "component.associatedUnits")]
    );
    let input = &element(&found, "u51").limit_missing()[0];
    assert_eq!(input.needed_by, ["13b"]);
    assert!(!input.required);
    assert_eq!(
        element(&found, "u51").uat_uses[0].measurement,
        MeasurementUse::Incomplete
    );
}

/// `measurement-not-usable` (architecture 9.4): the measurement was taken
/// with the associated units below their Real Power basis; Option 13b is
/// `invalidInputs`.
#[test]
fn measurement_not_usable() {
    let below = set(
        uat_plant(),
        "tu",
        &["component", "uatMeasurement", "generatorMw"],
        json!(79.9),
    );
    let found = located(&below);
    assert_eq!(
        diagnostic(&found, "u51", D::MeasurementNotUsable),
        (
            Severity::Warning,
            at("tu", "component.uatMeasurement.generatorMw"),
            vec![at("g1", "")]
        )
    );
    assert_eq!(
        states(&found, "u51"),
        [
            ("13a".to_string(), Availability::Available),
            ("13b".to_string(), Availability::InvalidInputs)
        ]
    );
    assert_eq!(
        element(&found, "u51").uat_uses[0].measurement,
        MeasurementUse::NotUsable
    );
    // At the basis of 80 MW the measurement is used (the plain plant), and
    // every field of it that is not entered is a missing input of 13b.
    for field in ["currentA", "generatorMw", "reference", "date"] {
        let empty = if field == "reference" || field == "date" {
            json!("")
        } else {
            Value::Null
        };
        let found = located(&set(
            uat_plant(),
            "tu",
            &["component", "uatMeasurement", field],
            empty,
        ));
        assert_eq!(
            states(&found, "u51")[1],
            ("13b".to_string(), Availability::MissingInputs),
            "{field}"
        );
        assert_eq!(
            missing_places(element(&found, "u51")),
            [at("tu", &format!("component.uatMeasurement.{field}"))]
        );
    }
    let found = located(&set(
        uat_plant(),
        "tu",
        &["component", "uatMeasurement"],
        Value::Null,
    ));
    assert_eq!(
        missing_places(element(&found, "u51")),
        [at("tu", "component.uatMeasurement")]
    );
    assert_eq!(
        element(&found, "u51").uat_uses[0].measurement,
        MeasurementUse::NotEntered
    );
}

/// `tap-winding-invalid` (architecture 8.3 and 18, scope rule 2): a tap
/// changer on a winding the transformer does not have. The options that
/// read the ratio are `invalidInputs`; an option at the interconnection
/// reads no ratio and stands.
#[test]
fn tap_winding_invalid() {
    let wrong = set(
        unit_plant(),
        "t1",
        &["component", "detc"],
        json!({ "type": "fitted", "winding": "w3", "inServiceKv": 346.5 }),
    );
    let found = located(&wrong);
    assert_eq!(
        diagnostic(&found, "low", D::TapWindingInvalid),
        (Severity::Error, at("t1", "component.detc.winding"), vec![])
    );
    assert_eq!(states(&found, "low"), without_a_ratio());
    assert!(raised(element(&found, "high"), D::TapWindingInvalid).is_none());
    assert_eq!(availability(&found, "high", "15a"), Availability::Available);
    // The on-load tap changer likewise.
    let wrong = set(
        unit_plant(),
        "t1",
        &["component", "ltc"],
        json!({ "winding": "w2", "minKv": 20.0, "maxKv": 23.0 }),
    );
    let found = located(&wrong);
    assert_eq!(
        diagnostic(&found, "low", D::TapWindingInvalid).1,
        at("t1", "component.ltc.winding")
    );
    // On the low-voltage winding of this transformer: the lowest tap of the
    // range is the voltage of the relay side (architecture 8.3, item 3).
    let fitted = set(
        unit_plant(),
        "t1",
        &["component", "ltc"],
        json!({ "winding": "lv", "minKv": 21.0, "maxKv": 23.0 }),
    );
    let found = located(&fitted);
    assert!(raised(element(&found, "low"), D::TapWindingInvalid).is_none());
    let detail = calculation(&found, "low", "2a");
    assert!((voltage(&detail) - 0.95 * 345.0 * 21.0 / 346.5).abs() < 1e-9);
}

/// Every tap input of a transformer is asked for at once (architecture
/// 8.3 and 10.1, item 1): where the de-energised tap changer is not
/// stated and the on-load range lacks the end the ratio reads, both are
/// missing inputs; and an option with a calculated voltage names the
/// impedance beside them.
#[test]
fn every_tap_input_is_asked_for_at_once() {
    let mut plant_json = set(unit_plant(), "t1", &["component", "detc"], Value::Null);
    plant_json = set(
        plant_json,
        "t1",
        &["component", "ltc"],
        json!({ "winding": "lv", "maxKv": 24.776 }),
    );
    for node in plant_json["nodes"].as_array_mut().unwrap() {
        if node["id"] == json!("t1") {
            node["component"].as_object_mut().unwrap().remove("impedance");
        }
    }
    let found = located(&plant_json);
    let lacking = |id: &str| -> Vec<(String, String)> {
        (option(element(&found, "low"), id).result.missing.iter())
            .map(|input| place(&input.at))
            .collect()
    };
    let taps = [
        at("t1", "component.ltc.minKv"),
        at("t1", "component.detc"),
    ];
    assert_eq!(lacking("2a"), taps);
    assert_eq!(
        lacking("2b"),
        [
            taps[0].clone(),
            taps[1].clone(),
            at("t1", "component.impedance.baseMva"),
            at("t1", "component.impedance.entry.zPercent"),
            at("t1", "component.impedance.entry.resistance"),
        ]
    );
    // With the end of the range entered, the choice alone is missing.
    let found = located(&set(
        plant_json,
        "t1",
        &["component", "ltc", "minKv"],
        json!(20.9),
    ));
    let lacking: Vec<(String, String)> = (option(element(&found, "low"), "2a").result.missing.iter())
        .map(|input| place(&input.at))
        .collect();
    assert_eq!(lacking, [at("t1", "component.detc")]);
}

/// `detc-and-ltc-same-winding` (architecture 8.3, item 4): an Info; the
/// range of the on-load tap changer is used.
#[test]
fn detc_and_ltc_same_winding() {
    let both = set(
        unit_plant(),
        "t1",
        &["component", "ltc"],
        json!({ "winding": "hv", "minKv": 330.0, "maxKv": 360.0 }),
    );
    let found = located(&both);
    assert_eq!(
        diagnostic(&found, "low", D::DetcAndLtcSameWinding),
        (
            Severity::Info,
            at("t1", "component.ltc"),
            vec![at("t1", "component.detc")]
        )
    );
    // The grid side at its highest tap: the lowest ratio.
    let detail = calculation(&found, "low", "2a");
    assert!((voltage(&detail) - 0.95 * 345.0 * 22.0 / 360.0).abs() < 1e-9);
    // A range whose lowest voltage is above its highest is refused.
    let reversed = set(
        unit_plant(),
        "t1",
        &["component", "ltc"],
        json!({ "winding": "hv", "minKv": 361.0, "maxKv": 360.0 }),
    );
    let found = located(&reversed);
    assert_eq!(
        diagnostic(&found, "low", D::ValueOutOfRange).1,
        at("t1", "component.ltc.minKv")
    );
    assert_eq!(states(&found, "low"), without_a_ratio());
}

/// `voltage-level-inconsistent` and `nominal-voltage-conflict`
/// (architecture 8.1): Warnings at the nominal voltage that is used.
#[test]
fn the_nominal_voltage() {
    // The bus on the high side states 300 kV beside a winding of 345 kV.
    let found = located(&set(
        unit_plant(),
        "bh",
        &["component", "nominalKv"],
        json!(300.0),
    ));
    for id in ["low", "high"] {
        assert_eq!(
            diagnostic(&found, id, D::VoltageLevelInconsistent),
            (
                Severity::Warning,
                at("bh", "component.nominalKv"),
                vec![at("t1", "")]
            )
        );
        // The bus and the grid symbol state different values at one node.
        assert_eq!(
            diagnostic(&found, id, D::NominalVoltageConflict),
            (
                Severity::Warning,
                at("bh", "component.nominalKv"),
                vec![at("grid", "component.nominalKv")]
            )
        );
    }
    // The bus comes before the grid symbol: 0.85 x 300 kV.
    assert_eq!(voltage(&calculation(&found, "high", "15a")), 255.0);
    // Within 10 % of the rated voltage, and equal to the grid symbol: none.
    let found = located(&set(
        unit_plant(),
        "bh",
        &["component", "nominalKv"],
        json!(345.0),
    ));
    assert!(codes(element(&found, "high")).is_empty());
    // 320 kV is within 10 % of 345 kV: the conflict alone.
    let found = located(&set(
        unit_plant(),
        "bh",
        &["component", "nominalKv"],
        json!(320.0),
    ));
    assert_eq!(codes(element(&found, "high")), [D::NominalVoltageConflict]);
    // The same where the nominal voltage comes from a grid symbol or from
    // a line: the Warning is at the source that is used, whichever symbol
    // it is.
    let found = located(&set(
        unit_plant(),
        "grid",
        &["component", "nominalKv"],
        json!(396.75),
    ));
    for id in ["low", "high"] {
        assert_eq!(
            diagnostic(&found, id, D::VoltageLevelInconsistent),
            (
                Severity::Warning,
                at("grid", "component.nominalKv"),
                vec![at("t1", "")]
            ),
            "{id}"
        );
    }
    assert!(
        (voltage(&calculation(&found, "high", "15a")) - 0.85 * 396.75).abs() < 1e-9,
        "the value entered is used"
    );
    let mut on_a_line = synchronous_plant();
    on_a_line = set(on_a_line, "grid", &["component", "nominalKv"], Value::Null);
    on_a_line = set(on_a_line, "l1", &["component", "nominalKv"], json!(396.75));
    let found = located(&on_a_line);
    assert_eq!(
        diagnostic(&found, "h51", D::VoltageLevelInconsistent),
        (
            Severity::Warning,
            at("l1", "component.nominalKv"),
            vec![at("t1", "")]
        )
    );
    let found = located(&set(on_a_line, "l1", &["component", "nominalKv"], json!(345.0)));
    assert!(raised(element(&found, "h51"), D::VoltageLevelInconsistent).is_none());
    // No nominal voltage at all: a missing input at the bus.
    let none = set(
        set(
            unit_plant(),
            "grid",
            &["component", "nominalKv"],
            Value::Null,
        ),
        "bh",
        &["component", "nominalKv"],
        Value::Null,
    );
    let found = located(&none);
    // The options with a simulated voltage use no nominal voltage.
    assert_eq!(
        states(&found, "low"),
        [
            ("2a".to_string(), Availability::MissingInputs),
            ("2b".to_string(), Availability::MissingInputs),
            ("2c".to_string(), Availability::Available)
        ]
    );
    assert_eq!(
        states(&found, "high"),
        [
            ("15a".to_string(), Availability::MissingInputs),
            ("15b".to_string(), Availability::Available)
        ]
    );
    // The bus is named, the source that is read first.
    for id in ["low", "high"] {
        assert_eq!(
            missing_places(element(&found, id)),
            [at("bh", "component.nominalKv")]
        );
    }
    // No bus, line or grid symbol on the high side: a bus is asked for at
    // the GSU.
    let mut step_up = example_gsu("t2");
    step_up["component"]["role"] = json!("other");
    let bare = plant(
        vec![
            grid("grid"),
            step_up,
            example_gsu("t1"),
            ct("ctl"),
            example_unit("g1"),
            relay("r", &["l"], vec![e51("low", &["l"])]),
        ],
        "grid.t-t2.hv t2.lv-t1.hv t1.lv-ctl.a ctl.b-g1.t ctl.s~r.l",
    );
    let found = located(&bare);
    let missing = element(&found, "low").limit_missing();
    assert!(
        missing.iter().any(|input| place(&input.at) == at("t1", "")
            && input.kind == crate::result::MissingKind::Component),
        "{:?}",
        missing_places(element(&found, "low"))
    );
}

/// `reactive-device-not-in-synchronous-criterion` (architecture 5.6, item
/// 3): an Info on the element while the compliance choice leaves the
/// devices behind synchronous units out; with `addAt130Percent` they are
/// an asynchronous part at 130 %.
#[test]
fn reactive_devices_with_synchronous_units() {
    let with_device = |choice: Value| {
        let mut plant_json = plant(
            vec![
                grid("grid"),
                bus("bh"),
                ct("cth"),
                example_gsu("t1"),
                bus("bg"),
                example_unit("g1"),
                device("d1", 50.0),
                relay(
                    "r",
                    &["h"],
                    vec![with_high_side_result(e51("high", &["h"]))],
                ),
            ],
            "grid.t-bh.p0 bh.p1-cth.a cth.b-t1.hv t1.lv-bg.p0 bg.p1-g1.t bg.p2-d1.t cth.s~r.h",
        );
        plant_json["study"] = json!({ "reactiveWithSynchronous": choice });
        plant_json
    };
    let plain = calculation(&located(&unit_plant()), "high", "15a");
    for choice in [Value::Null, json!("exclude")] {
        let found = located(&with_device(choice.clone()));
        assert_eq!(
            diagnostic(&found, "high", D::ReactiveDeviceNotInSynchronousCriterion),
            (Severity::Info, at("high", ""), vec![at("d1", "")]),
            "{choice}"
        );
        assert_eq!(calculation(&found, "high", "15a").load, plain.load);
    }
    let found = located(&with_device(json!("addAt130Percent")));
    assert!(codes(element(&found, "high")).is_empty());
    let detail = calculation(&found, "high", "15a");
    assert_eq!(value(&detail, "Q_a"), 50.0);
    let load = detail.load.expect("a criterion");
    let plain = plain.load.expect("a criterion");
    assert_eq!(load.p_mw.value, plain.p_mw.value);
    assert!((load.q_mvar.value - (plain.q_mvar.value + 1.30 * 50.0)).abs() < 1e-9);
}

/// The value of a member of a simulation result that is not entered: no
/// number, no place, an empty text.
fn value_of(member: &str) -> Value {
    match member {
        "maxMvar" | "coincidentKv" | "initialMw" | "location" => Value::Null,
        _ => json!(""),
    }
}

/// `simulation-not-usable` (architecture 8.7): every way in which a
/// complete entry is not usable makes its option `invalidInputs`, each
/// with the Warning at the entry. A member that is not entered is a
/// missing input at its own field, and so is an entry that is lacking.
#[test]
fn simulation_not_usable() {
    let entry = |keys: &[(&str, Value)]| {
        let mut result = simulated(440.7, 351.9, "gsuHighSide", 700.0);
        for (key, value) in keys {
            result[*key] = value.clone();
        }
        result
    };
    let on_the_high_side = |result: Value| {
        located(&set_element(
            unit_plant(),
            "high",
            &["simulations"],
            json!([result]),
        ))
    };
    let not_usable: [(&str, Value); 3] = [
        (
            "taken at another place",
            entry(&[("location", json!("remoteEndOfLine"))]),
        ),
        (
            "started below the Real Power basis",
            entry(&[("initialMw", json!(699.0))]),
        ),
        ("no Reactive Power", entry(&[("maxMvar", json!(0.0))])),
    ];
    for (what, result) in not_usable {
        let found = on_the_high_side(result);
        let (severity, place, _) = diagnostic(&found, "high", D::SimulationNotUsable);
        assert_eq!(
            (severity, place),
            (Severity::Warning, at("high", "simulations[0]")),
            "{what}"
        );
        assert_eq!(
            states(&found, "high"),
            [
                ("15a".to_string(), Availability::Available),
                ("15b".to_string(), Availability::InvalidInputs)
            ],
            "{what}"
        );
        assert!(missing_places(element(&found, "high")).is_empty(), "{what}");
    }
    // A member that is not entered: a missing input at the member, as for
    // a UAT measurement, and no Warning.
    let not_entered: [(&str, Value); 7] = [
        ("maxMvar", Value::Null),
        ("coincidentKv", Value::Null),
        ("initialMw", Value::Null),
        ("location", Value::Null),
        ("reference", json!(" ")),
        ("date", json!("")),
        ("case", json!("")),
    ];
    for (member, value) in not_entered {
        let found = on_the_high_side(entry(&[(member, value)]));
        assert_eq!(
            states(&found, "high"),
            [
                ("15a".to_string(), Availability::Available),
                ("15b".to_string(), Availability::MissingInputs)
            ],
            "{member}"
        );
        assert_eq!(
            missing_places(element(&found, "high")),
            [at("high", &format!("simulations[0].{member}"))],
            "{member}"
        );
        assert!(
            raised(element(&found, "high"), D::SimulationNotUsable).is_none(),
            "{member}"
        );
        let input = &element(&found, "high").limit_missing()[0];
        assert_eq!(input.needed_by, ["15b"], "{member}");
        assert!(!input.description.is_empty() && !input.expects.is_empty());
        // The same at the result of the unit.
        let found = located(&set(
            unit_plant(),
            "g1",
            &["component", "fieldForcing", member],
            entry(&[(member, value_of(member))])[member].clone(),
        ));
        assert_eq!(
            availability(&found, "low", "2c"),
            Availability::MissingInputs,
            "{member}"
        );
        assert_eq!(
            missing_places(element(&found, "low")),
            [at("g1", &format!("component.fieldForcing.{member}"))],
            "{member}"
        );
    }
    // A member that is not entered beside one that cannot be used: both
    // are shown, and the state is `missingInputs` (10.1, item 1).
    let found = on_the_high_side(entry(&[
        ("date", json!("")),
        ("location", json!("remoteEndOfLine")),
    ]));
    assert_eq!(
        availability(&found, "high", "15b"),
        Availability::MissingInputs
    );
    assert_eq!(
        missing_places(element(&found, "high")),
        [at("high", "simulations[0].date")]
    );
    assert!(raised(element(&found, "high"), D::SimulationNotUsable).is_some());
    // An entry for a combination that is not generated is named, and it
    // is the result of no configuration: the option also lacks one.
    let stray = entry(&[("configurationId", json!("g2"))]);
    let found = located(&set_element(
        unit_plant(),
        "high",
        &["simulations"],
        json!([stray]),
    ));
    assert_eq!(
        diagnostic(&found, "high", D::SimulationNotUsable).1,
        at("high", "simulations[0].configurationId")
    );
    assert_eq!(
        availability(&found, "high", "15b"),
        Availability::MissingInputs
    );
    assert_eq!(
        missing_places(element(&found, "high")),
        [at("high", "simulations")]
    );
    assert!(option(element(&found, "high"), "15b").details.is_empty());
    // For the configuration by its id: used.
    let named = entry(&[("configurationId", json!("g1"))]);
    let found = located(&set_element(
        unit_plant(),
        "high",
        &["simulations"],
        json!([named]),
    ));
    assert!(codes(element(&found, "high")).is_empty());
    assert_eq!(availability(&found, "high", "15b"), Availability::Available);
    // None: a missing input at the list of the element, needed by 15b.
    let found = located(&set_element(
        unit_plant(),
        "high",
        &["simulations"],
        json!([]),
    ));
    assert!(codes(element(&found, "high")).is_empty());
    assert_eq!(
        availability(&found, "high", "15b"),
        Availability::MissingInputs
    );
    assert_eq!(
        missing_places(element(&found, "high")),
        [at("high", "simulations")]
    );
    let input = &element(&found, "high").limit_missing()[0];
    assert_eq!(input.needed_by, ["15b"]);
    assert!(!input.required);
    // The result of the unit is at its bus, and is no result for the high
    // side; at the unit it is used (rule 3), and one that is not usable
    // there is named at the unit.
    let found = located(&set(
        unit_plant(),
        "g1",
        &["component", "fieldForcing", "initialMw"],
        json!(650.0),
    ));
    assert_eq!(
        diagnostic(&found, "low", D::SimulationNotUsable).1,
        at("g1", "component.fieldForcing")
    );
    assert_eq!(
        availability(&found, "low", "2c"),
        Availability::InvalidInputs
    );
    assert_eq!(availability(&found, "low", "2a"), Availability::Available);
}

/// The place of a simulation result follows the class of the location
/// (architecture 8.7), also where an override selects an application of
/// the other side: the voltage and the Reactive Power of the criterion
/// are those at the relay. On the high side of the GSU an option of a
/// generator-side cell takes the result of the high side and refuses one
/// taken at the generator bus.
#[test]
fn the_place_of_a_simulation_under_an_application_of_the_other_side() {
    let selected = |result: Value| {
        let plant_json = set_element(
            unit_plant(),
            "high",
            &["elementOverride"],
            json!({ "kind": "calculation", "application": "gsuSync",
                "reason": "Relay applied as a GSU relay", "reference": "Record 7",
                "by": "A. Reviewer", "date": "2026-03-01" }),
        );
        located(&set_element(
            plant_json,
            "high",
            &["simulations"],
            json!([result]),
        ))
    };
    // The result of the high side: used, at its voltage.
    let found = selected(simulated(440.7, 351.9, "gsuHighSide", 700.0));
    let facts = element(&found, "high");
    assert_eq!(
        facts.derivation.as_ref().unwrap().simulation_location,
        Some(crate::model::SimulationLocation::GsuHighSide)
    );
    let detail = calculation(&found, "high", "8c");
    assert_eq!(voltage(&detail), 351.9);
    assert_eq!(value(&detail, "Q_s"), 440.7);
    // A result taken at the generator bus is at another place.
    let found = selected(simulated(827.4, 21.758, "generatorBus", 700.0));
    assert_eq!(
        availability(&found, "high", "8c"),
        Availability::InvalidInputs
    );
    assert_eq!(
        diagnostic(&found, "high", D::SimulationNotUsable).1,
        at("high", "simulations[0]")
    );
    // The field-forcing result of the unit is no result for this place:
    // without an entry on the element the option lacks one.
    let found = located(&set_element(
        set_element(
            unit_plant(),
            "high",
            &["elementOverride"],
            json!({ "kind": "calculation", "application": "gsuSync",
                "reason": "Relay applied as a GSU relay", "reference": "Record 7",
                "by": "A. Reviewer", "date": "2026-03-01" }),
        ),
        "high",
        &["simulations"],
        json!([]),
    ));
    assert_eq!(
        availability(&found, "high", "8c"),
        Availability::MissingInputs
    );
}

/// The margin of the asynchronous part is read from the asynchronous row
/// of the option (architecture 9.4, "The values of a row"): a row that
/// holds none is refused, and 130 % stands in for nothing but the missing
/// row of the reactive devices beside synchronous units.
#[test]
fn the_margin_of_the_asynchronous_part_is_read_from_its_row() {
    let margin = crate::eval::options::asynchronous_margin;
    let mut row = (crate::catalog::catalog().options.into_iter())
        .find(|info| info.id == "11")
        .expect("Option 11");
    assert_eq!(row.margin_percent, Some(130.0));
    assert_eq!(margin(Some(&row)).ok(), Some(1.3));
    row.margin_percent = Some(125.0);
    assert_eq!(margin(Some(&row)).ok(), Some(1.25));
    row.margin_percent = None;
    let refused = margin(Some(&row)).expect_err("a row without a margin");
    assert_eq!(refused.invalid.len(), 1, "{refused:?}");
    assert!(refused.invalid[0].contains("Option 11"));
    assert!(refused.missing.is_empty() && refused.not_available.is_empty());
    // No asynchronous row: the reactive devices under `addAt130Percent`.
    assert_eq!(margin(None).ok(), Some(1.3));
}

/// The steps give every number that enters them (architecture 9.4, "The
/// steps shown"): the ratio as its two voltages, the impedance and the
/// high-side voltage of the calculated voltage, the margins of the
/// criterion and the two factors of the nameplate Real Power.
#[test]
fn the_steps_can_be_followed_by_hand() {
    let found = located(&unit_plant());
    let text = |id: &str, symbol: &str| {
        step(&calculation(&found, "low", id), symbol)
            .substitution
            .clone()
    };
    // The ratio is printed as its two voltages: 0.95 x 345 x 22 / 346.5
    // is 20.8095, where the ratio with four decimals, 0.0635, gave 20.812.
    assert_eq!(
        text("2a", "V"),
        "0.95 x 345.000 kV (GRID) x (22.000 kV / 346.500 kV) = 20.810 kV"
    );
    assert_eq!(
        text("2b", "V"),
        "0.99961 pu x 345.000 kV (GRID) x (22.000 kV / 346.500 kV) = 21.896 kV"
    );
    assert_eq!(
        text("2b", "V_ls"),
        "S = 700.00 MW + j 1151.32 Mvar on 903.00 MVA, Z = 0.00000 pu + j 0.12140 pu, V_hs = 0.85000 pu"
    );
    assert_eq!(text("2a", "MW_n"), "903.00 MVA x 0.85 (G1)");
    assert_eq!(
        text("2a", "S_c"),
        "1.15 x (700.00 MW + j 1151.32 Mvar) = 805.00 MW + j 1324.02 Mvar"
    );
    // Both margins where both parts are in the criterion.
    let found = located(&hybrid_plant());
    let hybrid = step(&calculation(&found, "l51", "8a+11"), "S_c")
        .substitution
        .clone();
    assert!(hybrid.starts_with("1.15 x ("), "{hybrid}");
    assert!(hybrid.contains(") + 1.3 x ("), "{hybrid}");
    // The star equivalent: its three impedances, the flow of each
    // low-voltage winding, the voltage held and the passes made.
    let found = located(&three_winding_plant(300.0, 12.0, 12.0, 24.0));
    assert_eq!(
        step(&calculation(&found, "first", "2b"), "V_ls")
            .substitution
            .as_str(),
        "on 300.00 MVA: Z_w1 = 0.00000 pu + j 0.00000 pu, Z_w2 = 0.00000 pu + j 0.12000 pu, \
         Z_w3 = 0.00000 pu + j 0.12000 pu; S_w2 = 700.00 MW + j 1151.32 Mvar, \
         S_w3 = 700.00 MW + j 1151.32 Mvar; V at w1 = 0.85000 pu; 22 passes"
    );
}

/// An entry of `simulations` for a configuration that is not evaluated
/// (architecture 8.7): the message says which of the two it is, a
/// combination that is generated and not evaluated for the element, or an
/// id that names none.
#[test]
fn the_two_messages_of_a_simulation_for_no_evaluated_configuration() {
    let message = |id: &str| {
        let mut plant_json = set_element(
            two_unit_plant(),
            "high",
            &["simulations"],
            json!([with(
                simulated(440.7, 351.9, "gsuHighSide", 700.0),
                "configurationId",
                json!(id)
            )]),
        );
        plant_json["operatingConfigurations"] = json!({ "changes": [{
            "inService": ["g1"], "evaluated": false, "reason": "Never run alone" }] });
        let found = located(&plant_json);
        let (_, place, _) = diagnostic(&found, "high", D::SimulationNotUsable);
        assert_eq!(place, at("high", "simulations[0].configurationId"));
        raised(element(&found, "high"), D::SimulationNotUsable)
            .expect("the Warning")
            .message
    };
    // Generated, and de-selected by the user.
    let deselected = message("g1");
    assert!(
        deselected.contains("\"g1\" is not evaluated for the element: a state of it is de-selected"),
        "{deselected}"
    );
    // No combination of the plant.
    let unknown = message("g9");
    assert!(
        unknown.contains("\"g9\" names no operating configuration that is generated for the plant"),
        "{unknown}"
    );
}

/// The formula of a limit names the factor that was used (architecture
/// 9.4, table of the limits): the margin of the row of Table 1 for
/// Options 13a and 13b, the 75 % of the control voltage for Options 3
/// and 6. The factor is the quotient of the result and the value it is
/// applied to.
#[test]
fn the_formula_of_a_limit_names_the_factor_used() {
    let margin_of = |id: &str| {
        let row = (crate::catalog::catalog().options.into_iter())
            .find(|info| info.id == id)
            .expect("a row");
        row.margin_percent.expect("a margin") / 100.0
    };
    let auxiliary = located(&uat_plant());
    let detail = calculation(&auxiliary, "u51", "13a");
    let factor = value(&detail, "I_lim") / value(&detail, "I_r");
    assert!((factor - margin_of("13a")).abs() < 1e-12);
    assert_eq!(
        step(&detail, "I_lim").formula,
        format!("I_lim = {} x I_r", margin_of("13a"))
    );
    assert_eq!(step(&detail, "I_lim").formula, "I_lim = 1.5 x I_r");
    let detail = calculation(&auxiliary, "u51", "13b");
    assert_eq!(
        step(&detail, "I_lim").formula,
        format!("I_lim = {} x sum(measured current)", margin_of("13b"))
    );
    assert!((limit(&detail) - margin_of("13b") * 1800.0).abs() < 1e-9);
    let synchronous = located(&synchronous_plant());
    let feeder = located(&feeder_plant());
    for (found, element_id, id) in [(&synchronous, "g51vc", "3"), (&feeder, "f51vc", "6")] {
        let detail = calculation(found, element_id, id);
        assert_eq!(step(&detail, "V_lim").formula, "V_lim = 0.75 x V");
        let factor = value(&detail, "V_lim") / voltage(&detail);
        assert!((factor - 0.75).abs() < 1e-12, "{id}: {factor}");
    }
}

/// A self-contained override names its option (architecture 10.1, item
/// 4, and 16.4): nothing of the topology is used, the other options of
/// the element are `notAvailable` with the reason, and none of them asks
/// for a field of the override that is entered for the named option.
#[test]
fn the_options_a_self_contained_override_does_not_name() {
    let entered = json!({ "kind": "calculation", "application": "syncGenerator", "option": "2a",
        "load": { "criterionMw": 805.0, "criterionMvar": 1324.0 }, "voltageKv": 20.8,
        "reason": "Limit taken from the study", "reference": "Study 12",
        "by": "A. Reviewer", "date": "2026-03-01" });
    // With and without a GSU on the path (`no-gsu-on-path` is set aside).
    let without_gsu = plant(
        vec![
            grid("grid"),
            bus("bh"),
            ct("ctl"),
            example_unit("g1"),
            relay("r", &["l"], vec![e51("low", &["l"])]),
        ],
        "grid.t-bh.p0 bh.p1-ctl.a ctl.b-g1.t ctl.s~r.l",
    );
    for plant_json in [unit_plant(), without_gsu] {
        let found = located(&set_element(
            plant_json,
            "low",
            &["elementOverride"],
            entered.clone(),
        ));
        let facts = element(&found, "low");
        assert!(facts.determined.self_contained);
        assert_eq!(
            states(&found, "low"),
            [
                ("2a".to_string(), Availability::Available),
                ("2b".to_string(), Availability::NotAvailable),
                ("2c".to_string(), Availability::NotAvailable),
            ]
        );
        assert!(facts.limit_missing().is_empty(), "{:?}", facts.limit_missing());
        for id in ["2b", "2c"] {
            let other = &option(facts, id).result;
            assert!(
                other.availability_reason.contains("Option 2a only"),
                "{}",
                other.availability_reason
            );
            assert!(other.configurations.is_empty());
        }
    }
    // The same override without the load is not self-contained: the other
    // options are examined. Without a GSU the calculated option has no
    // transformer to calculate from; it is not available and not
    // `invalidInputs` (8.8; 10.1, item 1).
    let mut named = entered.clone();
    named.as_object_mut().unwrap().remove("load");
    let without_gsu = plant(
        vec![
            grid("grid"),
            bus("bh"),
            ct("ctl"),
            example_unit("g1"),
            relay("r", &["l"], vec![e51("low", &["l"])]),
        ],
        "grid.t-bh.p0 bh.p1-ctl.a ctl.b-g1.t ctl.s~r.l",
    );
    let found = located(&set_element(without_gsu, "low", &["elementOverride"], named));
    let facts = element(&found, "low");
    assert!(facts.determined.applied && !facts.determined.self_contained);
    let found_states = states(&found, "low");
    assert_eq!(
        found_states[..2],
        [
            ("2a".to_string(), Availability::Available),
            ("2b".to_string(), Availability::NotAvailable),
        ]
    );
    // The want of the transformer makes Option 2b no `invalidInputs`.
    let other = &option(facts, "2b").result;
    assert!(other.missing.is_empty());
    assert!(
        other.availability_reason.contains("Option 2a only"),
        "{}",
        other.availability_reason
    );
}

/// A voltage that an override enters is that of the option it names
/// (architecture 8.8). Another option of the cell whose voltage the tool
/// cannot derive is not asked for the field again: it is `notAvailable`
/// with the reason. Without an entered voltage the field is the missing
/// input of every such option.
#[test]
fn an_entered_voltage_is_not_asked_for_again() {
    let without_gsu = |entered: Value| {
        let plant_json = plant(
            vec![
                grid("grid"),
                bus("bh"),
                ct("ctl"),
                example_unit("g1"),
                relay("r", &["l"], vec![e51("low", &["l"])]),
            ],
            "grid.t-bh.p0 bh.p1-ctl.a ctl.b-g1.t ctl.s~r.l",
        );
        located(&set_element(
            plant_json,
            "low",
            &["elementOverride"],
            entered,
        ))
    };
    let at_field = at("low", "elementOverride.voltageKv");
    // The application alone: Options 2a and 2b lack the voltage.
    let found = without_gsu(json!({ "kind": "calculation", "application": "syncGenerator",
        "reason": "Relay applied as a generator relay", "by": "A. Reviewer", "date": "2026-03-01" }));
    for id in ["2a", "2b"] {
        let result = &option(element(&found, "low"), id).result;
        assert_eq!(result.availability, Availability::MissingInputs, "{id}");
        assert!(result.missing.iter().any(|input| place(&input.at) == at_field));
    }
    // Option 2a named with its voltage: used for 2a, and Option 2b is not
    // asked for a field that is entered.
    let found = without_gsu(json!({ "kind": "calculation", "application": "syncGenerator",
        "option": "2a", "voltageKv": 13.11,
        "reason": "Voltage taken from the study", "reference": "Study 12",
        "by": "A. Reviewer", "date": "2026-03-01" }));
    let facts = element(&found, "low");
    assert!(facts.determined.applied && !facts.determined.self_contained);
    assert_eq!(availability(&found, "low", "2a"), Availability::Available);
    assert_eq!(voltage(&calculation(&found, "low", "2a")), 13.11);
    // Without a GSU the calculation of Option 2b has no transformer
    // either. That is the arrangement and no input that cannot be used:
    // with nothing else lacking the option is not available (8.8; 10.1,
    // item 1).
    let other = &option(facts, "2b").result;
    assert_eq!(other.availability, Availability::NotAvailable);
    assert!(other.missing.is_empty());
    assert!(other.configurations.iter().all(|outcome| !outcome.calculated));
    assert!(
        other.availability_reason.contains(
            "the voltage entered with the override is that of Option 2a only, and the tool \
             derives none for this option"
        ),
        "{}",
        other.availability_reason
    );
    assert!((facts.limit_missing().iter()).all(|input| place(&input.at) != at_field));
}

/// `typical-xr-out-of-range` (architecture 8.4): the typical X/R of a
/// transformer beyond the end of the curve; the end value is held and the
/// Warning says so. The GSU of the examples has 903 MVA.
#[test]
fn typical_xr_out_of_range() {
    let typical = |base: f64| {
        set(
            unit_plant(),
            "t1",
            &["component", "impedance"],
            json!({ "baseMva": base, "entry": { "type": "zOnly", "zPercent": 12.14,
                "resistance": { "type": "typicalXOverR", "coolingClass": "onan" } } }),
        )
    };
    let found = located(&typical(903.0));
    assert_eq!(
        diagnostic(&found, "low", D::TypicalXrOutOfRange),
        (
            Severity::Warning,
            at("t1", "component.impedance.baseMva"),
            vec![]
        )
    );
    // The option is calculated, with the end value of the curve.
    assert_eq!(availability(&found, "low", "2b"), Availability::Available);
    let derivation = element(&found, "low").derivation.as_ref().unwrap();
    let used = derivation.transformers[0]
        .impedance
        .as_ref()
        .expect("the impedance used");
    assert!(used.out_of_range);
    assert_eq!(used.x_over_r.as_ref().unwrap().text, "48.4000");
    // An option that reads no impedance does not raise it.
    assert!(raised(element(&found, "high"), D::TypicalXrOutOfRange).is_none());
    // Within the curve: no Warning, and the MVA of the lookup is shown.
    let found = located(&typical(100.0));
    assert!(codes(element(&found, "low")).is_empty());
    let derivation = element(&found, "low").derivation.as_ref().unwrap();
    let used = derivation.transformers[0]
        .impedance
        .as_ref()
        .expect("the impedance used");
    assert!(!used.out_of_range);
    assert!(used.lookup_mva.is_some() && used.x_over_r.is_some());
}

/// `voltage-solution-infeasible` (architecture 8.5): the equation of the
/// calculated voltage has no solution; the "b" option is `notAvailable`
/// and shows no number.
#[test]
fn voltage_solution_infeasible() {
    // 20 % on a base of 100 MVA is 181 % on the 903 MVA of the unit: its
    // flow cannot be carried at 0.85 per unit on the high side.
    let found = located(&set(
        unit_plant(),
        "t1",
        &["component", "impedance"],
        json!({ "baseMva": 100.0,
            "entry": { "type": "zOnly", "zPercent": 20.0, "resistance": { "type": "pureReactance" } } }),
    ));
    assert_eq!(
        diagnostic(&found, "low", D::VoltageSolutionInfeasible),
        (Severity::Warning, at("low", ""), vec![at("t1", "")])
    );
    assert_eq!(
        states(&found, "low"),
        [
            ("2a".to_string(), Availability::Available),
            ("2b".to_string(), Availability::NotAvailable),
            ("2c".to_string(), Availability::Available)
        ]
    );
    let option = option(element(&found, "low"), "2b");
    assert!(option.result.limit.is_none() && option.details.is_empty());
    assert!(option
        .result
        .configurations
        .iter()
        .all(|c| !c.calculated && c.limit.is_none()));
}

/// Two GSUs between one generator bus and the grid.
///
/// ```text
/// grid - bh - cta - t1 - ctl - bg - ctg - g1
///         |  - ctb - t2 ------- |
/// ```
fn two_gsu_plant(second: Value) -> Value {
    plant(
        vec![
            grid("grid"),
            bus("bh"),
            example_gsu("t1"),
            second,
            bus("bg"),
            ct("ctg"),
            example_unit("g1"),
            relay("r", &["g"], vec![e51("low", &["g"])]),
        ],
        "grid.t-bh.p0 bh.p1-t1.hv bh.p2-t2.hv t1.lv-bg.p0 t2.lv-bg.p1 bg.p2-ctg.a ctg.b-g1.t ctg.s~r.g",
    )
}

/// `parallel-flow-not-determined` and the reason `parallel-gsu`
/// (architecture 8.5 and section 6, rule 5): with equal in-service ratios
/// the "a" and "c" options are calculated and the "b" option is
/// `notAvailable`; with different ratios the element is not supported
/// until an override names an option and its voltage.
#[test]
fn several_gsu_transformers_in_the_zone() {
    let found = located(&two_gsu_plant(example_gsu("t2")));
    assert_eq!(
        diagnostic(&found, "low", D::ParallelFlowNotDetermined),
        (
            Severity::Warning,
            at("low", ""),
            vec![at("t1", ""), at("t2", "")]
        )
    );
    assert_eq!(
        states(&found, "low"),
        [
            ("2a".to_string(), Availability::Available),
            ("2b".to_string(), Availability::NotAvailable),
            ("2c".to_string(), Availability::Available)
        ]
    );
    assert!(element(&found, "low").not_supported.is_empty());

    // Another tap in service on the second transformer.
    let mut second = example_gsu("t2");
    second["component"]["detc"]["inServiceKv"] = json!(337.5);
    let different = two_gsu_plant(second);
    let found = located(&different);
    let facts = element(&found, "low");
    assert_eq!(
        facts
            .not_supported
            .iter()
            .map(|r| (r.code, r.lifted))
            .collect::<Vec<_>>(),
        [(N::ParallelGsu, false)]
    );
    assert!(all(&found, "low", Availability::NotAvailable));
    assert!(raised(facts, D::ParallelFlowNotDetermined).is_none());
    // Lifted by an override with the option and its voltage: that option
    // is calculated at the entered voltage, the others are not.
    let lifted = set_element(
        different,
        "low",
        &["elementOverride"],
        json!({ "kind": "calculation", "option": "2a", "voltageKv": 20.5,
            "reason": "Voltage of the generator bus from the load-flow study", "reference": "Study 12",
            "by": "A. Reviewer", "date": "2026-03-01" }),
    );
    let found = located(&lifted);
    let facts = element(&found, "low");
    assert_eq!(
        facts
            .not_supported
            .iter()
            .map(|r| (r.code, r.lifted))
            .collect::<Vec<_>>(),
        [(N::ParallelGsu, true)]
    );
    assert_eq!(
        states(&found, "low"),
        [
            ("2a".to_string(), Availability::Available),
            ("2b".to_string(), Availability::NotAvailable),
            ("2c".to_string(), Availability::NotAvailable)
        ]
    );
    assert_eq!(voltage(&calculation(&found, "low", "2a")), 20.5);

    // A ratio that cannot be formed: every option lacks the tap.
    let mut second = example_gsu("t2");
    second["component"]["detc"] = Value::Null;
    let found = located(&two_gsu_plant(second));
    assert!(all(&found, "low", Availability::MissingInputs));
    let missing = element(&found, "low").limit_missing();
    assert_eq!(place(&missing[0].at), at("t2", "component.detc"));
    assert!(missing[0].required);
    // No option is examined, and none lists a configuration (8.5; 10.1,
    // item 2): the reason and the missing input are on the option.
    for option in &element(&found, "low").options {
        assert!(option.result.configurations.is_empty());
        assert!(option.details.is_empty());
        assert!(!option.result.availability_reason.is_empty());
        assert_eq!(option.result.missing.len(), 1);
    }
    // The ratio of a single GSU that cannot be formed: the options that
    // read it list their configuration, not calculated, with the reason.
    let found = located(&set(unit_plant(), "t1", &["component", "detc"], Value::Null));
    let lacking = option(element(&found, "low"), "2a");
    assert_eq!(lacking.result.configurations.len(), 1);
    assert!(!lacking.result.configurations[0].calculated);
    assert!(!lacking.result.configurations[0].note.is_empty());
}

/// A three-winding GSU with a unit on each low-voltage winding.
///
/// ```text
/// grid - bh - t1 (w1) ; t1 (w2) - ct1 - g1 ; t1 (w3) - ct2 - g2
/// ```
fn three_winding_plant(base: f64, z12: f64, z13: f64, z23: f64) -> Value {
    let pair = |z: f64| {
        json!({ "baseMva": base,
        "entry": { "type": "zOnly", "zPercent": z, "resistance": { "type": "pureReactance" } } })
    };
    let gsu = node(
        "t1",
        json!({ "type": "transformer3W", "role": "gsu",
            "w1": { "ratedKv": 345.0, "maxMva": 1806.0 },
            "w2": { "ratedKv": 22.0, "maxMva": 903.0 },
            "w3": { "ratedKv": 22.0, "maxMva": 903.0 },
            "detc": { "type": "notFitted" },
            "z12": pair(z12), "z13": pair(z13), "z23": pair(z23) }),
    );
    plant(
        vec![
            grid("grid"),
            bus("bh"),
            gsu,
            ct("ct1"),
            example_unit("g1"),
            ct("ct2"),
            example_unit("g2"),
            relay("r", &["a", "b"], vec![e51("first", &["a"]), e51("second", &["b"])]),
        ],
        "grid.t-bh.p0 bh.p1-t1.w1 t1.w2-ct1.a ct1.b-g1.t t1.w3-ct2.a ct2.b-g2.t ct1.s~r.a ct2.s~r.b",
    )
}

/// `voltage-solution-not-converged` (architecture 8.6): the star
/// equivalent of a three-winding GSU beyond its limit. The "b" option is
/// `notAvailable` and shows no number; with impedances of an ordinary
/// size it is calculated.
#[test]
fn voltage_solution_not_converged() {
    let found = located(&three_winding_plant(903.0, 12.0, 12.0, 24.0));
    for id in ["first", "second"] {
        assert!(
            codes(element(&found, id)).is_empty(),
            "{:?}",
            codes(element(&found, id))
        );
        let detail = calculation(&found, id, "2b");
        let basis = detail.voltage.as_ref().unwrap();
        assert_eq!(
            basis.kind,
            crate::result::VoltageKind::CalculatedThreeWinding
        );
    }
    // The star of the kernel test (Z12 = Z13 = 22 %, Z23 = 40 %), entered
    // on a base of 100 MVA: 9 times as much for the units of 903 MVA.
    let found = located(&three_winding_plant(100.0, 22.0, 22.0, 40.0));
    for id in ["first", "second"] {
        // One for each flow that has no solution: the unit alone in
        // service, and both units.
        let raised = element(&found, id).limit_diagnostics();
        assert_eq!(raised.len(), 2, "{raised:#?}");
        for diagnostic in &raised {
            assert_eq!(diagnostic.code, D::VoltageSolutionNotConverged);
            assert_eq!(diagnostic.severity, Severity::Warning);
            assert_eq!(place(diagnostic.at.as_ref().unwrap()), at(id, ""));
            assert_eq!(
                diagnostic.related.iter().map(place).collect::<Vec<_>>(),
                [at("t1", "")]
            );
        }
        assert_ne!(raised[0].message, raised[1].message);
        assert_eq!(
            states(&found, id),
            [
                ("2a".to_string(), Availability::Available),
                ("2b".to_string(), Availability::NotAvailable),
                ("2c".to_string(), Availability::Available)
            ]
        );
        let option = option(element(&found, id), "2b");
        assert!(option.result.limit.is_none() && option.details.is_empty());
        assert!(option
            .result
            .configurations
            .iter()
            .all(|c| !c.calculated && c.limit.is_none()));
    }
}

/// `value-out-of-range` for the values these layers read (architecture
/// 19.3, items 1 and 4): the value is named at its path, the options that
/// read it are `invalidInputs`, and no number is formed from it.
#[test]
fn a_value_out_of_its_hard_range() {
    let cases: [(&str, Value, &str, (&str, &str)); 7] = [
        (
            "a power factor above 1",
            set(unit_plant(), "g1", &["component", "ratedPf"], json!(1.2)),
            "low",
            ("g1", "component.ratedPf"),
        ),
        (
            "a nameplate of 0 MVA",
            set(
                unit_plant(),
                "g1",
                &["component", "nameplateMva"],
                json!(0.0),
            ),
            "low",
            ("g1", "component.nameplateMva"),
        ),
        (
            "a negative Real Power",
            set(
                unit_plant(),
                "g1",
                &["component", "grossMwReported"],
                json!(-700.0),
            ),
            "low",
            ("g1", "component.grossMwReported"),
        ),
        (
            "a rated voltage of 0 kV",
            set(unit_plant(), "t1", &["component", "lvKv"], json!(0.0)),
            "low",
            ("t1", "component.lvKv"),
        ),
        (
            "a tap voltage of 0 kV",
            set(
                unit_plant(),
                "t1",
                &["component", "detc", "inServiceKv"],
                json!(0.0),
            ),
            "low",
            ("t1", "component.detc.inServiceKv"),
        ),
        (
            "a nominal voltage of 0 kV",
            set(
                unit_plant(),
                "grid",
                &["component", "nominalKv"],
                json!(0.0),
            ),
            "high",
            ("grid", "component.nominalKv"),
        ),
        (
            "an impedance of 0 %",
            set(
                unit_plant(),
                "t1",
                &["component", "impedance", "entry", "zPercent"],
                json!(0.0),
            ),
            "low",
            ("t1", "component.impedance.entry.zPercent"),
        ),
    ];
    for (what, plant_json, element_id, (id, path)) in cases {
        let found = located(&plant_json);
        let facts = element(&found, element_id);
        let diagnostic = raised(facts, D::ValueOutOfRange).unwrap_or_else(|| {
            panic!(
                "{what}: not raised on {element_id}: {:?}",
                states(&found, element_id)
            )
        });
        assert_eq!(diagnostic.severity, Severity::Error, "{what}");
        assert_eq!(
            place(diagnostic.at.as_ref().unwrap()),
            at(id, path),
            "{what}"
        );
        let invalid: Vec<_> = (facts.options.iter())
            .filter(|option| option.result.availability == Availability::InvalidInputs)
            .collect();
        assert!(
            !invalid.is_empty(),
            "{what}: {:?}",
            states(&found, element_id)
        );
        for option in invalid {
            assert!(
                option.result.limit.is_none() && option.details.is_empty(),
                "{what}"
            );
        }
        assert!(
            facts.options.iter().all(|option| matches!(
                option.result.availability,
                Availability::InvalidInputs | Availability::Available | Availability::MissingInputs
            )),
            "{what}"
        );
    }
    // An entered criterion of 0 MVA (item 4).
    let zero = set_element(
        unit_plant(),
        "low",
        &["elementOverride"],
        json!({ "kind": "calculation", "option": "2a", "load": { "criterionMw": 0.0, "criterionMvar": 0.0 },
            "reason": "Entered", "reference": "Study", "by": "A. Reviewer", "date": "2026-03-01" }),
    );
    let found = located(&zero);
    assert_eq!(
        diagnostic(&found, "low", D::ValueOutOfRange).1,
        at("low", "elementOverride.load.criterionMw")
    );
    assert_eq!(
        availability(&found, "low", "2a"),
        Availability::InvalidInputs
    );
}

/// The reason `shared-uat-feeder` (architecture 9.4 and 16.3) is lifted
/// under Option 13b where every UAT of the element has a usable
/// measurement: Option 13b is calculated and Option 13a is not.
#[test]
fn a_shared_uat_feeder_with_a_measurement() {
    // A load beside the UAT on the feeder.
    let mut shared = uat_plant();
    shared["nodes"]
        .as_array_mut()
        .unwrap()
        .extend([bus("bf"), load("lf")]);
    let wires =
        "grid.t-t1.hv t1.lv-bg.p0 bg.p1-g1.t bg.p2-ctu.a ctu.b-bf.p0 bf.p1-tu.hv bf.p2-lf.t \
                 tu.lv-ba.p0 ba.p1-la.t ctu.s~ru.i";
    shared["edges"] = plant(vec![], wires)["edges"].clone();
    let found = located(&shared);
    let facts = element(&found, "u51");
    assert_eq!(
        facts
            .not_supported
            .iter()
            .map(|r| (r.code, r.lifted))
            .collect::<Vec<_>>(),
        [(N::SharedUatFeeder, false)]
    );
    assert!(all(&found, "u51", Availability::NotAvailable));
    // The measurement is reported whether or not the options are shown.
    assert_eq!(facts.uat_uses[0].measurement, MeasurementUse::Usable);

    let named = set_element(
        shared.clone(),
        "u51",
        &["elementOverride"],
        json!({ "kind": "calculation", "option": "13b",
            "reason": "The current was measured at the CTs of the element", "by": "A. Reviewer",
            "date": "2026-03-01" }),
    );
    let found = located(&named);
    let facts = element(&found, "u51");
    assert_eq!(
        facts
            .not_supported
            .iter()
            .map(|r| (r.code, r.lifted))
            .collect::<Vec<_>>(),
        [(N::SharedUatFeeder, true)]
    );
    assert_eq!(
        states(&found, "u51"),
        [
            ("13a".to_string(), Availability::NotAvailable),
            ("13b".to_string(), Availability::Available)
        ]
    );
    // Without a usable measurement the reason stands.
    let below = set(
        named,
        "tu",
        &["component", "uatMeasurement", "generatorMw"],
        json!(10.0),
    );
    let found = located(&below);
    let facts = element(&found, "u51");
    assert_eq!(
        facts
            .not_supported
            .iter()
            .map(|r| (r.code, r.lifted))
            .collect::<Vec<_>>(),
        [(N::SharedUatFeeder, false)]
    );
    assert!(all(&found, "u51", Availability::NotAvailable));
}

// ---------------------------------------------------------------------------
// No default stands in for a value
// ---------------------------------------------------------------------------

/// Who an input belongs to, as a missing input names it.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
enum Owner {
    Node(String),
    Element(String),
    Project,
}

/// One entered value of a stored project.
#[derive(Debug, Clone)]
struct Input {
    /// Where it stands in the file (a JSON pointer).
    pointer: String,
    owner: Owner,
    /// The path by which the engine names it.
    path: String,
    /// The type of the component, `element` or `project`.
    kind: String,
}

impl Input {
    /// The kind and the path without the positions in lists.
    fn pattern(&self) -> String {
        let mut path = String::new();
        let mut within = false;
        for c in self.path.chars() {
            match c {
                '[' => {
                    within = true;
                    path.push_str("[]");
                }
                ']' => within = false,
                _ if within => {}
                _ => path.push(c),
            }
        }
        format!("{} {path}", self.kind)
    }
}

/// Keys that hold no input of a calculation: names, notes and the tags
/// that make the file readable.
const NO_INPUT: [&str; 10] = [
    "type",
    "id",
    "label",
    "name",
    "notes",
    "note",
    "vectorGroup",
    "elements",
    "tripUnit",
    "symbol",
];

/// The objects and lists that are also taken out as a whole.
const WHOLE: [&str; 11] = [
    "detc",
    "ltc",
    "impedance",
    "z12",
    "z13",
    "z23",
    "fieldForcing",
    "uatMeasurement",
    "associatedUnits",
    "simulations",
    "load",
];

fn walk(
    value: &Value,
    pointer: &str,
    path: &str,
    owner: &Owner,
    kind: &str,
    list: &mut Vec<Input>,
) {
    let input = |pointer: &str, path: &str| Input {
        pointer: pointer.to_string(),
        owner: owner.clone(),
        path: path.to_string(),
        kind: kind.to_string(),
    };
    match value {
        Value::Object(map) => {
            for (key, child) in map {
                if NO_INPUT.contains(&key.as_str()) || child.is_null() {
                    continue;
                }
                let pointer = format!("{pointer}/{key}");
                let path = if path.is_empty() {
                    key.clone()
                } else {
                    format!("{path}.{key}")
                };
                if WHOLE.contains(&key.as_str()) {
                    list.push(input(&pointer, &path));
                }
                walk(child, &pointer, &path, owner, kind, list);
            }
        }
        Value::Array(entries) => {
            for (index, child) in entries.iter().enumerate() {
                walk(
                    child,
                    &format!("{pointer}/{index}"),
                    &format!("{path}[{index}]"),
                    owner,
                    kind,
                    list,
                );
            }
        }
        Value::Null => {}
        _ => list.push(input(pointer, path)),
    }
}

/// Every entered value of the equipment, of the simulation results and
/// overrides of the elements, of the operating configurations and of the
/// compliance choices. The settings of the elements are read by the
/// layers that compare (architecture 11 to 15).
fn inputs_of(project: &Value) -> Vec<Input> {
    let mut list = Vec::new();
    for (position, node) in project["nodes"]
        .as_array()
        .into_iter()
        .flatten()
        .enumerate()
    {
        let id = node["id"].as_str().unwrap_or_default().to_string();
        let component = &node["component"];
        let kind = component["type"].as_str().unwrap_or_default();
        let at = format!("/nodes/{position}/component");
        walk(
            component,
            &at,
            "component",
            &Owner::Node(id),
            kind,
            &mut list,
        );
        for (key, elements) in [
            ("/elements", &component["elements"]),
            ("/tripUnit/elements", &component["tripUnit"]["elements"]),
        ] {
            for (index, element) in elements.as_array().into_iter().flatten().enumerate() {
                let owner = Owner::Element(element["id"].as_str().unwrap_or_default().to_string());
                for part in ["simulations", "elementOverride"] {
                    if element[part].is_null() {
                        continue;
                    }
                    let pointer = format!("{at}{key}/{index}/{part}");
                    if part == "simulations" {
                        list.push(Input {
                            pointer: pointer.clone(),
                            owner: owner.clone(),
                            path: part.to_string(),
                            kind: "element".to_string(),
                        });
                    }
                    walk(&element[part], &pointer, part, &owner, "element", &mut list);
                }
            }
        }
    }
    for part in ["operatingConfigurations", "study"] {
        walk(
            &project[part],
            &format!("/{part}"),
            part,
            &Owner::Project,
            "project",
            &mut list,
        );
    }
    list
}

/// The project without the input: the value is taken out, a text is left
/// empty, a list is left without entries. `None` where the engine then
/// does not read the file: such an input is one the file cannot be
/// without.
fn without(project: &Value, input: &Input) -> Option<(Value, Located)> {
    let entered = project.pointer(&input.pointer)?;
    let mut ways = vec![Value::Null];
    if entered.is_string() {
        ways.push(json!(""));
    }
    if entered.is_array() {
        ways.insert(0, json!([]));
    }
    for way in ways {
        let mut copy = project.clone();
        *copy.pointer_mut(&input.pointer)? = way;
        if let Some((_, found)) = found_in(&copy) {
            return Some((copy, found));
        }
    }
    None
}

/// The project with another value at the input: 1 % more, or 1 more for a
/// whole number or 0. `None` for an input that is no number.
fn with_another_value(project: &Value, input: &Input) -> Option<Located> {
    let entered = project.pointer(&input.pointer)?;
    let other = match (entered.as_u64(), entered.as_f64()) {
        (Some(whole), _) => json!(whole + 1),
        (None, Some(0.0)) => json!(1.0),
        (None, Some(number)) => json!(number * 1.01),
        _ => return None,
    };
    let mut copy = project.clone();
    *copy.pointer_mut(&input.pointer)? = other;
    found_in(&copy).map(|(_, found)| found)
}

/// True when a place of the result is that of the input: the same path,
/// the object it stands in, or a value within it.
fn at_input(at: &crate::result::InputRef, input: &Input) -> bool {
    let owner = match (at.target, &at.node_id, &at.element_id) {
        (RefTarget::Element, _, Some(id)) => Owner::Element(id.clone()),
        (RefTarget::Node, Some(id), _) => Owner::Node(id.clone()),
        _ => Owner::Project,
    };
    let within = |inner: &str, outer: &str| {
        inner == outer
            || (inner.strip_prefix(outer))
                .is_some_and(|rest| rest.starts_with('.') || rest.starts_with('['))
    };
    owner == input.owner && (within(&at.path, &input.path) || within(&input.path, &at.path))
}

/// True when a missing input names the input.
fn names(missing: &crate::result::MissingInput, input: &Input) -> bool {
    at_input(&missing.at, input)
}

/// True when no number of the option was formed without the input: the
/// option has no limit of its own, and what it still shows for a
/// configuration is what it showed with the input for the same units in
/// service, in a configuration that does not read the input. (The id of
/// a configuration is not compared: without an entry two combinations
/// that were one configuration can be two.)
fn no_number_without_it(with: &OptionLimits, without: &OptionLimits) -> bool {
    let result = &without.result;
    let nothing_of_its_own = result.limit.is_none()
        && result.voltage.is_none()
        && result.load.is_none()
        && result.steps.is_empty();
    let outcomes = result.configurations.iter().all(|outcome| {
        (outcome.limit.is_none() && !outcome.calculated)
            || with.result.configurations.iter().any(|before| {
                before.in_service_behind == outcome.in_service_behind
                    && before.in_service_through_transformer
                        == outcome.in_service_through_transformer
                    && before.transformer_flows == outcome.transformer_flows
                    && before.load == outcome.load
                    && before.voltage_kv == outcome.voltage_kv
                    && before.voltage_pu == outcome.voltage_pu
                    && before.limit == outcome.limit
            })
    });
    let details = without.details.iter().all(|detail| {
        !detail.configuration_id.is_empty()
            && with.details.iter().any(|before| {
                before.voltage == detail.voltage
                    && before.load == detail.load
                    && before.steps == detail.steps
                    && before.limit == detail.limit
            })
    });
    nothing_of_its_own && outcomes && details
}

/// The diagnostics of the element and of the study that were not raised
/// with the input.
fn new_diagnostics(base: &Located, after: &Located, element_id: &str) -> Vec<Diagnostic> {
    let of = |found: &Located| {
        let mut list = found.diagnostics.clone();
        if let Some(facts) = found
            .elements
            .iter()
            .find(|facts| facts.element_id == element_id)
        {
            list.extend(facts.limit_diagnostics());
        }
        list
    };
    let before = of(base);
    (of(after).into_iter())
        .filter(|diagnostic| !before.contains(diagnostic))
        .collect()
}

/// True when a diagnostic is raised at the input.
fn raised_at(diagnostic: &Diagnostic, input: &Input) -> bool {
    (diagnostic.at.as_ref()).is_some_and(|at| at_input(at, input))
}

/// A rule by which an option stays without one of its inputs, or by which
/// what it lacks is named at another place: the kind and the path of the
/// input, the rule, and what the option must then be.
struct SecondSource {
    pattern: &'static str,
    rule: &'static str,
    holds: Holds,
}

/// Whether a rule holds: the project, the input taken away, the option
/// before and after, the diagnostics that are new, and the element after.
type Holds =
    fn(&Value, &Input, &OptionLimits, Option<&OptionLimits>, &[Diagnostic], &ElementFacts) -> bool;

fn still_available(after: Option<&OptionLimits>) -> bool {
    after.is_some_and(|option| option.result.availability == Availability::Available)
}

fn raises(new: &[Diagnostic], code: D) -> bool {
    new.iter().any(|diagnostic| diagnostic.code == code)
}

/// The nominal voltages that the buses, lines and grid symbols of the
/// project state, without the one at `input`.
fn other_nominal_voltages(project: &Value, input: &Input) -> Vec<f64> {
    (project["nodes"].as_array().into_iter().flatten())
        .filter(|node| {
            Owner::Node(node["id"].as_str().unwrap_or_default().to_string()) != input.owner
        })
        .filter_map(|node| node["component"]["nominalKv"].as_f64())
        .collect()
}

/// The nominal voltages an option was calculated with.
fn nominal_voltages(option: &OptionLimits) -> Vec<f64> {
    (option.details.iter())
        .filter_map(|detail| detail.voltage.as_ref())
        .filter_map(|voltage| voltage.nominal_kv.as_ref())
        .map(|kv| kv.value)
        .collect()
}

const NOMINAL_VOLTAGE_RULE: &str = "8.1: the nominal voltage is that of the next source in the order of 8.1, a line or a grid symbol at the node or a bus further along the path; with none entered the missing input names the source that the order reads first";

/// The rule of 8.1 for an option without one of the sources of its
/// nominal voltage: it is calculated with the nominal voltage of another
/// source of the project, or it is `missingInputs` at a nominal voltage
/// and shows no number.
fn another_nominal_voltage(
    project: &Value,
    input: &Input,
    with: &OptionLimits,
    after: Option<&OptionLimits>,
    _: &[Diagnostic],
    _: &ElementFacts,
) -> bool {
    let others = other_nominal_voltages(project, input);
    after.is_some_and(|option| match option.result.availability {
        Availability::Available => nominal_voltages(option)
            .iter()
            .all(|kv| others.contains(kv)),
        Availability::MissingInputs => {
            (option.result.missing.iter()).any(|missing| missing.at.path == "component.nominalKv")
                && no_number_without_it(with, option)
        }
        _ => false,
    })
}

/// The sum of a step of the calculations of an option.
fn total(option: &OptionLimits, symbol: &str) -> f64 {
    (option.details.iter())
        .flat_map(|detail| detail.steps.iter())
        .filter(|step| step.symbol == symbol)
        .filter_map(|step| step.value)
        .sum()
}

const SECOND_SOURCES: [SecondSource; 18] = [
    SecondSource {
        pattern: "syncGenerator component.electedMw",
        rule: "4.1, item 2: without an elected capability the Real Power basis is the reported gross capability, which is never above it",
        holds: |_, _, with, after, _, _| {
            still_available(after)
                && after.is_some_and(|option| total(option, "P_s") <= total(with, "P_s"))
        },
    },
    SecondSource {
        pattern: "asyncResource component.reportedMva",
        rule: "4.1, item 3: without a reported capability the basis is the aggregate nameplate, which is never above the basis with it",
        holds: |_, _, with, after, _, _| {
            still_available(after)
                && after.is_some_and(|option| total(option, "P_a") <= total(with, "P_a"))
        },
    },
    SecondSource {
        pattern: "bus component.nominalKv",
        rule: NOMINAL_VOLTAGE_RULE,
        holds: another_nominal_voltage,
    },
    SecondSource {
        pattern: "line component.nominalKv",
        rule: NOMINAL_VOLTAGE_RULE,
        holds: another_nominal_voltage,
    },
    SecondSource {
        pattern: "grid component.nominalKv",
        rule: NOMINAL_VOLTAGE_RULE,
        holds: another_nominal_voltage,
    },
    SecondSource {
        pattern: "transformer2W component.ltc",
        rule: "8.3, item 5: without the entry the transformer has no on-load tap changer, and the winding is at its rated voltage or at its de-energised tap",
        holds: |_, _, _, after, _, _| still_available(after),
    },
    SecondSource {
        pattern: "element simulations[].configurationId",
        rule: "8.7, rule 2: an entry that names no configuration is a result for every configuration, and is used where it is usable",
        holds: |_, _, with, after, new, _| {
            still_available(after)
                || after.is_some_and(|option| {
                    option.result.availability == Availability::InvalidInputs
                        && raises(new, D::SimulationNotUsable)
                        && no_number_without_it(with, option)
                })
        },
    },
    SecondSource {
        pattern: "syncGenerator component.fieldForcing",
        rule: "8.7, rules 1 to 3: the result is entered at the unit or at the element; the missing input names the list of the element",
        holds: |_, _, with, after, _, _| {
            after.is_some_and(|option| {
                option.result.availability == Availability::MissingInputs
                    && option.result.missing.iter().any(|missing| missing.at.path == "simulations")
                    && no_number_without_it(with, option)
            })
        },
    },
    SecondSource {
        pattern: "element elementOverride.load",
        rule: "9.4: without an entered criterion the criterion is that of the units behind; with none behind, the units of the criterion are asked for",
        holds: |_, _, with, after, _, _| {
            still_available(after)
                || after.is_some_and(|option| {
                    option.result.availability == Availability::MissingInputs
                        && (option.result.missing.iter())
                            .any(|missing| missing.at.path == "elementOverride.unitsBehind")
                        && no_number_without_it(with, option)
                })
        },
    },
    SecondSource {
        pattern: "element elementOverride.voltageKv",
        rule: "8.8: without an entered voltage the voltage of the option is the one the tool derives",
        holds: |_, _, _, after, _, _| still_available(after),
    },
    SecondSource {
        pattern: "element elementOverride.application",
        rule: "16.4: without the application of the override the element has the application the tool derives, with the options of its cell",
        holds: |_, _, _, _, _, facts| {
            facts.application == facts.derived_application
        },
    },
    SecondSource {
        pattern: "element elementOverride.option",
        rule: "16.4: an override that needs an option and names none is not applied (override-invalid), and the result is that without it",
        holds: |_, _, _, _, new, facts| raises(new, D::OverrideInvalid) || !facts.determined.applied || facts.determined.option.is_none(),
    },
    SecondSource {
        pattern: "element elementOverride.unitsBehind[]",
        rule: "16.4: an entry of the units behind that names no unit makes the override invalid (override-invalid); it is not applied",
        holds: |_, _, _, _, new, _| raises(new, D::OverrideInvalid),
    },
    SecondSource {
        pattern: "element elementOverride.",
        rule: "16.4: an override without its reason, author, date or reference is not applied, and the missing input names the field",
        holds: |_, input, _, _, _, facts| {
            facts.limit_missing().iter().any(|missing| names(missing, input))
        },
    },
    SecondSource {
        pattern: "project operatingConfigurations.changes[].inService[]",
        rule: "7, item 5: an entry that names no generated state is not applied, with its Warning",
        holds: |_, _, _, _, new, _| raises(new, D::ConfigurationEntryNotApplied),
    },
    SecondSource {
        pattern: "project operatingConfigurations.changes[].realPower[].unit",
        rule: "7, item 6: a Real Power entered for no unit of the state is not applied, with its Warning",
        holds: |_, _, _, _, new, _| raises(new, D::ConfigurationEntryNotApplied),
    },
    SecondSource {
        pattern: "project study.reactiveWithSynchronous",
        rule: "22.2: a compliance choice that is not entered is the default of the catalogue (the devices are left out), reported with reactive-device-not-in-synchronous-criterion",
        holds: |_, _, _, after, new, _| {
            still_available(after) && raises(new, D::ReactiveDeviceNotInSynchronousCriterion)
        },
    },
    SecondSource {
        pattern: "project operatingConfigurations.dependences[].",
        rule: "7, items 2 and 3: a dependence that names no unit is an Error (unit-dependence-invalid); no configuration is formed and the options are invalidInputs",
        holds: |_, _, with, after, new, _| {
            raises(new, D::UnitDependenceInvalid)
                && after.is_some_and(|option| {
                    option.result.availability == Availability::InvalidInputs
                        && no_number_without_it(with, option)
                })
        },
    },
];

/// What taking an input out did to one option that was available: the
/// same, the input named as missing, the input reported, a rule of the
/// table, or `Err` with what was found.
fn outcome_without(
    project: &Value,
    base: &Located,
    with: &OptionLimits,
    after: &Located,
    element_id: &str,
    input: &Input,
) -> Result<String, String> {
    let Some(facts) = after
        .elements
        .iter()
        .find(|facts| facts.element_id == element_id)
    else {
        return Err("the element is gone".to_string());
    };
    let without = (facts.options.iter()).find(|other| other.result.option == with.result.option);
    if without == Some(with) {
        return Ok("the same".to_string());
    }
    if let Some(option) = without {
        if option.result.availability == Availability::MissingInputs
            && option
                .result
                .missing
                .iter()
                .any(|missing| names(missing, input))
        {
            return if no_number_without_it(with, option) {
                Ok("missingInputs at the input".to_string())
            } else {
                Err("missingInputs at the input, with a number".to_string())
            };
        }
    }
    let new = new_diagnostics(base, after, element_id);
    let pattern = input.pattern();
    if let Some(source) = SECOND_SOURCES
        .iter()
        .find(|source| pattern.starts_with(source.pattern))
    {
        return if (source.holds)(project, input, with, without, &new, facts) {
            Ok(format!("by rule {}", source.rule))
        } else {
            Err(format!(
                "the rule does not hold ({}): {:?}, new diagnostics {:?}",
                source.rule,
                without.map(|option| option.result.availability),
                new.iter().map(|d| d.code.as_str()).collect::<Vec<_>>()
            ))
        };
    }
    // The option is not calculated, and the input is named: as a missing
    // input of the element, or by an Error at its place.
    let not_calculated = without.is_none_or(|option| {
        option.result.availability != Availability::Available && no_number_without_it(with, option)
    });
    let named = facts
        .limit_missing()
        .iter()
        .any(|missing| names(missing, input));
    let error = (new.iter())
        .find(|diagnostic| diagnostic.severity == Severity::Error && raised_at(diagnostic, input));
    match (not_calculated, named, error) {
        (true, true, _) => {
            Ok("not calculated, the input named as missing on the element".to_string())
        }
        (true, false, Some(error)) => Ok(format!(
            "not calculated, Error {} at the input",
            error.code.as_str()
        )),
        _ => Err(format!(
            "{:?}{}; missing {:?}; new diagnostics {:?}",
            without.map(|option| option.result.availability),
            if not_calculated {
                ""
            } else {
                ", with a number"
            },
            facts
                .limit_missing()
                .iter()
                .map(|m| m.at.path.clone())
                .collect::<BTreeSet<_>>(),
            new.iter()
                .map(|d| (d.code.as_str(), d.at.as_ref().map(|at| at.path.clone())))
                .collect::<Vec<_>>()
        )),
    }
}

/// What the inputs of one case do: the tally by kind, path and outcome,
/// and what is not explained.
fn without_each_input(
    name: &str,
    project: &Value,
) -> (BTreeMap<String, usize>, Vec<String>, usize) {
    let mut tally: BTreeMap<String, usize> = BTreeMap::new();
    let mut unexplained = Vec::new();
    let mut runs = 1;
    let base = found(project);
    let available: Vec<(&ElementFacts, &OptionLimits)> = (base.elements.iter())
        .flat_map(|facts| facts.options.iter().map(move |option| (facts, option)))
        .filter(|(_, option)| option.result.availability == Availability::Available)
        .collect();
    if available.is_empty() {
        return (tally, unexplained, runs);
    }
    for input in inputs_of(project) {
        runs += 1;
        let pattern = input.pattern();
        let Some((_, after)) = without(project, &input) else {
            *tally
                .entry(format!("{pattern}: the file is not read without it"))
                .or_default() += 1;
            continue;
        };
        let mut other: Option<Option<Located>> = None;
        for (facts, option) in &available {
            let at = format!(
                "{name}, {}, Option {}, {:?} {}",
                facts.element_id, option.result.option, input.owner, input.path
            );
            let outcome =
                outcome_without(project, &base, option, &after, &facts.element_id, &input);
            let outcome = match outcome {
                Ok(outcome) if outcome == "the same" => {
                    // Not read by the option: then no other value of it
                    // may change the option either.
                    let other = other.get_or_insert_with(|| {
                        runs += 1;
                        with_another_value(project, &input)
                    });
                    let same = other.as_ref().is_none_or(|other| {
                        (other.elements.iter())
                            .find(|other| other.element_id == facts.element_id)
                            .and_then(|other| {
                                other
                                    .options
                                    .iter()
                                    .find(|o| o.result.option == option.result.option)
                            })
                            == Some(*option)
                    });
                    let explained =
                        (SECOND_SOURCES.iter()).any(|source| pattern.starts_with(source.pattern));
                    if same {
                        "not read".to_string()
                    } else if explained {
                        "the same without it by its rule, and read".to_string()
                    } else {
                        unexplained.push(format!("{at}: A DEFAULT: the result is the same without the input and another with another value"));
                        continue;
                    }
                }
                Ok(outcome) => outcome,
                Err(what) => {
                    unexplained.push(format!("{at}: {what}"));
                    continue;
                }
            };
            *tally.entry(format!("{pattern}: {outcome}")).or_default() += 1;
        }
    }
    (tally, unexplained, runs)
}

/// No default stands in for a value (architecture 17.3 and 19.3). Over
/// every case: every entered value of the equipment, of the simulation
/// results, of the overrides, of the operating configurations and of the
/// compliance choices is taken out, one at a time. An option that was
/// available is then the same and does not read the value (no other value
/// of it changes the option either); or it is `missingInputs` and names
/// the value, and no number was formed without it; or the element is not
/// calculated and names it; or a rule gives the value a second source or
/// names what is lacking at another place, and the test names that rule
/// and holds what it says.
///
/// The cases are divided among four threads: the test stays one test and
/// its tally is that of every case.
#[test]
fn no_default_stands_in_for_a_value() {
    let started = std::time::Instant::now();
    let mut projects = case_projects();
    let cases = projects.len();
    // The plants of this file, for the options and the inputs that no
    // case holds: an elected and a reported capability among them.
    projects.extend([
        ("the synchronous plant", synchronous_plant()),
        ("the asynchronous plant", asynchronous_plant()),
        ("the feeder plant", feeder_plant()),
        ("the hybrid plant", hybrid_plant()),
        ("the plant with a UAT", uat_plant()),
        (
            "the unit with an elected capability",
            set(
                unit_plant(),
                "g1",
                &["component", "electedMw"],
                json!(720.0),
            ),
        ),
        (
            "the resources with a reported capability",
            set(
                asynchronous_plant(),
                "a1",
                &["component", "reportedMva"],
                json!(50.0),
            ),
        ),
    ]);
    let results: Vec<(BTreeMap<String, usize>, Vec<String>, usize)> = std::thread::scope(|scope| {
        let workers: Vec<_> = (0..4)
            .map(|worker| {
                let projects = &projects;
                scope.spawn(move || {
                    (projects.iter().enumerate())
                        .filter(|(position, _)| position % 4 == worker)
                        .map(|(_, (name, project))| without_each_input(name, project))
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        (workers.into_iter())
            .flat_map(|worker| worker.join().expect("a worker"))
            .collect()
    });
    let mut tally: BTreeMap<String, usize> = BTreeMap::new();
    let mut unexplained = Vec::new();
    let mut runs = 0;
    for (part, failures, count) in results {
        for (line, count) in part {
            *tally.entry(line).or_default() += count;
        }
        unexplained.extend(failures);
        runs += count;
    }
    let mut by_outcome: BTreeMap<&str, usize> = BTreeMap::new();
    for (line, count) in &tally {
        let outcome = line.split_once(": ").map_or("", |(_, outcome)| outcome);
        *by_outcome.entry(outcome).or_default() += count;
        if outcome != "not read" {
            println!("{count:6} {line}");
        }
    }
    println!(
        "no default: {runs} runs over {cases} cases and {} plants of this file in {:.1?}",
        projects.len() - cases,
        started.elapsed()
    );
    for (outcome, count) in &by_outcome {
        println!("{count:6} {outcome}");
    }
    assert!(
        unexplained.is_empty(),
        "{} not explained:\n{}",
        unexplained.len(),
        unexplained.join("\n")
    );
    // The table holds no rule that no case uses.
    for source in &SECOND_SOURCES {
        assert!(
            tally
                .keys()
                .any(|line| line.starts_with(source.pattern) && line.contains(source.rule)),
            "no case uses the rule for {}",
            source.pattern
        );
    }
    assert!(by_outcome
        .get("missingInputs at the input")
        .is_some_and(|count| *count > 1000));
}

// ---------------------------------------------------------------------------
// Every code of these layers is raised by a plant of this file
// ---------------------------------------------------------------------------

/// One plant for every diagnostic that the layers of sections 4.1, 8 and
/// 9 raise, with the element that carries it: the plants of the tests
/// above.
fn raising() -> Vec<(D, Value, &'static str)> {
    let typical = json!({ "baseMva": 903.0, "entry": { "type": "zOnly", "zPercent": 12.14,
        "resistance": { "type": "typicalXOverR", "coolingClass": "onan" } } });
    let beyond = json!({ "baseMva": 100.0,
        "entry": { "type": "zOnly", "zPercent": 20.0, "resistance": { "type": "pureReactance" } } });
    vec![
        (
            D::ElectedBelowReported,
            set(
                unit_plant(),
                "g1",
                &["component", "electedMw"],
                json!(650.0),
            ),
            "low",
        ),
        (
            D::ReportedBelowNameplate,
            set(
                asynchronous_plant(),
                "a1",
                &["component", "reportedMva"],
                json!(30.0),
            ),
            "l51",
        ),
        (
            D::AssociatedUnitInvalid,
            set(
                uat_plant(),
                "tu",
                &["component", "associatedUnits"],
                json!(["la"]),
            ),
            "u51",
        ),
        (
            D::MeasurementNotUsable,
            set(
                uat_plant(),
                "tu",
                &["component", "uatMeasurement", "generatorMw"],
                json!(79.9),
            ),
            "u51",
        ),
        (
            D::TapWindingInvalid,
            set(
                unit_plant(),
                "t1",
                &["component", "detc", "winding"],
                json!("w3"),
            ),
            "low",
        ),
        (
            D::DetcAndLtcSameWinding,
            set(
                unit_plant(),
                "t1",
                &["component", "ltc"],
                json!({ "winding": "hv", "minKv": 330.0, "maxKv": 360.0 }),
            ),
            "low",
        ),
        (
            D::VoltageLevelInconsistent,
            set(
                unit_plant(),
                "bh",
                &["component", "nominalKv"],
                json!(300.0),
            ),
            "high",
        ),
        (
            D::NominalVoltageConflict,
            set(
                unit_plant(),
                "bh",
                &["component", "nominalKv"],
                json!(320.0),
            ),
            "high",
        ),
        (
            D::ReactiveDeviceNotInSynchronousCriterion,
            hybrid_plant(),
            "l21",
        ),
        (
            D::SimulationNotUsable,
            set_element(
                unit_plant(),
                "high",
                &["simulations"],
                json!([simulated(440.7, 351.9, "gsuHighSide", 699.0)]),
            ),
            "high",
        ),
        (
            D::TypicalXrOutOfRange,
            set(unit_plant(), "t1", &["component", "impedance"], typical),
            "low",
        ),
        (
            D::VoltageSolutionInfeasible,
            set(unit_plant(), "t1", &["component", "impedance"], beyond),
            "low",
        ),
        (
            D::VoltageSolutionNotConverged,
            three_winding_plant(100.0, 22.0, 22.0, 40.0),
            "first",
        ),
        (
            D::ParallelFlowNotDetermined,
            two_gsu_plant(example_gsu("t2")),
            "low",
        ),
        (
            D::ValueOutOfRange,
            set(unit_plant(), "g1", &["component", "ratedPf"], json!(1.2)),
            "low",
        ),
    ]
}

/// Every diagnostic code that the modules of these layers name is raised
/// by a plant of this file, on the options of its element and not on its
/// location: a code that is added to the layers fails this test until a
/// plant raises it.
#[test]
fn every_code_of_these_layers_is_raised() {
    let sources = [
        include_str!("../eval/options.rs"),
        include_str!("../eval/voltage.rs"),
        include_str!("../eval/fields.rs"),
        include_str!("../eval/equipment.rs"),
    ];
    let mut named: BTreeSet<String> = BTreeSet::new();
    for source in sources {
        for part in source.split("DiagnosticCode::").skip(1) {
            let name: String = part
                .chars()
                .take_while(char::is_ascii_alphanumeric)
                .collect();
            if name.chars().next().is_some_and(char::is_uppercase) {
                named.insert(name);
            }
        }
    }
    let plants = raising();
    let raised: BTreeSet<String> = plants
        .iter()
        .map(|(code, _, _)| format!("{code:?}"))
        .collect();
    // `equipment.rs` also holds the checks of the location (sections 4.2
    // and 5), whose codes the tests of the location raise.
    let of_the_location: BTreeSet<String> = (named.difference(&raised).cloned()).collect();
    for name in &of_the_location {
        assert!(
            !sources[..3]
                .iter()
                .any(|source| source.contains(&format!("DiagnosticCode::{name}"))),
            "no plant of this file raises {name}"
        );
        let section = sources[3]
            .split("// The values of a generating unit and of a reactive device (section 4.1)")
            .nth(1);
        assert!(
            !section
                .expect("the section of 4.1")
                .contains(&format!("DiagnosticCode::{name}")),
            "no plant of this file raises {name}"
        );
    }
    assert_eq!(raised.len(), 15);
    for (code, plant_json, element_id) in &plants {
        let found = located(plant_json);
        let facts = element(&found, element_id);
        assert!(
            facts
                .option_diagnostics
                .iter()
                .any(|diagnostic| diagnostic.code == *code),
            "{code:?} on {element_id}: {:?}",
            codes(facts)
        );
    }
    // The two "not supported" reasons of these layers.
    for (name, test) in [
        ("ParallelGsu", "several_gsu_transformers_in_the_zone"),
        ("SharedUatFeeder", "a_shared_uat_feeder_with_a_measurement"),
    ] {
        assert!(sources[0].contains(&format!("NotSupportedCode::{name}")));
        assert!(include_str!("limits.rs").contains(&format!("fn {test}()")));
    }
    let reasons: BTreeSet<&str> = (sources[..2].iter())
        .flat_map(|source| source.split("NotSupportedCode::").skip(1))
        .map(|part| {
            part.split(|c: char| !c.is_ascii_alphanumeric())
                .next()
                .unwrap_or_default()
        })
        .collect();
    assert_eq!(reasons, BTreeSet::from(["ParallelGsu", "SharedUatFeeder"]));
}

// ---------------------------------------------------------------------------
// More generation behind, and a configuration less
// ---------------------------------------------------------------------------

/// The units of a drawn plant: three synchronous units and three
/// asynchronous resources with values from the generator, of which a
/// plant takes the first few.
struct Drawn {
    synchronous: Vec<Value>,
    resources: Vec<Value>,
    gsu: Value,
    result_mvar: f64,
}

fn draw(rng: &mut Prng) -> Drawn {
    let mut between = |low: f64, high: f64, step: f64| {
        let steps = ((high - low) / step) as usize;
        low + step * rng.below(steps + 1) as f64
    };
    let synchronous = (1..=3)
        .map(|position| {
            let mva = between(60.0, 900.0, 10.0);
            let pf = between(0.80, 0.95, 0.01);
            let mw = (mva * pf * between(0.80, 1.0, 0.05) * 10.0).round() / 10.0;
            node(
                &format!("s{position}"),
                json!({ "type": "syncGenerator", "nameplateMva": mva, "ratedPf": pf, "ratedKv": 22.0,
                    "grossMwReported": mw,
                    "fieldForcing": simulated(between(0.8, 1.6, 0.1) * mw, between(21.0, 22.5, 0.25), "generatorBus", mw) }),
            )
        })
        .collect();
    let resources = (1..=3)
        .map(|position| {
            node(
                &format!("a{position}"),
                json!({ "type": "asyncResource", "unitMva": between(2.0, 6.0, 0.5),
                    "unitCount": 5 + between(0.0, 60.0, 5.0) as u64,
                    "ratedPf": between(0.85, 1.0, 0.05), "ratedKv": 22.0 }),
            )
        })
        .collect();
    let gsu = node(
        "t1",
        json!({ "type": "transformer2W", "role": "gsu", "maxMva": 3000.0, "hvKv": 345.0, "lvKv": 22.0,
            "detc": { "type": "fitted", "winding": "hv", "inServiceKv": between(336.375, 353.625, 4.3125) },
            "impedance": { "baseMva": 3000.0, "entry": { "type": "zAndXOverR",
                "zPercent": between(8.0, 16.0, 0.5), "xOverR": between(20.0, 60.0, 5.0) } } }),
    );
    Drawn {
        synchronous,
        resources,
        gsu,
        result_mvar: between(200.0, 2000.0, 100.0),
    }
}

/// The first units of a drawing on one bus behind the GSU, with elements
/// toward the GSU (`l21`, `l51`, `l67`) and on its high side (`h21`,
/// `h51`, `h67`). The simulation result of the high side names no
/// configuration and started from more Real Power than the plant has: it
/// is entered as a result for every configuration.
fn drawn_plant(drawn: &Drawn, synchronous: usize, resources: usize) -> Value {
    let result = json!([simulated(drawn.result_mvar, 352.0, "gsuHighSide", 5000.0)]);
    let high = |element: Value| with(element, "simulations", result.clone());
    let mut nodes = vec![
        grid("grid"),
        bus("bh"),
        ct("cth"),
        drawn.gsu.clone(),
        ct("ctl"),
        bus("bg"),
        vt("vtg"),
        vt("vth"),
        relay(
            "rl",
            &["i", "v"],
            vec![
                e21("l21", &["i"], "v"),
                e51("l51", &["i"]),
                with(e67("l67", &["i"]), "voltageInput", json!("v")),
            ],
        ),
        relay(
            "rh",
            &["i", "v"],
            vec![
                high(e21("h21", &["i"], "v")),
                high(e51("h51", &["i"])),
                high(with(e67("h67", &["i"]), "voltageInput", json!("v"))),
            ],
        ),
    ];
    let mut wires = String::from(
        "grid.t-bh.p0 bh.p1-cth.a cth.b-t1.hv t1.lv-ctl.a ctl.b-bg.p0 vtg.p-bg.p1 vth.p-bh.p2 \
         ctl.s~rl.i vtg.s~rl.v cth.s~rh.i vth.s~rh.v",
    );
    let units =
        (drawn.synchronous.iter().take(synchronous)).chain(drawn.resources.iter().take(resources));
    for (position, unit) in units.enumerate() {
        wires.push_str(&format!(
            " bg.p{}-{}.t",
            position + 2,
            unit["id"].as_str().unwrap()
        ));
        nodes.push(unit.clone());
    }
    plant(nodes, &wires)
}

fn in_service(outcome: &crate::result::ConfigurationOutcome) -> BTreeSet<String> {
    outcome.in_service_behind.iter().cloned().collect()
}

/// More generation behind an element never makes a limit less restrictive
/// in the sense of its row (architecture 9.4): with one unit more in
/// service an impedance limit is not larger and a current limit is not
/// smaller, for every option, in every configuration; and with that unit
/// out of service the plant has the limits it had without the unit. The
/// asynchronous resources of a plant are in service together (section 7,
/// item 3): a further resource is in service wherever the others are. The
/// plants are drawn from the generator of the stage before, started from
/// a fixed number.
#[test]
fn more_generation_never_makes_a_limit_less_restrictive() {
    let mut rng = Prng(0x0C0F_FEE5);
    let (mut more, mut strictly, mut same, mut options) = (0, 0, 0, BTreeSet::new());
    let mut another_row = 0;
    for round in 0..60 {
        let drawn = draw(&mut rng);
        let (synchronous, resources) = match rng.below(8) {
            0 => (0, 1 + rng.below(2)),
            1 => (1 + rng.below(2), 0),
            _ => (1 + rng.below(2), 1 + rng.below(2)),
        };
        let another_synchronous = synchronous > 0 && (resources == 0 || rng.below(2) == 0);
        let (new, larger) = if another_synchronous {
            (
                format!("s{}", synchronous + 1),
                drawn_plant(&drawn, synchronous + 1, resources),
            )
        } else {
            (
                format!("a{}", resources + 1),
                drawn_plant(&drawn, synchronous, resources + 1),
            )
        };
        let before = located(&drawn_plant(&drawn, synchronous, resources));
        let after = located(&larger);
        for facts in &before.elements {
            let other = element(&after, &facts.element_id);
            for option in &facts.options {
                // An element with one unit alone behind it is at that
                // unit (section 6); with a second unit it is toward the
                // GSU, and has the options of another row.
                let Some(larger) = (other.options.iter())
                    .find(|larger| larger.result.option == option.result.option)
                else {
                    assert!(synchronous + resources == 1 && facts.application != other.application);
                    another_row += 1;
                    continue;
                };
                let at = format!(
                    "round {round}, {}, Option {}, with {new}",
                    facts.element_id, option.result.option
                );
                let configuration = |units: &BTreeSet<String>| {
                    (larger.result.configurations.iter())
                        .find(|other| in_service(other) == *units)
                        .unwrap_or_else(|| panic!("{at}: no configuration with {units:?}"))
                };
                for outcome in &option.result.configurations {
                    let Some(limit) = &outcome.limit else {
                        continue;
                    };
                    let units = in_service(outcome);
                    let resources_in_service = units.iter().any(|unit| unit.starts_with('a'));
                    // The new unit out of service: the same numbers.
                    if another_synchronous || !resources_in_service {
                        let without = configuration(&units);
                        assert_eq!(
                            (&without.limit, &without.voltage_kv, &without.load),
                            (&outcome.limit, &outcome.voltage_kv, &outcome.load),
                            "{at}: {units:?}"
                        );
                        same += 1;
                    }
                    if !another_synchronous && !resources_in_service {
                        continue;
                    }
                    let mut with_it = units.clone();
                    with_it.insert(new.clone());
                    let Some(other) = &configuration(&with_it).limit else {
                        continue;
                    };
                    assert_eq!(limit.unit, other.unit, "{at}");
                    match limit.unit {
                        crate::result::Unit::OhmPrimary => {
                            assert!(
                                other.value <= limit.value,
                                "{at}: {units:?}: {} to {}",
                                limit.text,
                                other.text
                            )
                        }
                        crate::result::Unit::APrimary => {
                            assert!(
                                other.value >= limit.value,
                                "{at}: {units:?}: {} to {}",
                                limit.text,
                                other.text
                            )
                        }
                        _ => panic!("{at}: a limit in {:?}", limit.unit),
                    }
                    more += 1;
                    if other.value != limit.value {
                        strictly += 1;
                    }
                    options.insert(option.result.option.clone());
                }
            }
        }
    }
    println!(
        "more generation: {more} limits compared with one unit more in service ({strictly} of them \
         more restrictive, none less), {same} with it out of service; {another_row} options of an \
         element at a unit that is alone no longer; options {options:?}"
    );
    assert!(more > 1000 && strictly * 10 > more * 9, "{more} {strictly}");
    assert!(options.len() >= 30, "{options:?}");
}

/// The project with one generated state de-selected (architecture 7, item
/// 5), drawn from the states that are evaluated; `None` where the project
/// has none.
fn with_a_state_deselected(project: &Value, rng: &mut Prng) -> Option<(Value, String)> {
    let parsed = crate::parse_project(&project.to_string()).ok()?;
    let generated = crate::configurations::generate(&parsed);
    let states: Vec<(Vec<String>, Vec<String>)> = (generated.groups.iter())
        .flat_map(|group| group.states.iter().map(move |state| (group, state)))
        .filter(|(_, state)| state.summary.evaluated && !state.summary.in_service.is_empty())
        .map(|(group, state)| {
            let within: Vec<String> = state
                .summary
                .in_service
                .iter()
                .map(|unit| unit.id.clone())
                .collect();
            let out = (group.units.iter())
                .map(|unit| unit.id.clone())
                .filter(|id| !within.contains(id))
                .collect();
            (within, out)
        })
        .collect();
    if states.is_empty() {
        return None;
    }
    let (within, out) = &states[rng.below(states.len())];
    let mut copy = project.clone();
    if !copy["operatingConfigurations"].is_object() {
        copy["operatingConfigurations"] = json!({});
    }
    if !copy["operatingConfigurations"]["changes"].is_array() {
        copy["operatingConfigurations"]["changes"] = json!([]);
    }
    let changes = copy["operatingConfigurations"]["changes"].as_array_mut()?;
    let same_state = |entry: &Value| {
        let listed: BTreeSet<String> = strings(&entry["inService"]).into_iter().collect();
        listed == within.iter().cloned().collect()
    };
    match changes.iter_mut().find(|entry| same_state(entry)) {
        Some(entry) => {
            entry["evaluated"] = json!(false);
            entry["reason"] = json!("Not operated");
        }
        None => changes.push(
            json!({ "inService": within, "outOfService": out, "evaluated": false,
            "reason": "Not operated" }),
        ),
    }
    Some((copy, within.join("+")))
}

/// De-selecting a configuration never changes the limit of another
/// (architecture 7, item 5): every configuration that an option still
/// calculates has the units, the voltage, the criterion and the limit
/// that it had, and at least one configuration fewer is evaluated
/// somewhere. An option with a simulated voltage shows no number where
/// the de-selected configuration has a simulation result of its own: the
/// stored entry then names a configuration that is not evaluated, is not
/// usable, and makes the option `invalidInputs` until it is taken out
/// (architecture 8.7). Over every case and over drawn plants.
#[test]
fn a_deselected_configuration_changes_no_other() {
    let mut rng = Prng(0xDE5E_1EC7);
    let mut projects: Vec<(String, Value)> = (case_projects().into_iter())
        .map(|(name, project)| (name.to_string(), project))
        .collect();
    for round in 0..20 {
        let drawn = draw(&mut rng);
        let plant_json = drawn_plant(&drawn, 1 + rng.below(3), rng.below(3));
        projects.push((format!("drawn plant {round}"), plant_json));
    }
    let (mut deselected, mut compared, mut fewer, mut withheld) = (0, 0, 0, 0);
    for (name, project) in &projects {
        let before = found(project);
        for _ in 0..2 {
            let Some((copy, state)) = with_a_state_deselected(project, &mut rng) else {
                continue;
            };
            deselected += 1;
            let after = found(&copy);
            for facts in &before.elements {
                let other = element(&after, &facts.element_id);
                if other.configurations.len() < facts.configurations.len() {
                    fewer += 1;
                }
                let stale_result = new_diagnostics(&before, &after, &facts.element_id)
                    .iter()
                    .any(|diagnostic| {
                        diagnostic.code == D::SimulationNotUsable
                            && diagnostic
                                .at
                                .as_ref()
                                .is_some_and(|at| at.path.ends_with(".configurationId"))
                    });
                for option in &facts.options {
                    let at = format!(
                        "{name}, without {state}: {}, Option {}",
                        facts.element_id, option.result.option
                    );
                    let Some(left) = (other.options.iter())
                        .find(|left| left.result.option == option.result.option)
                    else {
                        panic!("{at}: the option is gone");
                    };
                    assert!(
                        left.result.configurations.len() <= option.result.configurations.len(),
                        "{at}"
                    );
                    for outcome in &left.result.configurations {
                        // The configuration it was: by its id or, where
                        // the configuration that stood for it is the one
                        // de-selected, by its units and its numbers.
                        let had = (option.result.configurations.iter())
                            .find(|had| had.configuration_id == outcome.configuration_id)
                            .or_else(|| {
                                option.result.configurations.iter().find(|had| {
                                    in_service(had) == in_service(outcome)
                                        && had.limit == outcome.limit
                                })
                            })
                            .unwrap_or_else(|| panic!("{at}: {} is new", outcome.configuration_id));
                        assert_eq!(in_service(had), in_service(outcome), "{at}");
                        if !outcome.calculated && had.calculated {
                            // Not another number: none, by the rule of 8.7.
                            assert!(
                                stale_result,
                                "{at}: {} is no longer calculated: {}",
                                outcome.configuration_id, outcome.note
                            );
                            assert_eq!(
                                left.result.availability,
                                Availability::InvalidInputs,
                                "{at}"
                            );
                            assert!(outcome.limit.is_none() && outcome.load.is_none(), "{at}");
                            withheld += 1;
                            continue;
                        }
                        assert_eq!(
                            (
                                had.calculated,
                                &had.voltage_kv,
                                &had.voltage_pu,
                                &had.load,
                                &had.limit
                            ),
                            (
                                outcome.calculated,
                                &outcome.voltage_kv,
                                &outcome.voltage_pu,
                                &outcome.load,
                                &outcome.limit
                            ),
                            "{at}: {}",
                            outcome.configuration_id
                        );
                        compared += 1;
                    }
                }
            }
        }
    }
    println!(
        "de-selection: {deselected} states de-selected in {} projects; {compared} configurations of \
         options the same as before, {withheld} not calculated while a stored simulation result names \
         the de-selected configuration; {fewer} elements with fewer configurations",
        projects.len()
    );
    assert!(deselected > 100 && compared > 2000 && fewer > 100);
}

// ---------------------------------------------------------------------------
// No value stops the layers
// ---------------------------------------------------------------------------

/// The places of every number of a stored project.
fn numbers(value: &Value, pointer: &str, list: &mut Vec<String>) {
    match value {
        Value::Object(map) => {
            for (key, child) in map {
                numbers(child, &format!("{pointer}/{key}"), list);
            }
        }
        Value::Array(entries) => {
            for (index, child) in entries.iter().enumerate() {
                numbers(child, &format!("{pointer}/{index}"), list);
            }
        }
        Value::Number(_) => list.push(pointer.to_string()),
        _ => {}
    }
}

const VALUES: [&str; 12] = [
    "0",
    "the same below 0",
    "the largest number",
    "the smallest number",
    "1e300",
    "1e-300",
    "a million times as much",
    "a millionth",
    "1",
    "not entered",
    "a text",
    "the next number",
];

/// One value of a stored project replaced by an odd one.
fn odd_value(project: &mut Value, kind: usize, rng: &mut Prng) {
    let mut places = Vec::new();
    numbers(&project["nodes"], "/nodes", &mut places);
    numbers(
        &project["operatingConfigurations"],
        "/operatingConfigurations",
        &mut places,
    );
    if places.is_empty() {
        return;
    }
    let place = &places[rng.below(places.len())];
    let Some(target) = project.pointer_mut(place) else {
        return;
    };
    let entered = target.as_f64().unwrap_or(0.0);
    *target = match kind {
        0 => json!(0.0),
        1 => json!(-entered),
        2 => json!(f64::MAX),
        3 => json!(5e-324),
        4 => json!(1e300),
        5 => json!(1e-300),
        6 => json!(entered * 1e6),
        7 => json!(entered * 1e-6),
        8 => json!(1.0),
        9 => Value::Null,
        10 => json!("12.5"),
        _ => json!(f64::from_bits(entered.to_bits() + 1)),
    };
}

/// What every option must be, whatever the inputs (architecture 10.1 and
/// 17.4): its state and what it shows agree, and every number shown is a
/// number.
fn check_the_form(facts: &ElementFacts, at: &str) {
    let number = |quantity: &Option<crate::result::Quantity>, positive: bool| {
        quantity.as_ref().is_none_or(|quantity| {
            quantity.value.is_finite()
                && (!positive || quantity.value > 0.0)
                && !quantity.text.is_empty()
        })
    };
    for option in &facts.options {
        let result = &option.result;
        let at = format!("{at}: {}, Option {}", facts.element_id, result.option);
        let available = result.availability == Availability::Available;
        assert_eq!(result.availability_reason.is_empty(), available, "{at}");
        assert_eq!(
            result.missing.is_empty(),
            result.availability != Availability::MissingInputs,
            "{at}: {:?}",
            result.availability
        );
        if !available {
            assert!(
                result.limit.is_none() && result.voltage.is_none() && result.load.is_none(),
                "{at}"
            );
            assert!(result.steps.is_empty(), "{at}");
        }
        if let Some(limit) = &result.limit {
            assert!(number(&limit.primary, true), "{at}: {:?}", limit.primary);
        }
        if let Some(voltage) = &result.voltage {
            assert!(
                number(&voltage.voltage_kv, true),
                "{at}: {:?}",
                voltage.voltage_kv
            );
        }
        for outcome in &result.configurations {
            assert!(number(&outcome.limit, true), "{at}: {:?}", outcome.limit);
            assert!(
                number(&outcome.voltage_kv, true),
                "{at}: {:?}",
                outcome.voltage_kv
            );
            assert!(
                number(&outcome.voltage_pu, true),
                "{at}: {:?}",
                outcome.voltage_pu
            );
            if let Some(load) = &outcome.load {
                for quantity in [&load.p_mw, &load.q_mvar, &load.s_mva, &load.angle_deg] {
                    assert!(quantity.value.is_finite(), "{at}: {quantity:?}");
                }
                assert!(load.s_mva.value > 0.0, "{at}: {:?}", load.s_mva);
            }
            assert!(outcome.calculated || outcome.limit.is_none(), "{at}");
            assert!(outcome.calculated || !outcome.note.is_empty(), "{at}");
            assert!(!available || outcome.calculated, "{at}");
            // The comparison is made by the layers after these.
            assert!(
                outcome.pass.is_none() && outcome.margin_percent.is_none() && !outcome.governing,
                "{at}"
            );
        }
        for detail in &option.details {
            // A limit in ohms is given along the angle of the load it is
            // formed from, and no other limit has an angle.
            if let Some(limit) = &detail.limit {
                let angle = limit.load_angle_deg.as_ref();
                let in_ohms = limit.kind == crate::result::LimitKind::MaxImpedance;
                assert_eq!(angle.is_some(), in_ohms, "{at}");
                let of_the_load = detail.load.as_ref().map(|load| &load.angle_deg);
                assert!(angle.is_none() || angle == of_the_load, "{at}: {angle:?}");
                let of_the_step = (detail.steps.iter())
                    .find(|step| step.symbol == "Z_lim")
                    .and_then(|step| step.angle_deg);
                assert_eq!(angle.map(|angle| angle.value), of_the_step, "{at}");
            }
            for step in &detail.steps {
                assert!(step.value.is_none_or(f64::is_finite), "{at}: {step:?}");
                assert!(step.angle_deg.is_none_or(f64::is_finite), "{at}: {step:?}");
                assert!(
                    !step.result.contains("NaN") && !step.result.contains("inf"),
                    "{at}: {step:?}"
                );
            }
        }
    }
    for missing in &facts.option_missing {
        assert!(!missing.needed_by.is_empty(), "{at}: {missing:?}");
    }
    // Every quantity of the records of the element is a number.
    let records = [
        serde_json::to_value(&facts.generation).expect("the generation behind"),
        serde_json::to_value(&facts.derivation).expect("the derivation"),
        serde_json::to_value(&facts.uat_uses).expect("the UATs"),
    ];
    for record in &records {
        quantities_are_numbers(record, &format!("{at}: {}", facts.element_id));
    }
}

/// Every displayed number below a value of the result is a number: a
/// number that is none is written as `null` (architecture 17.4).
fn quantities_are_numbers(value: &Value, at: &str) {
    match value {
        Value::Object(map) => {
            if map.contains_key("unit") && map.contains_key("text") {
                assert!(map["value"].is_number(), "{at}: {value}");
            }
            for child in map.values() {
                quantities_are_numbers(child, at);
            }
        }
        Value::Array(entries) => {
            for child in entries {
                quantities_are_numbers(child, at);
            }
        }
        _ => {}
    }
}

/// No value stops the layers: every case with one to three of its numbers
/// replaced by 0, by its negative, by the largest and the smallest number
/// a file can hold, by nothing and by a text. A project the engine still
/// reads gives one entry for every protective element, every option in a
/// state that agrees with what it shows and no number that is none; a
/// second run gives the same. A panic or a search that does not end fails
/// the test.
#[test]
fn no_value_stops_the_layers() {
    const ROUNDS: usize = 24;
    let started = std::time::Instant::now();
    let mut rng = Prng(0x0DD_5EED);
    let (mut read, mut not_read, mut options) = (0, 0, 0);
    let mut states: BTreeMap<String, usize> = BTreeMap::new();
    let mut applied = [0usize; VALUES.len()];
    let projects = case_projects();
    for (name, project) in &projects {
        for round in 0..ROUNDS {
            let mut altered = project.clone();
            let mut steps = Vec::new();
            for _ in 0..1 + rng.below(3) {
                let kind = if steps.is_empty() {
                    round % VALUES.len()
                } else {
                    rng.below(VALUES.len())
                };
                odd_value(&mut altered, kind, &mut rng);
                applied[kind] += 1;
                steps.push(VALUES[kind]);
            }
            let Some((parsed, found)) = found_in(&altered) else {
                not_read += 1;
                continue;
            };
            read += 1;
            let at = format!("{name}: {steps:?}");
            assert_eq!(
                super::alterations::protective_elements(&parsed),
                super::alterations::listed(&found),
                "{at}"
            );
            for facts in &found.elements {
                check_the_form(facts, &at);
                options += facts.options.len();
                for option in &facts.options {
                    *states
                        .entry(format!("{:?}", option.result.availability))
                        .or_default() += 1;
                }
            }
            if round % 6 == 0 {
                let again =
                    crate::eval::element_facts(&parsed, &crate::configurations::generate(&parsed));
                assert!(found == again, "{at}: a second run differs");
            }
        }
    }
    println!(
        "odd values: {read} projects through the layers with {options} options ({states:?}), \
         {not_read} not read, in {:.1} s",
        started.elapsed().as_secs_f64()
    );
    assert_eq!(read + not_read, projects.len() * ROUNDS);
    assert!(
        read * 2 > projects.len() * ROUNDS,
        "{read} projects were read"
    );
    assert!(
        applied.iter().all(|count| *count >= projects.len()),
        "{applied:?}"
    );
    assert!(states.len() == 4, "{states:?}");
}

/// The form of every option holds on every case and on the plants of
/// this file as they stand.
#[test]
fn every_option_has_a_state_that_agrees_with_what_it_shows() {
    for (name, project) in case_projects() {
        for facts in &found(&project).elements {
            check_the_form(facts, name);
        }
    }
    for plant_json in [
        synchronous_plant(),
        asynchronous_plant(),
        feeder_plant(),
        hybrid_plant(),
        uat_plant(),
    ] {
        for facts in &located(&plant_json).elements {
            check_the_form(facts, "a plant of this file");
        }
    }
}

// ---------------------------------------------------------------------------
// Time
// ---------------------------------------------------------------------------

/// A plant at the bounds of architecture 7 with every value of the limits
/// entered: eight units of the examples, the most a group holds, on one
/// generator bus behind one GSU of eight times the rating of the
/// examples. A 21 and a 51 stand at every unit (`g1-21`, `g1-51`, ...),
/// toward the GSU (`t-21`, `t-51`) and on its high side (`h-21`, `h-51`);
/// the last four hold a simulation result that bounds every
/// configuration. `dependent`: the last unit runs only with one of the
/// others, which makes the eight one group.
fn plant_at_the_bounds(dependent: bool) -> Value {
    const UNITS: usize = 8;
    let units = UNITS as f64;
    let mut gsu = example_gsu("t1");
    gsu["component"]["maxMva"] = json!(903.0 * units);
    gsu["component"]["impedance"]["baseMva"] = json!(903.0 * units);
    let at_the_bus = json!([simulated(
        827.4 * units,
        21.758,
        "generatorBus",
        700.0 * units
    )]);
    let on_the_high_side = json!([simulated(
        440.7 * units,
        351.9,
        "gsuHighSide",
        700.0 * units
    )]);
    let mut nodes = vec![
        grid("grid"),
        bus("bh"),
        ct("cth"),
        gsu,
        ct("ctt"),
        bus("bg"),
        vt("vtg"),
        vt("vth"),
    ];
    let mut wires = String::from(
        "grid.t-bh.p0 bh.p1-cth.a cth.b-t1.hv t1.lv-ctt.a ctt.b-bg.p0 vtg.p-bg.p9 vth.p-bh.p2 \
         cth.s~r.h ctt.s~r.t vtg.s~r.v vth.s~r.vh",
    );
    let mut inputs = vec!["h".to_string(), "t".to_string()];
    let mut elements = vec![
        with(
            e21("h-21", &["h"], "vh"),
            "simulations",
            on_the_high_side.clone(),
        ),
        with(e51("h-51", &["h"]), "simulations", on_the_high_side),
        with(e21("t-21", &["t"], "v"), "simulations", at_the_bus.clone()),
        with(e51("t-51", &["t"]), "simulations", at_the_bus),
    ];
    for unit in 1..=UNITS {
        nodes.push(ct(&format!("ct{unit}")));
        nodes.push(example_unit(&format!("g{unit}")));
        wires.push_str(&format!(
            " bg.p{unit}-ct{unit}.a ct{unit}.b-g{unit}.t ct{unit}.s~r.i{unit}"
        ));
        let input = format!("i{unit}");
        elements.push(e21(&format!("g{unit}-21"), &[&input], "v"));
        elements.push(e51(&format!("g{unit}-51"), &[&input]));
        inputs.push(input);
    }
    inputs.push("v".to_string());
    inputs.push("vh".to_string());
    let inputs: Vec<&str> = inputs.iter().map(String::as_str).collect();
    nodes.push(relay("r", &inputs, elements));
    let mut project = plant(nodes, &wires);
    if dependent {
        project["operatingConfigurations"] = json!({ "dependences": [{ "unit": "g8",
            "runsOnlyWith": ["g1", "g2", "g3", "g4", "g5", "g6", "g7"] }] });
    }
    project
}

/// The time the layers take up to the limits, printed (`cargo test --
/// --nocapture`): on the largest case and on the plants at the bounds of
/// the operating configurations, where every option of every element is
/// calculated in every configuration. The limit asserted is a guard
/// against a calculation that grows with the square of the
/// configurations, far above the times seen.
#[test]
fn the_time_the_limits_take() {
    let count = |project: &Value, key: &str| project[key].as_array().map_or(0, Vec::len);
    let (largest_name, largest) = (case_projects().into_iter())
        .max_by_key(|(_, project)| (count(project, "nodes"), count(project, "edges")))
        .expect("a case");
    // An element toward the GSU or on its high side has the eight units
    // behind it and is evaluated in every combination with a unit in
    // service; an element at a unit in the combinations with its own unit
    // in service (architecture 7, items 7 and 8).
    let plants = [
        (largest_name, largest, None),
        (
            "8 units in 8 groups",
            plant_at_the_bounds(false),
            Some((255, 128, 128)),
        ),
        (
            "8 units in 1 group",
            plant_at_the_bounds(true),
            Some((254, 128, 127)),
        ),
    ];
    for (name, stored, configurations) in plants {
        let project = crate::parse_project(&stored.to_string()).unwrap();
        let generated = crate::configurations::generate(&project);
        const RUNS: u32 = 3;
        let started = std::time::Instant::now();
        let mut found = Located::default();
        for _ in 0..RUNS {
            found = crate::eval::element_facts(&project, &generated);
        }
        let taken = started.elapsed() / RUNS;
        let options: usize = found.elements.iter().map(|facts| facts.options.len()).sum();
        let outcomes = || {
            (found.elements.iter())
                .flat_map(|facts| &facts.options)
                .flat_map(|option| &option.result.configurations)
        };
        let calculated = outcomes().filter(|outcome| outcome.calculated).count();
        println!(
            "{name}: {} nodes, {} elements, {options} options, {} outcomes of configurations \
             ({calculated} calculated); element_facts with the limits {:.1} ms",
            project.nodes.len(),
            found.elements.len(),
            outcomes().count(),
            taken.as_secs_f64() * 1000.0
        );
        if let Some((all, at_a_unit, at_the_last)) = configurations {
            assert_eq!(found.elements.len(), 20, "{name}");
            for facts in &found.elements {
                let expected = match facts.element_id.as_str() {
                    "h-21" | "h-51" | "t-21" | "t-51" => all,
                    "g8-21" | "g8-51" => at_the_last,
                    _ => at_a_unit,
                };
                let at = format!("{name}: {}", facts.element_id);
                assert!(
                    facts.limit_diagnostics().is_empty(),
                    "{at}: {:?}",
                    codes(facts)
                );
                assert!(
                    facts.limit_missing().is_empty(),
                    "{at}: {:?}",
                    missing_places(facts)
                );
                assert!(facts.options.len() >= 2, "{at}");
                for option in &facts.options {
                    let at = format!("{at}, Option {}", option.result.option);
                    assert_eq!(option.result.availability, Availability::Available, "{at}");
                    assert_eq!(option.result.configurations.len(), expected, "{at}");
                    assert!(
                        (option.result.configurations.iter())
                            .all(|outcome| outcome.calculated && outcome.limit.is_some()),
                        "{at}"
                    );
                    assert_eq!(option.details.len(), expected, "{at}");
                }
            }
        }
        assert!(taken.as_secs_f64() < 10.0, "{name}: {taken:?}");
    }
}
