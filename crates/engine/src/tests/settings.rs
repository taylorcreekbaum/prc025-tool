//! The layers from the limit of an option to the comparison of the setting
//! with it (architecture 10.1, 10.2 and 11 to 14), on plants built here.
//!
//! - The worked examples of the standard: every setting limit that
//!   `spec/examples/S1.json` to `S4.json` print in relay quantities is
//!   reproduced from a plant with the ratios of the examples, at the
//!   digits printed.
//! - Every row of the conversion table (11.2) and every element type
//!   (9.1) is compared by a plant of this file, and every diagnostic code
//!   that these layers raise is raised by one plant and absent from one
//!   that comes close.
//! - The tie (10.2): a setting at its limit, and one part in `10^13` and
//!   in `10^11` on either side of it, for every kind of element.
//! - The direction of safety: a more sensitive setting never turns "not
//!   met" into "met", and a programmed ratio never hides the installed
//!   one.
//! - No default: over all cases, an input that a compared option read is
//!   taken out, and the option is then `missingInputs` at that input and
//!   has no comparison.
//! - No setting stops the layers: altered settings of the case projects.

use std::collections::BTreeSet;

use serde_json::{json, Value};

use super::alterations::{case_projects, found_in, plant_at_the_bounds, Prng};
use super::limits::{
    asynchronous_plant, calculation, element, example_gsu, example_resource, example_unit,
    feeder_plant, hybrid_plant, limit, load_angle, place, set, set_element, synchronous_plant,
    uat_plant,
};
use super::location::{bus, ct_of, e21, e51, e51vc, e67, grid, located, node, plant, vt};
use crate::catalog::DiagnosticCode as D;
use crate::configurations::rounded;
use crate::eval::{ElementFacts, Located};
use crate::result::{Availability, OptionResult, SettingInterpretation};

// ---------------------------------------------------------------------------
// What the layers returned
// ---------------------------------------------------------------------------

/// An option of an element after the comparison.
fn compared<'a>(facts: &'a ElementFacts, id: &str) -> &'a OptionResult {
    (facts.compared.iter())
        .map(|option| &option.result)
        .find(|result| result.option == id)
        .unwrap_or_else(|| {
            let cell: Vec<&str> = (facts.compared.iter())
                .map(|option| option.result.option.as_str())
                .collect();
            panic!("{}: no option {id} among {cell:?}", facts.element_id)
        })
}

fn setting<'a>(facts: &'a ElementFacts, id: &str) -> &'a SettingInterpretation {
    (facts.settings.iter())
        .find(|setting| setting.id == id)
        .unwrap_or_else(|| {
            let ids: Vec<&str> = facts.settings.iter().map(|s| s.id.as_str()).collect();
            panic!("{}: no setting {id} among {ids:?}", facts.element_id)
        })
}

fn codes(facts: &ElementFacts) -> Vec<D> {
    facts.all_diagnostics().iter().map(|d| d.code).collect()
}

fn has(facts: &ElementFacts, code: D) -> bool {
    codes(facts).contains(&code)
}

/// The missing inputs of an element: the id of the node or element and
/// the path.
fn missing(facts: &ElementFacts) -> Vec<(String, String)> {
    facts.all_missing().iter().map(|m| place(&m.at)).collect()
}

/// Whether the option is compared, and met.
fn met(found: &Located, element_id: &str, option_id: &str) -> Option<bool> {
    let result = compared(element(found, element_id), option_id);
    (result.availability == Availability::Available)
        .then_some(result.pass)
        .flatten()
}

fn margin(found: &Located, element_id: &str, option_id: &str) -> String {
    let result = compared(element(found, element_id), option_id);
    (result.margin_percent.as_ref()).map_or_else(String::new, |margin| margin.text.clone())
}

// ---------------------------------------------------------------------------
// Plants and settings
// ---------------------------------------------------------------------------

/// The plant with `value` at `key` of the configuration of an input of a
/// relay.
fn set_input(mut plant_json: Value, relay: &str, input: &str, key: &str, value: Value) -> Value {
    for node in plant_json["nodes"].as_array_mut().unwrap() {
        if node["id"] == json!(relay) {
            for entry in node["component"]["inputs"].as_array_mut().unwrap() {
                if entry["id"] == json!(input) {
                    entry["config"][key] = value.clone();
                }
            }
        }
    }
    plant_json
}

/// The plant with `value` at the JSON pointer below the component of a
/// node.
fn set_at(mut plant_json: Value, id: &str, pointer: &str, value: Value) -> Value {
    let node = (plant_json["nodes"].as_array_mut().unwrap().iter_mut())
        .find(|node| node["id"] == json!(id))
        .unwrap_or_else(|| panic!("no node {id}"));
    let (parent, key) = pointer.rsplit_once('/').expect("a pointer");
    let target = (node["component"].pointer_mut(parent))
        .unwrap_or_else(|| panic!("nothing at {pointer} of {id}"));
    target[key] = value;
    plant_json
}

/// A CT with this primary rating, installed and programmed.
fn with_ct(plant_json: Value, ct: &str, relay: &str, primary: f64) -> Value {
    let plant_json = set_at(plant_json, ct, "/primaryA", json!(primary));
    set_input(plant_json, relay, "i", "ctPrimaryA", json!(primary))
}

/// A VT with this ratio to 1, installed and programmed.
fn with_vt(plant_json: Value, vt: &str, relay: &str, ratio: f64) -> Value {
    let plant_json = set_at(plant_json, vt, "/ratioPrimary", json!(ratio));
    let plant_json = set_at(plant_json, vt, "/ratioSecondary", json!(1.0));
    set_input(plant_json, relay, "v", "vtRatio", json!(ratio))
}

/// A mho through the origin with the maximum torque angle of the
/// examples, in secondary ohms.
fn mho(reach: f64) -> Value {
    json!({ "type": "distance", "shape": "mho", "reach": reach, "mtaDeg": 85.0, "offset": 0.0,
        "unit": "secondaryOhms" })
}

fn pickup(value: f64, unit: &str) -> Value {
    json!({ "type": "overcurrent", "pickup": value, "unit": unit })
}

/// The plant with this function on each of the elements.
fn with_functions(mut plant_json: Value, functions: &[(&str, Value)]) -> Value {
    for (id, function) in functions {
        plant_json = set_element(plant_json, id, &["function"], function.clone());
    }
    plant_json
}

/// The unit of the examples behind its GSU, with relay `r` at the unit:
/// input `i` on CT `ctg` (25000:5, wye), input `v` on VT `vtg` (200:1).
///
/// ```text
/// grid - bh - t1 - bg - ctg - g1
/// ```
fn unit_relay_plant(elements: Vec<Value>) -> Value {
    let relay = node(
        "r",
        json!({ "type": "relay", "elements": elements, "inputs": [
            { "id": "i", "label": "I", "config": { "type": "current", "ctPrimaryA": 25000.0,
                "ctSecondaryA": 5.0, "ctConnection": "wye" } },
            { "id": "v", "label": "V", "config": { "type": "voltage", "vtRatio": 200.0,
                "vtConnection": "wye", "nominalVoltage": 115.0,
                "nominalVoltageForm": "secondaryVolts", "nominalVoltageBasis": "lineToLine" } }
        ] }),
    );
    let mut vt_json = vt("vtg");
    vt_json["component"] = json!({ "type": "vt", "ratioPrimary": 24000.0, "ratioSecondary": 120.0,
        "connection": "wye", "basis": { "source": "nameplate", "reference": "Nameplate" } });
    let mut ct_json = ct_of("ctg", 25000.0);
    ct_json["component"]["basis"] = json!({ "source": "nameplate", "reference": "Nameplate" });
    plant(
        vec![
            grid("grid"),
            bus("bh"),
            example_gsu("t1"),
            bus("bg"),
            ct_json,
            example_unit("g1"),
            vt_json,
            relay,
        ],
        "grid.t-bh.p0 bh.p1-t1.hv t1.lv-bg.p0 bg.p1-ctg.a ctg.b-g1.t vtg.p-bg.p2 \
         ctg.s~r.i vtg.s~r.v",
    )
}

fn e51_with(id: &str, function: Value) -> Value {
    let mut element_json = e51(id, &["i"]);
    element_json["function"] = function;
    element_json
}

fn e21_with(id: &str, function: Value) -> Value {
    let mut element_json = e21(id, &["i"], "v");
    element_json["function"] = function;
    element_json["direction"] = json!("towardTransmission");
    element_json
}

fn e51vc_with(id: &str, function: Value) -> Value {
    let mut element_json = e51vc(id, &["i"], "v");
    element_json["function"] = function;
    element_json
}

/// A restraint characteristic of the usual form: the pickup follows the
/// voltage down to a quarter.
fn restraint() -> Value {
    json!({ "points": [{ "voltagePu": 0.0, "multiple": 0.25 },
        { "voltagePu": 0.25, "multiple": 0.25 }, { "voltagePu": 1.0, "multiple": 1.0 }],
        "reference": "Instruction manual" })
}

fn e51vr_with(id: &str, function: Value) -> Value {
    let mut element_json = e51vc(id, &["i"], "v");
    element_json["function"] = function;
    element_json
}

// ---------------------------------------------------------------------------
// The worked examples of the standard, at the relay
// ---------------------------------------------------------------------------

fn decimals_printed(number: &str) -> usize {
    number
        .split_once('.')
        .map_or(0, |(_, fraction)| fraction.len())
}

