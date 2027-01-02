//! The layers of the location (architecture 3 to 7 and 16.3) on altered
//! plants: what may not change a result, what may only take away, and that
//! no diagram, however broken, stops them.
//!
//! Every alteration is drawn from the generator below, which is written
//! here and started from a fixed number: a run is the same on every
//! machine and on every day, and a failure names the case and the step.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::{json, Value};

use super::location::{bus, ct, e51, grid, plant, relay, sync, transformer};
use super::CASES;
use crate::catalog::{DiagnosticCode as D, NotSupportedCode as N};
use crate::configurations::generate;
use crate::eval::{element_facts, ElementFacts, Located};
use crate::model::{Component, Project};
use crate::result::{DeviceKind, MissingKind, SplitOutcome};

// ---------------------------------------------------------------------------
// The generator and the plants
// ---------------------------------------------------------------------------

/// SplitMix64 (Steele, Lea and Flood, 2014): one 64-bit state, a full
/// period, and no dependence on the platform.
pub(super) struct Prng(pub(super) u64);

impl Prng {
    pub(super) fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// A number below `bound`; 0 for a bound of 0.
    pub(super) fn below(&mut self, bound: usize) -> usize {
        if bound == 0 {
            0
        } else {
            (self.next() % bound as u64) as usize
        }
    }

    pub(super) fn shuffle<T>(&mut self, list: &mut [T]) {
        for last in (1..list.len()).rev() {
            list.swap(last, self.below(last + 1));
        }
    }
}

/// The generator gives the sequence of its reference: the first values of
/// SplitMix64 started from 0.
#[test]
fn the_generator_is_the_one_it_says() {
    let mut rng = Prng(0);
    assert_eq!(rng.next(), 0xE220_A839_7B1D_CDAF);
    assert_eq!(rng.next(), 0x6E78_9E6A_A1B9_65F4);
    assert_eq!(rng.next(), 0x06C4_5D18_8009_454F);
}

/// The stored project of every case.
pub(super) fn case_projects() -> Vec<(&'static str, Value)> {
    (CASES.iter())
        .map(|(name, text)| {
            let case: Value = serde_json::from_str(text).unwrap();
            (*name, case["project"].clone())
        })
        .collect()
}

/// What the layers find for a stored project; `None` for a file the engine
/// does not read.
pub(super) fn found_in(project: &Value) -> Option<(Project, Located)> {
    let project = crate::parse_project(&project.to_string()).ok()?;
    let found = element_facts(&project, &generate(&project));
    Some((project, found))
}

pub(super) fn found(project: &Value) -> Located {
    found_in(project).expect("a project the engine reads").1
}

fn list_mut<'a>(project: &'a mut Value, key: &str) -> &'a mut Vec<Value> {
    if !project[key].is_array() {
        project[key] = json!([]);
    }
    project[key].as_array_mut().unwrap()
}

fn text(value: &Value) -> String {
    value.as_str().unwrap_or_default().to_string()
}

fn ids(units: &[crate::result::NodeRef]) -> BTreeSet<String> {
    units.iter().map(|unit| unit.id.clone()).collect()
}

/// The protective elements of a project: those of its relays and of its
/// trip units, in file order, as (device, element).
pub(super) fn protective_elements(project: &Project) -> Vec<(String, String)> {
    let mut list = Vec::new();
    for node in &project.nodes {
        let elements = match &node.component {
            Component::Relay(relay) => relay.elements.as_slice(),
            Component::Breaker(breaker) => match &breaker.trip_unit {
                Some(trip_unit) => trip_unit.elements.as_slice(),
                None => &[],
            },
            _ => &[],
        };
        for element in elements {
            list.push((node.id.clone(), element.id.clone()));
        }
    }
    list
}

pub(super) fn listed(found: &Located) -> Vec<(String, String)> {
    (found.elements.iter())
        .map(|facts| (facts.device_id.clone(), facts.element_id.clone()))
        .collect()
}

// ---------------------------------------------------------------------------
// What changes nothing
// ---------------------------------------------------------------------------

/// The place, the rotation and the size of a symbol, the course of a wire
/// and the notes on the drawing are display only (architecture 3.1): the
/// layers find the same, to the last text.
#[test]
fn moving_the_symbols_changes_nothing() {
    let mut rng = Prng(0x10CA_7104);
    for (name, project) in case_projects() {
        let before = found(&project);
        let mut moved = project.clone();
        for node in list_mut(&mut moved, "nodes") {
            node["x"] = json!(rng.below(4000) as f64 - 2000.0);
            node["y"] = json!(rng.below(4000) as f64 - 2000.0);
            node["rotation"] = json!([0, 90, 180, 270][rng.below(4)]);
            node["notes"] = json!("moved");
            if node["component"]["type"] == "bus" {
                node["size"] = json!(40.0 + rng.below(400) as f64);
            }
        }
        for edge in list_mut(&mut moved, "edges") {
            let points: Vec<Value> = (0..rng.below(4))
                .map(|_| json!({ "x": rng.below(900) as f64, "y": rng.below(900) as f64 }))
                .collect();
            edge["waypoints"] = json!(points);
        }
        moved["annotations"] = json!([]);
        assert!(before == found(&moved), "{name}");
    }
}

/// The ids of nodes and edges are opaque texts (architecture 7, item 4):
/// with every id replaced by another, in another alphabetical order, the
/// layers find the same with the new ids in the places of the old.
#[test]
fn renaming_the_ids_changes_nothing_but_the_ids() {
    let mut rng = Prng(0x1D5);
    for (name, project) in case_projects() {
        let before = format!("{:#?}", found(&project));
        let (renamed, pairs) = with_new_ids(&project, &mut rng);
        let mut after = format!("{:#?}", found(&renamed));
        for (new, old) in &pairs {
            after = after.replace(new.as_str(), old);
        }
        if before != after {
            let line = (before.lines().zip(after.lines())).find(|(a, b)| a != b);
            panic!("{name}: {line:?}");
        }
    }
}

