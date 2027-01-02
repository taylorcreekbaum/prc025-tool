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