/// Every setting limit that the examples print in relay quantities
/// (`I_sec_limit`, `Z_sec_limit` and `Z_max` of `spec/examples`), formed
/// by the layers from the limit in primary quantities, the installed
/// ratios and the setting, at the digits printed.
#[test]
fn the_worked_examples_at_the_relay() {
    // The ratios of the examples: 25000:5 and 200:1 at the generator,
    // 2000:5 and 2000:1 on the high side, 5000:5 and 300:5 in the
    // asynchronous examples, 5000:5 at the UAT.
    let settings = |plant_json: Value, elements: &[&str]| -> Value {
        let functions: Vec<(&str, Value)> = (elements.iter())
            .map(|id| {
                let function = if id.ends_with("21") {
                    mho(1.0)
                } else if id.ends_with("51vc") {
                    json!({ "type": "voltageControlled", "pickup": 1.0, "unit": "secondaryAmps",
                        "controlVoltage": 50.0, "voltageUnit": "secondaryVoltsLineToLine" })
                } else {
                    pickup(20.0, "secondaryAmps")
                };
                (*id, function)
            })
            .collect();
        with_functions(plant_json, &functions)
    };
    let mut synchronous = synchronous_plant();
    for (ct, relay, primary) in [
        ("ctg", "rg", 25000.0),
        ("ctl", "rl", 25000.0),
        ("cth", "rh", 2000.0),
        ("ctr", "rr", 2000.0),
    ] {
        synchronous = with_ct(synchronous, ct, relay, primary);
    }
    synchronous = with_vt(synchronous, "vtg", "rg", 200.0);
    synchronous = set_input(synchronous, "rl", "v", "vtRatio", json!(200.0));
    synchronous = with_vt(synchronous, "vth", "rh", 2000.0);
    synchronous = with_vt(synchronous, "vtr", "rr", 2000.0);
    let synchronous = located(&settings(
        synchronous,
        &["g21", "g51", "g51vc", "l21", "l51", "l67", "h21", "h51", "h67", "r21", "r51", "r67"],
    ));
    let mut feeder = with_ct(feeder_plant(), "ctf", "rf", 5000.0);
    feeder = with_ct(feeder, "ctu", "ru", 5000.0);
    feeder = with_vt(feeder, "vtc", "rf", 200.0);
    feeder = set_input(feeder, "ru", "v", "vtRatio", json!(200.0));
    let feeder = located(&settings(feeder, &["f21", "f51", "f51vc", "u21"]));
    let mut hybrid = with_ct(hybrid_plant(), "ctl", "rl", 25000.0);
    hybrid = with_vt(hybrid, "vtg", "rl", 200.0);
    let hybrid = located(&settings(hybrid, &["l21", "l51", "l67"]));
    let mut asynchronous = with_ct(asynchronous_plant(), "ctl", "rl", 5000.0);
    asynchronous = with_ct(asynchronous, "cth", "rh", 300.0);
    asynchronous = with_vt(asynchronous, "vtc", "rl", 200.0);
    asynchronous = with_vt(asynchronous, "vth", "rh", 2000.0);
    let asynchronous = located(&settings(
        asynchronous,
        &["l21", "l51", "l67", "h21", "h51", "h67"],
    ));
    let auxiliary = with_ct(uat_plant(), "ctu", "ru", 5000.0);
    let auxiliary = located(&settings(auxiliary, &["u51"]));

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
    // The number an example prints for a symbol, and the digits to reach:
    // those printed, or those of the full-precision value of the vectors
    // where the example formed the number from rounded values and the
    // print cannot be reached (`matches_printed`; methods document,
    // section 12.1).
    let target = |example: &str, symbol: &str| -> Option<(String, usize, bool)> {
        let vector = (vectors.iter())
            .find(|vector| vector["id"] == json!(example))
            .unwrap_or_else(|| panic!("no example {example}"));
        let step = (vector["steps"].as_array().unwrap().iter())
            .find(|step| step["symbol"] == json!(symbol))?;
        let printed = step["value"].as_f64().expect("a printed value");
        let text = step["printed_result"].as_str().unwrap_or_default();
        let shown = (text.split_whitespace())
            .map(|token| token.trim_start_matches('<'))
            .find(|token| token.parse::<f64>().is_ok_and(|number| number == printed))
            .unwrap_or_else(|| panic!("{example}: {symbol}: \"{text}\""));
        let decimals = decimals_printed(shown);
        let as_printed = step["matches_printed"] == json!(true);
        // The full-precision value of a "b" example rests on the voltage
        // after two passes of the standard's iteration. The layers solve
        // the voltage in closed form, 4.4 parts in a million higher
        // (methods document, section 12.5): a current limit is lower by
        // that much, an impedance limit higher by twice as much.
        let two_pass = 1.0 - 4.4e-6;
        let closed_form = match (example, symbol) {
            ("opt-2b" | "opt-8b-9b", _) => two_pass,
            ("opt-1b-7b", _) => 1.0 / (two_pass * two_pass),
            _ => 1.0,
        };
        let full = step["recomputed_value"].as_f64();
        Some(match (as_printed, full) {
            (false, Some(full)) => (rounded(full * closed_form, decimals), decimals, false),
            _ => (rounded(printed, decimals), decimals, true),
        })
    };
    // Plant, element, option and the example that prints its limit.
    let plan: [(&Located, &str, &str, &str); 35] = [
        (&synchronous, "g21", "1a", "opt-1a"),
        (&synchronous, "l21", "7a", "opt-1a"),
        (&synchronous, "g21", "1b", "opt-1b-7b"),
        (&synchronous, "l21", "7b", "opt-1b-7b"),
        (&synchronous, "g21", "1c", "opt-1c-7c"),
        (&synchronous, "l21", "7c", "opt-1c-7c"),
        (&synchronous, "g51", "2a", "opt-2a"),
        (&synchronous, "g51", "2b", "opt-2b"),
        (&synchronous, "g51", "2c", "opt-2c"),
        (&feeder, "u21", "4", "opt-4"),
        (&feeder, "f51", "5a", "opt-5a"),
        (&hybrid, "l21", "7a+10", "opt-7a-10"),
        (&synchronous, "l51", "8a", "opt-8a-9a"),
        (&synchronous, "l67", "9a", "opt-8a-9a"),
        (&synchronous, "l51", "8b", "opt-8b-9b"),
        (&synchronous, "l67", "9b", "opt-8b-9b"),
        (&hybrid, "l51", "8a+11", "opt-8a-9a-11-12"),
        (&hybrid, "l67", "9a+12", "opt-8a-9a-11-12"),
        (&synchronous, "l51", "8c", "opt-8c-9c"),
        (&synchronous, "l67", "9c", "opt-8c-9c"),
        (&asynchronous, "l21", "10", "opt-10"),
        (&asynchronous, "l51", "11", "opt-11-12"),
        (&asynchronous, "l67", "12", "opt-11-12"),
        (&auxiliary, "u51", "13a", "opt-13a-13b"),
        (&synchronous, "h21", "14a", "opt-14a"),
        (&synchronous, "h21", "14b", "opt-14b"),
        (&synchronous, "h51", "15a", "opt-15a-16a"),
        (&synchronous, "h67", "16a", "opt-15a-16a"),
        (&synchronous, "r51", "15a", "opt-15a-16a"),
        (&synchronous, "r67", "16a", "opt-15a-16a"),
        (&synchronous, "h51", "15b", "opt-15b-16b"),
        (&synchronous, "h67", "16b", "opt-15b-16b"),
        (&asynchronous, "h21", "17", "opt-17"),
        (&asynchronous, "h51", "18", "opt-18-19"),
        (&asynchronous, "h67", "19", "opt-18-19"),
    ];
    let mut differing = Vec::new();
    let (mut numbers, mut as_printed) = (0, 0);
    let mut examples: BTreeSet<&str> = BTreeSet::new();
    for (found, element_id, option_id, example) in plan {
        let facts = element(found, element_id);
        let result = compared(facts, option_id);
        let at = format!("{example}: {element_id}, option {option_id}");
        assert_eq!(
            result.availability,
            Availability::Available,
            "{at}: {} {:?}",
            result.availability_reason,
            missing(facts)
        );
        examples.insert(example);
        let limit = result.limit.as_ref().expect("a limit");
        let secondary = limit.secondary.as_ref().expect("a limit at the relay");
        let distance = element_id.ends_with("21");
        let at_relay = if distance { "Z_sec_limit" } else { "I_sec_limit" };
        let (printed, decimals, exact) =
            target(example, at_relay).unwrap_or_else(|| panic!("{at}: no {at_relay}"));
        numbers += 1;
        as_printed += usize::from(exact);
        let formed = rounded(secondary.value, decimals);
        if formed != printed {
            differing.push(format!("{at}: {at_relay} {printed}, and the layers give {formed}"));
        }
        if distance {
            let (printed, decimals, exact) =
                target(example, "Z_max").unwrap_or_else(|| panic!("{at}: no Z_max"));
            numbers += 1;
            as_printed += usize::from(exact);
            let reach = limit.max_reach_at_mta.as_ref().expect("a reach at the MTA");
            let formed = rounded(reach.value, decimals);
            if formed != printed {
                differing.push(format!("{at}: Z_max {printed}, and the layers give {formed}"));
            }
        } else {
            assert!(limit.max_reach_at_mta.is_none(), "{at}");
        }
    }
    println!(
        "worked examples at the relay: {numbers} numbers of {} examples through {} options, \
         {as_printed} at the digits printed and {} against the full-precision value of the vectors",
        examples.len(),
        plan.len(),
        numbers - as_printed
    );
    // Options 3 and 6 print their limit in kV at the generator bus
    // (16.429 kV): at the relay it is that voltage through the VT, 200:1.
    let limit = compared(element(&synchronous, "g51vc"), "3").limit.clone().unwrap();
    assert_eq!(limit.primary.unwrap().text, "16.429 kV");
    assert_eq!(rounded(limit.secondary.unwrap().value, 2), "82.14");
    assert_eq!(differing, Vec::<String>::new());
}

// ---------------------------------------------------------------------------
// The conversion table and the element types
// ---------------------------------------------------------------------------

fn close(found: f64, expected: f64) -> bool {
    (found - expected).abs() <= 6.0e-4 * expected.abs().max(1.0e-3)
}

/// The setting `id` of the one element `e` of the unit relay plant with
/// these changes of the plant: at the relay, in primary quantities through
/// the installed ratios, and through the programmed ratios.
fn converted(element_json: Value, id: &str, changes: &[(&str, &str, Value)]) -> (f64, f64, f64) {
    let mut plant_json = unit_relay_plant(vec![element_json]);
    for (node_id, pointer, value) in changes {
        plant_json = set_at(plant_json, node_id, pointer, value.clone());
    }
    let found = located(&plant_json);
    let facts = element(&found, "e");
    let entry = setting(facts, id);
    let value = |quantity: &Option<crate::result::Quantity>| {
        (quantity.as_ref()).map_or(f64::NAN, |quantity| quantity.value)
    };
    assert!(
        entry.relay_secondary.is_some() && entry.actual_primary.is_some(),
        "{id}: {:?} {:?}",
        missing(facts),
        codes(facts)
    );
    // The element is compared with what was converted.
    assert!(
        (facts.compared.iter()).any(|option| option.result.pass.is_some()),
        "{id}: no option is compared: {:?}",
        missing(facts)
    );
    (
        value(&entry.relay_secondary),
        value(&entry.actual_primary),
        value(&entry.programmed_primary),
    )
}