/// The project with a new id for every node and every edge, and the pairs
/// (new id, old id). A new id is a text that occurs nowhere else, and the
/// new ids sort in another order than the old.
fn with_new_ids(project: &Value, rng: &mut Prng) -> (Value, Vec<(String, String)>) {
    let mut renamed = project.clone();
    let mut old: Vec<String> = Vec::new();
    for key in ["nodes", "edges"] {
        for entry in list_mut(&mut renamed, key).iter() {
            let id = text(&entry["id"]);
            if !old.contains(&id) {
                old.push(id);
            }
        }
    }
    let mut numbers: Vec<usize> = (0..old.len()).collect();
    rng.shuffle(&mut numbers);
    let new_of: BTreeMap<String, String> = (old.iter().zip(&numbers))
        .map(|(id, number)| (id.clone(), format!("Q{number:04}Z")))
        .collect();
    let one = |value: &mut Value| {
        if let Some(new) = value.as_str().and_then(|id| new_of.get(id)) {
            *value = json!(new);
        }
    };
    let each = |value: &mut Value| {
        for entry in value.as_array_mut().into_iter().flatten() {
            one(entry);
        }
    };
    // The id of a combination is formed from the ids of its units
    // (architecture 7, item 4).
    let combination = |value: &mut Value| {
        let Some(id) = value.as_str() else { return };
        let (prefix, units) = match id.strip_prefix("out:") {
            Some(units) => ("out:", units),
            None => ("", id),
        };
        let units: Vec<String> = (units.split('+'))
            .map(|unit| {
                new_of
                    .get(unit)
                    .cloned()
                    .unwrap_or_else(|| unit.to_string())
            })
            .collect();
        *value = json!(format!("{prefix}{}", units.join("+")));
    };
    for edge in list_mut(&mut renamed, "edges") {
        one(&mut edge["id"]);
        one(&mut edge["from"]["node"]);
        one(&mut edge["to"]["node"]);
    }
    for node in list_mut(&mut renamed, "nodes") {
        one(&mut node["id"]);
        let component = &mut node["component"];
        if component.get("associatedUnits").is_some() {
            each(&mut component["associatedUnits"]);
        }
        let elements = if component.get("tripUnit").is_some_and(Value::is_object) {
            &mut component["tripUnit"]["elements"]
        } else {
            &mut component["elements"]
        };
        for element in elements.as_array_mut().into_iter().flatten() {
            if element.get("elementOverride").is_some_and(Value::is_object) {
                each(&mut element["elementOverride"]["unitsBehind"]);
            }
            if let Some(simulations) = element.get_mut("simulations") {
                for simulation in simulations.as_array_mut().into_iter().flatten() {
                    if simulation.get("configurationId").is_some() {
                        combination(&mut simulation["configurationId"]);
                    }
                }
            }
        }
    }
    if renamed
        .get("operatingConfigurations")
        .is_some_and(Value::is_object)
    {
        let stored = &mut renamed["operatingConfigurations"];
        for dependence in stored["dependences"].as_array_mut().into_iter().flatten() {
            one(&mut dependence["unit"]);
            each(&mut dependence["runsOnlyWith"]);
        }
        for change in stored["changes"].as_array_mut().into_iter().flatten() {
            each(&mut change["inService"]);
            each(&mut change["outOfService"]);
            for entry in change["realPower"].as_array_mut().into_iter().flatten() {
                one(&mut entry["unit"]);
            }
        }
    }
    let pairs = new_of.into_iter().map(|(old, new)| (new, old)).collect();
    (renamed, pairs)
}

