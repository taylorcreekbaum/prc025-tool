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

fn element<'a>(found: &'a Located, id: &str) -> &'a ElementFacts {
    (found.elements.iter())
        .find(|element| element.element_id == id)
        .unwrap_or_else(|| panic!("no element {id}"))
}

fn option<'a>(facts: &'a ElementFacts, id: &str) -> &'a OptionLimits {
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
    option(element(found, element_id), option_id).result.availability
}

/// The calculation of an available option: that of an option evaluated
/// once, otherwise that of the configuration with the most units in
/// service.
fn calculation(found: &Located, element_id: &str, option_id: &str) -> Detail {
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

fn limit(detail: &Detail) -> f64 {
    let limit = detail.limit.as_ref().expect("a limit");
    limit.primary.as_ref().expect("a primary limit").value
}

fn load_angle(detail: &Detail) -> f64 {
    let limit = detail.limit.as_ref().expect("a limit");
    limit.load_angle_deg.as_ref().expect("a load angle").value
}

fn codes(facts: &ElementFacts) -> Vec<D> {
    facts.all_diagnostics().iter().map(|d| d.code).collect()
}

fn raised(facts: &ElementFacts, code: D) -> Option<Diagnostic> {
    (facts.all_diagnostics().into_iter()).find(|diagnostic| diagnostic.code == code)
}

/// The place of a diagnostic or of a missing input: the node or the
/// element, and the path.
fn place(at: &crate::result::InputRef) -> (String, String) {
    let id = match at.target {
        RefTarget::Node => at.node_id.clone(),
        RefTarget::Element => at.element_id.clone(),
        _ => None,
    };
    (id.unwrap_or_default(), at.path.clone())
}

fn missing_places(facts: &ElementFacts) -> Vec<(String, String)> {
    (facts.all_missing().iter())
        .map(|input| place(&input.at))
        .collect()
}

// ---------------------------------------------------------------------------
// The plants of the worked examples (PRC-025-2, pp. 57-58)
// ---------------------------------------------------------------------------

/// A simulation result, entered completely.
fn simulated(mvar: f64, kv: f64, location: &str, mw: f64) -> Value {
    json!({ "maxMvar": mvar, "coincidentKv": kv, "location": location, "initialMw": mw,
        "reference": "Field-forcing study", "date": "2026-01-15",
        "case": "0.85 per unit at the high-voltage terminals before field-forcing" })
}

/// The synchronous unit of the examples: 903 MVA at 0.85, 22 kV, 700.0 MW
/// reported, with the simulated values of the "c" examples at its bus
/// (827.4 Mvar at 0.989 x 22 kV).
fn example_unit(id: &str) -> Value {
    node(
        id,
        json!({ "type": "syncGenerator", "nameplateMva": 903.0, "ratedPf": 0.85, "ratedKv": 22.0,
            "grossMwReported": 700.0, "fieldForcing": simulated(827.4, 21.758, "generatorBus", 700.0) }),
    )
}

/// The GSU of the examples: 903 MVA, 12.14 % on its rating, 22 kV to
/// 346.5 kV in service on a 345 kV system.
fn example_gsu(id: &str) -> Value {
    node(
        id,
        json!({ "type": "transformer2W", "role": "gsu", "maxMva": 903.0, "hvKv": 345.0, "lvKv": 22.0,
            "detc": { "type": "fitted", "winding": "hv", "inServiceKv": 346.5 },
            "impedance": { "baseMva": 903.0,
                "entry": { "type": "zOnly", "zPercent": 12.14, "resistance": { "type": "pureReactance" } } } }),
    )
}

/// One asynchronous unit of the examples: 40 MVA at 0.85.
fn example_resource(id: &str) -> Value {
    node(
        id,
        json!({ "type": "asyncResource", "unitMva": 40.0, "unitCount": 1, "ratedPf": 0.85, "ratedKv": 22.0 }),
    )
}

fn device(id: &str, mvar: f64) -> Value {
    node(id, json!({ "type": "reactiveDevice", "ratedMvar": mvar }))
}

/// A two-winding transformer of role `uat` with its rating.
fn uat(id: &str, mva: f64, hv_kv: f64, lv_kv: f64) -> Value {
    node(
        id,
        json!({ "type": "transformer2W", "role": "uat", "maxMva": mva, "hvKv": hv_kv, "lvKv": lv_kv }),
    )
}

fn with(mut value: Value, key: &str, entry: Value) -> Value {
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
fn synchronous_plant() -> Value {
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
                vec![e21("g21", &["i"], "v"), e51("g51", &["i"]), e51vc("g51vc", &["i"], "v")],
            ),
            relay(
                "rl",
                &["i", "v"],
                vec![e21("l21", &["i"], "v"), e51("l51", &["i"]), with(e67("l67", &["i"]), "voltageInput", json!("v"))],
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
                vec![e21("r21", &["i"], "v"), e51("r51", &["i"]), with(e67("r67", &["i"]), "voltageInput", json!("v"))],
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
fn asynchronous_plant() -> Value {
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
                vec![e21("l21", &["i"], "v"), e51("l51", &["i"]), with(e67("l67", &["i"]), "voltageInput", json!("v"))],
            ),
            relay(
                "rh",
                &["i", "v"],
                vec![e21("h21", &["i"], "v"), e51("h51", &["i"]), with(e67("h67", &["i"]), "voltageInput", json!("v"))],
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
fn feeder_plant() -> Value {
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
                vec![e21("f21", &["i"], "v"), e51("f51", &["i"]), e51vc("f51vc", &["i"], "v")],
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
fn hybrid_plant() -> Value {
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
                vec![e21("l21", &["i"], "v"), e51("l51", &["i"]), with(e67("l67", &["i"]), "voltageInput", json!("v"))],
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
fn uat_plant() -> Value {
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
            ("Eq. (79)", "S_Synch", vec![value(d, "P_s"), value(d, "Q_s")]),
            ("Eq. (80)", "P_Asynch", v("P_a")),
            ("Eq. (81)", "Q_Asynch", v("Q_a")),
            ("Eq. (82)", "S_Asynch", vec![value(d, "P_a"), value(d, "Q_a")]),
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
    number.split_once('.').map_or(0, |(_, fraction)| fraction.len())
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
            let full = [&printed["recomputed_value"], &printed["recomputed_angle_deg"]];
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
            rows.iter().map(|(e, s, _)| (*e, *s)).collect::<BTreeSet<_>>().len(),
            "{at}: a row of the test names a step the example does not print"
        );
        reproduced.insert(example);
    }
    // Every example was reproduced through an option of a plant.
    for vector in &vectors {
        let id = vector["id"].as_str().unwrap();
        assert!(reproduced.contains(id), "the example {id} is not reproduced");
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
                let once = result.limit.as_ref().and_then(|limit| limit.primary.as_ref());
                let with_limit = once.is_some()
                    || (!result.configurations.is_empty()
                        && result.configurations.iter().all(|c| c.limit.is_some()));
                let with_voltage = result.voltage.is_some()
                    || (!result.configurations.is_empty()
                        && result.configurations.iter().all(|c| c.voltage_kv.is_some()));
                assert!(with_voltage, "{name}, {}: {}", facts.element_id, result.option);
                assert_eq!(
                    with_limit,
                    result.option != "5b",
                    "{name}, {}: {}",
                    facts.element_id,
                    result.option
                );
                assert_eq!(
                    result.rows.iter().map(|row| row.option.clone()).collect::<Vec<_>>(),
                    result.option.split('+').map(str::to_string).collect::<Vec<_>>(),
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
    assert_eq!(found, rows, "the options calculated and the rows of Table 1");
    for (row, places) in &calculated {
        println!("Option {row}: {}", places.join(", "));
    }
}

// ---------------------------------------------------------------------------
// Every diagnostic and every reason that these layers raise
// ---------------------------------------------------------------------------

/// The plant with `value` at the keys below the node `id`.
fn set(mut plant_json: Value, id: &str, keys: &[&str], value: Value) -> Value {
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
fn set_element(mut plant_json: Value, id: &str, keys: &[&str], value: Value) -> Value {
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
fn unit_plant() -> Value {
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
                vec![e51("low", &["l"]), with_high_side_result(e51("high", &["h"]))],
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
        facts.all_diagnostics()
    );
    // The text names the user, never another person at the keyboard.
    assert!(!raised.message.to_lowercase().contains("engineer"));
    (
        raised.severity,
        place(raised.at.as_ref().expect("a place")),
        raised.related.iter().map(place).collect(),
    )
}

fn at(id: &str, path: &str) -> (String, String) {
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
                facts.option_diagnostics.iter().map(|d| d.code).collect::<Vec<_>>(),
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
    let found = located(&set(unit_plant(), "g1", &["component", "electedMw"], json!(650.0)));
    for id in ["low", "high"] {
        assert_eq!(
            diagnostic(&found, id, D::ElectedBelowReported),
            (
                Severity::Error,
                at("g1", "component.electedMw"),
                vec![at("g1", "component.grossMwReported")]
            )
        );
        assert!(all(&found, id, Availability::InvalidInputs), "{:?}", states(&found, id));
    }
    // An elected value above the reported one is the basis.
    let found = located(&set(unit_plant(), "g1", &["component", "electedMw"], json!(720.0)));
    assert!(raised(element(&found, "low"), D::ElectedBelowReported).is_none());
    assert_eq!(value(&calculation(&found, "low", "2a"), "P_s"), 720.0);
    // Equal to it: no Error.
    let found = located(&set(unit_plant(), "g1", &["component", "electedMw"], json!(700.0)));
    assert!(raised(element(&found, "low"), D::ElectedBelowReported).is_none());
    assert_eq!(value(&calculation(&found, "low", "2a"), "P_s"), 700.0);
}

/// `reported-below-nameplate` (architecture 4.1, item 3): an Info; the
/// aggregate nameplate is used.
#[test]
fn reported_below_nameplate() {
    let lower = set(asynchronous_plant(), "a1", &["component", "reportedMva"], json!(30.0));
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
    let higher = set(asynchronous_plant(), "a1", &["component", "reportedMva"], json!(50.0));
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
            (Severity::Error, at("tu", "component.associatedUnits"), vec![]),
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
    let input = &element(&found, "u51").all_missing()[0];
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
    // No nominal voltage at all: a missing input at the bus.
    let none = set(
        set(unit_plant(), "grid", &["component", "nominalKv"], Value::Null),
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
        assert_eq!(missing_places(element(&found, id)), [at("bh", "component.nominalKv")]);
    }
    // No bus, line or grid symbol on the high side: a bus is asked for at
    // the GSU.
    let mut step_up = example_gsu("t2");
    step_up["component"]["role"] = json!("other");
    let bare = plant(
        vec![grid("grid"), step_up, example_gsu("t1"), ct("ctl"), example_unit("g1"), relay("r", &["l"], vec![e51("low", &["l"])])],
        "grid.t-t2.hv t2.lv-t1.hv t1.lv-ctl.a ctl.b-g1.t ctl.s~r.l",
    );
    let found = located(&bare);
    let missing = element(&found, "low").all_missing();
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

/// `simulation-not-usable` (architecture 8.7): every way in which an
/// entry is not usable makes its option `invalidInputs`, each with the
/// Warning at the entry; an entry that is lacking is a missing input.
#[test]
fn simulation_not_usable() {
    let entry = |keys: &[(&str, Value)]| {
        let mut result = simulated(440.7, 351.9, "gsuHighSide", 700.0);
        for (key, value) in keys {
            result[*key] = value.clone();
        }
        result
    };
    let not_usable: [(&str, Value, &str); 9] = [
        ("taken at another place", entry(&[("location", json!("remoteEndOfLine"))]), "simulations[0]"),
        ("started below the Real Power basis", entry(&[("initialMw", json!(699.0))]), "simulations[0]"),
        ("no Reactive Power", entry(&[("maxMvar", json!(0.0))]), "simulations[0]"),
        ("no voltage", entry(&[("coincidentKv", Value::Null)]), "simulations[0]"),
        ("no place", entry(&[("location", Value::Null)]), "simulations[0]"),
        ("no reference", entry(&[("reference", json!(" "))]), "simulations[0]"),
        ("no date", entry(&[("date", json!(""))]), "simulations[0]"),
        ("no case", entry(&[("case", json!(""))]), "simulations[0]"),
        ("no initial Real Power", entry(&[("initialMw", Value::Null)]), "simulations[0]"),
    ];
    for (what, result, path) in not_usable {
        let found = located(&set_element(unit_plant(), "high", &["simulations"], json!([result])));
        let (severity, place, _) = diagnostic(&found, "high", D::SimulationNotUsable);
        assert_eq!((severity, place), (Severity::Warning, at("high", path)), "{what}");
        assert_eq!(
            states(&found, "high"),
            [
                ("15a".to_string(), Availability::Available),
                ("15b".to_string(), Availability::InvalidInputs)
            ],
            "{what}"
        );
    }
    // An entry for a combination that is not generated is named, and it
    // is the result of no configuration: the option also lacks one.
    let stray = entry(&[("configurationId", json!("g2"))]);
    let found = located(&set_element(unit_plant(), "high", &["simulations"], json!([stray])));
    assert_eq!(
        diagnostic(&found, "high", D::SimulationNotUsable).1,
        at("high", "simulations[0].configurationId")
    );
    assert_eq!(availability(&found, "high", "15b"), Availability::MissingInputs);
    assert_eq!(missing_places(element(&found, "high")), [at("high", "simulations")]);
    assert!(option(element(&found, "high"), "15b").details.is_empty());
    // For the configuration by its id: used.
    let named = entry(&[("configurationId", json!("g1"))]);
    let found = located(&set_element(unit_plant(), "high", &["simulations"], json!([named])));
    assert!(codes(element(&found, "high")).is_empty());
    assert_eq!(availability(&found, "high", "15b"), Availability::Available);
    // None: a missing input at the list of the element, needed by 15b.
    let found = located(&set_element(unit_plant(), "high", &["simulations"], json!([])));
    assert!(codes(element(&found, "high")).is_empty());
    assert_eq!(availability(&found, "high", "15b"), Availability::MissingInputs);
    assert_eq!(missing_places(element(&found, "high")), [at("high", "simulations")]);
    let input = &element(&found, "high").all_missing()[0];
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
    assert_eq!(availability(&found, "low", "2c"), Availability::InvalidInputs);
    assert_eq!(availability(&found, "low", "2a"), Availability::Available);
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
        (Severity::Warning, at("t1", "component.impedance.baseMva"), vec![])
    );
    // The option is calculated, with the end value of the curve.
    assert_eq!(availability(&found, "low", "2b"), Availability::Available);
    let derivation = element(&found, "low").derivation.as_ref().unwrap();
    let used = derivation.transformers[0].impedance.as_ref().expect("the impedance used");
    assert!(used.out_of_range);
    assert_eq!(used.x_over_r.as_ref().unwrap().text, "48.4000");
    // An option that reads no impedance does not raise it.
    assert!(raised(element(&found, "high"), D::TypicalXrOutOfRange).is_none());
    // Within the curve: no Warning, and the MVA of the lookup is shown.
    let found = located(&typical(100.0));
    assert!(codes(element(&found, "low")).is_empty());
    let derivation = element(&found, "low").derivation.as_ref().unwrap();
    let used = derivation.transformers[0].impedance.as_ref().expect("the impedance used");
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
    assert!(option.result.configurations.iter().all(|c| !c.calculated && c.limit.is_none()));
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
        facts.not_supported.iter().map(|r| (r.code, r.lifted)).collect::<Vec<_>>(),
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
        facts.not_supported.iter().map(|r| (r.code, r.lifted)).collect::<Vec<_>>(),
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
    let missing = element(&found, "low").all_missing();
    assert_eq!(place(&missing[0].at), at("t2", "component.detc"));
    assert!(missing[0].required);
}

/// A three-winding GSU with a unit on each low-voltage winding.
///
/// ```text
/// grid - bh - t1 (w1) ; t1 (w2) - ct1 - g1 ; t1 (w3) - ct2 - g2
/// ```
fn three_winding_plant(base: f64, z12: f64, z13: f64, z23: f64) -> Value {
    let pair = |z: f64| json!({ "baseMva": base,
        "entry": { "type": "zOnly", "zPercent": z, "resistance": { "type": "pureReactance" } } });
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
        assert!(codes(element(&found, id)).is_empty(), "{:?}", codes(element(&found, id)));
        let detail = calculation(&found, id, "2b");
        let basis = detail.voltage.as_ref().unwrap();
        assert_eq!(basis.kind, crate::result::VoltageKind::CalculatedThreeWinding);
    }
    // The star of the kernel test (Z12 = Z13 = 22 %, Z23 = 40 %), entered
    // on a base of 100 MVA: 9 times as much for the units of 903 MVA.
    let found = located(&three_winding_plant(100.0, 22.0, 22.0, 40.0));
    for id in ["first", "second"] {
        // One for each flow that has no solution: the unit alone in
        // service, and both units.
        let raised = element(&found, id).all_diagnostics();
        assert_eq!(raised.len(), 2, "{raised:#?}");
        for diagnostic in &raised {
            assert_eq!(diagnostic.code, D::VoltageSolutionNotConverged);
            assert_eq!(diagnostic.severity, Severity::Warning);
            assert_eq!(place(diagnostic.at.as_ref().unwrap()), at(id, ""));
            assert_eq!(diagnostic.related.iter().map(place).collect::<Vec<_>>(), [at("t1", "")]);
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
        assert!(option.result.configurations.iter().all(|c| !c.calculated && c.limit.is_none()));
    }
}

/// `value-out-of-range` for the values these layers read (architecture
/// 19.3, items 1 and 4): the value is named at its path, the options that
/// read it are `invalidInputs`, and no number is formed from it.
#[test]
fn a_value_out_of_its_hard_range() {
    let cases: [(&str, Value, &str, (&str, &str)); 7] = [
        ("a power factor above 1", set(unit_plant(), "g1", &["component", "ratedPf"], json!(1.2)), "low", ("g1", "component.ratedPf")),
        ("a nameplate of 0 MVA", set(unit_plant(), "g1", &["component", "nameplateMva"], json!(0.0)), "low", ("g1", "component.nameplateMva")),
        ("a negative Real Power", set(unit_plant(), "g1", &["component", "grossMwReported"], json!(-700.0)), "low", ("g1", "component.grossMwReported")),
        ("a rated voltage of 0 kV", set(unit_plant(), "t1", &["component", "lvKv"], json!(0.0)), "low", ("t1", "component.lvKv")),
        ("a tap voltage of 0 kV", set(unit_plant(), "t1", &["component", "detc", "inServiceKv"], json!(0.0)), "low", ("t1", "component.detc.inServiceKv")),
        ("a nominal voltage of 0 kV", set(unit_plant(), "grid", &["component", "nominalKv"], json!(0.0)), "high", ("grid", "component.nominalKv")),
        ("an impedance of 0 %", set(unit_plant(), "t1", &["component", "impedance", "entry", "zPercent"], json!(0.0)), "low", ("t1", "component.impedance.entry.zPercent")),
    ];
    for (what, plant_json, element_id, (id, path)) in cases {
        let found = located(&plant_json);
        let facts = element(&found, element_id);
        let diagnostic = raised(facts, D::ValueOutOfRange)
            .unwrap_or_else(|| panic!("{what}: not raised on {element_id}: {:?}", states(&found, element_id)));
        assert_eq!(diagnostic.severity, Severity::Error, "{what}");
        assert_eq!(place(diagnostic.at.as_ref().unwrap()), at(id, path), "{what}");
        let invalid: Vec<_> = (facts.options.iter())
            .filter(|option| option.result.availability == Availability::InvalidInputs)
            .collect();
        assert!(!invalid.is_empty(), "{what}: {:?}", states(&found, element_id));
        for option in invalid {
            assert!(option.result.limit.is_none() && option.details.is_empty(), "{what}");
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
    assert_eq!(availability(&found, "low", "2a"), Availability::InvalidInputs);
}

/// The reason `shared-uat-feeder` (architecture 9.4 and 16.3) is lifted
/// under Option 13b where every UAT of the element has a usable
/// measurement: Option 13b is calculated and Option 13a is not.
#[test]
fn a_shared_uat_feeder_with_a_measurement() {
    // A load beside the UAT on the feeder.
    let mut shared = uat_plant();
    shared["nodes"].as_array_mut().unwrap().extend([bus("bf"), load("lf")]);
    let wires = "grid.t-t1.hv t1.lv-bg.p0 bg.p1-g1.t bg.p2-ctu.a ctu.b-bf.p0 bf.p1-tu.hv bf.p2-lf.t \
                 tu.lv-ba.p0 ba.p1-la.t ctu.s~ru.i";
    shared["edges"] = plant(vec![], wires)["edges"].clone();
    let found = located(&shared);
    let facts = element(&found, "u51");
    assert_eq!(
        facts.not_supported.iter().map(|r| (r.code, r.lifted)).collect::<Vec<_>>(),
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
        facts.not_supported.iter().map(|r| (r.code, r.lifted)).collect::<Vec<_>>(),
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
        facts.not_supported.iter().map(|r| (r.code, r.lifted)).collect::<Vec<_>>(),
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
    "type", "id", "label", "name", "notes", "note", "vectorGroup", "elements", "tripUnit", "symbol",
];

/// The objects and lists that are also taken out as a whole.
const WHOLE: [&str; 11] = [
    "detc", "ltc", "impedance", "z12", "z13", "z23", "fieldForcing", "uatMeasurement",
    "associatedUnits", "simulations", "load",
];

fn walk(value: &Value, pointer: &str, path: &str, owner: &Owner, kind: &str, list: &mut Vec<Input>) {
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
                let path = if path.is_empty() { key.clone() } else { format!("{path}.{key}") };
                if WHOLE.contains(&key.as_str()) {
                    list.push(input(&pointer, &path));
                }
                walk(child, &pointer, &path, owner, kind, list);
            }
        }
        Value::Array(entries) => {
            for (index, child) in entries.iter().enumerate() {
                walk(child, &format!("{pointer}/{index}"), &format!("{path}[{index}]"), owner, kind, list);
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
    for (position, node) in project["nodes"].as_array().into_iter().flatten().enumerate() {
        let id = node["id"].as_str().unwrap_or_default().to_string();
        let component = &node["component"];
        let kind = component["type"].as_str().unwrap_or_default();
        let at = format!("/nodes/{position}/component");
        walk(component, &at, "component", &Owner::Node(id), kind, &mut list);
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
        walk(&project[part], &format!("/{part}"), part, &Owner::Project, "project", &mut list);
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
        (None, Some(number)) if number == 0.0 => json!(1.0),
        (None, Some(number)) => json!(number * 1.01),
        _ => return None,
    };
    let mut copy = project.clone();
    *copy.pointer_mut(&input.pointer)? = other;
    found_in(&copy).map(|(_, found)| found)
}

/// True when a missing input names the input: the same path, the object
/// it stands in, or a value within it.
fn names(missing: &crate::result::MissingInput, input: &Input) -> bool {
    let at = &missing.at;
    let owner = match (at.target, &at.node_id, &at.element_id) {
        (RefTarget::Element, _, Some(id)) => Owner::Element(id.clone()),
        (RefTarget::Node, Some(id), _) => Owner::Node(id.clone()),
        _ => Owner::Project,
    };
    let within = |inner: &str, outer: &str| {
        inner == outer
            || (inner.strip_prefix(outer)).is_some_and(|rest| rest.starts_with('.') || rest.starts_with('['))
    };
    owner == input.owner && (within(&at.path, &input.path) || within(&input.path, &at.path))
}

fn has_a_limit(option: &OptionLimits) -> bool {
    let result = &option.result;
    result.limit.is_some()
        || !option.details.is_empty()
        || result.configurations.iter().any(|outcome| outcome.limit.is_some())
}

/// What taking an input out did to one option that was available.
fn outcome_without(
    base: &ElementFacts,
    option: &OptionLimits,
    after: &Located,
    input: &Input,
) -> String {
    let facts = after.elements.iter().find(|facts| facts.element_id == base.element_id);
    let Some(facts) = facts else {
        return "CHANGED: the element is gone".to_string();
    };
    let other = (facts.options.iter()).find(|other| other.result.option == option.result.option);
    if other == Some(option) {
        return "the same".to_string();
    }
    let named = facts.all_missing().iter().any(|missing| names(missing, input));
    match other {
        None if named => "missing input named, no option".to_string(),
        Some(other)
            if other.result.availability == Availability::MissingInputs
                && !has_a_limit(other)
                && other.result.missing.iter().any(|missing| names(missing, input)) =>
        {
            "missing input named".to_string()
        }
        None => format!(
            "CHANGED: no option; missing {:?}",
            facts.all_missing().iter().map(|m| m.at.path.clone()).collect::<BTreeSet<_>>()
        ),
        Some(other) => {
            let new: BTreeSet<String> = (facts.all_diagnostics().iter())
                .filter(|d| !base.all_diagnostics().iter().any(|b| b.code == d.code))
                .map(|d| d.code.as_str().to_string())
                .collect();
            format!(
                "CHANGED: {:?}{}; missing {:?}; new diagnostics {new:?}",
                other.result.availability,
                if has_a_limit(other) { " with a limit" } else { "" },
                other.result.missing.iter().map(|m| m.at.path.clone()).collect::<BTreeSet<_>>()
            )
        }
    }
}

/// Discovery of what every input does when it is taken out.
#[test]
fn no_default_discovery() {
    let started = std::time::Instant::now();
    let mut tally: BTreeMap<String, usize> = BTreeMap::new();
    let mut runs = 0;
    for (_name, project) in case_projects() {
        let base = found(&project);
        let available = |facts: &ElementFacts| {
            (facts.options.iter())
                .filter(|option| option.result.availability == Availability::Available)
                .count()
        };
        if base.elements.iter().map(available).sum::<usize>() == 0 {
            continue;
        }
        for input in inputs_of(&project) {
            runs += 1;
            let Some((_, after)) = without(&project, &input) else {
                *tally.entry(format!("{}: the file is not read without it", input.pattern())).or_default() += 1;
                continue;
            };
            let mut other: Option<Option<Located>> = None;
            for facts in &base.elements {
                for option in &facts.options {
                    if option.result.availability != Availability::Available {
                        continue;
                    }
                    let mut outcome = outcome_without(facts, option, &after, &input);
                    if outcome == "the same" {
                        let other = other.get_or_insert_with(|| {
                            runs += 1;
                            with_another_value(&project, &input)
                        });
                        if let Some(other) = other {
                            let same = (other.elements.iter())
                                .find(|f| f.element_id == facts.element_id)
                                .and_then(|f| f.options.iter().find(|o| o.result.option == option.result.option))
                                == Some(option);
                            if !same {
                                outcome = "DEFAULT: the same without it, another result with another value".to_string();
                            }
                        }
                    }
                    *tally.entry(format!("{}: {outcome}", input.pattern())).or_default() += 1;
                }
            }
        }
    }
    for (line, count) in &tally {
        if !line.ends_with(": the same") {
            println!("{count:6} {line}");
        }
    }
    println!("{runs} runs in {:?}", started.elapsed());
}