/// Every row of the three tables of architecture 11.2: each unit of a
/// setting through step 1 and step 2, by a plant with the values the row
/// needs.
#[test]
fn every_row_of_the_conversion_table() {
    let sqrt3 = 3.0_f64.sqrt();
    let current = |value: f64, unit: &str| e51_with("e", pickup(value, unit));
    let none: &[(&str, &str, Value)] = &[];
    // Current: CT 25000:5, programmed and installed.
    let rows: [(&str, Value, &[(&str, &str, Value)], f64, f64); 8] = [
        ("secondaryAmps", current(9.0, "secondaryAmps"), none, 9.0, 45000.0),
        ("primaryAmps", current(45000.0, "primaryAmps"), none, 9.0, 45000.0),
        // The rating of the input is not entered: the CT secondary.
        ("multipleOfCtRating", current(1.8, "multipleOfCtRating"), none, 9.0, 45000.0),
        (
            "multipleOfCtRating of an entered rating",
            current(1.8, "multipleOfCtRating"),
            &[("r", "/inputs/0/config/ratedCurrentA", json!(1.0))],
            1.8,
            9000.0,
        ),
        (
            "multipleOfNominal",
            current(2.0, "multipleOfNominal"),
            &[("r", "/inputs/0/config/nominalCurrentA", json!(4.5))],
            9.0,
            45000.0,
        ),
        (
            "perUnitOfBase",
            current(2.0, "perUnitOfBase"),
            &[("r", "/baseCurrentA", json!(22500.0))],
            9.0,
            45000.0,
        ),
        (
            "percentOfBase",
            current(200.0, "percentOfBase"),
            &[("r", "/baseCurrentA", json!(22500.0))],
            9.0,
            45000.0,
        ),
        // The base current from the base power and voltage:
        // 903 MVA / (sqrt(3) x 22 kV) = 23 697.6 A.
        (
            "perUnitOfBase of a base power",
            current(1.0, "perUnitOfBase"),
            &[
                ("r", "/baseMva", json!(903.0)),
                ("r", "/baseKv", json!(22.0)),
            ],
            903_000.0 / (sqrt3 * 22.0) / 5000.0,
            903_000.0 / (sqrt3 * 22.0),
        ),
    ];
    for (row, element_json, changes, at_relay, primary) in rows {
        let (secondary, actual, programmed) = converted(element_json, "pickup", changes);
        assert!(close(secondary, at_relay), "{row}: {secondary} at the relay");
        assert!(close(actual, primary), "{row}: {actual} A");
        assert!(close(programmed, primary), "{row}: {programmed} A programmed");
    }
    // Voltage: VT 200:1, nominal voltage of the input 115 V line-to-line.
    let voltage = |value: f64, unit: &str| {
        e51vc_with(
            "e",
            json!({ "type": "voltageControlled", "pickup": 5.0, "unit": "secondaryAmps",
                "controlVoltage": value, "voltageUnit": unit }),
        )
    };
    let rows: [(&str, Value, &[(&str, &str, Value)], f64, f64); 6] = [
        ("secondaryVoltsLineToLine", voltage(80.0, "secondaryVoltsLineToLine"), none, 80.0, 16.0),
        (
            "secondaryVoltsLineToNeutral",
            voltage(80.0 / sqrt3, "secondaryVoltsLineToNeutral"),
            none,
            80.0,
            16.0,
        ),
        ("primaryKvLineToLine", voltage(16.0, "primaryKvLineToLine"), none, 80.0, 16.0),
        ("perUnitOfNominal", voltage(0.8, "perUnitOfNominal"), none, 92.0, 18.4),
        ("percentOfNominal", voltage(80.0, "percentOfNominal"), none, 92.0, 18.4),
        // A nominal voltage in primary kV: 24 kV through 200:1 is 120 V.
        (
            "perUnitOfNominal of a primary voltage",
            voltage(0.5, "perUnitOfNominal"),
            &[
                ("r", "/inputs/1/config/nominalVoltage", json!(24.0)),
                ("r", "/inputs/1/config/nominalVoltageForm", json!("primaryKv")),
            ],
            60.0,
            12.0,
        ),
    ];
    for (row, element_json, changes, at_relay, primary) in rows {
        let (secondary, actual, programmed) = converted(element_json, "controlVoltage", changes);
        assert!(close(secondary, at_relay), "{row}: {secondary} V at the relay");
        assert!(close(actual, primary), "{row}: {actual} kV");
        assert!(close(programmed, primary), "{row}: {programmed} kV programmed");
    }
    // Impedance: CT 25000:5 over VT 200:1 is 25; base 903 MVA at 22 kV.
    let reach = |value: f64, unit: &str| {
        let mut function = mho(value);
        function["unit"] = json!(unit);
        e21_with("e", function)
    };
    let base: &[(&str, &str, Value)] = &[
        ("r", "/baseMva", json!(903.0)),
        ("r", "/baseKv", json!(22.0)),
    ];
    let z_base = 22.0 * 22.0 / 903.0;
    let rows: [(&str, Value, &[(&str, &str, Value)], f64, f64); 4] = [
        ("secondaryOhms", reach(5.0, "secondaryOhms"), none, 5.0, 0.2),
        ("primaryOhms", reach(0.2, "primaryOhms"), none, 5.0, 0.2),
        ("perUnit", reach(0.5, "perUnit"), base, 0.5 * z_base * 25.0, 0.5 * z_base),
        ("percent", reach(50.0, "percent"), base, 0.5 * z_base * 25.0, 0.5 * z_base),
    ];
    for (row, element_json, changes, at_relay, primary) in rows {
        let (secondary, actual, programmed) = converted(element_json, "reach", changes);
        assert!(close(secondary, at_relay), "{row}: {secondary} ohm at the relay");
        assert!(close(actual, primary), "{row}: {actual} ohm");
        assert!(close(programmed, primary), "{row}: {programmed} ohm programmed");
    }

    // The installed connection. Delta CTs, overcurrent pickup: the line
    // current at which the relay current equals the pickup.
    let delta: &[(&str, &str, Value)] = &[
        ("ctg", "/connection", json!("delta")),
        ("r", "/inputs/0/config/ctConnection", json!("delta")),
    ];
    let (secondary, actual, _) = converted(current(9.0, "secondaryAmps"), "pickup", delta);
    assert!(close(secondary, 9.0) && close(actual, 45000.0 / sqrt3), "{actual}");
    // Delta CTs, impedance: the entered factor, and the angle turns the
    // characteristic.
    let conversion = json!({ "factor": sqrt3, "angleDeg": -30.0, "reference": "Manual" });
    let mut distance = reach(5.0, "secondaryOhms");
    distance["deltaCtConversion"] = conversion.clone();
    let (secondary, actual, _) = converted(distance, "reach", delta);
    assert!(close(secondary, 5.0) && close(actual, sqrt3 * 0.2), "{actual}");
    // Delta CTs, current of a 51V element: the entered factor.
    let mut controlled = voltage(80.0, "secondaryVoltsLineToLine");
    controlled["deltaCtConversion"] = json!({ "factor": 0.5, "reference": "Manual" });
    let (secondary, actual, _) = converted(controlled, "pickup", delta);
    assert!(close(secondary, 5.0) && close(actual, 0.5 * 25000.0), "{actual}");

    // The units of a trip unit: multiples of the sensor, of the plug and
    // of the long-time pickup.
    let trip = |unit: &str, value: f64, kind: &str| {
        json!({ "id": kind, "function": { "type": "overcurrent", "kind": kind, "pickup": value,
            "unit": unit } })
    };
    let primary = |elements: Vec<Value>, long_time: Value, id: &str| -> f64 {
        let found = located(&trip_unit_plant(elements, long_time));
        let facts = element(&found, id);
        let entry = setting(facts, "pickup");
        assert!(entry.relay_secondary.is_none(), "a trip unit has no relay terminals");
        assert!(
            (facts.compared.iter()).any(|option| option.result.pass.is_some()),
            "{id}: {:?}",
            missing(facts)
        );
        entry.actual_primary.as_ref().expect("a primary pickup").value
    };
    let long = trip("multipleOfSensor", 0.9, "tripUnitLongTime");
    assert!(close(primary(vec![long.clone()], Value::Null, "tripUnitLongTime"), 1800.0));
    let plug = trip("multipleOfPlug", 1.0, "tripUnitLongTime");
    assert!(close(primary(vec![plug], Value::Null, "tripUnitLongTime"), 1600.0));
    // `I_r` is the primary pickup of the enabled long-time element, else
    // the entered long-time pickup.
    let short = trip("multipleOfLongTimePickup", 4.0, "tripUnitShortTime");
    let both = vec![long, short.clone()];
    assert!(close(primary(both, json!(1500.0), "tripUnitShortTime"), 7200.0));
    assert!(close(primary(vec![short], json!(1500.0), "tripUnitShortTime"), 6000.0));
}

/// A breaker with a trip unit (sensor 2000 A, plug 1600 A) between the
/// collector bus and one resource of 40 MVA; a second resource on the
/// bus, so that the trip unit carries less than the plant (application
/// `asyncGenerator`, Options 5a and 5b).
fn trip_unit_plant(elements: Vec<Value>, long_time_pickup: Value) -> Value {
    let breaker = node(
        "52f",
        json!({ "type": "breaker", "tripUnit": { "sensorA": 2000.0, "plugA": 1600.0,
            "longTimePickupA": long_time_pickup, "elements": elements } }),
    );
    plant(
        vec![
            grid("grid"),
            example_gsu("t1"),
            bus("bc"),
            breaker,
            example_resource("a1"),
            example_resource("a2"),
        ],
        "grid.t-t1.hv t1.lv-bc.p0 bc.p1-52f.a 52f.b-a1.t bc.p2-a2.t",
    )
}