/// What the layers find for an element, without what the rules tie to file
/// order: lists as sets, no message and no name of a configuration, and
/// neither the relay location node nor the path to the grid, which are the
/// first among equals in file order (architecture 5.3 and 5.5).
fn order_free(found: &Located) -> BTreeMap<String, Vec<String>> {
    fn set(list: &[String]) -> String {
        let sorted: BTreeSet<&String> = list.iter().collect();
        format!("{sorted:?}")
    }
    fn diagnostics(list: &[crate::result::Diagnostic]) -> String {
        let lines: BTreeSet<String> = (list.iter())
            .map(|d| {
                let related: BTreeSet<String> =
                    d.related.iter().map(|at| format!("{at:?}")).collect();
                format!(
                    "{:?} {:?} at {:?} with {related:?}",
                    d.severity, d.code, d.at
                )
            })
            .collect();
        format!("{lines:#?}")
    }
    let mut forms = BTreeMap::new();
    for facts in &found.elements {
        let mut lines = vec![
            format!("enabled {} type {:?}", facts.enabled, facts.function),
            format!(
                "application {:?} derived {:?}",
                facts.application, facts.derived_application
            ),
            format!("B {:?}", ids(&facts.units_behind)),
            format!("units in effect {:?}", ids(&facts.units_in_effect)),
            format!("R {:?}", ids(&facts.relevant_units)),
            format!(
                "units of the calculation {:?}",
                ids(&facts.calculation_units)
            ),
            format!("G {:?}", ids(&facts.calculation_gsus)),
            format!("UATs {:?}", ids(&facts.uats)),
            format!("reactive devices {:?}", ids(&facts.reactive_devices)),
            format!("above the bound {}", facts.above_bound),
        ];
        if let Some(derivation) = &facts.derivation {
            lines.push(format!(
                "split {:?} class {:?} row {:?} type {:?} simulation at {:?}",
                derivation.split,
                derivation.location_class,
                derivation.application_rule,
                derivation.generation_type,
                derivation.simulation_location
            ));
            lines.push(format!("cut {}", set(&derivation.cut_device_ids)));
            lines.push(format!("behind {}", set(&derivation.behind_node_ids)));
            lines.push(format!("grids {}", set(&derivation.grid_node_ids)));
            lines.push(format!("Z {}", set(&derivation.zone_unit_ids)));
        }
        let configurations: BTreeSet<String> = (facts.configurations.iter())
            .map(|configuration| {
                // Of the combinations a configuration stands for, the
                // first in the order of the states gives the entry that
                // is named (architecture 7, item 8): the value and its
                // reference are compared, not which entry held them.
                let power: BTreeSet<String> = (configuration.real_power.iter())
                    .map(|power| {
                        let entered = (power.entered.as_ref())
                            .map(|entered| (entered.mw, entered.reference.as_str()));
                        format!("{} {:?} {entered:?}", power.unit.id, power.basis_mw)
                    })
                    .collect();
                format!(
                    "{:?} for {} with {power:?}",
                    ids(&configuration.summary.in_service),
                    1 + configuration.summary.also_stands_for.len()
                )
            })
            .collect();
        lines.push(format!("configurations {configurations:#?}"));
        // Within one code the reasons stand in the file order of their
        // units (architecture 16.3).
        let mut reasons: Vec<String> = (facts.not_supported.iter())
            .map(|reason| {
                format!(
                    "{:?} lifted {} {}",
                    reason.code,
                    reason.lifted,
                    set(&reason.related)
                )
            })
            .collect();
        reasons.sort();
        lines.push(format!("not supported {reasons:?}"));
        let missing: BTreeSet<String> = (facts.missing.iter())
            .map(|missing| format!("{:?} {:?}", missing.at, missing.kind))
            .collect();
        lines.push(format!("missing {missing:#?}"));
        lines.push(format!("diagnostics {}", diagnostics(&facts.diagnostics)));
        // The options (architecture 8 to 10.1): every number as printed,
        // the configurations by their units in service.
        let printed = |quantity: &Option<crate::result::Quantity>| {
            quantity.as_ref().map(|quantity| quantity.text.clone())
        };
        let criterion = |load: &Option<crate::result::LoadPoint>| {
            load.as_ref().map(|load| {
                format!(
                    "{} {} {} {}",
                    load.p_mw.text, load.q_mvar.text, load.s_mva.text, load.angle_deg.text
                )
            })
        };
        for option in &facts.options {
            let result = &option.result;
            let outcomes: BTreeSet<String> = (result.configurations.iter())
                .map(|outcome| {
                    format!(
                        "{} calculated {} voltage {:?} {:?} criterion {:?} limit {:?}",
                        set(&outcome.in_service_behind),
                        outcome.calculated,
                        printed(&outcome.voltage_kv),
                        printed(&outcome.voltage_pu),
                        criterion(&outcome.load),
                        printed(&outcome.limit)
                    )
                })
                .collect();
            let rows: Vec<&str> = result.rows.iter().map(|row| row.option.as_str()).collect();
            let missing: BTreeSet<String> = (result.missing.iter())
                .map(|missing| format!("{:?} {:?}", missing.at, missing.kind))
                .collect();
            let once = (result.limit.as_ref()).map(|limit| printed(&limit.primary));
            let voltage = (result.voltage.as_ref()).map(|voltage| printed(&voltage.voltage_kv));
            lines.push(format!(
                "option {} rows {rows:?} {:?} entered criterion {} once {once:?} at {voltage:?} \
                 with {:?} missing {missing:?} outcomes {outcomes:#?}",
                result.option,
                result.availability,
                result.entered_criterion,
                criterion(&result.load)
            ));
        }
        let option_missing: BTreeSet<String> = (facts.option_missing.iter())
            .map(|missing| {
                format!(
                    "{:?} {:?} for {} required {}",
                    missing.at,
                    missing.kind,
                    set(&missing.needed_by),
                    missing.required
                )
            })
            .collect();
        lines.push(format!("missing of the options {option_missing:#?}"));
        lines.push(format!(
            "diagnostics of the options {}",
            diagnostics(&facts.option_diagnostics)
        ));
        let uats: BTreeSet<String> = (facts.uat_uses.iter())
            .map(|uat| {
                format!(
                    "{} {:?} {:?} {:?}",
                    uat.transformer.id,
                    uat.measurement,
                    printed(&uat.rated_current),
                    printed(&uat.measured_current)
                )
            })
            .collect();
        lines.push(format!("UAT uses {uats:?}"));
        forms.insert(format!("{} / {}", facts.device_id, facts.element_id), lines);
    }
    forms.insert("study".to_string(), vec![diagnostics(&found.diagnostics)]);
    forms
}

/// A stored `configurationId` names a combination by the ids of its units
/// in service in file order (architecture 7, item 8). After the nodes are
/// put in another order the combination has another id, and a stored one
/// is written anew: the same units, in the new order. (Left as stored it
/// names no combination, and the entry is reported as not usable.)
fn in_the_new_order(project: &mut Value) {
    fn rewrite(value: &mut Value, order: &[String]) {
        match value {
            Value::Object(map) => {
                for (key, child) in map.iter_mut() {
                    match child.as_str() {
                        Some(id) if key == "configurationId" => {
                            let mut units: Vec<&str> = id.split('+').collect();
                            units.sort_by_key(|unit| order.iter().position(|other| other == unit));
                            *child = json!(units.join("+"));
                        }
                        _ => rewrite(child, order),
                    }
                }
            }
            Value::Array(entries) => entries.iter_mut().for_each(|entry| rewrite(entry, order)),
            _ => {}
        }
    }
    let order: Vec<String> = (project["nodes"].as_array().into_iter().flatten())
        .map(|node| text(&node["id"]))
        .collect();
    rewrite(project, &order);
}