/// Every element type of architecture 9.1 is compared by a plant of this
/// file: it has an option with a comparison.
#[test]
fn every_element_type_is_compared() {
    let directional = |mut element_json: Value| {
        element_json["direction"] = json!("towardTransmission");
        element_json
    };
    let instantaneous = json!({ "type": "overcurrent", "kind": "instantaneous50", "pickup": 12.0,
        "unit": "secondaryAmps" });
    let time = json!({ "type": "overcurrent", "kind": "time51", "pickup": 9.0,
        "unit": "secondaryAmps" });
    let found = located(&unit_relay_plant(vec![
        e21_with("e21", mho(5.0)),
        e51_with("e50", instantaneous.clone()),
        e51_with("e51", time.clone()),
        directional(e51_with("e67i", instantaneous)),
        directional(e51_with("e67t", time)),
        e51vr_with(
            "e51vr",
            json!({ "type": "voltageRestrained", "pickup": 12.0, "unit": "secondaryAmps",
                "fullRestraintVoltage": 115.0, "voltageUnit": "secondaryVoltsLineToLine",
                "restraint": restraint() }),
        ),
        e51vc_with(
            "e51vc",
            json!({ "type": "voltageControlled", "pickup": 5.0, "unit": "secondaryAmps",
                "controlVoltage": 80.0, "voltageUnit": "secondaryVoltsLineToLine" }),
        ),
    ]));
    let trip = |kind: &str, value: f64| {
        json!({ "id": kind, "function": { "type": "overcurrent", "kind": kind, "pickup": value,
            "unit": "multipleOfSensor" } })
    };
    let trip_units = located(&trip_unit_plant(
        vec![
            trip("tripUnitLongTime", 0.9),
            trip("tripUnitShortTime", 4.0),
            trip("tripUnitInstantaneous", 8.0),
        ],
        Value::Null,
    ));
    let types: [(&Located, &str, &str); 10] = [
        (&found, "e21", "1a"),
        (&found, "e50", "2a"),
        (&found, "e51", "2a"),
        // A 67 at a unit is evaluated under the rows of the GSU
        // (architecture 6).
        (&found, "e67i", "9a"),
        (&found, "e67t", "9a"),
        (&found, "e51vr", "2a"),
        (&found, "e51vc", "3"),
        (&trip_units, "tripUnitLongTime", "5a"),
        (&trip_units, "tripUnitShortTime", "5a"),
        (&trip_units, "tripUnitInstantaneous", "5a"),
    ];
    for (found, element_id, option_id) in types {
        let facts = element(found, element_id);
        let result = compared(facts, option_id);
        assert_eq!(
            (result.availability, result.pass),
            (Availability::Available, Some(true)),
            "{element_id}: {} {:?}",
            result.availability_reason,
            missing(facts)
        );
        let margin = result.margin_percent.as_ref().expect("a margin");
        assert!(margin.text.starts_with('+'), "{element_id}: {}", margin.text);
        assert!(result.governing_configuration_id.is_some(), "{element_id}");
        assert!(result.compared_setting.is_some(), "{element_id}");
    }
}

// ---------------------------------------------------------------------------
// The diagnostics of these layers, each raised and absent
// ---------------------------------------------------------------------------

/// The elements of the plant on which the diagnostics are shown: all of
/// them are met, and nothing is raised for them.
fn quiet_elements() -> Vec<Value> {
    vec![
        e51_with("e51", pickup(12.0, "secondaryAmps")),
        e21_with("e21", mho(5.0)),
        e51vc_with(
            "e51vc",
            json!({ "type": "voltageControlled", "pickup": 5.0, "unit": "secondaryAmps",
                "controlVoltage": 80.0, "voltageUnit": "secondaryVoltsLineToLine" }),
        ),
        e51vr_with(
            "e51vr",
            json!({ "type": "voltageRestrained", "pickup": 12.0, "unit": "secondaryAmps",
                "fullRestraintVoltage": 115.0, "voltageUnit": "secondaryVoltsLineToLine",
                "restraint": restraint() }),
        ),
    ]
}

/// The three resources of the examples on a feeder, each with a flat
/// capability, and the element `f51` of the feeder with this function
/// and no tolerance (Options 5a and 5b).
fn capability_plant(function: Value) -> Value {
    let mut plant_json = feeder_plant();
    for unit in ["a1", "a2", "a3", "a4"] {
        plant_json = set_at(
            plant_json,
            unit,
            "/capabilityCurve",
            json!({ "points": [{ "timeS": 0.0, "multiple": 1.0 }], "interpolation": "step",
                "reference": "Data sheet" }),
        );
    }
    plant_json = set_element(plant_json, "f51", &["function"], function);
    plant_json = set_element(
        plant_json,
        "f51",
        &["pickupTolerance"],
        json!({ "type": "percent", "minusPercent": 0.0, "plusPercent": 0.0 }),
    );
    set_element(
        plant_json,
        "f51",
        &["timeTolerance"],
        json!({ "minusPercent": 0.0, "minusSeconds": 0.0 }),
    )
}

fn custom_curve(points: &[(f64, f64)]) -> Value {
    let points: Vec<Value> = (points.iter())
        .map(|(multiple, time)| json!({ "multiple": multiple, "timeS": time }))
        .collect();
    json!({ "family": "custom", "points": points })
}

fn time_element(pickup_a: f64, curve: Value) -> Value {
    json!({ "type": "overcurrent", "kind": "time51", "pickup": pickup_a, "unit": "primaryAmps",
        "curve": curve })
}

const STAGE_CODES: [D; 15] = [
    D::CtRatioMismatch,
    D::VtRatioMismatch,
    D::CtConnectionMismatch,
    D::CtProgrammedEqualsFullRatio,
    D::RatioMismatchUnverified,
    D::RatioBasisUnverified,
    D::DeltaCtConversionEntered,
    D::DeltaCtConversionNotUsed,
    D::VoltageBasisInconsistent,
    D::DistanceOrientationNotStated,
    D::RestraintDataNotEntered,
    D::ChoiceChangesOutcome,
    D::CustomCurveStartsAbovePickup,
    D::CustomCurveTooShort,
    D::CapabilityCurveInvalid,
];

/// Every diagnostic code of architecture 10.2 and 11 to 14 is raised by
/// one plant, on the element it concerns, and absent from a plant that
/// comes close.
#[test]
fn every_diagnostic_of_the_comparison_is_raised_and_absent() {
    let quiet = unit_relay_plant(quiet_elements());
    let found = located(&quiet);
    for id in ["e51", "e21", "e51vc", "e51vr"] {
        let facts = element(&found, id);
        let raised: Vec<D> = (codes(facts).into_iter())
            .filter(|code| STAGE_CODES.contains(code) || *code == D::ValueOutOfRange)
            .collect();
        assert!(raised.is_empty(), "{id}: {raised:?}");
        assert!(missing(facts).is_empty(), "{id}: {:?}", missing(facts));
        assert!((facts.compared.iter()).any(|option| option.result.pass == Some(true)));
    }
    let mut shown: BTreeSet<&'static str> = BTreeSet::new();
    let mut show = |plant_json: &Value, id: &str, raised: &[D], absent: &[D]| {
        let found = located(plant_json);
        let facts = element(&found, id);
        for code in raised {
            assert!(has(facts, *code), "{id}: {code:?} is not raised: {:?}", codes(facts));
            shown.insert(code.as_str());
        }
        for code in absent {
            assert!(!has(facts, *code), "{id}: {code:?} is raised");
        }
    };
    let programmed = |primary: f64| {
        set_at(quiet.clone(), "r", "/inputs/0/config/ctPrimaryA", json!(primary))
    };
    let unverified = |plant_json: Value| set_at(plant_json, "ctg", "/basis/source", json!("unverified"));
    // 11.3: the ratios.
    show(
        &programmed(20000.0),
        "e51",
        &[D::CtRatioMismatch],
        &[D::RatioMismatchUnverified, D::RatioBasisUnverified, D::CtProgrammedEqualsFullRatio],
    );
    show(
        &unverified(programmed(20000.0)),
        "e51",
        &[D::CtRatioMismatch, D::RatioMismatchUnverified],
        &[D::RatioBasisUnverified],
    );
    show(
        &unverified(quiet.clone()),
        "e51",
        &[D::RatioBasisUnverified],
        &[D::CtRatioMismatch, D::RatioMismatchUnverified],
    );
    let full_ratio = |primary: f64| set_at(programmed(primary), "ctg", "/fullRatioPrimaryA", json!(30000.0));
    show(
        &full_ratio(30000.0),
        "e51",
        &[D::CtRatioMismatch, D::CtProgrammedEqualsFullRatio],
        &[],
    );
    show(&full_ratio(20000.0), "e51", &[D::CtRatioMismatch], &[D::CtProgrammedEqualsFullRatio]);
    let other_vt = set_at(quiet.clone(), "r", "/inputs/1/config/vtRatio", json!(180.0));
    show(&other_vt, "e21", &[D::VtRatioMismatch], &[D::CtRatioMismatch]);
    // An element that reads no voltage does not read the VT.
    show(&other_vt, "e51", &[], &[D::VtRatioMismatch]);
    let connection = set_at(quiet.clone(), "r", "/inputs/0/config/ctConnection", json!("delta"));
    show(&connection, "e51", &[D::CtConnectionMismatch], &[D::CtRatioMismatch]);
    // 11.2: delta CTs.
    let delta = set_at(connection, "ctg", "/connection", json!("delta"));
    let conversion = json!({ "factor": 1.7320508, "angleDeg": -30.0, "reference": "Manual" });
    let converted = set_element(delta.clone(), "e21", &["deltaCtConversion"], conversion.clone());
    show(
        &converted,
        "e21",
        &[D::DeltaCtConversionEntered],
        &[D::DeltaCtConversionNotUsed, D::CtConnectionMismatch],
    );
    // An overcurrent pickup on delta CTs needs no conversion.
    show(&converted, "e51", &[], &[D::DeltaCtConversionEntered]);
    let not_used = set_element(quiet.clone(), "e21", &["deltaCtConversion"], conversion);
    show(&not_used, "e21", &[D::DeltaCtConversionNotUsed], &[D::DeltaCtConversionEntered]);
    // 11.2: a line-to-neutral setting on an open-delta VT.
    let neutral = set_element(
        set_element(quiet.clone(), "e51vc", &["function", "voltageUnit"], json!("secondaryVoltsLineToNeutral")),
        "e51vc",
        &["function", "controlVoltage"],
        json!(46.0),
    );
    show(&neutral, "e51vc", &[], &[D::VoltageBasisInconsistent]);
    let open_delta = set_at(
        set_at(neutral, "vtg", "/connection", json!("openDelta")),
        "r",
        "/inputs/1/config/vtConnection",
        json!("openDelta"),
    );
    show(&open_delta, "e51vc", &[D::VoltageBasisInconsistent], &[]);
    let facts_found = located(&open_delta);
    let option = compared(element(&facts_found, "e51vc"), "3");
    assert_eq!(option.availability, Availability::InvalidInputs);
    assert_eq!(option.pass, None);
    // 12.1: the orientation.
    let not_stated = set_element(quiet.clone(), "e21", &["direction"], json!("nonDirectional"));
    show(&not_stated, "e21", &[D::DistanceOrientationNotStated], &[]);
    // 13.1: the restraint data, and the choice.
    let mut bare = quiet_elements();
    bare[3]["function"] = json!({ "type": "voltageRestrained", "pickup": 12.0, "unit": "secondaryAmps" });
    show(&unit_relay_plant(bare), "e51vr", &[D::RestraintDataNotEntered], &[D::ChoiceChangesOutcome]);
    // 45 000 A is above the limit of Option 2a (42 991 A); at the voltage
    // of the option the effective pickup is 0.905 x 45 000 A, below it.
    let low = set_element(quiet.clone(), "e51vr", &["function", "pickup"], json!(9.0));
    show(&low, "e51vr", &[D::ChoiceChangesOutcome], &[D::RestraintDataNotEntered]);
    let facts_found = located(&low);
    let warning = (element(&facts_found, "e51vr").all_diagnostics().into_iter())
        .find(|d| d.code == D::ChoiceChangesOutcome)
        .unwrap();
    assert_eq!(warning.at.as_ref().map(|at| at.path.as_str()), Some("study.restraintEvaluation"));

    // 14: the curves and the capability.
    let flat = custom_curve(&[(1.05, 200.0), (5.0, 20.0)]);
    let curve_codes = [D::CustomCurveStartsAbovePickup, D::CustomCurveTooShort, D::CapabilityCurveInvalid];
    let entered = capability_plant(time_element(3600.0, flat.clone()));
    show(&entered, "f51", &[], &curve_codes);
    let late = capability_plant(time_element(3600.0, custom_curve(&[(2.0, 100.0), (5.0, 20.0)])));
    show(&late, "f51", &[D::CustomCurveStartsAbovePickup], &[D::CustomCurveTooShort]);
    // With a pickup of 1000 A the capability of 3470 A is 3.47 times
    // pickup, above the last point of a curve that ends at 3.
    let short = capability_plant(time_element(1000.0, custom_curve(&[(1.05, 200.0), (3.0, 50.0)])));
    show(&short, "f51", &[D::CustomCurveTooShort], &[D::CustomCurveStartsAbovePickup]);
    let long = capability_plant(time_element(1000.0, flat));
    show(&long, "f51", &[], &[D::CustomCurveTooShort]);
    let below = set_at(
        entered.clone(),
        "a1",
        "/capabilityCurve/points",
        json!([{ "timeS": 0.0, "multiple": 1.1 }, { "timeS": 10.0, "multiple": 0.9 }]),
    );
    show(&below, "f51", &[D::CapabilityCurveInvalid, D::ValueOutOfRange], &[]);
    let facts_found = located(&below);
    assert_eq!(
        compared(element(&facts_found, "f51"), "5b").availability,
        Availability::InvalidInputs
    );
    // The two sums of the capability: 3600 A is above the vector sum
    // (3470 A) and below the arithmetic sum (3690 A).
    let between = capability_plant(json!({ "type": "overcurrent", "kind": "instantaneous50",
        "pickup": 3600.0, "unit": "primaryAmps" }));
    show(&between, "f51", &[D::ChoiceChangesOutcome], &curve_codes);
    let facts_found = located(&between);
    let warning = (element(&facts_found, "f51").all_diagnostics().into_iter())
        .find(|d| d.code == D::ChoiceChangesOutcome)
        .unwrap();
    assert_eq!(warning.at.as_ref().map(|at| at.path.as_str()), Some("study.capabilitySum"));
    let above = capability_plant(json!({ "type": "overcurrent", "kind": "instantaneous50",
        "pickup": 3700.0, "unit": "primaryAmps" }));
    show(&above, "f51", &[], &[D::ChoiceChangesOutcome]);
    // A value outside its hard range is an input that cannot be used.
    let turned = set_element(quiet.clone(), "e21", &["function", "mtaDeg"], json!(200.0));
    show(&turned, "e21", &[D::ValueOutOfRange], &[]);
    let facts_found = located(&turned);
    assert!((element(&facts_found, "e21").compared.iter())
        .all(|option| option.result.availability == Availability::InvalidInputs
            && option.result.pass.is_none()));

    let all: BTreeSet<&'static str> = (STAGE_CODES.iter())
        .map(|code| code.as_str())
        .collect();
    let not_shown: Vec<&&str> = all.difference(&shown).collect();
    assert!(not_shown.is_empty(), "codes raised by no plant: {not_shown:?}");
}

// ---------------------------------------------------------------------------
// The tie
// ---------------------------------------------------------------------------

/// The state of a comparison: met, and the text of the margin.
fn outcome(plant_json: &Value, element_id: &str, option_id: &str) -> (Option<bool>, String) {
    let found = located(plant_json);
    (
        met(&found, element_id, option_id),
        margin(&found, element_id, option_id),
    )
}

/// A setting at its limit is not met, and neither is one within one part
/// in `10^12` of it (architecture 10.2): for every kind of element the
/// setting exactly at the limit, one part in `10^13` on either side and
/// one part in `10^11` on either side. `above` says on which side of the
/// limit the setting is met; `setting` gives the plant with the setting
/// at `limit x (1 + part)`.
fn tie(kind: &str, above: bool, element_id: &str, option_id: &str, setting: &dyn Fn(f64) -> Value) {
    for part in [0.0, 1.0e-13, -1.0e-13] {
        assert_eq!(
            outcome(&setting(part), element_id, option_id),
            (Some(false), "0.0 %".to_string()),
            "{kind}: at the limit, part {part:e}"
        );
    }
    let (met_side, other_side) = if above { (1.0e-11, -1.0e-11) } else { (-1.0e-11, 1.0e-11) };
    assert_eq!(
        outcome(&setting(met_side), element_id, option_id),
        (Some(true), "+0.0 %".to_string()),
        "{kind}: one part in 10^11 on the side that is met"
    );
    assert_eq!(
        outcome(&setting(other_side), element_id, option_id),
        (Some(false), "-0.0 %".to_string()),
        "{kind}: one part in 10^11 on the other side"
    );
}

#[test]
fn a_setting_at_its_limit_is_not_met() {
    let quiet = unit_relay_plant(quiet_elements());
    let found = located(&quiet);
    let limit_of = |element_id: &str, option_id: &str| limit(&calculation(&found, element_id, option_id));

    // 50, 51 and 67: the pickup above the limit of Option 2a (9a for the
    // directional element).
    let current = limit_of("e51", "2a");
    for (kind, element_kind, direction, option_id) in [
        ("51", "time51", "nonDirectional", "2a"),
        ("50", "instantaneous50", "nonDirectional", "2a"),
        ("67 (time)", "time51", "towardTransmission", "9a"),
        ("67 (instantaneous)", "instantaneous50", "towardTransmission", "9a"),
    ] {
        tie(kind, true, "e51", option_id, &|part| {
            let function = json!({ "type": "overcurrent", "kind": element_kind,
                "pickup": current * (1.0 + part), "unit": "primaryAmps" });
            let plant_json = set_element(quiet.clone(), "e51", &["function"], function);
            set_element(plant_json, "e51", &["direction"], json!(direction))
        });
    }
    // 21: the reach of a mho at the angle of the load, below the limit.
    let detail = calculation(&found, "e21", "1a");
    let (impedance, theta) = (limit(&detail), load_angle(&detail));
    tie("21", false, "e21", "1a", &|part| {
        let function = json!({ "type": "distance", "shape": "mho", "offset": 0.0,
            "reach": impedance * (1.0 + part), "mtaDeg": theta, "unit": "primaryOhms" });
        set_element(quiet.clone(), "e21", &["function"], function)
    });
    // 51V-C: the control voltage below the limit of Option 3.
    let voltage = limit_of("e51vc", "3");
    tie("51V-C", false, "e51vc", "3", &|part| {
        set_element(
            set_element(quiet.clone(), "e51vc", &["function", "voltageUnit"], json!("primaryKvLineToLine")),
            "e51vc",
            &["function", "controlVoltage"],
            json!(voltage * (1.0 + part)),
        )
    });
    // 51V-R at full voltage (the default): the pickup above the limit.
    let restrained = limit_of("e51vr", "2a");
    let pickup_at = |value: f64| {
        set_element(
            set_element(quiet.clone(), "e51vr", &["function", "unit"], json!("primaryAmps")),
            "e51vr",
            &["function", "pickup"],
            json!(value),
        )
    };
    tie("51V-R at full voltage", true, "e51vr", "2a", &|part| pickup_at(restrained * (1.0 + part)));
    // 51V-R at the voltage of the option: the effective pickup
    // `m x I_pickup` above the limit.
    let multiplier = (compared(element(&found, "e51vr"), "2a").restraint.as_ref())
        .and_then(|restraint| restraint.restraint_multiplier.as_ref())
        .expect("a multiplier")
        .value;
    assert!(multiplier > 0.5 && multiplier < 1.0, "{multiplier}");
    tie("51V-R at the voltage of the option", true, "e51vr", "2a", &|part| {
        let mut plant_json = pickup_at(restrained / multiplier * (1.0 + part));
        plant_json["study"] = json!({ "restraintEvaluation": "atCalculatedVoltage" });
        plant_json
    });

    // L, S and I of a trip unit: the pickup above the limit of Option 5a.
    let trip = |kind: &str, value: f64| {
        json!({ "id": "t", "function": { "type": "overcurrent", "kind": kind, "pickup": value,
            "unit": "multipleOfSensor" } })
    };
    let base = located(&trip_unit_plant(vec![trip("tripUnitLongTime", 1.0)], Value::Null));
    let resource = limit(&calculation(&base, "t", "5a"));
    for kind in ["tripUnitLongTime", "tripUnitShortTime", "tripUnitInstantaneous"] {
        tie(kind, true, "t", "5a", &|part| {
            trip_unit_plant(vec![trip(kind, resource * (1.0 + part) / 2000.0)], Value::Null)
        });
    }

    // Option 5b: the lowest pickup of an instantaneous element at the
    // capability of the resources (the vector sum, the default).
    let instantaneous = |value: f64| {
        capability_plant(json!({ "type": "overcurrent", "kind": "instantaneous50",
            "pickup": value, "unit": "primaryAmps" }))
    };
    let base = located(&instantaneous(3700.0));
    let capability = (compared(element(&base, "f51"), "5b").characteristic.as_ref())
        .and_then(|characteristic| characteristic.capability_vector.as_ref())
        .expect("a capability current")
        .value;
    assert!(close(capability, 3469.6), "{capability}");
    tie("Option 5b", true, "f51", "5b", &|part| instantaneous(capability * (1.0 + part)));
}