/// The order of the nodes and of the edges in the file, and which end of
/// an edge is written first, decide nothing but the order of lists and the
/// first among equals (architecture 5.3: the file order of electrical
/// nodes). The options are compared with every number as printed and
/// their configurations by the units in service (architecture 8 to 10.1).
#[test]
fn reordering_nodes_and_edges_changes_only_the_order() {
    let mut rng = Prng(0x0DE5);
    for (name, project) in case_projects() {
        let before = order_free(&found(&project));
        for round in 0..3 {
            let mut reordered = project.clone();
            rng.shuffle(list_mut(&mut reordered, "nodes"));
            rng.shuffle(list_mut(&mut reordered, "edges"));
            for edge in list_mut(&mut reordered, "edges") {
                if rng.below(2) == 1 {
                    let from = edge["from"].take();
                    edge["from"] = edge["to"].take();
                    edge["to"] = from;
                }
            }
            in_the_new_order(&mut reordered);
            let after = order_free(&found(&reordered));
            assert_eq!(
                before.keys().collect::<Vec<_>>(),
                after.keys().collect::<Vec<_>>(),
                "{name}"
            );
            for (key, lines) in &before {
                assert_eq!(Some(lines), after.get(key), "{name}, round {round}: {key}");
            }
        }
    }
}

// ---------------------------------------------------------------------------
// What can only take away
// ---------------------------------------------------------------------------

/// True when the tool has a *behind* for the element (architecture 5.3):
/// the cut splits, or the element is evaluated without a split.
fn has_behind(facts: &ElementFacts) -> bool {
    let Some(derivation) = &facts.derivation else {
        return false;
    };
    match derivation.split {
        Some(SplitOutcome::Split) => true,
        Some(SplitOutcome::BothSidesReachGrid) => facts
            .not_supported
            .iter()
            .all(|reason| reason.code != N::ParallelPaths),
        _ => false,
    }
}

/// Opening a switching device never adds a unit behind an element that had
/// a *behind* before (architecture 5.4, item 1: a breaker drawn open
/// conducts nothing, and *behind* is found by what conducts). Every
/// breaker of every case is opened in turn, and a breaker drawn open is
/// put into power edges drawn from each case.
///
/// The one element the sentence does not hold for is stated with it: an
/// element that was not supported for `parallel-paths` had no *behind* of
/// the tool's own, and with the other path opened its cut splits and its
/// units are found.
#[test]
fn opening_a_device_never_adds_a_unit_behind() {
    const EDGES_OF_A_CASE: usize = 8;
    let mut rng = Prng(0x0BE4);
    let (mut opened, mut compared, mut smaller, mut found_for_the_first_time) = (0, 0, 0, 0);
    for (name, project) in case_projects() {
        let before = found(&project);
        let mut alterations: Vec<(String, Value)> = Vec::new();
        for (position, node) in project["nodes"].as_array().unwrap().iter().enumerate() {
            if node["component"]["type"] == "breaker"
                && node["component"]["normallyOpen"] != json!(true)
            {
                let mut altered = project.clone();
                altered["nodes"][position]["component"]["normallyOpen"] = json!(true);
                alterations.push((text(&node["id"]), altered));
            }
        }
        let power: Vec<usize> = (project["edges"].as_array().unwrap().iter().enumerate())
            .filter(|(_, edge)| edge["kind"] == "power")
            .map(|(position, _)| position)
            .collect();
        for _ in 0..EDGES_OF_A_CASE.min(power.len()) {
            let position = power[rng.below(power.len())];
            let mut altered = project.clone();
            let far = altered["edges"][position]["to"].take();
            altered["edges"][position]["to"] = json!({ "node": "opened", "port": "a" });
            list_mut(&mut altered, "edges").push(json!({ "id": "opened-b", "kind": "power",
                "from": { "node": "opened", "port": "b" }, "to": far }));
            list_mut(&mut altered, "nodes").push(json!({ "id": "opened", "name": "OPENED",
                "component": { "type": "breaker", "normallyOpen": true } }));
            alterations.push((
                format!("edge {}", text(&project["edges"][position]["id"])),
                altered,
            ));
        }
        for (device, altered) in alterations {
            let after = found(&altered);
            opened += 1;
            assert_eq!(listed(&before), listed(&after), "{name}");
            for (was, is) in before.elements.iter().zip(&after.elements) {
                let (units_before, units_after) = (ids(&was.units_behind), ids(&is.units_behind));
                if has_behind(was) {
                    compared += 1;
                    assert!(
                        units_after.is_subset(&units_before),
                        "{name}: {} gains {:?} with {device} opened",
                        was.element_id,
                        units_after.difference(&units_before).collect::<Vec<_>>(),
                    );
                    if units_after.len() < units_before.len() {
                        smaller += 1;
                    }
                } else if !units_after.is_empty() {
                    // Nothing was behind for want of a *behind*.
                    assert!(units_before.is_empty(), "{name}: {}", was.element_id);
                    assert!(
                        was.not_supported
                            .iter()
                            .any(|reason| reason.code == N::ParallelPaths),
                        "{name}: {} with {device} opened",
                        was.element_id
                    );
                    found_for_the_first_time += 1;
                }
            }
        }
    }
    println!(
        "devices opened {opened}, elements compared {compared}, with fewer units behind {smaller}, \
         with units found once the other path was open {found_for_the_first_time}"
    );
    assert!(
        opened > 600 && compared > 1500 && smaller > 300,
        "too little was compared"
    );
    assert!(found_for_the_first_time > 0, "the exception is not reached");
}