// ---------------------------------------------------------------------------
// The direction of safety
// ---------------------------------------------------------------------------

/// A number between `low` and `high`, drawn on a logarithmic scale.
fn drawn(rng: &mut Prng, low: f64, high: f64) -> f64 {
    let share = rng.below(10_001) as f64 / 10_000.0;
    low * crate::calc::math::exp(share * crate::calc::math::ln(high / low))
}

/// A more sensitive setting never turns "not met" into "met": a lower
/// pickup, a longer reach, a higher control voltage, a faster curve.
/// Settings are drawn around the limits with the generator of the tests;
/// for each the setting and a more sensitive one are compared.
#[test]
fn a_more_sensitive_setting_is_never_better() {
    let mut rng = Prng(0x5E77_1465);
    let quiet = unit_relay_plant(quiet_elements());
    let calculated = {
        let mut plant_json = quiet.clone();
        plant_json["study"] = json!({ "restraintEvaluation": "atCalculatedVoltage" });
        plant_json
    };
    let states = |plant_json: &Value, element_id: &str| -> Vec<(String, Option<bool>)> {
        let found = located(plant_json);
        (element(&found, element_id).compared.iter())
            .map(|option| (option.result.option.clone(), option.result.pass))
            .collect()
    };
    let (mut pairs, mut turned, mut met_before) = (0, 0, 0);
    let mut check = |kind: &str, element_id: &str, plant_of: &dyn Fn(f64, f64) -> Value,
                     setting: f64, time: f64, more: (f64, f64)| {
        let before = states(&plant_of(setting, time), element_id);
        let after = states(&plant_of(more.0, more.1), element_id);
        assert_eq!(before.len(), after.len(), "{kind}");
        for ((option, was), (_, is)) in before.iter().zip(&after) {
            pairs += 1;
            met_before += usize::from(*was == Some(true));
            turned += usize::from(*was == Some(true) && *is == Some(false));
            assert!(
                !(*was != Some(true) && *is == Some(true)),
                "{kind}, option {option}: {setting} ({time}) is {was:?} and the more sensitive \
                 {} ({}) is met",
                more.0,
                more.1
            );
        }
    };
    for _ in 0..60 {
        let less = 1.0 - rng.below(9_000) as f64 / 10_000.0;
        // 51 and 51V-R: a lower pickup. The limits lie between 6.6 A and
        // 8.6 A at the relay.
        let amps = drawn(&mut rng, 4.0, 14.0);
        for (kind, plant_json, element_id) in [
            ("51", &quiet, "e51"),
            ("51V-R at full voltage", &quiet, "e51vr"),
            ("51V-R at the voltage of the option", &calculated, "e51vr"),
        ] {
            check(
                kind,
                element_id,
                &|value, _| set_element(plant_json.clone(), element_id, &["function", "pickup"], json!(value)),
                amps,
                0.0,
                (amps * less, 0.0),
            );
        }
        // 21: a longer reach. The limits lie between 7.0 and 9.5 ohm.
        let ohms = drawn(&mut rng, 3.0, 16.0);
        check(
            "21",
            "e21",
            &|value, _| set_element(quiet.clone(), "e21", &["function", "reach"], json!(value)),
            ohms,
            0.0,
            (ohms / less, 0.0),
        );
        // 51V-C: a higher control voltage. The limit is 82.1 V.
        let volts = drawn(&mut rng, 40.0, 110.0);
        check(
            "51V-C",
            "e51vc",
            &|value, _| set_element(quiet.clone(), "e51vc", &["function", "controlVoltage"], json!(value)),
            volts,
            0.0,
            ((volts / less).min(199.0), 0.0),
        );
        // Option 5b: a lower pickup, a lower time dial, or both. The
        // capability is 3470 A, flat.
        let pickup_a = drawn(&mut rng, 1500.0, 6000.0);
        let dial = drawn(&mut rng, 0.5, 10.0);
        let faster = 1.0 - rng.below(9_000) as f64 / 10_000.0;
        let timed = |value: f64, dial: f64| {
            capability_plant(time_element(
                value,
                json!({ "family": "ieeeVeryInverse", "timeDial": dial }),
            ))
        };
        for more in [(pickup_a * less, dial), (pickup_a, dial * faster), (pickup_a * less, dial * faster)] {
            check("Option 5b", "f51", &timed, pickup_a, dial, more);
        }
    }
    println!(
        "direction of safety: {pairs} comparisons of a setting with a more sensitive one; \
         {met_before} were met, {turned} of them no longer with the more sensitive setting"
    );
    // The draws lie on both sides of the limits.
    assert!(met_before > pairs / 10 && turned > 20, "{met_before} {turned}");
}

/// A programmed ratio that differs from the installed one never hides
/// behind the programmed value: the comparison is that of the installed
/// ratio, both values are returned, and the difference is reported.
#[test]
fn a_programmed_ratio_never_hides_the_installed_one() {
    let mut rng = Prng(0x0CE7_2A71);
    let quiet = unit_relay_plant(quiet_elements());
    let current = limit(&calculation(&located(&quiet), "e51", "2a"));
    let ratings = [8000.0, 12000.0, 20000.0, 25000.0, 30000.0, 40000.0];
    let (mut hidden, mut draws) = (0, 0);
    for _ in 0..120 {
        let installed = ratings[rng.below(ratings.len())];
        let programmed = ratings[rng.below(ratings.len())];
        let amps = drawn(&mut rng, 4.0, 30.0);
        let mut plant_json = set_at(quiet.clone(), "ctg", "/primaryA", json!(installed));
        plant_json = set_at(plant_json, "r", "/inputs/0/config/ctPrimaryA", json!(programmed));
        plant_json = set_element(plant_json, "e51", &["function", "pickup"], json!(amps));
        let found = located(&plant_json);
        let facts = element(&found, "e51");
        let entry = setting(facts, "pickup");
        let (actual, as_programmed) = (amps * installed / 5.0, amps * programmed / 5.0);
        assert!(close(entry.actual_primary.as_ref().unwrap().value, actual));
        assert!(close(entry.programmed_primary.as_ref().unwrap().value, as_programmed));
        // The verdict is that of the installed ratio.
        assert_eq!(met(&found, "e51", "2a"), Some(actual > current), "{installed} {programmed} {amps}");
        let differs = installed != programmed;
        assert_eq!(entry.ct_mismatch, differs);
        assert_eq!(has(facts, D::CtRatioMismatch), differs);
        assert_eq!(facts.ratio_mismatch, differs);
        draws += 1;
        hidden += usize::from(as_programmed > current && actual <= current);
    }
    println!("ratios: {draws} draws, {hidden} with a setting that only the programmed ratio would pass");
    assert!(hidden > 5, "{hidden}");
}

// ---------------------------------------------------------------------------
// The trip unit and the ray
// ---------------------------------------------------------------------------

/// Owner's answer of 2026-12-28: what the published curve of a trip unit
/// is drawn against depends on the manufacturer (architecture 14.2).
/// Where the pickup band lies above the setting and a time is read from
/// the curve, the entry decides; not entered, it is a missing input at
/// its path and Option 5b has no comparison; where the band does not lie
/// above the setting, or the time does not depend on the current, it is
/// not asked for.
///
/// The long-time element: 1020 A, `i2t` with 5 s at 6 times, no trip
/// below 1.05 times the setting (1071 A). The resource behind it
/// delivers 9.3 times its current of 1054.3 A for 2 s: 9805 A. The
/// element operates in 2 s at 9.4868 times the base of its curve: at
/// 9677 A when the curve is drawn against the setting (1.3 % below
/// that current), and at 10 160 A when it is drawn against the current
/// at which the unit picks up. The lowest pickup is then what comes
/// nearest to the capability: 1071 A against 1054.3 A at 900 s, 1.6 %
/// above it.
#[test]
fn the_curve_of_a_trip_unit_is_drawn_against_what_the_user_enters() {
    let unit = |band: Value, curve: Value| {
        let element_json = json!({ "id": "t", "function": { "type": "overcurrent",
            "kind": "tripUnitLongTime", "pickup": 0.51, "unit": "multipleOfSensor", "curve": curve },
            "pickupTolerance": band,
            "timeTolerance": { "minusPercent": 0.0, "minusSeconds": 0.0 } });
        let mut plant_json = trip_unit_plant(vec![element_json], Value::Null);
        for resource in ["a1", "a2"] {
            plant_json = set_at(
                plant_json,
                resource,
                "/capabilityCurve",
                json!({ "points": [{ "timeS": 0.0, "multiple": 9.3 }, { "timeS": 2.0, "multiple": 1.0 }],
                    "interpolation": "step", "reference": "Data sheet" }),
            );
        }
        located(&plant_json)
    };
    let i2t = json!({ "family": "i2t", "definiteTimeS": 5.0, "referenceMultiple": 6.0 });
    let band = |no_trip: f64, entry: Value| {
        json!({ "type": "band", "noTripMultiple": no_trip, "mustTripMultiple": 1.2,
            "curveMultiplesOf": entry })
    };
    let at_field = ("t".to_string(), "pickupTolerance.curveMultiplesOf".to_string());

    // Not entered: a missing input of the kind `choice`, no comparison of
    // Option 5b; Option 5a reads no time and is compared.
    let found = unit(band(1.05, Value::Null), i2t.clone());
    let facts = element(&found, "t");
    let option = compared(facts, "5b");
    assert_eq!(option.availability, Availability::MissingInputs);
    assert_eq!((option.pass, &option.margin_percent, &option.characteristic), (None, &None, &None));
    assert!(option.configurations.iter().all(|outcome| outcome.pass.is_none()));
    let asked: Vec<&crate::result::MissingInput> =
        option.missing.iter().filter(|input| place(&input.at) == at_field).collect();
    assert_eq!(asked.len(), 1, "{:?}", option.missing);
    assert_eq!(asked[0].kind, crate::result::MissingKind::Choice);
    assert!(missing(facts).contains(&at_field));
    assert_eq!(compared(facts, "5a").pass, Some(false));

    // Entered: the two readings, with the currents of the kernel.
    let clearance = |found: &Located| {
        let option = compared(element(found, "t"), "5b");
        assert_eq!(option.availability, Availability::Available, "{}", option.availability_reason);
        assert!(missing(element(found, "t")).is_empty());
        let characteristic = option.characteristic.as_ref().expect("the test of Option 5b");
        (
            option.pass,
            characteristic.limiting_time_s.as_ref().map(|time| time.value),
            (characteristic.clearance_percent.as_ref())
                .map_or_else(String::new, |clearance| clearance.text.clone()),
        )
    };
    assert_eq!(
        clearance(&unit(band(1.05, json!("setting")), i2t.clone())),
        (Some(false), Some(2.0), "-1.3 %".to_string())
    );
    assert_eq!(
        clearance(&unit(band(1.05, json!("pickupCurrent")), i2t.clone())),
        (Some(true), Some(900.0), "+1.6 %".to_string())
    );

    // A band that does not lie above the setting: not asked for, and an
    // entry made there changes nothing.
    let plain = clearance(&unit(band(1.0, Value::Null), i2t.clone()));
    assert_eq!(plain, clearance(&unit(band(1.0, json!("pickupCurrent")), i2t.clone())));
    assert_eq!(plain, clearance(&unit(band(1.0, json!("setting")), i2t)));
    // A time that does not depend on the current: not asked for.
    let definite = json!({ "family": "definiteTime", "definiteTimeS": 3.0 });
    let fixed = clearance(&unit(band(1.05, Value::Null), definite.clone()));
    assert_eq!(fixed, clearance(&unit(band(1.05, json!("pickupCurrent")), definite)));
}