/// An element whose CT is taken out of the file stays in the output and is
/// reported as the rules say: the wire that named the CT is an
/// `edge-dangling` of the element (architecture 3.3 and 18), and an input
/// left without a CT is a missing connection at that input, with no cut,
/// no class and no application (architecture 5.1, item 2).
#[test]
fn an_element_whose_ct_is_removed_is_still_reported() {
    let mut rng = Prng(0xC7);
    let (mut removed, mut without_input) = (0, 0);
    for (name, project) in case_projects() {
        let before = found(&project);
        for (position, was) in before.elements.iter().enumerate() {
            let Some(derivation) = &was.derivation else {
                continue;
            };
            if was.device_kind != DeviceKind::Relay || derivation.cut_device_ids.is_empty() {
                continue;
            }
            let ct = &derivation.cut_device_ids[rng.below(derivation.cut_device_ids.len())];
            let mut altered = project.clone();
            list_mut(&mut altered, "nodes").retain(|node| node["id"] != json!(ct));
            let after = found(&altered);
            removed += 1;
            // Every element is still listed, in the same order.
            assert_eq!(listed(&before), listed(&after), "{name}: {ct}");
            let is = &after.elements[position];
            let what = format!("{name}: {} without {ct}", was.element_id);
            assert!(
                is.diagnostics.iter().any(|d| d.code == D::EdgeDangling),
                "{what}"
            );
            let found_now = is.derivation.as_ref().expect("an enabled element");
            let left: Vec<&String> = derivation
                .cut_device_ids
                .iter()
                .filter(|id| *id != ct)
                .collect();
            assert_eq!(
                found_now.cut_device_ids.iter().collect::<Vec<_>>(),
                left,
                "{what}"
            );
            let emptied: Vec<usize> = (derivation.current_inputs.iter())
                .filter(|input| input.sources.iter().all(|source| &source.id == ct))
                .map(|input| {
                    let inputs = (project["nodes"].as_array().unwrap().iter())
                        .find(|node| node["id"] == json!(was.device_id))
                        .and_then(|node| node["component"]["inputs"].as_array())
                        .unwrap();
                    inputs
                        .iter()
                        .position(|entry| entry["id"] == json!(input.input_id))
                        .unwrap()
                })
                .collect();
            if emptied.is_empty() {
                continue;
            }
            without_input += 1;
            for input in emptied {
                let path = format!("component.inputs[{input}]");
                assert!(
                    is.missing
                        .iter()
                        .any(|missing| missing.kind == MissingKind::Connection
                            && missing.at.node_id.as_deref() == Some(was.device_id.as_str())
                            && missing.at.path == path),
                    "{what}: {:?}",
                    is.missing
                );
            }
            assert_eq!(
                (
                    found_now.split,
                    found_now.location_class,
                    found_now.application_rule
                ),
                (None, None, None),
                "{what}"
            );
            assert!(
                is.derived_application.is_none() && is.units_behind.is_empty(),
                "{what}"
            );
            assert!(
                is.not_supported.iter().all(|r| r.code != N::ParallelPaths),
                "{what}"
            );
            // No configuration is formed, unless an applied override names
            // the units of the criterion (architecture 16.4).
            assert!(
                is.configurations.is_empty() || is.determined.units.is_some(),
                "{what}"
            );
        }
    }
    println!("CTs removed {removed}, of them the only CT of an input {without_input}");
    assert!(removed > 250 && without_input > 200);
}

// ---------------------------------------------------------------------------
// Totality
// ---------------------------------------------------------------------------

/// The ends of the edges of a kind, as (node, port).
fn ends(project: &Value, kind: &str) -> Vec<(String, String)> {
    let mut list = Vec::new();
    for edge in project["edges"].as_array().into_iter().flatten() {
        if edge["kind"] == json!(kind) {
            for end in ["from", "to"] {
                list.push((text(&edge[end]["node"]), text(&edge[end]["port"])));
            }
        }
    }
    list
}

fn positions_of(project: &Value, types: &[&str]) -> Vec<usize> {
    (project["nodes"]
        .as_array()
        .into_iter()
        .flatten()
        .enumerate())
    .filter(|(_, node)| {
        types
            .iter()
            .any(|kind| node["component"]["type"] == json!(kind))
    })
    .map(|(position, _)| position)
    .collect()
}

const ALTERATIONS: [&str; 24] = [
    "an edge to a node that does not exist",
    "an edge to a port that does not exist",
    "an edge from a terminal to itself",
    "an edge between two ports of one component",
    "two components with one id",
    "two edges with one id",
    "a loop",
    "one node left",
    "no node left",
    "no edge left",
    "a transformer port left open",
    "a relay without inputs",
    "a relay without elements",
    "an element that names other inputs",
    "a node removed",
    "an edge removed",
    "the kind of an edge changed",
    "every breaker drawn open",
    "another transformer role",
    "two signal wires exchanged",
    "a terminal on the neutral of a unit",
    "the component of another node",
    "an override of whatever kind",
    "dependences between whatever nodes",
];