/// The angle of a limit is itself a rounded number (architecture 12.2):
/// the comparison is made on the ray at that angle and on the rays
/// `10^-12` degree on either side of it, and the largest reach decides.
/// A mho of 900 000 ohm with blinders 0.001 ohm on either side of the
/// origin at 60 degrees, the load at `60 - 10^-7` degree: the ray runs
/// into a blinder at about 573 000 ohm, and one part in `10^5` of that
/// further out on the ray that lies `10^-12` degree nearer the blinder.
#[test]
fn the_rounding_of_the_load_angle_is_covered() {
    use crate::calc::distance::{characteristic, TestRay};
    use crate::eval::distance::{on_three_rays, rays, ANGLE_ROUNDING_DEG};
    use crate::model::{BlinderMeasure, Blinders, DistanceSettings, DistanceShape};

    let settings = DistanceSettings {
        shape: DistanceShape::Mho,
        reach: Some(900_000.0),
        offset: Some(0.0),
        mta_deg: Some(60.0),
        blinders: Some(Blinders {
            resistive_reach: Some(0.001),
            angle_deg: Some(60.0),
            measure: BlinderMeasure::Perpendicular,
        }),
        ..Default::default()
    };
    let built = characteristic(&settings, 1.0).expect("a characteristic");
    let theta = 60.0 - 1.0e-7;
    let [at_angle, below, above] = rays(theta, false, 0.0);
    assert_eq!(at_angle, TestRay::as_entered(theta));
    assert_eq!(below, TestRay::as_entered(theta - ANGLE_ROUNDING_DEG));
    assert_eq!(above, TestRay::as_entered(theta + ANGLE_ROUNDING_DEG));
    let reach = |ray: TestRay| built.ray_test(ray).expect("a ray").reach;
    let (alone, nearer) = (reach(at_angle), reach(above));
    assert!(close(alone, 572_957.8), "{alone}");
    assert!(nearer - alone > 5.6 && nearer - alone < 5.8, "{}", nearer - alone);
    // One part in 10^5 of the angle between ray and blinder moves the
    // reach by one part in 10^5: far more than the comparison allows for.
    assert!(nearer > alone * (1.0 + 5.0e-6) && nearer < alone * (1.0 + 2.0e-5), "{alone} {nearer}");
    // A limit between the two reaches: met on the ray at the angle alone,
    // and not met by the test of the three rays.
    let limit = (alone + nearer) / 2.0;
    assert!(built.compare_with_limit(at_angle, limit).unwrap().met);
    let (at_theta, largest) = on_three_rays(&built, theta, limit, false, 0.0).unwrap();
    assert!(at_theta.met);
    assert!((largest - nearer).abs() <= 1.0e-12 * nearer, "{largest} {nearer}");
    assert!(largest > limit);
    // Away from a blinder the three rays give the same reach to the last
    // places: a mho through the origin at its maximum torque angle.
    let plain = DistanceSettings { blinders: None, ..settings };
    let built = characteristic(&plain, 1.0).expect("a characteristic");
    let (at_theta, largest) = on_three_rays(&built, 40.0, 1.0e6, false, 0.0).unwrap();
    assert!((largest - at_theta.reach_compared).abs() <= 1.0e-12 * largest);
    // The rule is written where it belongs.
    let flat = |text: &str| text.split_whitespace().collect::<Vec<_>>().join(" ");
    assert!(flat(include_str!("../../../../docs/architecture.md"))
        .contains("on three rays: the ray at the angle of the limit and the rays `10^-12` degree on either side of it"));
    assert!(flat(include_str!("../../../../docs/calculation-basis.md"))
        .contains("on the ray at that angle and on the two rays 1e-12 degree on either side of it"));
}

// ---------------------------------------------------------------------------
// No default
// ---------------------------------------------------------------------------

/// One entered value that the conversion of a setting or a comparison
/// can read: where it stands in the file, who holds it, and the path by
/// which the engine names it.
#[derive(Debug, Clone)]
struct Entered {
    pointer: String,
    owner: String,
    path: String,
}

/// Every entered scalar below `value`.
fn leaves(value: &Value, pointer: &str, path: &str, owner: &str, list: &mut Vec<Entered>) {
    match value {
        Value::Object(map) => {
            for (key, child) in map {
                let path = if path.is_empty() { key.clone() } else { format!("{path}.{key}") };
                leaves(child, &format!("{pointer}/{key}"), &path, owner, list);
            }
        }
        Value::Array(entries) => {
            for (index, child) in entries.iter().enumerate() {
                leaves(child, &format!("{pointer}/{index}"), &format!("{path}[{index}]"), owner, list);
            }
        }
        Value::Null => {}
        _ => list.push(Entered {
            pointer: pointer.to_string(),
            owner: owner.to_string(),
            path: path.to_string(),
        }),
    }
}

/// For every protective element of a stored project, with its device:
/// the values that these layers can read for it. Its settings, tolerances and delta CT
/// conversion; the base values of its relay and the configuration of the
/// inputs it uses; the CTs and VTs wired to those inputs; the ratings of
/// its trip unit; the capability curves of the resources.
fn setting_inputs(project: &Value) -> Vec<(String, String, Vec<Entered>)> {
    let text = |value: &Value| value.as_str().unwrap_or_default().to_string();
    let nodes = project["nodes"].as_array().cloned().unwrap_or_default();
    let mut curves = Vec::new();
    for (position, node) in nodes.iter().enumerate() {
        if node["component"]["type"] == json!("asyncResource") {
            leaves(
                &node["component"]["capabilityCurve"],
                &format!("/nodes/{position}/component/capabilityCurve"),
                "component.capabilityCurve",
                &text(&node["id"]),
                &mut curves,
            );
        }
    }
    let mut list = Vec::new();
    for (position, node) in nodes.iter().enumerate() {
        let component = &node["component"];
        let device = text(&node["id"]);
        let at = format!("/nodes/{position}/component");
        for (key, elements) in [
            ("/elements", &component["elements"]),
            ("/tripUnit/elements", &component["tripUnit"]["elements"]),
        ] {
            for (index, element_json) in elements.as_array().into_iter().flatten().enumerate() {
                let id = text(&element_json["id"]);
                let mut read = curves.clone();
                for part in ["function", "pickupTolerance", "timeTolerance", "deltaCtConversion"] {
                    let pointer = format!("{at}{key}/{index}/{part}");
                    leaves(&element_json[part], &pointer, part, &id, &mut read);
                }
                for base in ["baseMva", "baseKv", "baseCurrentA"] {
                    let path = format!("component.{base}");
                    leaves(&component[base], &format!("{at}/{base}"), &path, &device, &mut read);
                }
                for rating in ["sensorA", "plugA", "longTimePickupA"] {
                    let path = format!("component.tripUnit.{rating}");
                    let pointer = format!("{at}/tripUnit/{rating}");
                    leaves(&component["tripUnit"][rating], &pointer, &path, &device, &mut read);
                }
                let mut used: Vec<String> = (element_json["currentInputs"].as_array().into_iter())
                    .flatten()
                    .map(text)
                    .collect();
                used.push(text(&element_json["voltageInput"]));
                for (order, input) in component["inputs"].as_array().into_iter().flatten().enumerate() {
                    let input_id = text(&input["id"]);
                    if !used.contains(&input_id) {
                        continue;
                    }
                    leaves(
                        &input["config"],
                        &format!("{at}/inputs/{order}/config"),
                        &format!("component.inputs[{order}].config"),
                        &device,
                        &mut read,
                    );
                    for edge in project["edges"].as_array().into_iter().flatten() {
                        if edge["kind"] != json!("signal") {
                            continue;
                        }
                        let ends = [(&edge["from"], &edge["to"]), (&edge["to"], &edge["from"])];
                        for (here, there) in ends {
                            if text(&here["node"]) != device || text(&here["port"]) != input_id {
                                continue;
                            }
                            let source = text(&there["node"]);
                            let Some(place) = nodes.iter().position(|n| text(&n["id"]) == source) else {
                                continue;
                            };
                            for value in ["primaryA", "secondaryA", "connection", "ratioPrimary", "ratioSecondary"] {
                                leaves(
                                    &nodes[place]["component"][value],
                                    &format!("/nodes/{place}/component/{value}"),
                                    &format!("component.{value}"),
                                    &source,
                                    &mut read,
                                );
                            }
                        }
                    }
                }
                list.push((device.clone(), id, read));
            }
        }
    }
    list
}

/// What a comparison shows: compared to tell whether a value was read.
fn shown(result: &OptionResult) -> Value {
    json!({
        "availability": result.availability,
        "pass": result.pass,
        "margin": result.margin_percent,
        "limit": result.limit,
        "restraint": result.restraint,
        "characteristic": result.characteristic,
        "outcomes": (result.configurations.iter())
            .map(|outcome| json!([outcome.pass, outcome.margin_percent]))
            .collect::<Vec<Value>>(),
    })
}

/// The path without the positions in lists.
fn pattern(path: &str) -> String {
    let mut plain = String::new();
    let mut inside = false;
    for character in path.chars() {
        match character {
            '[' => {
                inside = true;
                plain.push_str("[]");
            }
            ']' => inside = false,
            _ if !inside => plain.push(character),
            _ => {}
        }
    }
    plain
}

/// The values whose absence leaves the verdict of an option as it is and
/// takes the comparison at the voltage of the option away, each with the
/// rule.
const NOT_ASKED_FOR: &[(&str, &str)] = &[
    (
        "function.fullRestraintVoltage",
        "13.1: at full voltage, the default of `study.restraintEvaluation`, the pickup decides; \
         the restraint data are read by the comparison at the voltage of the option alone",
    ),
    ("function.voltageUnit", "13.1: the unit of the full-restraint voltage, as above"),
    ("component.inputs[].config.vtRatio", "13.1: the ratio that converts the full-restraint voltage"),
    ("component.ratioPrimary", "13.1: the VT that converts the full-restraint voltage"),
    ("component.ratioSecondary", "13.1: the VT that converts the full-restraint voltage"),
];

/// The project with the elements that are named and no other element of
/// a relay: the elements of a relay are evaluated one by one and read
/// nothing of each other here. The elements of a trip unit stay
/// together, since one reads the pickup of another (11.2).
fn only_elements(project: &Value, elements: &[String]) -> Value {
    let mut copy = project.clone();
    for node in copy["nodes"].as_array_mut().into_iter().flatten() {
        let component = &mut node["component"];
        if let Some(list) = component["elements"].as_array_mut() {
            list.retain(|entry| elements.iter().any(|id| entry["id"] == json!(id)));
        }
        if let Some(list) = component["tripUnit"]["elements"].as_array_mut() {
            if !list.iter().any(|entry| elements.iter().any(|id| entry["id"] == json!(id))) {
                list.clear();
            }
        }
    }
    copy
}

/// What taking the values out of the cases showed.
#[derive(Default)]
struct TakenOut {
    values: usize,
    t_ok: f64, t_fail: f64, t_fail2: f64, t_rest: f64,
    no_file: usize,
    read: usize,
    not_read: usize,
    /// The values an option asked for, by pattern of their path.
    asked: BTreeSet<String>,
    /// Those of [`NOT_ASKED_FOR`], with the number of options.
    second: std::collections::BTreeMap<String, usize>,
    /// Every other outcome, with the number of options and one of them.
    other: std::collections::BTreeMap<String, (usize, String)>,
}

/// One case of [`no_default_stands_in_for_a_setting`]: every value that
/// an element of the project can read is taken out once, and each option
/// of those elements that was compared is looked at.
fn taken_out_of(name: &str, project: &Value, tally: &mut TakenOut) {
    let within = |inner: &str, outer: &str| {
        inner == outer
            || (inner.strip_prefix(outer)).is_some_and(|rest| rest.starts_with('.') || rest.starts_with('['))
    };
    let Some((_, before)) = found_in(project) else {
        return;
    };
    // Every value once, with the elements that can read it.
    let mut values: std::collections::BTreeMap<String, (Entered, Vec<String>)> = Default::default();
    for (_, element_id, inputs) in setting_inputs(project) {
        let Some(facts) = before.elements.iter().find(|facts| facts.element_id == element_id) else {
            continue;
        };
        let passes = |option: &crate::eval::comparison::OptionCompared| option.result.pass.is_some();
        if !facts.compared.iter().any(passes) {
            continue;
        }
        // A capability curve is read by Option 5b alone.
        let reads_capability =
            (facts.compared.iter()).any(|option| passes(option) && option.result.option == "5b");
        for input in inputs {
            if input.path.starts_with("component.capabilityCurve") && !reads_capability {
                continue;
            }
            let entry = values.entry(input.pointer.clone()).or_insert((input, Vec::new()));
            entry.1.push(element_id.clone());
        }
    }
    for (input, elements) in values.values() {
        let mut copy = project.clone();
        *copy.pointer_mut(&input.pointer).expect("the value") = Value::Null;
        tally.values += 1;
        // The elements that read the value alone, where that is a
        // project the engine reads; else the whole project.
        let t0 = std::time::Instant::now();
        let first = found_in(&only_elements(&copy, elements));
        let dt = t0.elapsed().as_secs_f64();
        if first.is_some() { tally.t_ok += dt } else { tally.t_fail += dt }
        let after = match first {
            Some((_, after)) => after,
            None => match found_in(&copy) {
                Some((_, after)) => after,
                None => {
                    tally.no_file += 1;
                    tally.t_fail2 += t0.elapsed().as_secs_f64() - dt;
                    continue;
                }
            },
        };
        let t1 = std::time::Instant::now();
        let _defer = ();
        for element_id in elements {
            let facts = element(&after, element_id);
            let names = |missing: &crate::result::MissingInput| {
                let (owner, path) = place(&missing.at);
                owner == input.owner && (within(&path, &input.path) || within(&input.path, &path))
            };
            for was in &element(&before, element_id).compared {
                let was = &was.result;
                if was.pass.is_none() {
                    continue;
                }
                let is = compared(facts, &was.option);
                if shown(was) == shown(is) {
                    tally.not_read += 1;
                    continue;
                }
                tally.read += 1;
                let nothing = is.pass.is_none()
                    && is.margin_percent.is_none()
                    && is.configurations.iter().all(|outcome| outcome.pass.is_none());
                let key = pattern(&input.path);
                if is.availability == Availability::MissingInputs && is.missing.iter().any(names) && nothing {
                    tally.asked.insert(key);
                    continue;
                }
                let said = has(facts, D::RestraintDataNotEntered)
                    || facts.all_missing().iter().any(|missing| names(missing) && !missing.required);
                let same_verdict = is.availability == Availability::Available
                    && is.pass == was.pass
                    && is.margin_percent == was.margin_percent
                    && (is.restraint.as_ref())
                        .is_some_and(|restraint| restraint.pass_at_calculated_voltage.is_none());
                if said && same_verdict && NOT_ASKED_FOR.iter().any(|(known, _)| *known == key) {
                    *tally.second.entry(key).or_default() += 1;
                    continue;
                }
                let entry = tally.other.entry(key).or_insert((
                    0,
                    format!(
                        "{name}, {element_id}, option {}: without {} of {} it is {:?} ({}), missing {:?}, on the element {:?}",
                        was.option,
                        input.path,
                        input.owner,
                        is.availability,
                        is.availability_reason,
                        is.missing.iter().map(|m| place(&m.at)).collect::<Vec<_>>(),
                        missing(facts)
                    ),
                ));
                entry.0 += 1;
            }
        }
        tally.t_rest += t1.elapsed().as_secs_f64();
    }
}

/// No default stands in for a value (architecture 19.3, item 3): over
/// all cases, every entered value that the comparison of an option read
/// is taken out, one at a time. The option is then `missingInputs` with
/// a missing input at that value and has no comparison. The one other
/// outcome is that of [`NOT_ASKED_FOR`]: the verdict and the margin of
/// the option are what they were, the comparison at the voltage of the
/// option is gone, and the element says so: by a missing input that is
/// not required, or by `restraint-data-not-entered`.
///
/// Each value is taken out of the project with the elements that can
/// read it; the comparison before is that of the whole project. Some
/// 3500 projects are evaluated; the cases are shared among four threads.
#[test]
fn no_default_stands_in_for_a_setting() {
    let started = std::time::Instant::now();
    let cases = case_projects();
    let parts: Vec<TakenOut> = std::thread::scope(|scope| {
        let workers: Vec<_> = (0..4)
            .map(|worker| {
                let cases = &cases;
                scope.spawn(move || {
                    let mut tally = TakenOut::default();
                    for (name, project) in cases.iter().skip(worker).step_by(4) {
                        taken_out_of(name, project, &mut tally);
                    }
                    tally
                })
            })
            .collect();
        (workers.into_iter()).map(|worker| worker.join().expect("a worker")).collect()
    });
    let mut all = TakenOut::default();
    for part in parts {
        all.values += part.values;
        println!("ZZ ok {:.2} fail {:.2} fail2 {:.2} rest {:.2}", part.t_ok, part.t_fail, part.t_fail2, part.t_rest);
        all.no_file += part.no_file;
        all.read += part.read;
        all.not_read += part.not_read;
        all.asked.extend(part.asked);
        for (key, count) in part.second {
            *all.second.entry(key).or_default() += count;
        }
        for (key, (count, example)) in part.other {
            all.other.entry(key).or_insert((0, example)).0 += count;
        }
    }
    println!(
        "no default: {} values taken out ({} of them leave no file the engine reads); \
         {} comparisons read the value, {} did not; in {:.1} s\nasked for: {:?}\n\
         the verdict unchanged and the comparison at the voltage of the option gone: {:?}",
        all.values,
        all.no_file,
        all.read,
        all.not_read,
        started.elapsed().as_secs_f64(),
        all.asked,
        all.second
    );
    let unexplained: Vec<String> = (all.other.iter())
        .map(|(pattern, (count, example))| format!("{pattern} ({count}): {example}"))
        .collect();
    assert!(unexplained.is_empty(), "read with a value in its place:\n{}", unexplained.join("\n"));
    for (known, rule) in NOT_ASKED_FOR {
        assert!(all.second.contains_key(*known), "{known} is read by no case ({rule})");
    }
    assert!(all.read > 500 && all.asked.len() > 12, "{} {:?}", all.read, all.asked);
}