/// One structural alteration of a stored project.
fn alter(project: &mut Value, kind: usize, rng: &mut Prng) {
    let node_count = project["nodes"].as_array().map_or(0, Vec::len);
    let edge_count = project["edges"].as_array().map_or(0, Vec::len);
    let node_id = |project: &Value, position: usize| text(&project["nodes"][position]["id"]);
    let end = ["from", "to"][rng.below(2)];
    match kind {
        0 if edge_count > 0 => {
            project["edges"][rng.below(edge_count)][end]["node"] = json!("nowhere");
        }
        1 if edge_count > 0 => {
            project["edges"][rng.below(edge_count)][end]["port"] = json!("zz");
        }
        2 if edge_count > 0 => {
            let edge = &mut project["edges"][rng.below(edge_count)];
            edge["to"] = edge["from"].clone();
        }
        3 if edge_count > 0 => {
            let edge = &mut project["edges"][rng.below(edge_count)];
            edge["to"]["node"] = edge["from"]["node"].clone();
        }
        4 if node_count > 1 => {
            let id = node_id(project, rng.below(node_count));
            project["nodes"][rng.below(node_count)]["id"] = json!(id);
        }
        5 if edge_count > 1 => {
            let id = project["edges"][rng.below(edge_count)]["id"].clone();
            project["edges"][rng.below(edge_count)]["id"] = id;
        }
        6 => {
            let power = ends(project, "power");
            if power.len() > 1 {
                let (a, b) = (
                    &power[rng.below(power.len())],
                    &power[rng.below(power.len())],
                );
                let edge = json!({ "id": format!("loop{}", rng.below(1000)), "kind": "power",
                    "from": { "node": a.0, "port": a.1 }, "to": { "node": b.0, "port": b.1 } });
                list_mut(project, "edges").push(edge);
            }
        }
        7 if node_count > 0 => {
            let kept = project["nodes"][rng.below(node_count)].clone();
            project["nodes"] = json!([kept]);
            if rng.below(2) == 1 {
                project["edges"] = json!([]);
            }
        }
        8 => {
            project["nodes"] = json!([]);
            if rng.below(2) == 1 {
                project["edges"] = json!([]);
            }
        }
        9 => project["edges"] = json!([]),
        10 => {
            let transformers = positions_of(project, &["transformer2W", "transformer3W"]);
            if !transformers.is_empty() {
                let id = node_id(project, transformers[rng.below(transformers.len())]);
                let port = ["hv", "lv", "w1", "w2", "w3"][rng.below(5)];
                list_mut(project, "edges").retain(|edge| {
                    !["from", "to"].iter().any(|end| {
                        edge[*end]["node"] == json!(id) && edge[*end]["port"] == json!(port)
                    })
                });
            }
        }
        11..=13 => {
            let relays = positions_of(project, &["relay"]);
            if !relays.is_empty() {
                let component = &mut project["nodes"][relays[rng.below(relays.len())]]["component"];
                match kind {
                    11 => component["inputs"] = json!([]),
                    12 => component["elements"] = json!([]),
                    _ => {
                        for element in component["elements"].as_array_mut().into_iter().flatten() {
                            match rng.below(4) {
                                0 => element["currentInputs"] = json!([]),
                                1 => element["currentInputs"] = json!(["zz"]),
                                2 => {
                                    let named = element["currentInputs"].clone();
                                    let mut twice = named.as_array().cloned().unwrap_or_default();
                                    twice.extend(named.as_array().cloned().unwrap_or_default());
                                    element["currentInputs"] = json!(twice);
                                }
                                _ => {
                                    let first = element["currentInputs"][0].clone();
                                    element["voltageInput"] = first;
                                }
                            }
                        }
                    }
                }
            }
        }
        14 if node_count > 0 => {
            list_mut(project, "nodes").remove(rng.below(node_count));
        }
        15 if edge_count > 0 => {
            list_mut(project, "edges").remove(rng.below(edge_count));
        }
        16 if edge_count > 0 => {
            let edge = &mut project["edges"][rng.below(edge_count)];
            edge["kind"] = if edge["kind"] == "power" {
                json!("signal")
            } else {
                json!("power")
            };
        }
        17 => {
            for position in positions_of(project, &["breaker"]) {
                project["nodes"][position]["component"]["normallyOpen"] = json!(true);
            }
        }
        18 => {
            let transformers = positions_of(project, &["transformer2W", "transformer3W"]);
            if !transformers.is_empty() {
                let component =
                    &mut project["nodes"][transformers[rng.below(transformers.len())]]["component"];
                match rng.below(6) {
                    0 => {
                        if let Some(fields) = component.as_object_mut() {
                            fields.remove("role");
                        }
                    }
                    role => {
                        component["role"] = json!(
                            ["gsu", "uat", "collector", "interconnection", "other"][role - 1]
                        );
                    }
                }
            }
        }
        19 => {
            let signals: Vec<usize> = (project["edges"]
                .as_array()
                .into_iter()
                .flatten()
                .enumerate())
            .filter(|(_, edge)| edge["kind"] == "signal")
            .map(|(position, _)| position)
            .collect();
            if signals.len() > 1 {
                let (a, b) = (
                    signals[rng.below(signals.len())],
                    signals[rng.below(signals.len())],
                );
                let from = project["edges"][a]["from"].clone();
                project["edges"][a]["from"] = project["edges"][b]["to"].clone();
                project["edges"][b]["to"] = from;
            }
        }
        20 => {
            let units = positions_of(project, &["syncGenerator", "asyncResource"]);
            let power = ends(project, "power");
            if !units.is_empty() && !power.is_empty() {
                let unit = node_id(project, units[rng.below(units.len())]);
                let other = &power[rng.below(power.len())];
                let edge = json!({ "id": format!("n{}", rng.below(1000)), "kind": "power",
                    "from": { "node": unit, "port": "n" }, "to": { "node": other.0, "port": other.1 } });
                list_mut(project, "edges").push(edge);
            }
        }
        21 if node_count > 1 => {
            let component = project["nodes"][rng.below(node_count)]["component"].clone();
            project["nodes"][rng.below(node_count)]["component"] = component;
        }
        22 => {
            let devices = positions_of(project, &["relay", "breaker"]);
            if !devices.is_empty() && node_count > 0 {
                let unit = node_id(project, rng.below(node_count));
                let kind = ["calculation", "notSubject", "ownEvaluation", "zz"][rng.below(4)];
                let application = [
                    "syncGenerator",
                    "gsuSync",
                    "gsuAsync",
                    "uat",
                    "interconnectionSync",
                    "interconnectionHybrid",
                ][rng.below(6)];
                let option =
                    ["1a", "2b", "5b", "8a", "13a", "13b", "15a", "17", "99"][rng.below(9)];
                let entered = json!({
                    "kind": kind,
                    "application": application,
                    "option": option,
                    "unitsBehind": [unit, "nowhere", unit],
                    "voltageKv": 13.8,
                    "load": { "criterionMw": 10.0, "criterionMvar": 5.0 },
                    "statementType": "transmissionLine",
                    "reason": "r", "reference": "x", "by": "A. Reviewer", "date": "2026-01-01"
                });
                let mut entered = entered;
                if let Some(fields) = entered.as_object_mut() {
                    for key in [
                        "application",
                        "option",
                        "unitsBehind",
                        "voltageKv",
                        "load",
                        "reference",
                    ] {
                        if rng.below(2) == 1 {
                            fields.remove(key);
                        }
                    }
                }
                let component =
                    &mut project["nodes"][devices[rng.below(devices.len())]]["component"];
                let elements = if component.get("tripUnit").is_some_and(Value::is_object) {
                    &mut component["tripUnit"]["elements"]
                } else {
                    &mut component["elements"]
                };
                for element in elements.as_array_mut().into_iter().flatten() {
                    element["elementOverride"] = entered.clone();
                }
            }
        }
        23 if node_count > 0 => {
            let dependences: Vec<Value> = (0..1 + rng.below(4))
                .map(|_| {
                    let others: Vec<String> = (0..rng.below(3))
                        .map(|_| node_id(project, rng.below(node_count)))
                        .collect();
                    json!({ "unit": node_id(project, rng.below(node_count)), "runsOnlyWith": others })
                })
                .collect();
            let changes = json!([{ "inService": [node_id(project, rng.below(node_count))],
                "outOfService": [node_id(project, rng.below(node_count))], "evaluated": false }]);
            project["operatingConfigurations"] =
                json!({ "dependences": dependences, "changes": changes });
        }
        _ => {}
    }
}

/// No diagram stops the layers: a few thousand structural alterations of
/// the case projects, one to three at a time, each give one entry for
/// every protective element of the altered project, and the same again on
/// a second run. A panic or a search that does not end fails the test; the
/// time taken is printed.
#[test]
fn no_alteration_of_a_plant_stops_the_layers() {
    const ROUNDS: usize = 36;
    let started = std::time::Instant::now();
    let mut rng = Prng(0x707A_1177);
    let (mut read, mut not_read, mut elements) = (0, 0, 0);
    let mut applied = [0usize; ALTERATIONS.len()];
    for (name, project) in case_projects() {
        for round in 0..ROUNDS {
            let mut altered = project.clone();
            let mut steps = Vec::new();
            for _ in 0..1 + rng.below(3) {
                // Every kind in turn, so that each is applied to every
                // case; the further steps of a round are drawn.
                let kind = if steps.is_empty() {
                    round % ALTERATIONS.len()
                } else {
                    rng.below(ALTERATIONS.len())
                };
                alter(&mut altered, kind, &mut rng);
                applied[kind] += 1;
                steps.push(ALTERATIONS[kind]);
            }
            let Some((parsed, found)) = found_in(&altered) else {
                not_read += 1;
                continue;
            };
            read += 1;
            elements += found.elements.len();
            assert_eq!(
                protective_elements(&parsed),
                listed(&found),
                "{name}: {steps:?}"
            );
            for facts in &found.elements {
                assert_eq!(
                    facts.enabled,
                    facts.derivation.is_some(),
                    "{name}: {steps:?}"
                );
            }
            if round % 6 == 0 {
                assert!(
                    found == element_facts(&parsed, &generate(&parsed)),
                    "{name}: {steps:?}: a second run differs"
                );
            }
        }
    }
    println!(
        "alterations: {read} projects located with {elements} elements, {not_read} not read, in {:.1} s",
        started.elapsed().as_secs_f64()
    );
    assert_eq!(read + not_read, CASES.len() * ROUNDS);
    assert!(
        read > 2500,
        "{read} of {} projects were read",
        read + not_read
    );
    assert!(
        applied.iter().all(|count| *count >= CASES.len()),
        "{applied:?}"
    );
}

/// The smallest diagrams: nothing, one symbol of every kind alone, and a
/// relay whose wires lead nowhere.
#[test]
fn the_smallest_diagrams() {
    // Nothing: no element, and nothing to report (`no-grid-node` is for a
    // project that has protective elements, architecture 18).
    let empty = found(&json!({ "schemaVersion": 2 }));
    assert!(empty.elements.is_empty() && empty.diagnostics.is_empty());
    // A relay alone: its elements are listed, each with the input it lacks,
    // and the project has no grid symbol.
    let lone = found(&plant(vec![relay("a", &["i"], vec![e51("e", &["i"])])], ""));
    assert_eq!(lone.elements.len(), 1);
    assert_eq!(lone.elements[0].missing.len(), 1);
    assert_eq!(lone.elements[0].missing[0].kind, MissingKind::Connection);
    assert_eq!(
        lone.diagnostics.iter().map(|d| d.code).collect::<Vec<_>>(),
        vec![D::NoGridNode]
    );
    let alone = [
        grid("a"),
        bus("a"),
        sync("a"),
        ct("a"),
        transformer("a", "gsu"),
        transformer("a", ""),
        relay("a", &["i", "v"], vec![e51("e", &["i"])]),
        relay("a", &[], vec![e51("e", &["i"]), e51("f", &[])]),
    ];
    for symbol in alone {
        let project = plant(
            vec![symbol.clone()],
            "a.t-a.t a.s~a.i a.a-a.b nowhere.t-a.zz",
        );
        let (parsed, found) = found_in(&project).unwrap();
        assert_eq!(protective_elements(&parsed), listed(&found), "{symbol}");
        let project = plant(vec![symbol.clone()], "");
        let (parsed, found) = found_in(&project).unwrap();
        assert_eq!(protective_elements(&parsed), listed(&found), "{symbol}");
    }
}

// ---------------------------------------------------------------------------
// Time
// ---------------------------------------------------------------------------

/// A plant at the bounds of architecture 7: eight synchronous units, the
/// most a group holds, on one generator bus behind one GSU, each behind
/// its own CT, with an element at every unit, one toward the transformer
/// and one on its high side. `dependent`: the last unit runs only with one
/// of the others, which makes the eight one group of 254 states; without
/// it they are eight groups and 255 combinations with a unit in service,
/// 256 with the one in which none is.
pub(super) fn plant_at_the_bounds(dependent: bool) -> Value {
    let mut nodes = vec![
        grid("grid"),
        ct("cth"),
        transformer("t1", "gsu"),
        ct("ctt"),
        bus("bg"),
    ];
    let mut wires =
        String::from("grid.t-cth.a cth.b-t1.hv t1.lv-ctt.a ctt.b-bg.p0 cth.s~r.h ctt.s~r.t");
    let mut inputs = vec!["h".to_string(), "t".to_string()];
    let mut elements = vec![e51("eh", &["h"]), e51("et", &["t"])];
    for unit in 1..=8 {
        nodes.push(ct(&format!("ct{unit}")));
        nodes.push(sync(&format!("g{unit}")));
        wires.push_str(&format!(
            " bg.p{unit}-ct{unit}.a ct{unit}.b-g{unit}.t ct{unit}.s~r.i{unit}"
        ));
        inputs.push(format!("i{unit}"));
        elements.push(e51(&format!("e{unit}"), &[&format!("i{unit}")]));
    }
    let inputs: Vec<&str> = inputs.iter().map(String::as_str).collect();
    nodes.push(relay("r", &inputs, elements));
    let mut project = plant(nodes, &wires);
    if dependent {
        project["operatingConfigurations"] = json!({ "dependences": [{ "unit": "g8",
            "runsOnlyWith": ["g1", "g2", "g3", "g4", "g5", "g6", "g7"] }] });
    }
    project
}

/// The time the layers take, printed (`cargo test -- --nocapture`): on the
/// largest case and on plants at the bounds of the operating
/// configurations. The limit asserted is a guard against a search that
/// grows with the square of the combinations, far above the times seen.
#[test]
fn the_time_the_layers_take() {
    // The largest case: the most nodes, then the most edges.
    let count = |project: &Value, key: &str| project[key].as_array().map_or(0, Vec::len);
    let (largest_name, largest) = (case_projects().into_iter())
        .max_by_key(|(_, project)| (count(project, "nodes"), count(project, "edges")))
        .expect("a case");
    // The elements toward the transformer and on its high side have the
    // eight units behind them: every combination with a unit in service.
    // An element at one unit has the eight among its relevant units, for
    // the calculated voltage, and is evaluated in the combinations with
    // its own unit in service (architecture 7, items 7 and 8): 2^7, and
    // one fewer for the unit that does not run alone.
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
        let started = std::time::Instant::now();
        let generated = generate(&project);
        let generating = started.elapsed();
        const RUNS: u32 = 5;
        let started = std::time::Instant::now();
        let mut found = Located::default();
        for _ in 0..RUNS {
            found = element_facts(&project, &generated);
        }
        let locating = started.elapsed() / RUNS;
        let formed: usize = found
            .elements
            .iter()
            .map(|facts| facts.configurations.len())
            .sum();
        println!(
            "{name}: {} nodes, {} edges, {} elements, {formed} configurations of elements; \
             generate {:.2} ms, element_facts {:.2} ms",
            project.nodes.len(),
            project.edges.len(),
            found.elements.len(),
            generating.as_secs_f64() * 1000.0,
            locating.as_secs_f64() * 1000.0
        );
        if let Some((all, at_a_unit, at_the_last)) = configurations {
            for facts in &found.elements {
                let expected = match facts.element_id.as_str() {
                    "eh" | "et" => all,
                    "e8" => at_the_last,
                    _ => at_a_unit,
                };
                assert_eq!(
                    facts.configurations.len(),
                    expected,
                    "{name}: {}",
                    facts.element_id
                );
                assert_eq!(
                    facts.relevant_units.len(),
                    8,
                    "{name}: {}",
                    facts.element_id
                );
                assert!(!facts.above_bound && facts.diagnostics.is_empty());
            }
        }
        assert!(locating.as_secs_f64() < 5.0, "{name}: {locating:?}");
    }
}
