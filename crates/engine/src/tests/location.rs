//! The layers from the diagram to the application of an element
//! (architecture 3 to 7 and 16.3), on plants built here from the smallest
//! diagram that shows a rule: every row of the table of section 6, every
//! class of section 5.5, and every diagnostic and every "not supported"
//! reason these layers raise, each raised by one plant and absent from one
//! that comes close.

use serde_json::{json, Value};

use crate::catalog::{DiagnosticCode as D, NotSupportedCode as N};
use crate::configurations::generate;
use crate::eval::{element_facts, ElementFacts, Located};
use crate::model::{Application as A, Project, SimulationLocation};
use crate::result::{LocationClass as C, RefTarget, Severity, SplitOutcome as S};

// ---------------------------------------------------------------------------
// Plants
// ---------------------------------------------------------------------------

/// A node of a plant; its name is its id in capitals.
pub(super) fn node(id: &str, component: Value) -> Value {
    json!({ "id": id, "name": id.to_uppercase(), "component": component })
}

pub(super) fn grid(id: &str) -> Value {
    node(id, json!({ "type": "grid", "nominalKv": 345.0 }))
}

pub(super) fn bus(id: &str) -> Value {
    node(id, json!({ "type": "bus" }))
}

/// A synchronous unit of 100 MVA with a Real Power basis of 80 MW.
pub(super) fn sync(id: &str) -> Value {
    node(
        id,
        json!({ "type": "syncGenerator", "nameplateMva": 100.0, "ratedPf": 0.85, "ratedKv": 13.8, "grossMwReported": 80.0 }),
    )
}

pub(super) fn resource(id: &str) -> Value {
    node(
        id,
        json!({ "type": "asyncResource", "unitMva": 2.5, "unitCount": 20, "ratedPf": 0.95, "ratedKv": 0.69 }),
    )
}

pub(super) fn load(id: &str) -> Value {
    node(id, json!({ "type": "load" }))
}

pub(super) fn reactive(id: &str) -> Value {
    node(id, json!({ "type": "reactiveDevice", "ratedMvar": 10.0 }))
}

pub(super) fn line(id: &str) -> Value {
    node(id, json!({ "type": "line" }))
}

pub(super) fn breaker(id: &str) -> Value {
    node(id, json!({ "type": "breaker" }))
}

pub(super) fn open_breaker(id: &str) -> Value {
    node(id, json!({ "type": "breaker", "normallyOpen": true }))
}

/// A CT 1000:5, wye.
pub(super) fn ct(id: &str) -> Value {
    ct_of(id, 1000.0)
}

pub(super) fn ct_of(id: &str, primary: f64) -> Value {
    node(
        id,
        json!({ "type": "ct", "primaryA": primary, "secondaryA": 5.0, "connection": "wye" }),
    )
}

pub(super) fn vt(id: &str) -> Value {
    node(
        id,
        json!({ "type": "vt", "ratioPrimary": 14400.0, "ratioSecondary": 120.0 }),
    )
}

/// A two-winding transformer 345/13.8 kV; `role` empty: no role.
pub(super) fn transformer(id: &str, role: &str) -> Value {
    let mut component = json!({ "type": "transformer2W", "hvKv": 345.0, "lvKv": 13.8 });
    if !role.is_empty() {
        component["role"] = json!(role);
    }
    node(id, component)
}

pub(super) fn transformer3(id: &str, role: &str) -> Value {
    node(
        id,
        json!({ "type": "transformer3W", "role": role,
            "w1": { "ratedKv": 345.0 }, "w2": { "ratedKv": 13.8 }, "w3": { "ratedKv": 13.8 } }),
    )
}

/// A relay: the inputs whose id starts with `v` are voltage inputs, all
/// others current inputs with the ratio 1000:5.
pub(super) fn relay(id: &str, inputs: &[&str], elements: Vec<Value>) -> Value {
    let inputs: Vec<Value> = (inputs.iter())
        .map(|input| {
            let config = if input.starts_with('v') {
                json!({ "type": "voltage", "vtRatio": 120.0 })
            } else {
                json!({ "type": "current", "ctPrimaryA": 1000.0, "ctSecondaryA": 5.0, "ctConnection": "wye" })
            };
            json!({ "id": input, "label": input.to_uppercase(), "config": config })
        })
        .collect();
    node(
        id,
        json!({ "type": "relay", "inputs": inputs, "elements": elements }),
    )
}

/// A 51 on these current inputs.
pub(super) fn e51(id: &str, inputs: &[&str]) -> Value {
    json!({ "id": id, "label": id, "function": { "type": "overcurrent" }, "currentInputs": inputs })
}

/// A 67 (time) toward the Transmission system.
pub(super) fn e67(id: &str, inputs: &[&str]) -> Value {
    let mut element = e51(id, inputs);
    element["direction"] = json!("towardTransmission");
    element
}

/// A 21 on these current inputs and this voltage input.
pub(super) fn e21(id: &str, inputs: &[&str], voltage: &str) -> Value {
    json!({ "id": id, "label": id, "function": { "type": "distance" },
        "currentInputs": inputs, "voltageInput": voltage })
}

pub(super) fn e51vc(id: &str, inputs: &[&str], voltage: &str) -> Value {
    json!({ "id": id, "label": id, "function": { "type": "voltageControlled" },
        "currentInputs": inputs, "voltageInput": voltage })
}

/// A plant: the nodes in file order, and the edges written as
/// `node.port-node.port` (power) or `node.port~node.port` (signal),
/// separated by blanks. The edges are named `e1`, `e2`, ... in that order.
pub(super) fn plant(nodes: Vec<Value>, wires: &str) -> Value {
    let end = |text: &str| {
        let (node, port) = text.split_once('.').unwrap_or((text, ""));
        json!({ "node": node, "port": port })
    };
    let edges: Vec<Value> = (wires.split_whitespace().enumerate())
        .map(|(position, wire)| {
            let (kind, (from, to)) = match wire.split_once('~') {
                Some(ends) => ("signal", ends),
                None => ("power", wire.split_once('-').expect("an edge")),
            };
            json!({ "id": format!("e{}", position + 1), "kind": kind, "from": end(from), "to": end(to) })
        })
        .collect();
    json!({ "schemaVersion": 2, "nodes": nodes, "edges": edges })
}

pub(super) fn project_of(plant: &Value) -> Project {
    crate::parse_project(&plant.to_string()).expect("a project")
}

pub(super) fn located(plant: &Value) -> Located {
    let project = project_of(plant);
    element_facts(&project, &generate(&project))
}

fn element<'a>(found: &'a Located, id: &str) -> &'a ElementFacts {
    (found.elements.iter())
        .find(|element| element.element_id == id)
        .unwrap_or_else(|| panic!("no element {id}"))
}

fn ids(units: &[crate::result::NodeRef]) -> Vec<&str> {
    units.iter().map(|unit| unit.id.as_str()).collect()
}

fn codes(facts: &ElementFacts) -> Vec<D> {
    facts.diagnostics.iter().map(|d| d.code).collect()
}

fn reasons(facts: &ElementFacts) -> Vec<(N, bool)> {
    (facts.not_supported.iter())
        .map(|reason| (reason.code, reason.lifted))
        .collect()
}

/// Row, class and application in effect of an element.
fn row(facts: &ElementFacts) -> (Option<u8>, Option<C>, Option<A>) {
    let derivation = facts.derivation.as_ref().expect("a derivation");
    (
        derivation.application_rule,
        derivation.location_class,
        facts.application,
    )
}

/// One unit behind its GSU, with a CT on each side of the transformer and
/// one relay: element `eh` on the high side, `el` on the low side.
///
/// ```text
/// grid - bh - cth - t1 - ctl - g1
/// ```
fn one_unit(unit: Value, elements: Vec<Value>) -> Value {
    plant(
        vec![
            grid("grid"),
            bus("bh"),
            ct("cth"),
            transformer("t1", "gsu"),
            ct("ctl"),
            unit,
            relay("r", &["h", "l", "v"], elements),
        ],
        "grid.t-bh.p0 bh.p1-cth.a cth.b-t1.hv t1.lv-ctl.a ctl.b-g1.t cth.s~r.h ctl.s~r.l",
    )
}

/// Two units on one generator bus behind one GSU, each with its own CT,
/// and one CT toward the transformer.
///
/// ```text
/// grid - t1 - ctt - bg - ct1 - g1
///                    |  - ct2 - g2
/// ```
fn two_units(first: Value, second: Value, elements: Vec<Value>) -> Value {
    plant(
        vec![
            grid("grid"),
            transformer("t1", "gsu"),
            ct("ctt"),
            bus("bg"),
            ct("ct1"),
            first,
            ct("ct2"),
            second,
            relay("r", &["t", "a", "b"], elements),
        ],
        "grid.t-t1.hv t1.lv-ctt.a ctt.b-bg.p0 bg.p1-ct1.a ct1.b-g1.t bg.p2-ct2.a ct2.b-g2.t ctt.s~r.t ct1.s~r.a ct2.s~r.b",
    )
}

/// A unit with a unit auxiliary transformer tapped at its bus: a CT at the
/// high-voltage terminals of the UAT, a CT on its low-voltage side, a CT
/// toward the GSU.
///
/// ```text
/// grid - t1 - ctt - bg - g1
///                    |  - ctu - tu - ctx - ba - la
/// ```
fn unit_with_uat(elements: Vec<Value>) -> Value {
    plant(
        vec![
            grid("grid"),
            transformer("t1", "gsu"),
            ct("ctt"),
            bus("bg"),
            sync("g1"),
            ct("ctu"),
            transformer("tu", "uat"),
            ct("ctx"),
            bus("ba"),
            load("la"),
            relay("r", &["t", "u", "x", "v"], elements),
        ],
        "grid.t-t1.hv t1.lv-ctt.a ctt.b-bg.p0 bg.p1-g1.t bg.p2-ctu.a ctu.b-tu.hv tu.lv-ctx.a ctx.b-ba.p0 ba.p1-la.t ctt.s~r.t ctu.s~r.u ctx.s~r.x",
    )
}

/// Two lines between the high-voltage bus of the plant and the bus of the
/// grid, a CT on the first.
///
/// ```text
/// grid - bs - l1 - ct1 - bh - t1 - g1
///         |  - l2 ------- |
/// ```
fn two_lines(elements: Vec<Value>) -> Value {
    plant(
        vec![
            grid("grid"),
            bus("bs"),
            line("l1"),
            ct("ct1"),
            line("l2"),
            bus("bh"),
            transformer("t1", "gsu"),
            sync("g1"),
            relay("r", &["i", "v"], elements),
        ],
        "grid.t-bs.p0 bs.p1-l1.a l1.b-ct1.a ct1.b-bh.p0 bs.p2-l2.a l2.b-bh.p1 bh.p2-t1.hv t1.lv-g1.t ct1.s~r.i",
    )
}

// ---------------------------------------------------------------------------
// The table of section 6, row by row, and the classes of section 5.5
// ---------------------------------------------------------------------------

/// Row 1: no node of `T` reaches a grid symbol, and one does with the UATs
/// joined. Class `uatLowSide`, no application.
#[test]
fn row_1_low_voltage_side_of_a_uat() {
    let found = located(&unit_with_uat(vec![e51("ex", &["x"])]));
    let facts = element(&found, "ex");
    assert_eq!(row(facts), (Some(1), Some(C::UatLowSide), None));
    let derivation = facts.derivation.as_ref().unwrap();
    assert_eq!(derivation.split, Some(S::NeitherSideReachesGrid));
    assert!(facts.units_behind.is_empty() && facts.configurations.is_empty());
    assert!(codes(facts).is_empty(), "{:?}", codes(facts));
}

/// Row 2: no node of `T` reaches a grid symbol at all. No class;
/// `no-path-to-transmission`, and `no-grid-node` in a project without a
/// grid symbol.
#[test]
fn row_2_no_path_to_a_grid_symbol() {
    let island = |with_grid: bool| {
        let mut nodes = vec![
            bus("bx"),
            ct("cx"),
            load("lx"),
            relay("r", &["i"], vec![e51("e", &["i"])]),
        ];
        if with_grid {
            nodes.push(grid("grid"));
        }
        plant(nodes, "bx.p0-cx.a cx.b-lx.t cx.s~r.i")
    };
    let found = located(&island(true));
    let facts = element(&found, "e");
    assert_eq!(row(facts), (Some(2), None, None));
    assert_eq!(codes(facts), vec![D::NoPathToTransmission]);
    assert_eq!(facts.diagnostics[0].severity, Severity::Error);

    let found = located(&island(false));
    let facts = element(&found, "e");
    assert_eq!(row(facts), (Some(2), None, None));
    assert_eq!(codes(facts), vec![D::NoGridNode]);
    // On the element it concerns, and therefore not once more for the study.
    assert!(found.diagnostics.iter().all(|d| d.code != D::NoGridNode));
}

/// Row 3 and rule 6: the cut does not split. On one of several export
/// paths the element is evaluated for all connected generation (row 6), or
/// is not supported under the option `notEvaluated`.
#[test]
fn row_3_one_of_several_export_paths() {
    let mut plant = two_lines(vec![e51("e", &["i"])]);
    let found = located(&plant);
    let facts = element(&found, "e");
    assert_eq!(
        row(facts),
        (
            Some(6),
            Some(C::Interconnection),
            Some(A::InterconnectionSync)
        )
    );
    let derivation = facts.derivation.as_ref().unwrap();
    assert_eq!(derivation.split, Some(S::BothSidesReachGrid));
    assert_eq!(ids(&facts.units_behind), ["g1"]);
    assert!(reasons(facts).is_empty());
    // The first node of `T` in file order: the node of `l1.b` and `ct1.a`.
    assert_eq!(derivation.relay_location_node_ids, ["l1", "ct1"]);
    assert_eq!(
        derivation.simulation_location,
        Some(SimulationLocation::GsuHighSide)
    );
    // The grid symbol and its bus are not behind.
    assert!(!derivation.behind_node_ids.contains(&"grid".to_string()));
    assert!(!derivation.behind_node_ids.contains(&"bs".to_string()));
    assert!(derivation.behind_node_ids.contains(&"g1".to_string()));

    plant["study"] = json!({ "parallelExportPaths": "notEvaluated" });
    let found = located(&plant);
    let facts = element(&found, "e");
    assert_eq!(row(facts), (Some(3), None, None));
    assert_eq!(reasons(facts), vec![(N::ParallelPaths, false)]);
    assert_eq!(facts.not_supported[0].related, ["ct1"]);
    assert!(facts.units_behind.is_empty() && facts.configurations.is_empty());
    let derivation = facts.derivation.as_ref().unwrap();
    assert!(derivation.relay_location_node_ids.is_empty());
    assert_eq!(derivation.simulation_location, None);
}

/// Row 3, every other case: a node of `T` reaches a grid symbol only
/// through a GSU (one of two transformers in parallel). Not supported,
/// whatever the choice.
#[test]
fn row_3_one_of_two_gsu_in_parallel() {
    let nodes = vec![
        grid("grid"),
        bus("bh"),
        transformer("t1", "gsu"),
        transformer("t2", "gsu"),
        ct("ct1"),
        bus("bg"),
        sync("g1"),
        relay("r", &["i"], vec![e51("e", &["i"])]),
    ];
    let mut plant = plant(
        nodes,
        "grid.t-bh.p0 bh.p1-t1.hv bh.p2-t2.hv t1.lv-ct1.a ct1.b-bg.p0 t2.lv-bg.p1 bg.p2-g1.t ct1.s~r.i",
    );
    for choice in ["allConnectedGeneration", "notEvaluated"] {
        plant["study"] = json!({ "parallelExportPaths": choice });
        let found = located(&plant);
        let facts = element(&found, "e");
        assert_eq!(row(facts), (Some(3), None, None), "{choice}");
        assert_eq!(reasons(facts), vec![(N::ParallelPaths, false)], "{choice}");
        let derivation = facts.derivation.as_ref().unwrap();
        assert_eq!(derivation.split, Some(S::BothSidesReachGrid));
        assert!(derivation.behind_node_ids.is_empty());
    }
}

/// Row 3 with no unit connected: evaluated without a split, `B` is empty,
/// row 5 decides and row 4 is not considered.
#[test]
fn row_3_without_generation_is_row_5() {
    // A line between the buses of two grid symbols, with a UAT tapped at
    // the middle: without a split row 4 is not considered.
    let nodes = vec![
        grid("ga"),
        line("l1"),
        ct("ct1"),
        bus("bm"),
        transformer("tu", "uat"),
        load("la"),
        line("l2"),
        grid("gb"),
        relay("r", &["i"], vec![e51("e", &["i"])]),
    ];
    let found = located(&plant(
        nodes,
        "ga.t-l1.a l1.b-ct1.a ct1.b-bm.p0 bm.p1-tu.hv tu.lv-la.t bm.p2-l2.a l2.b-gb.t ct1.s~r.i",
    ));
    let facts = element(&found, "e");
    assert_eq!(row(facts), (Some(5), Some(C::NoGeneration), None));
    assert_eq!(
        facts.derivation.as_ref().unwrap().split,
        Some(S::BothSidesReachGrid)
    );
    assert!(facts.uats.is_empty() && reasons(facts).is_empty());
}

/// Row 4: `B` is empty and the part behind holds the high-voltage terminal
/// of a UAT. Class and application `uat`; evaluated once, without
/// configurations.
#[test]
fn row_4_high_voltage_terminals_of_a_uat() {
    let found = located(&unit_with_uat(vec![e51("eu", &["u"])]));
    let facts = element(&found, "eu");
    assert_eq!(row(facts), (Some(4), Some(C::Uat), Some(A::Uat)));
    assert_eq!(ids(&facts.uats), ["tu"]);
    assert!(facts.units_behind.is_empty());
    assert!(facts.configurations.is_empty() && facts.relevant_units.is_empty());
    assert!(reasons(facts).is_empty() && codes(facts).is_empty());
    assert_eq!(facts.derivation.as_ref().unwrap().simulation_location, None);
}

/// Row 5: `B` is empty otherwise. Class `noGeneration`.
#[test]
fn row_5_no_generating_unit_behind() {
    // A feeder to a load through a transformer of role `other`.
    let nodes = vec![
        grid("grid"),
        bus("bh"),
        ct("cf"),
        transformer("ts", "other"),
        load("la"),
        relay("r", &["i"], vec![e51("e", &["i"])]),
    ];
    let found = located(&plant(
        nodes,
        "grid.t-bh.p0 bh.p1-cf.a cf.b-ts.hv ts.lv-la.t cf.s~r.i",
    ));
    let facts = element(&found, "e");
    assert_eq!(row(facts), (Some(5), Some(C::NoGeneration), None));
    assert_eq!(facts.derivation.as_ref().unwrap().split, Some(S::Split));
    assert!(facts.uats.is_empty() && codes(facts).is_empty());
}

/// Row 6: the relay location node reaches a grid symbol without passing a
/// GSU. Class `interconnection`; the application by the types in `B`.
#[test]
fn row_6_interconnection_by_generation_type() {
    let found = located(&one_unit(sync("g1"), vec![e51("eh", &["h"])]));
    let facts = element(&found, "eh");
    assert_eq!(
        row(facts),
        (
            Some(6),
            Some(C::Interconnection),
            Some(A::InterconnectionSync)
        )
    );
    let derivation = facts.derivation.as_ref().unwrap();
    assert_eq!(derivation.split, Some(S::Split));
    assert_eq!(derivation.cut_device_ids, ["cth"]);
    assert_eq!(derivation.relay_location_node_ids, ["grid", "bh", "cth"]);
    assert_eq!(derivation.grid_node_ids, ["grid"]);
    assert_eq!(derivation.behind_node_ids, ["cth", "t1", "ctl", "g1"]);
    assert_eq!(
        derivation.simulation_location,
        Some(SimulationLocation::GsuHighSide)
    );
    assert_eq!(ids(&facts.units_behind), ["g1"]);
    assert_eq!(ids(&facts.relevant_units), ["g1"]);
    assert_eq!(facts.configurations.len(), 1);
    assert!(codes(facts).is_empty());

    let found = located(&one_unit(resource("g1"), vec![e51("eh", &["h"])]));
    assert_eq!(
        row(element(&found, "eh")),
        (
            Some(6),
            Some(C::Interconnection),
            Some(A::InterconnectionAsync)
        )
    );

    // Both types behind the high side of one GSU.
    let nodes = vec![
        grid("grid"),
        ct("cth"),
        transformer("t1", "gsu"),
        bus("bg"),
        sync("g1"),
        resource("w1"),
        relay("r", &["h"], vec![e51("eh", &["h"])]),
    ];
    let found = located(&plant(
        nodes,
        "grid.t-cth.a cth.b-t1.hv t1.lv-bg.p0 bg.p1-g1.t bg.p2-w1.t cth.s~r.h",
    ));
    assert_eq!(
        row(element(&found, "eh")),
        (
            Some(6),
            Some(C::Interconnection),
            Some(A::InterconnectionHybrid)
        )
    );
}

/// A relay at the remote end of the line: the high-voltage terminal of the
/// GSU is not reached without passing through a line (architecture 8.7).
#[test]
fn row_6_remote_end_of_the_line() {
    let nodes = vec![
        grid("grid"),
        ct("cr"),
        line("l1"),
        transformer("t1", "gsu"),
        sync("g1"),
        relay("r", &["i"], vec![e51("e", &["i"])]),
    ];
    let found = located(&plant(
        nodes,
        "grid.t-cr.a cr.b-l1.a l1.b-t1.hv t1.lv-g1.t cr.s~r.i",
    ));
    let facts = element(&found, "e");
    assert_eq!(
        row(facts),
        (
            Some(6),
            Some(C::Interconnection),
            Some(A::InterconnectionSync)
        )
    );
    assert_eq!(
        facts.derivation.as_ref().unwrap().simulation_location,
        Some(SimulationLocation::RemoteEndOfLine)
    );
}

/// Row 7: generator side, `B` holds both types. `gsuHybrid`.
#[test]
fn row_7_both_types_on_the_generator_side() {
    let found = located(&two_units(
        sync("g1"),
        resource("g2"),
        vec![e51("et", &["t"])],
    ));
    let facts = element(&found, "et");
    assert_eq!(
        row(facts),
        (Some(7), Some(C::GeneratorSide), Some(A::GsuHybrid))
    );
    assert_eq!(ids(&facts.units_behind), ["g1", "g2"]);
    assert_eq!(
        facts.derivation.as_ref().unwrap().zone_unit_ids,
        ["g1", "g2"]
    );
}

/// Row 8: generator side, `B` synchronous, with each of its three tests:
/// neutral-side CTs alone, the unit alone, `B` smaller than `Z`. A 67 whose
/// `B` equals `Z` is reported under the GSU rows, the row stays 8 (rule 2).
#[test]
fn row_8_at_the_synchronous_unit() {
    // The unit alone.
    let found = located(&one_unit(
        sync("g1"),
        vec![e51("el", &["l"]), e67("el67", &["l"])],
    ));
    let facts = element(&found, "el");
    assert_eq!(
        row(facts),
        (Some(8), Some(C::GeneratorSide), Some(A::SyncGenerator))
    );
    let derivation = facts.derivation.as_ref().unwrap();
    assert_eq!(derivation.zone_unit_ids, ["g1"]);
    assert_eq!(derivation.relay_location_node_ids, ["t1", "ctl"]);
    assert_eq!(
        derivation.simulation_location,
        Some(SimulationLocation::GeneratorBus)
    );
    // Rule 2: the 67 between one unit and its GSU.
    assert_eq!(
        row(element(&found, "el67")),
        (Some(8), Some(C::GeneratorSide), Some(A::GsuSync))
    );

    // `B` smaller than `Z`: the unit with a load beside it, so that it is
    // not alone, on a bus with a second unit.
    let mut smaller = two_units(
        sync("g1"),
        sync("g2"),
        vec![e51("ea", &["a"]), e67("ea67", &["a"])],
    );
    smaller["nodes"].as_array_mut().unwrap().push(load("la"));
    smaller["edges"]
        .as_array_mut()
        .unwrap()
        .push(json!({ "id": "x1", "kind": "power",
        "from": { "node": "la", "port": "t" }, "to": { "node": "g1", "port": "t" } }));
    let found = located(&smaller);
    let facts = element(&found, "ea");
    assert_eq!(
        row(facts),
        (Some(8), Some(C::GeneratorSide), Some(A::SyncGenerator))
    );
    assert_eq!(ids(&facts.units_behind), ["g1"]);
    assert_eq!(
        facts.derivation.as_ref().unwrap().zone_unit_ids,
        ["g1", "g2"]
    );
    // The relevant units hold the units of the calculation: the cell has an
    // option with a calculated voltage (architecture 7, item 7).
    assert_eq!(ids(&facts.relevant_units), ["g1", "g2"]);
    assert_eq!(ids(&facts.calculation_gsus), ["t1"]);
    // A 67 whose `B` is smaller than `Z` keeps the unit rows.
    assert_eq!(
        row(element(&found, "ea67")),
        (Some(8), Some(C::GeneratorSide), Some(A::SyncGenerator))
    );

    // Neutral-side CTs alone, on a bus with a load: not the unit alone.
    let nodes = vec![
        grid("grid"),
        transformer("t1", "gsu"),
        bus("bg"),
        load("la"),
        sync("g1"),
        ct("cn"),
        relay("r", &["i"], vec![e51("en", &["i"]), e67("en67", &["i"])]),
    ];
    let found = located(&plant(
        nodes,
        "grid.t-t1.hv t1.lv-bg.p0 bg.p1-la.t bg.p2-g1.t g1.n-cn.a cn.s~r.i",
    ));
    let facts = element(&found, "en");
    assert_eq!(
        row(facts),
        (Some(8), Some(C::GeneratorSide), Some(A::SyncGenerator))
    );
    let derivation = facts.derivation.as_ref().unwrap();
    assert_eq!(derivation.split, Some(S::Split));
    assert_eq!(derivation.behind_node_ids, ["g1"]);
    assert_eq!(ids(&facts.units_behind), ["g1"]);
    assert!(codes(facts).is_empty(), "{:?}", codes(facts));
    assert_eq!(
        row(element(&found, "en67")),
        (Some(8), Some(C::GeneratorSide), Some(A::GsuSync))
    );
}

/// Row 9: generator side, `B` synchronous and equal to `Z`, and none of
/// the tests of row 8 holds. `gsuSync`, whatever the relay type.
#[test]
fn row_9_everything_that_enters_the_gsu() {
    let found = located(&two_units(
        sync("g1"),
        sync("g2"),
        vec![e51("et", &["t"]), e67("et67", &["t"])],
    ));
    for id in ["et", "et67"] {
        let facts = element(&found, id);
        assert_eq!(
            row(facts),
            (Some(9), Some(C::GeneratorSide), Some(A::GsuSync)),
            "{id}"
        );
        assert_eq!(ids(&facts.units_behind), ["g1", "g2"]);
    }
    // One unit with the winding of its UAT in the part behind (Figure 5).
    let found = located(&unit_with_uat(vec![e51("et", &["t"])]));
    let facts = element(&found, "et");
    assert_eq!(
        row(facts),
        (Some(9), Some(C::GeneratorSide), Some(A::GsuSync))
    );
    assert!(
        facts.uats.is_empty(),
        "the UATs are listed for the class uat only"
    );
}

/// Rows 10 and 11: asynchronous generation is decided by the comparison of
/// `B` with `Z` alone (rule 1).
#[test]
fn rows_10_and_11_asynchronous_by_b_and_z() {
    let found = located(&two_units(
        resource("g1"),
        resource("g2"),
        vec![e51("ea", &["a"]), e51("et", &["t"])],
    ));
    let feeder = element(&found, "ea");
    assert_eq!(
        row(feeder),
        (Some(10), Some(C::GeneratorSide), Some(A::AsyncGenerator))
    );
    assert_eq!(ids(&feeder.units_behind), ["g1"]);
    let main = element(&found, "et");
    assert_eq!(
        row(main),
        (Some(11), Some(C::GeneratorSide), Some(A::GsuAsync))
    );
    // One resource alone behind its CT: `B` equals `Z`, row 11; the tests
    // "the unit alone" and "neutral-side CTs" are for synchronous units.
    let found = located(&one_unit(resource("g1"), vec![e51("el", &["l"])]));
    assert_eq!(
        row(element(&found, "el")),
        (Some(11), Some(C::GeneratorSide), Some(A::GsuAsync))
    );
}

/// A trip unit: its breaker is the cut, and it has no input.
#[test]
fn a_trip_unit_cuts_at_its_breaker() {
    let trip = node(
        "52f",
        json!({ "type": "breaker", "tripUnit": { "elements": [
            { "id": "tl", "function": { "type": "overcurrent", "kind": "tripUnitLongTime" } },
            { "id": "off", "enabled": false, "function": { "type": "overcurrent", "kind": "tripUnitShortTime" } }
        ] } }),
    );
    let nodes = vec![
        grid("grid"),
        transformer("t1", "gsu"),
        bus("bc"),
        trip,
        resource("w1"),
        resource("w2"),
    ];
    let found = located(&plant(
        nodes,
        "grid.t-t1.hv t1.lv-bc.p0 bc.p1-52f.a 52f.b-w1.t bc.p2-w2.t",
    ));
    let facts = element(&found, "tl");
    assert_eq!(
        row(facts),
        (Some(10), Some(C::GeneratorSide), Some(A::AsyncGenerator))
    );
    let derivation = facts.derivation.as_ref().unwrap();
    assert_eq!(derivation.cut_device_ids, ["52f"]);
    assert_eq!(derivation.current_inputs.len(), 1);
    assert_eq!(derivation.current_inputs[0].sources[0].id, "52f");
    // A disabled element is listed with nothing derived.
    let off = element(&found, "off");
    assert!(!off.enabled && off.derivation.is_none() && off.diagnostics.is_empty());
    assert_eq!(found.elements.len(), 2);
}

// ---------------------------------------------------------------------------
// The diagnostics of these layers, each raised and absent
// ---------------------------------------------------------------------------

fn has(facts: &ElementFacts, code: D) -> bool {
    facts.diagnostics.iter().any(|d| d.code == code)
}

fn study_has(found: &Located, code: D) -> bool {
    found.diagnostics.iter().any(|d| d.code == code)
}

/// A plant with further edges.
fn with_wires(mut plant_json: Value, wires: &str) -> Value {
    let more = plant(Vec::new(), wires);
    let edges = plant_json["edges"].as_array_mut().unwrap();
    for (position, mut edge) in more["edges"]
        .as_array()
        .unwrap()
        .iter()
        .cloned()
        .enumerate()
    {
        edge["id"] = json!(format!("x{}", position + 1));
        edges.push(edge);
    }
    plant_json
}

/// A plant with further nodes, at the end of the file.
fn with_nodes(mut plant_json: Value, nodes: Vec<Value>) -> Value {
    plant_json["nodes"].as_array_mut().unwrap().extend(nodes);
    plant_json
}

fn both_sides() -> Value {
    one_unit(sync("g1"), vec![e51("eh", &["h"]), e51("el", &["l"])])
}

/// The plant every "absent" below starts from raises nothing at all.
#[test]
fn the_plain_plants_raise_nothing() {
    for plant in [
        both_sides(),
        two_units(
            sync("g1"),
            sync("g2"),
            vec![e51("ea", &["a"]), e51("et", &["t"])],
        ),
        unit_with_uat(vec![
            e51("et", &["t"]),
            e51("eu", &["u"]),
            e51("ex", &["x"]),
        ]),
        two_lines(vec![e51("e", &["i"])]),
    ] {
        let found = located(&plant);
        assert!(found.diagnostics.is_empty(), "{:?}", found.diagnostics);
        for facts in &found.elements {
            assert!(facts.diagnostics.is_empty(), "{:?}", facts.diagnostics);
            assert!(facts.not_supported.is_empty() && facts.missing.is_empty());
        }
    }
}

/// `edge-dangling` (architecture 3.3): an edge names a node or a port that
/// does not exist. An edge of the wiring concerns the elements that have
/// an existing end of it on their own record, and the study when none has;
/// every other edge concerns every enabled element.
#[test]
fn edge_dangling() {
    // A node that does not exist, from a bus: the edge could have joined
    // equipment behind any relay, so every enabled element holds it and
    // the study does not.
    let found = located(&with_wires(both_sides(), "bh.p2-nowhere.a"));
    for id in ["eh", "el"] {
        let raised: Vec<_> = (element(&found, id).diagnostics.iter())
            .filter(|d| d.code == D::EdgeDangling)
            .collect();
        assert_eq!(raised.len(), 1, "{id}");
        let at = raised[0].at.as_ref().unwrap();
        assert_eq!(
            (at.target, at.edge_id.as_deref()),
            (RefTarget::Edge, Some("x1"))
        );
        assert_eq!(raised[0].severity, Severity::Error);
    }
    assert!(!study_has(&found, D::EdgeDangling));
    // Without an enabled element it is listed once for the study.
    let mut disabled = with_wires(both_sides(), "bh.p2-nowhere.a");
    for element in disabled["nodes"][6]["component"]["elements"]
        .as_array_mut()
        .unwrap()
    {
        element["enabled"] = json!(false);
    }
    let found = located(&disabled);
    assert_eq!(
        (found.diagnostics.iter())
            .filter(|d| d.code == D::EdgeDangling)
            .count(),
        1
    );
    assert!(found
        .elements
        .iter()
        .all(|facts| !has(facts, D::EdgeDangling)));
    // A port the relay does not have, from the CT of one element: an edge
    // of the wiring. Every element of the relay, and no entry for the
    // study.
    let found = located(&with_wires(both_sides(), "cth.s~r.zz"));
    assert!(has(element(&found, "eh"), D::EdgeDangling));
    assert!(has(element(&found, "el"), D::EdgeDangling));
    assert!(!study_has(&found, D::EdgeDangling));
    // No other edge diagnostic is raised for that edge.
    assert!(!has(element(&found, "eh"), D::EdgeKindMismatch));
    assert!(!has(element(&found, "eh"), D::SignalWiringInvalid));
    // The edge joins nothing, and the element is located as without it.
    assert_eq!(row(element(&found, "eh")).0, Some(6));
    // An edge of the wiring on the record of no element: a CT that no
    // relay reads, wired to a node that does not exist. Once for the
    // study.
    let found = located(&with_wires(
        with_nodes(both_sides(), vec![ct("spare")]),
        "spare.s~nowhere.i",
    ));
    assert!(study_has(&found, D::EdgeDangling));
    assert!(found
        .elements
        .iter()
        .all(|facts| !has(facts, D::EdgeDangling)));
}

/// An edge of the primary network that joins nothing leaves equipment out
/// of the part behind that no other rule reports (architecture 3.3): a
/// reactive device, a UAT. The Error stands on every enabled element.
#[test]
fn an_edge_of_the_primary_network_that_joins_nothing() {
    // A reactive device at the generator: drawn whole it is behind both
    // elements and nothing is raised.
    let whole = located(&with_wires(
        with_nodes(both_sides(), vec![reactive("rx")]),
        "rx.t-g1.t",
    ));
    for id in ["eh", "el"] {
        assert_eq!(ids(&element(&whole, id).reactive_devices), ["rx"]);
        assert!(codes(element(&whole, id)).is_empty());
    }
    assert!(whole.diagnostics.is_empty());
    // Its only edge names a port it does not have, or is drawn as a signal
    // edge: the device is in no part behind, and every enabled element
    // says so.
    for (wire, code) in [
        ("rx.zz-g1.t", D::EdgeDangling),
        ("rx.t~g1.t", D::EdgeKindMismatch),
    ] {
        let found = located(&with_wires(
            with_nodes(both_sides(), vec![reactive("rx")]),
            wire,
        ));
        for id in ["eh", "el"] {
            let facts = element(&found, id);
            assert!(facts.reactive_devices.is_empty(), "{wire}, {id}");
            assert_eq!(codes(facts), [code], "{wire}, {id}");
        }
        assert!(!study_has(&found, code), "{wire}");
    }
    // The UAT behind a breaker: drawn whole, the element at its CT is of
    // class `uat` (row 4).
    let nodes = || {
        vec![
            grid("grid"),
            transformer("t1", "gsu"),
            ct("ctt"),
            bus("bg"),
            sync("g1"),
            ct("ctu"),
            breaker("ku"),
            transformer("tu", "uat"),
            bus("ba"),
            load("la"),
            relay(
                "r",
                &["t", "u"],
                vec![e51("et", &["t"]), e51("eu", &["u"])],
            ),
        ]
    };
    let wires = |last: &str| {
        format!(
            "grid.t-t1.hv t1.lv-ctt.a ctt.b-bg.p0 bg.p1-g1.t bg.p2-ctu.a ctu.b-ku.a {last} \
             tu.lv-ba.p0 ba.p1-la.t ctt.s~r.t ctu.s~r.u"
        )
    };
    let whole = located(&plant(nodes(), &wires("ku.b-tu.hv")));
    assert_eq!(row(element(&whole, "eu")), (Some(4), Some(C::Uat), Some(A::Uat)));
    assert!(codes(element(&whole, "eu")).is_empty());
    assert!(codes(element(&whole, "et")).is_empty());
    // The edge from the breaker names a port the UAT does not have: the
    // element reaches no UAT (row 5), and the Error on it says why.
    let found = located(&plant(nodes(), &wires("ku.b-tu.hx")));
    assert_eq!(row(element(&found, "eu")).0, Some(5));
    for id in ["eu", "et"] {
        assert_eq!(codes(element(&found, id)), [D::EdgeDangling], "{id}");
    }
    assert!(!study_has(&found, D::EdgeDangling));
}

/// `edge-kind-mismatch` (architecture 3.3): both ends exist, and the kind
/// of the edge differs from the kind of a port.
#[test]
fn edge_kind_mismatch() {
    // A signal edge between two power ports: no edge of the wiring, every
    // enabled element.
    let found = located(&with_wires(both_sides(), "bh.p2~t1.hv"));
    assert!(!study_has(&found, D::EdgeKindMismatch));
    assert!(found
        .elements
        .iter()
        .all(|facts| has(facts, D::EdgeKindMismatch)));
    // A power edge from a CT secondary to a relay input, an edge of the
    // wiring: the element that reads the input, and not the other element
    // of the relay.
    let nodes = vec![
        grid("grid"),
        ct("cth"),
        transformer("t1", "gsu"),
        ct("ctl"),
        sync("g1"),
        relay("r", &["h", "l"], vec![e51("eh", &["h"]), e51("el", &["l"])]),
    ];
    let found = located(&plant(
        nodes,
        "grid.t-cth.a cth.b-t1.hv t1.lv-ctl.a ctl.b-g1.t cth.s-r.h ctl.s~r.l",
    ));
    assert!(has(element(&found, "eh"), D::EdgeKindMismatch));
    assert!(!has(element(&found, "el"), D::EdgeKindMismatch));
    assert!(!study_has(&found, D::EdgeKindMismatch));
    // The edge joins nothing: input `h` has no CT, a missing connection at
    // the input of the relay.
    let missing = &element(&found, "eh").missing;
    assert_eq!(missing.len(), 1);
    assert_eq!(missing[0].at.path, "component.inputs[0]");
    assert_eq!(missing[0].at.node_id.as_deref(), Some("r"));
    assert_eq!(missing[0].kind, crate::result::MissingKind::Connection);
    assert_eq!(row(element(&found, "eh")), (None, None, None));
    assert_eq!(row(element(&found, "el")).0, Some(8));
    // A power port wired to a CT secondary: one end is no signal port, so
    // the edge is not of the wiring and concerns every enabled element.
    let found = located(&with_wires(both_sides(), "bh.p2-cth.s"));
    assert!(has(element(&found, "eh"), D::EdgeKindMismatch));
    assert!(has(element(&found, "el"), D::EdgeKindMismatch));
}

/// `signal-wiring-invalid` (architecture 3.2 and 3.3): a signal edge
/// between two signal ports that is no CT to a current input and no VT to
/// a voltage input; and a second VT on one voltage input.
#[test]
fn signal_wiring_invalid() {
    // CT secondary to CT secondary: both elements have one of the CTs.
    let found = located(&with_wires(both_sides(), "cth.s~ctl.s"));
    assert!(has(element(&found, "eh"), D::SignalWiringInvalid));
    assert!(has(element(&found, "el"), D::SignalWiringInvalid));
    // A CT secondary to a voltage input: the element whose CT it is.
    let found = located(&with_wires(both_sides(), "ctl.s~r.v"));
    assert!(has(element(&found, "el"), D::SignalWiringInvalid));
    assert!(!has(element(&found, "eh"), D::SignalWiringInvalid));
    // Two VTs on one voltage input: the element that reads the input.
    let two_vts = with_wires(
        with_nodes(
            one_unit(sync("g1"), vec![e21("e21", &["h"], "v"), e51("eh", &["h"])]),
            vec![vt("vta"), vt("vtb")],
        ),
        "vta.p-bh.p2 vtb.p-bh.p3 vta.s~r.v vtb.s~r.v",
    );
    let found = located(&two_vts);
    let facts = element(&found, "e21");
    assert!(has(facts, D::SignalWiringInvalid));
    let raised = facts
        .diagnostics
        .iter()
        .find(|d| d.code == D::SignalWiringInvalid)
        .unwrap();
    let at = raised.at.as_ref().unwrap();
    assert_eq!(
        (at.node_id.as_deref(), at.path.as_str()),
        (Some("r"), "component.inputs[2]")
    );
    assert!(!has(element(&found, "eh"), D::SignalWiringInvalid));
    // One VT: nothing.
    let mut one_vt = two_vts.clone();
    one_vt["edges"].as_array_mut().unwrap().pop();
    let found = located(&one_vt);
    assert!(element(&found, "e21").diagnostics.is_empty());
}

/// `relay-input-unknown` (architecture 5.1, item 1).
#[test]
fn relay_input_unknown() {
    let found = located(&one_unit(
        sync("g1"),
        vec![
            e51("none", &["zz"]),
            e51("kind", &["v"]),
            e51("twice", &["h", "h"]),
            e21("voltage", &["h"], "l"),
            e51("fine", &["h"]),
        ],
    ));
    for (id, path) in [
        ("none", "currentInputs[0]"),
        ("kind", "currentInputs[0]"),
        ("twice", "currentInputs[1]"),
        ("voltage", "voltageInput"),
    ] {
        let facts = element(&found, id);
        let raised: Vec<_> = (facts.diagnostics.iter())
            .filter(|d| d.code == D::RelayInputUnknown)
            .collect();
        assert_eq!(raised.len(), 1, "{id}");
        assert_eq!(raised[0].at.as_ref().unwrap().path, path, "{id}");
        assert_eq!(
            raised[0].at.as_ref().unwrap().element_id.as_deref(),
            Some(id)
        );
    }
    // Without its inputs an element has no cut and no row.
    assert_eq!(row(element(&found, "none")), (None, None, None));
    assert!(!has(element(&found, "fine"), D::RelayInputUnknown));
    assert_eq!(row(element(&found, "fine")).0, Some(6));
}

/// An element that names no input on a relay with several current inputs:
/// a missing input of kind `choice`, and no guess (architecture 5.1, item
/// 1). With one current input it is used.
#[test]
fn the_only_current_input_is_used() {
    let found = located(&one_unit(sync("g1"), vec![e51("e", &[])]));
    let facts = element(&found, "e");
    assert_eq!(facts.missing.len(), 1);
    assert_eq!(facts.missing[0].at.path, "currentInputs");
    assert_eq!(facts.missing[0].kind, crate::result::MissingKind::Choice);
    assert_eq!(row(facts), (None, None, None));

    let nodes = vec![
        grid("grid"),
        ct("cth"),
        transformer("t1", "gsu"),
        sync("g1"),
        relay("r", &["h", "v"], vec![e51("e", &[])]),
    ];
    let found = located(&plant(
        nodes,
        "grid.t-cth.a cth.b-t1.hv t1.lv-g1.t cth.s~r.h",
    ));
    let facts = element(&found, "e");
    assert!(facts.missing.is_empty());
    assert_eq!(row(facts).0, Some(6));
}

/// `ct-not-in-series` (architecture 5.2, items 3 and 4).
#[test]
fn ct_not_in_series() {
    let feeder = |wires: &str| {
        let nodes = vec![
            grid("grid"),
            bus("bh"),
            ct("cx"),
            transformer("t1", "gsu"),
            sync("g1"),
            bus("bn"),
            relay("r", &["i"], vec![e51("e", &["i"])]),
        ];
        located(&plant(
            nodes,
            &format!("grid.t-bh.p0 bh.p1-t1.hv t1.lv-g1.t cx.s~r.i {wires}"),
        ))
    };
    // A primary terminal that is not connected.
    let found = feeder("bh.p2-cx.a");
    assert_eq!(codes(element(&found, "e")), vec![D::CtNotInSeries]);
    assert_eq!(row(element(&found, "e")), (None, None, None));
    assert_eq!(
        element(&found, "e")
            .derivation
            .as_ref()
            .unwrap()
            .cut_device_ids,
        ["cx"]
    );
    // Both primary terminals on one electrical node.
    let found = feeder("bh.p2-cx.a bh.p3-cx.b");
    assert_eq!(codes(element(&found, "e")), vec![D::CtNotInSeries]);
    // On the neutral lead of a unit together with something other than
    // CTs.
    let found = feeder("g1.n-cx.a cx.b-bn.p0");
    assert_eq!(codes(element(&found, "e")), vec![D::CtNotInSeries]);
    // A neutral-side CT may have one terminal that is not connected.
    let found = feeder("g1.n-cx.a");
    assert!(codes(element(&found, "e")).is_empty());
    assert_eq!(row(element(&found, "e")).0, Some(8));
}

/// `generating-unit-not-connected` (architecture 4.1, item 5, and 5.4,
/// item 2): on every enabled element; it names the devices drawn open.
#[test]
fn generating_unit_not_connected() {
    // A unit with nothing connected to its terminal.
    let found = located(&with_nodes(both_sides(), vec![sync("g9")]));
    for id in ["eh", "el"] {
        let facts = element(&found, id);
        let raised: Vec<_> = (facts.diagnostics.iter())
            .filter(|d| d.code == D::GeneratingUnitNotConnected)
            .collect();
        assert_eq!(raised.len(), 1, "{id}");
        assert_eq!(
            raised[0].at.as_ref().unwrap().node_id.as_deref(),
            Some("g9")
        );
        assert!(raised[0].message.contains(
            "Take a unit out of service with an operating configuration, close the device, or remove the unit."
        ));
        // The element is still located: the Error decides its status later.
        assert!(row(facts).0.is_some());
    }
    assert!(!study_has(&found, D::GeneratingUnitNotConnected));
    // A unit behind a breaker drawn open: the breaker is named.
    let found = located(&with_wires(
        with_nodes(both_sides(), vec![open_breaker("52x"), sync("g9")]),
        "bh.p2-52x.a 52x.b-g9.t",
    ));
    let facts = element(&found, "eh");
    let raised = (facts.diagnostics.iter())
        .find(|d| d.code == D::GeneratingUnitNotConnected)
        .unwrap();
    assert_eq!(raised.related.len(), 1);
    assert_eq!(raised.related[0].node_id.as_deref(), Some("52x"));
    assert!(raised.message.contains("52X"));
    // With the breaker closed the unit is connected.
    let found = located(&with_wires(
        with_nodes(both_sides(), vec![breaker("52x"), sync("g9")]),
        "bh.p2-52x.a 52x.b-g9.t",
    ));
    assert!(found
        .elements
        .iter()
        .all(|f| !has(f, D::GeneratingUnitNotConnected)));
    // Without an enabled element it is listed once for the study.
    let found = located(&plant(vec![grid("grid"), sync("g9")], ""));
    assert!(study_has(&found, D::GeneratingUnitNotConnected));
}

/// The nodes of a unit behind its GSU with a second CT symbol `ctx` ahead
/// of the CT `cth` and a VT `vth`, without the relay.
fn found_nodes_with_a_second_ct() -> Vec<Value> {
    vec![
        grid("grid"),
        bus("bh"),
        ct("ctx"),
        ct("cth"),
        transformer("t1", "gsu"),
        sync("g1"),
        vt("vth"),
    ]
}

/// The texts of the catalogue for three codes say what the rules of
/// sections 5.1 and 5.7 raise them for (architecture 18).
#[test]
fn the_catalogue_says_what_the_location_rules_raise() {
    let when = |code: D| {
        (crate::catalog::diagnostics().into_iter())
            .find(|info| info.code == code)
            .map(|info| info.when)
            .unwrap()
    };
    // 5.1, item 3: the ratings are compared as entered, so two CTs of one
    // ratio and different ratings differ.
    assert!(when(D::SummedCtRatioMismatch).contains("primary rating, secondary rating or connection"));
    // 5.7, item 3: a VT whose primary is connected to nothing.
    assert!(when(D::CtVtDifferentVoltageLevel).contains("connected to nothing"));
    // 5.7, item 2: not in the node of a cut terminal, whatever lies
    // between.
    assert!(!when(D::VtOnOtherBus).contains("breaker"));
}

/// `summed-ct-ratio-mismatch` (architecture 5.1, items 3 and 4).
#[test]
fn summed_ct_ratio_mismatch() {
    // Two CTs in series on one feeder, paralleled on one input.
    let paralleled = |second: Value| {
        let nodes = vec![
            grid("grid"),
            ct("cta"),
            second,
            transformer("t1", "gsu"),
            sync("g1"),
            relay("r", &["i"], vec![e51("e", &["i"])]),
        ];
        located(&plant(
            nodes,
            "grid.t-cta.a cta.b-ctb.a ctb.b-t1.hv t1.lv-g1.t cta.s~r.i ctb.s~r.i",
        ))
    };
    let found = paralleled(ct_of("ctb", 2000.0));
    let facts = element(&found, "e");
    assert_eq!(codes(facts), vec![D::SummedCtRatioMismatch]);
    assert_eq!(
        facts.diagnostics[0].at.as_ref().unwrap().path,
        "component.inputs[0]"
    );
    assert_eq!(
        facts.derivation.as_ref().unwrap().cut_device_ids,
        ["cta", "ctb"]
    );
    let found = paralleled(ct("ctb"));
    assert!(codes(element(&found, "e")).is_empty());
    assert_eq!(row(element(&found, "e")).0, Some(6));
    // The CTs of two inputs summed by one element differ in connection.
    let mut delta = two_units(sync("g1"), sync("g2"), vec![e51("sum", &["a", "b"])]);
    delta["nodes"][6]["component"]["connection"] = json!("delta");
    let found = located(&delta);
    assert_eq!(
        codes(element(&found, "sum")),
        vec![D::SummedCtRatioMismatch]
    );
    let found = located(&two_units(
        sync("g1"),
        sync("g2"),
        vec![e51("sum", &["a", "b"])],
    ));
    let facts = element(&found, "sum");
    assert!(codes(facts).is_empty());
    assert_eq!(ids(&facts.units_behind), ["g1", "g2"]);
}

/// `summed-cts-different-voltage-level` (architecture 5.1, item 6).
#[test]
fn summed_cts_different_voltage_level() {
    let found = located(&one_unit(
        sync("g1"),
        vec![e51("sum", &["h", "l"]), e51("eh", &["h"])],
    ));
    let facts = element(&found, "sum");
    assert_eq!(codes(facts), vec![D::SummedCtsDifferentVoltageLevel]);
    let derivation = facts.derivation.as_ref().unwrap();
    assert_eq!(derivation.cut_device_ids, ["cth", "ctl"]);
    assert_eq!(
        (derivation.split, derivation.application_rule),
        (None, None)
    );
    assert!(!has(
        element(&found, "eh"),
        D::SummedCtsDifferentVoltageLevel
    ));
}

/// `ct-vt-different-voltage-level` and `vt-on-other-bus` (architecture
/// 5.7).
#[test]
fn the_voltage_input() {
    // The VT on the high-voltage bus, at a terminal of the high-side CT.
    let base = with_wires(
        with_nodes(
            one_unit(
                sync("g1"),
                vec![e21("high", &["h"], "v"), e21("low", &["l"], "v")],
            ),
            vec![vt("vth")],
        ),
        "vth.p-bh.p2 vth.s~r.v",
    );
    let found = located(&base);
    assert!(codes(element(&found, "high")).is_empty());
    assert_eq!(
        codes(element(&found, "low")),
        vec![D::CtVtDifferentVoltageLevel]
    );
    // The element is located; the Error is on its own record.
    assert_eq!(row(element(&found, "low")).0, Some(8));

    // A breaker between the bus of the VT and the CT: an Info.
    let nodes = vec![
        grid("grid"),
        bus("bh"),
        breaker("52h"),
        ct("cth"),
        transformer("t1", "gsu"),
        sync("g1"),
        vt("vth"),
        relay(
            "r",
            &["h", "v"],
            vec![e21("e", &["h"], "v"), e51("e51", &["h"])],
        ),
    ];
    let found = located(&plant(
        nodes,
        "grid.t-bh.p0 bh.p1-52h.a 52h.b-cth.a cth.b-t1.hv t1.lv-g1.t vth.p-bh.p2 cth.s~r.h vth.s~r.v",
    ));
    let facts = element(&found, "e");
    assert_eq!(codes(facts), vec![D::VtOnOtherBus]);
    assert_eq!(facts.diagnostics[0].severity, Severity::Info);
    // An element that uses no voltage is not held against the VT.
    assert!(codes(element(&found, "e51")).is_empty());
    // A second CT symbol between the bus of the VT and the CT of the
    // element is enough: the message says where the VT is not, and names
    // nothing that lies between.
    let mut nodes = found_nodes_with_a_second_ct();
    nodes.push(relay("r", &["h", "v"], vec![e21("e", &["h"], "v")]));
    let found = located(&plant(
        nodes,
        "grid.t-bh.p0 bh.p1-ctx.a ctx.b-cth.a cth.b-t1.hv t1.lv-g1.t vth.p-bh.p2 cth.s~r.h vth.s~r.v",
    ));
    let facts = element(&found, "e");
    assert_eq!(codes(facts), vec![D::VtOnOtherBus]);
    assert_eq!(
        facts.diagnostics[0].message,
        "VT VTH of element e is in the voltage level of its CTs and not at one of their terminals."
    );
    // A VT that is needed and not wired: a missing connection.
    let found = located(&one_unit(sync("g1"), vec![e21("e", &["h"], "v")]));
    let facts = element(&found, "e");
    assert_eq!(facts.missing.len(), 1);
    assert_eq!(facts.missing[0].at.path, "component.inputs[2]");
    // A VT that is wired and whose primary is connected to nothing is in
    // the voltage level of no CT.
    let found = located(&with_wires(
        with_nodes(
            one_unit(sync("g1"), vec![e21("e", &["h"], "v")]),
            vec![vt("vth")],
        ),
        "vth.s~r.v",
    ));
    let facts = element(&found, "e");
    assert_eq!(codes(facts), vec![D::CtVtDifferentVoltageLevel]);
    assert!(facts.missing.is_empty());

    // An element without a relay location node is held against the level
    // of its CTs all the same: on the low-voltage side of a UAT (row 1)
    // with its VT on the generator bus, and with its VT on its own bus.
    let low_side = |bus_of_the_vt: &str| {
        located(&with_wires(
            with_nodes(unit_with_uat(vec![e21("ex", &["x"], "v")]), vec![vt("vtx")]),
            &format!("vtx.p-{bus_of_the_vt}.p3 vtx.s~r.v"),
        ))
    };
    let found = low_side("bg");
    let facts = element(&found, "ex");
    assert_eq!(row(facts), (Some(1), Some(C::UatLowSide), None));
    assert_eq!(codes(facts), vec![D::CtVtDifferentVoltageLevel]);
    let found = low_side("ba");
    assert!(codes(element(&found, "ex")).is_empty());
}

/// `no-gsu-on-path` (architecture 5.5, further rule 2).
#[test]
fn no_gsu_on_path() {
    let mut plant = both_sides();
    plant["nodes"][3]["component"]["role"] = json!("interconnection");
    let found = located(&plant);
    let facts = element(&found, "eh");
    assert_eq!(codes(facts), vec![D::NoGsuOnPath]);
    // The class and the application are still derived.
    assert_eq!(
        row(facts),
        (
            Some(6),
            Some(C::Interconnection),
            Some(A::InterconnectionSync)
        )
    );
    assert!(!has(element(&located(&both_sides()), "eh"), D::NoGsuOnPath));
}

/// `two-gsu-in-series` (architecture 5.5, further rule 3).
#[test]
fn two_gsu_in_series() {
    let series = |second_role: &str| {
        let nodes = vec![
            grid("grid"),
            ct("cth"),
            transformer("t1", "gsu"),
            ct("ctm"),
            transformer("t2", second_role),
            ct("ctl"),
            sync("g1"),
            relay(
                "r",
                &["h", "m", "l"],
                vec![e51("eh", &["h"]), e51("em", &["m"]), e51("el", &["l"])],
            ),
        ];
        located(&plant(
            nodes,
            "grid.t-cth.a cth.b-t1.hv t1.lv-ctm.a ctm.b-t2.hv t2.lv-ctl.a ctl.b-g1.t cth.s~r.h ctm.s~r.m ctl.s~r.l",
        ))
    };
    let found = series("gsu");
    for id in ["eh", "em", "el"] {
        assert_eq!(codes(element(&found, id)), vec![D::TwoGsuInSeries], "{id}");
    }
    let found = series("collector");
    for id in ["eh", "em", "el"] {
        assert!(codes(element(&found, id)).is_empty(), "{id}");
    }
}

/// `transformer-role-missing` (architecture 4.2): on every element with a
/// node of its `T` connected to the transformer, with the UATs joined; for
/// the study when no element is.
#[test]
fn transformer_role_missing() {
    let beside = |role: &str| {
        located(&with_wires(
            with_nodes(both_sides(), vec![transformer("tx", role), load("lx")]),
            "bh.p2-tx.hv tx.lv-lx.t",
        ))
    };
    let found = beside("");
    for id in ["eh", "el"] {
        let facts = element(&found, id);
        assert_eq!(codes(facts), vec![D::TransformerRoleMissing], "{id}");
        let at = facts.diagnostics[0].at.as_ref().unwrap();
        assert_eq!(
            (at.node_id.as_deref(), at.path.as_str()),
            (Some("tx"), "component.role")
        );
    }
    assert!(!study_has(&found, D::TransformerRoleMissing));
    let found = beside("other");
    assert!(found.elements.iter().all(|f| f.diagnostics.is_empty()));
    // A transformer no element is connected to.
    let found = located(&with_nodes(both_sides(), vec![transformer("tx", "")]));
    assert!(study_has(&found, D::TransformerRoleMissing));
    assert!(found.elements.iter().all(|f| f.diagnostics.is_empty()));
}

/// `transformer-role-suspect` (architecture 4.2, "Checks"): a Warning at
/// the transformer, for the study.
#[test]
fn transformer_role_suspect() {
    let suspect = |found: &Located| -> Vec<String> {
        (found.diagnostics.iter())
            .filter(|d| d.code == D::TransformerRoleSuspect)
            .map(|d| d.at.as_ref().unwrap().node_id.clone().unwrap())
            .collect()
    };
    // A generating unit behind a transformer of role `other`.
    let mut plant_json = both_sides();
    plant_json["nodes"][3]["component"]["role"] = json!("other");
    let found = located(&plant_json);
    assert_eq!(suspect(&found), ["t1"]);
    assert_eq!(found.diagnostics[0].severity, Severity::Warning);
    // A collector transformer on the system side of the GSU.
    let chain = |first: &str, second: &str| {
        let nodes = vec![
            grid("grid"),
            transformer("ta", first),
            transformer("tb", second),
            sync("g1"),
        ];
        located(&plant(nodes, "grid.t-ta.hv ta.lv-tb.hv tb.lv-g1.t"))
    };
    assert_eq!(suspect(&chain("collector", "gsu")), ["ta"]);
    assert!(suspect(&chain("interconnection", "gsu")).is_empty());
    assert!(suspect(&chain("gsu", "collector")).is_empty());
    // A GSU drawn the wrong way round.
    let reversed = plant(
        vec![grid("grid"), transformer("t1", "gsu"), sync("g1")],
        "grid.t-t1.lv t1.hv-g1.t",
    );
    assert_eq!(suspect(&located(&reversed)), ["t1"]);
    assert!(suspect(&located(&both_sides())).is_empty());
    // A transformer of role `other` that supplies load only.
    let nodes = vec![grid("grid"), transformer("ts", "other"), load("la")];
    assert!(suspect(&located(&plant(nodes, "grid.t-ts.hv ts.lv-la.t"))).is_empty());
}

/// `transformer-winding-order` (architecture 4.2, "Port names and rated
/// voltages").
#[test]
fn transformer_winding_order() {
    let mut plant_json = both_sides();
    plant_json["nodes"][3]["component"]["hvKv"] = json!(13.8);
    plant_json["nodes"][3]["component"]["lvKv"] = json!(345.0);
    let found = located(&plant_json);
    for id in ["eh", "el"] {
        assert_eq!(
            codes(element(&found, id)),
            vec![D::TransformerWindingOrder],
            "{id}"
        );
    }
    assert!(!study_has(&found, D::TransformerWindingOrder));
    // Equal voltages raise nothing.
    plant_json["nodes"][3]["component"]["hvKv"] = json!(345.0);
    let found = located(&plant_json);
    assert!(found.elements.iter().all(|f| f.diagnostics.is_empty()));
    // A UAT with its high-voltage winding on the other port: the element
    // on its low-voltage side (row 1) is concerned, and the element at its
    // terminals as well.
    let mut uat = unit_with_uat(vec![e51("eu", &["u"]), e51("ex", &["x"])]);
    uat["nodes"][6]["component"]["hvKv"] = json!(4.16);
    uat["nodes"][6]["component"]["lvKv"] = json!(13.8);
    let found = located(&uat);
    assert_eq!(
        codes(element(&found, "ex")),
        vec![D::TransformerWindingOrder]
    );
    assert_eq!(
        codes(element(&found, "eu")),
        vec![D::TransformerWindingOrder]
    );
    // A transformer that no element depends on: once for the study.
    let mut apart = with_nodes(both_sides(), vec![transformer("tx", "other")]);
    apart["nodes"][7]["component"]["hvKv"] = json!(1.0);
    let found = located(&apart);
    assert!(study_has(&found, D::TransformerWindingOrder));
    assert!(found.elements.iter().all(|f| f.diagnostics.is_empty()));
}

/// `open-device-bounds-element` (architecture 5.4, item 3).
#[test]
fn open_device_bounds_element() {
    let tie = |device: Value| {
        located(&with_wires(
            with_nodes(both_sides(), vec![device, load("lx")]),
            "g1.t-52x.a 52x.b-lx.t",
        ))
    };
    let found = tie(open_breaker("52x"));
    for id in ["eh", "el"] {
        let facts = element(&found, id);
        assert_eq!(codes(facts), vec![D::OpenDeviceBoundsElement], "{id}");
        assert_eq!(facts.diagnostics[0].severity, Severity::Warning);
        assert_eq!(
            facts.diagnostics[0].related[0].node_id.as_deref(),
            Some("52x")
        );
    }
    let found = tie(breaker("52x"));
    assert!(found.elements.iter().all(|f| f.diagnostics.is_empty()));
}

/// The diagnostics of the operating configurations (architecture 7, items
/// 2, 5, 8, 13 and 14) on the elements they concern.
#[test]
fn operating_configurations_on_the_elements() {
    let base = || unit_with_uat(vec![e51("et", &["t"]), e51("eu", &["u"])]);
    // `unit-dependence-invalid`: every enabled element whose units in
    // effect are not empty.
    let mut invalid = base();
    invalid["operatingConfigurations"] =
        json!({ "dependences": [{ "unit": "g1", "runsOnlyWith": ["la"] }] });
    let found = located(&invalid);
    assert_eq!(codes(element(&found, "et")), vec![D::UnitDependenceInvalid]);
    assert!(element(&found, "et").configurations.is_empty());
    assert!(codes(element(&found, "eu")).is_empty());
    assert!(!study_has(&found, D::UnitDependenceInvalid));
    // Without an element it concerns: once for the study.
    let mut alone = plant(vec![grid("grid"), sync("g1")], "grid.t-g1.t");
    alone["operatingConfigurations"] = invalid["operatingConfigurations"].clone();
    assert!(study_has(&located(&alone), D::UnitDependenceInvalid));

    // `configuration-entry-not-applied`: for the study.
    let mut stale = base();
    stale["operatingConfigurations"] =
        json!({ "changes": [{ "inService": ["g7"], "evaluated": false }] });
    let found = located(&stale);
    assert!(study_has(&found, D::ConfigurationEntryNotApplied));
    assert!(found.elements.iter().all(|f| f.diagnostics.is_empty()));
    assert_eq!(element(&found, "et").configurations.len(), 1);

    // `no-configuration-with-unit-behind` and `unit-never-in-service`: the
    // only state with the unit in service is de-selected.
    let mut never = base();
    never["operatingConfigurations"] =
        json!({ "changes": [{ "inService": ["g1"], "evaluated": false, "reason": "test" }] });
    let found = located(&never);
    let facts = element(&found, "et");
    assert_eq!(
        codes(facts),
        vec![D::NoConfigurationWithUnitBehind, D::UnitNeverInService]
    );
    assert!(facts.configurations.is_empty());
    assert_eq!(ids(&facts.relevant_units), ["g1"]);
    assert!(codes(element(&found, "eu")).is_empty());
    assert!(!study_has(&found, D::UnitNeverInService));
    // No element has the unit behind it: once for the study.
    let mut alone = plant(vec![grid("grid"), sync("g1")], "grid.t-g1.t");
    alone["operatingConfigurations"] = never["operatingConfigurations"].clone();
    assert!(study_has(&located(&alone), D::UnitNeverInService));
}

/// `aggregate-configuration-not-evaluated` (architecture 7, item 14): by a
/// de-selection, and by an entered Real Power.
#[test]
fn aggregate_configuration_not_evaluated() {
    let base = || {
        two_units(
            sync("g1"),
            sync("g2"),
            vec![e51("et", &["t"]), e51("ea", &["a"])],
        )
    };
    let found = located(&base());
    assert_eq!(element(&found, "et").configurations.len(), 3);
    assert!(found.elements.iter().all(|f| f.diagnostics.is_empty()));
    // The state with the second unit in service is de-selected.
    let mut deselected = base();
    deselected["operatingConfigurations"] =
        json!({ "changes": [{ "inService": ["g2"], "evaluated": false, "reason": "test" }] });
    let found = located(&deselected);
    let facts = element(&found, "et");
    assert_eq!(
        codes(facts),
        vec![D::UnitNeverInService, D::AggregateConfigurationNotEvaluated]
    );
    let aggregate = &facts.diagnostics[1];
    assert_eq!(aggregate.severity, Severity::Warning);
    assert_eq!(aggregate.related.len(), 2);
    assert_eq!(facts.configurations.len(), 1);
    // The element of the first unit alone has all its generation in
    // service.
    assert!(codes(element(&found, "ea")).is_empty());
    // A Real Power entered for the unit in its state.
    let mut entered = base();
    entered["operatingConfigurations"] = json!({ "changes": [{ "inService": ["g1"],
        "realPower": [{ "unit": "g1", "mw": 60.0, "reference": "test" }] }] });
    let found = located(&entered);
    assert_eq!(
        codes(element(&found, "ea")),
        vec![D::AggregateConfigurationNotEvaluated]
    );
    assert!(element(&found, "ea").diagnostics[0].message.contains("G1"));
    assert_eq!(
        codes(element(&found, "et")),
        vec![D::AggregateConfigurationNotEvaluated]
    );
}

/// Above the bound of combinations nothing is formed and no reduced set is
/// chosen (architecture 7, item 9): a missing input of kind `choice` at
/// `operatingConfigurations`.
#[test]
fn above_the_bound_of_combinations() {
    let feeders = |count: usize| {
        let mut nodes = vec![grid("grid"), ct("ctt"), transformer("t1", "gsu"), bus("bg")];
        let mut wires = String::from("grid.t-ctt.a ctt.b-t1.hv t1.lv-bg.p0 ctt.s~r.i");
        for unit in 1..=count {
            nodes.push(sync(&format!("g{unit}")));
            wires.push_str(&format!(" bg.p{unit}-g{unit}.t"));
        }
        nodes.push(relay("r", &["i"], vec![e51("e", &["i"])]));
        located(&plant(nodes, &wires))
    };
    // Eight independent units: 2^8 = 256 combinations, 255 of them with a
    // unit in service.
    let found = feeders(8);
    let facts = element(&found, "e");
    assert!(!facts.above_bound && facts.missing.is_empty());
    assert_eq!(facts.configurations.len(), 255);
    // Nine: 512.
    let found = feeders(9);
    let facts = element(&found, "e");
    assert!(facts.above_bound && facts.configurations.is_empty());
    assert_eq!(facts.missing.len(), 1);
    let missing = &facts.missing[0];
    assert_eq!(
        (missing.at.target, missing.at.path.as_str()),
        (RefTarget::Project, "operatingConfigurations")
    );
    assert_eq!(missing.kind, crate::result::MissingKind::Choice);
    assert_eq!(
        missing.expects,
        "More than 256 combinations of operating configurations for this element; the tool evaluates up to 256. On the page Operating configurations, de-select the states that do not occur."
    );
    assert!(facts.diagnostics.is_empty());
}

/// `statement-on-only-path` (architecture 16.4, kind `notSubject`, item 3).
#[test]
fn statement_on_only_path() {
    let stated = |mut element: Value| {
        element["elementOverride"] = json!({ "kind": "notSubject", "statementType": "transmissionLine",
            "reason": "Line of the Transmission system", "reference": "Record 1", "by": "A. Reviewer", "date": "2026-01-01" });
        element
    };
    let found = located(&one_unit(
        sync("g1"),
        vec![stated(e51("eh", &["h"])), e51("el", &["l"])],
    ));
    let facts = element(&found, "eh");
    assert_eq!(codes(facts), vec![D::StatementOnOnlyPath]);
    let raised = &facts.diagnostics[0];
    assert_eq!(
        raised.at.as_ref().unwrap().path,
        "elementOverride.statementType"
    );
    assert_eq!(raised.related[0].node_id.as_deref(), Some("g1"));
    assert!(raised
        .message
        .contains("this element is the only connection of G1 to the Transmission system"));
    // The statement changes nothing of the derivation.
    assert_eq!(
        row(facts),
        (
            Some(6),
            Some(C::Interconnection),
            Some(A::InterconnectionSync)
        )
    );
    assert!(codes(element(&found, "el")).is_empty());
    // On one of two lines the cut does not split: no Warning.
    let found = located(&two_lines(vec![stated(e51("e", &["i"]))]));
    assert!(codes(element(&found, "e")).is_empty());
    // Another statement on the only path: no Warning.
    let mut other = stated(e51("eh", &["h"]));
    other["elementOverride"]["statementType"] = json!("notLoadResponsive");
    let found = located(&one_unit(sync("g1"), vec![other]));
    assert!(codes(element(&found, "eh")).is_empty());
}

// ---------------------------------------------------------------------------
// Not supported (architecture 16.3), each reason raised, lifted and absent
// ---------------------------------------------------------------------------

fn calculation(fields: Value) -> Value {
    let mut entered = json!({ "kind": "calculation", "reason": "Test", "reference": "Record 1",
        "by": "A. Reviewer", "date": "2026-01-01" });
    for (key, value) in fields.as_object().unwrap() {
        entered[key] = value.clone();
    }
    entered
}

fn overridden(mut element: Value, fields: Value) -> Value {
    element["elementOverride"] = calculation(fields);
    element
}

/// `parallel-paths`: lifted by the application and the units; a
/// generator-side application also needs the option and the voltage.
#[test]
fn parallel_paths_and_what_lifts_it() {
    let on_line = |fields: Value| {
        let mut plant = two_lines(vec![overridden(e51("e", &["i"]), fields)]);
        plant["study"] = json!({ "parallelExportPaths": "notEvaluated" });
        located(&plant)
    };
    // The application and the units of the criterion.
    let found = on_line(json!({ "application": "interconnectionSync", "unitsBehind": ["g1"] }));
    let facts = element(&found, "e");
    assert_eq!(reasons(facts), vec![(N::ParallelPaths, true)]);
    // Architecture 16.4, rule 8: the class of the selected application, the
    // first node of `T`, and no place for a simulation.
    assert_eq!(
        row(facts),
        (
            Some(3),
            Some(C::Interconnection),
            Some(A::InterconnectionSync)
        )
    );
    let derivation = facts.derivation.as_ref().unwrap();
    assert_eq!(derivation.relay_location_node_ids, ["l1", "ct1"]);
    assert_eq!(derivation.simulation_location, None);
    assert!(derivation.behind_node_ids.is_empty());
    assert_eq!(ids(&facts.units_in_effect), ["g1"]);
    assert!(facts.units_behind.is_empty());
    assert_eq!(facts.configurations.len(), 1);
    // A generator-side application without the option and the voltage.
    let found = on_line(json!({ "application": "gsuSync", "unitsBehind": ["g1"] }));
    assert_eq!(
        reasons(element(&found, "e")),
        vec![(N::ParallelPaths, false)]
    );
    assert_eq!(row(element(&found, "e")), (Some(3), None, Some(A::GsuSync)));
    let found = on_line(
        json!({ "application": "gsuSync", "unitsBehind": ["g1"], "option": "8a", "voltageKv": 13.8 }),
    );
    assert_eq!(
        reasons(element(&found, "e")),
        vec![(N::ParallelPaths, true)]
    );
    assert_eq!(row(element(&found, "e")).1, Some(C::GeneratorSide));
    // The application alone does not lift it.
    let found = on_line(json!({ "application": "interconnectionSync" }));
    assert_eq!(
        reasons(element(&found, "e")),
        vec![(N::ParallelPaths, false)]
    );
    // A self-contained override lifts it; nothing of the topology is used
    // and the element has no class of the tool's own.
    let found = on_line(
        json!({ "application": "interconnectionSync", "option": "15a",
        "load": { "criterionMw": 92.0, "criterionMvar": 127.5 }, "voltageKv": 293.25 }),
    );
    let facts = element(&found, "e");
    assert_eq!(reasons(facts), vec![(N::ParallelPaths, true)]);
    assert!(facts.determined.self_contained);
    assert_eq!(row(facts), (Some(3), None, Some(A::InterconnectionSync)));
    // An override that is not finished is not applied: the reason stands,
    // and the missing input names the field.
    let mut plant = two_lines(vec![e51("e", &["i"])]);
    plant["study"] = json!({ "parallelExportPaths": "notEvaluated" });
    plant["nodes"][8]["component"]["elements"][0]["elementOverride"] = json!({ "kind": "calculation", "application": "interconnectionSync", "unitsBehind": ["g1"], "by": "A. Reviewer", "date": "2026-01-01" });
    let found = located(&plant);
    let facts = element(&found, "e");
    assert_eq!(reasons(facts), vec![(N::ParallelPaths, false)]);
    assert_eq!(facts.application, None);
    assert_eq!(facts.missing.len(), 1);
    assert_eq!(facts.missing[0].at.path, "elementOverride.reason");
}

/// `no-table1-criterion`: a 21 or a 51V-C at a UAT, a 51V-C at the
/// interconnection; lifted by the application and the option.
#[test]
fn no_table1_criterion() {
    let found = located(&unit_with_uat(vec![
        e21("e21", &["u"], "v"),
        e51vc("e51vc", &["u"], "v"),
        e51("e51", &["u"]),
        overridden(
            e21("lifted", &["u"], "v"),
            json!({ "application": "syncGenerator", "option": "1a" }),
        ),
        overridden(
            e21("application", &["u"], "v"),
            json!({ "application": "syncGenerator" }),
        ),
        overridden(e21("stays", &["u"], "v"), json!({ "application": "uat" })),
    ]));
    for id in ["e21", "e51vc"] {
        let facts = element(&found, id);
        assert_eq!(reasons(facts), vec![(N::NoTable1Criterion, false)], "{id}");
        assert_eq!(facts.not_supported[0].related, ["tu"]);
        assert_eq!(row(facts), (Some(4), Some(C::Uat), Some(A::Uat)));
    }
    assert!(reasons(element(&found, "e51")).is_empty());
    let facts = element(&found, "lifted");
    assert_eq!(reasons(facts), vec![(N::NoTable1Criterion, true)]);
    assert_eq!(row(facts), (Some(4), Some(C::Uat), Some(A::SyncGenerator)));
    // The application alone: the reason stands until the option is entered.
    assert_eq!(
        reasons(element(&found, "application")),
        vec![(N::NoTable1Criterion, false)]
    );
    assert_eq!(
        reasons(element(&found, "stays")),
        vec![(N::NoTable1Criterion, false)]
    );
    // A 51V-C at the interconnection; none of its UATs to name.
    let found = located(&one_unit(
        sync("g1"),
        vec![
            e51vc("e51vc", &["h"], "v"),
            overridden(
                e51vc("lifted", &["h"], "v"),
                json!({ "application": "interconnectionSync", "option": "15a" }),
            ),
            // A cell "none" selected on an element whose derived cell is not.
            overridden(
                e51("selected", &["l"]),
                json!({ "application": "interconnectionSync" }),
            ),
            overridden(
                e51vc("selected-none", &["l"], "v"),
                json!({ "application": "interconnectionSync" }),
            ),
        ],
    ));
    let facts = element(&found, "e51vc");
    assert_eq!(reasons(facts), vec![(N::NoTable1Criterion, false)]);
    assert!(facts.not_supported[0].related.is_empty());
    // Nor is a UAT of the plant named at the interconnection: the UAT is in
    // the part behind, and the cell "none" is not that of a UAT.
    let nodes = vec![
        grid("grid"),
        ct("cth"),
        transformer("t1", "gsu"),
        bus("bg"),
        sync("g1"),
        transformer("tu", "uat"),
        load("la"),
        vt("vth"),
        relay("r", &["h", "v"], vec![e51vc("e51vc", &["h"], "v")]),
    ];
    let with_uat = located(&plant(
        nodes,
        "grid.t-cth.a cth.b-t1.hv t1.lv-bg.p0 bg.p1-g1.t bg.p2-tu.hv tu.lv-la.t vth.p-cth.a cth.s~r.h vth.s~r.v",
    ));
    let facts = element(&with_uat, "e51vc");
    assert_eq!(
        row(facts),
        (
            Some(6),
            Some(C::Interconnection),
            Some(A::InterconnectionSync)
        )
    );
    assert_eq!(reasons(facts), vec![(N::NoTable1Criterion, false)]);
    assert!(facts.not_supported[0].related.is_empty());
    assert_eq!(
        reasons(element(&found, "lifted")),
        vec![(N::NoTable1Criterion, true)]
    );
    assert!(reasons(element(&found, "selected")).is_empty());
    assert_eq!(
        reasons(element(&found, "selected-none")),
        vec![(N::NoTable1Criterion, false)]
    );
}

/// `shared-uat-feeder`: more than the UAT is supplied through the same
/// CTs. The class stays `uat`. Lifted by Option 13a with the criterion.
#[test]
fn shared_uat_feeder() {
    let shared = |element: Value| {
        located(&with_wires(
            with_nodes(unit_with_uat(vec![element]), vec![load("lb")]),
            "lb.t-tu.hv",
        ))
    };
    let found = shared(e51("eu", &["u"]));
    let facts = element(&found, "eu");
    assert_eq!(reasons(facts), vec![(N::SharedUatFeeder, false)]);
    assert_eq!(facts.not_supported[0].related, ["tu", "lb"]);
    assert_eq!(row(facts), (Some(4), Some(C::Uat), Some(A::Uat)));
    let found = shared(overridden(
        e51("eu", &["u"]),
        json!({ "option": "13a", "load": { "criterionMw": 5.0, "criterionMvar": 3.0 } }),
    ));
    assert_eq!(
        reasons(element(&found, "eu")),
        vec![(N::SharedUatFeeder, true)]
    );
    // Option 13a alone names an option on an element that carries the
    // reason: no election, and the reason stands.
    let found = shared(overridden(e51("eu", &["u"]), json!({ "option": "13a" })));
    let facts = element(&found, "eu");
    assert_eq!(reasons(facts), vec![(N::SharedUatFeeder, false)]);
    assert!(facts.determined.applied && !facts.determined.election);
    // The UAT alone behind its CTs.
    let found = located(&unit_with_uat(vec![e51("eu", &["u"])]));
    assert!(reasons(element(&found, "eu")).is_empty());
    // A closed bypass around the UAT: its low-voltage winding lies in the
    // part behind as well. The UAT is named once, then the other
    // equipment.
    let found = located(&with_wires(
        with_nodes(unit_with_uat(vec![e51("eu", &["u"])]), vec![breaker("kb")]),
        "kb.a-tu.hv kb.b-ba.p2",
    ));
    let facts = element(&found, "eu");
    assert_eq!(reasons(facts), vec![(N::SharedUatFeeder, false)]);
    assert_eq!(facts.not_supported[0].related, ["tu", "la"]);
}

/// `summed-inputs-different-ratio`: no override lifts it.
#[test]
fn summed_inputs_different_ratio() {
    let summed = |element: Value| {
        let mut plant = two_units(sync("g1"), sync("g2"), vec![element]);
        plant["nodes"][6] = ct_of("ct2", 2000.0);
        located(&plant)
    };
    let found = summed(e51("sum", &["a", "b"]));
    let facts = element(&found, "sum");
    assert_eq!(reasons(facts), vec![(N::SummedInputsDifferentRatio, false)]);
    assert_eq!(facts.not_supported[0].related, ["ct1", "ct2"]);
    // The cut is made all the same.
    assert_eq!(ids(&facts.units_behind), ["g1", "g2"]);
    let found = summed(overridden(
        e51("sum", &["a", "b"]),
        json!({ "application": "gsuSync", "option": "8a",
            "load": { "criterionMw": 184.0, "criterionMvar": 255.0 }, "voltageKv": 13.1 }),
    ));
    let facts = element(&found, "sum");
    assert!(facts.determined.self_contained);
    assert_eq!(reasons(facts), vec![(N::SummedInputsDifferentRatio, false)]);
    // Equal ratios: evaluated on the sum.
    let found = located(&two_units(
        sync("g1"),
        sync("g2"),
        vec![e51("sum", &["a", "b"])],
    ));
    assert!(reasons(element(&found, "sum")).is_empty());
    // A ratio that cannot be formed is not compared, and the others are
    // (5.1, item 4): three inputs, the rating of the first CT not entered,
    // the other two CTs 1000:5 and 2000:5.
    let three = |second: f64| {
        let mut plant = two_units(sync("g1"), sync("g2"), vec![e51("sum", &["t", "a", "b"])]);
        plant["nodes"][2]["component"]["primaryA"] = Value::Null;
        plant["nodes"][6] = ct_of("ct2", second);
        located(&plant)
    };
    assert_eq!(
        reasons(element(&three(2000.0), "sum")),
        vec![(N::SummedInputsDifferentRatio, false)]
    );
    assert!(reasons(element(&three(1000.0), "sum")).is_empty());
    // The programmed ratios differ, the installed ones are equal.
    let mut programmed = two_units(sync("g1"), sync("g2"), vec![e51("sum", &["a", "b"])]);
    programmed["nodes"][8]["component"]["inputs"][2]["config"]["ctPrimaryA"] = json!(1200.0);
    let found = located(&programmed);
    assert_eq!(
        reasons(element(&found, "sum")),
        vec![(N::SummedInputsDifferentRatio, false)]
    );
}

/// `generation-behind-uat`: on every enabled element, once for each such
/// unit; lifted by a self-contained override alone.
#[test]
fn generation_behind_uat() {
    let behind = |elements: Vec<Value>| {
        located(&with_wires(
            with_nodes(unit_with_uat(elements), vec![sync("gx")]),
            "gx.t-ba.p2",
        ))
    };
    let found = behind(vec![
        e51("et", &["t"]),
        e51("ex", &["x"]),
        overridden(
            e51("own", &["t"]),
            json!({ "application": "gsuSync", "option": "8a",
            "load": { "criterionMw": 92.0, "criterionMvar": 127.5 }, "voltageKv": 13.1 }),
        ),
        overridden(
            e51("units", &["t"]),
            json!({ "application": "gsuSync", "unitsBehind": ["g1"] }),
        ),
    ]);
    for id in ["et", "ex", "units"] {
        let facts = element(&found, id);
        assert_eq!(
            reasons(facts),
            vec![(N::GenerationBehindUat, false)],
            "{id}"
        );
        assert_eq!(facts.not_supported[0].related, ["gx", "tu"]);
        assert_eq!(
            facts.not_supported[0].text,
            "Generating unit GX is connected on the low-voltage side of unit auxiliary transformer TU. The tool treats a unit auxiliary transformer as a load and does not place this unit."
        );
        assert!(!has(facts, D::GeneratingUnitNotConnected));
    }
    assert_eq!(
        reasons(element(&found, "own")),
        vec![(N::GenerationBehindUat, true)]
    );
    let found = located(&unit_with_uat(vec![e51("et", &["t"])]));
    assert!(reasons(element(&found, "et")).is_empty());
    // A name is put into the text as it is, also one that holds the
    // placeholder of the catalogue.
    let mut named = with_wires(
        with_nodes(unit_with_uat(vec![e51("et", &["t"])]), vec![sync("gx")]),
        "gx.t-ba.p2",
    );
    named["nodes"][11]["name"] = json!("G {name}");
    let found = located(&named);
    assert_eq!(
        element(&found, "et").not_supported[0].text,
        "Generating unit G {name} is connected on the low-voltage side of unit auxiliary transformer TU. The tool treats a unit auxiliary transformer as a load and does not place this unit."
    );
}

/// The reasons stand in the order of the table of architecture 16.3, and a
/// reason raised by a later layer is put at its place.
#[test]
fn the_reasons_stand_in_the_order_of_the_table() {
    // A 21 at a UAT feeder that supplies a load as well, in a plant with a
    // unit behind the UAT.
    let found = located(&with_wires(
        with_nodes(
            unit_with_uat(vec![e21("e", &["u"], "v")]),
            vec![load("lb"), sync("gx")],
        ),
        "lb.t-tu.hv gx.t-ba.p2",
    ));
    let facts = element(&found, "e");
    assert_eq!(
        reasons(facts),
        vec![
            (N::NoTable1Criterion, false),
            (N::SharedUatFeeder, false),
            (N::GenerationBehindUat, false)
        ]
    );
    let mut list = facts.not_supported.clone();
    crate::eval::not_supported::place(
        &mut list,
        crate::eval::not_supported::raised_later(N::ParallelGsu, vec!["t1".to_string()], false),
    );
    let order: Vec<N> = list.iter().map(|reason| reason.code).collect();
    assert_eq!(
        order,
        [
            N::ParallelGsu,
            N::NoTable1Criterion,
            N::SharedUatFeeder,
            N::GenerationBehindUat
        ]
    );
    assert!(!list[0].text.is_empty() && !list[0].way_forward.is_empty());
    // No message of the engine holds the feature-request contact.
    for reason in &list {
        assert!(!reason
            .text
            .contains(crate::catalog::FEATURE_REQUEST_CONTACT));
        assert!(!reason
            .way_forward
            .contains(crate::catalog::FEATURE_REQUEST_CONTACT));
    }
}

// ---------------------------------------------------------------------------
// The override of an element, as far as the location reads it (16.4)
// ---------------------------------------------------------------------------

/// The application and the units in effect, the election, and an override
/// that cannot be applied.
#[test]
fn the_override_as_the_location_reads_it() {
    let found = located(&two_units(
        sync("g1"),
        sync("g2"),
        vec![
            // An election: an option of the derived cell, alone.
            json!({ "id": "elected", "function": { "type": "overcurrent" }, "currentInputs": ["t"],
                "elementOverride": { "kind": "calculation", "option": "8a" } }),
            // The units of the criterion replaced.
            overridden(e51("units", &["t"]), json!({ "unitsBehind": ["g2"] })),
            // An option of another family: not applied.
            overridden(e51("family", &["t"]), json!({ "option": "7a" })),
            // An application for the other generation type.
            overridden(e51("type", &["t"]), json!({ "application": "gsuAsync" })),
            // A unit that is none, and one named twice.
            overridden(
                e51("unit", &["t"]),
                json!({ "unitsBehind": ["bg", "g1", "g1"] }),
            ),
            // An own evaluation and a statement change nothing here.
            json!({ "id": "own", "function": { "type": "overcurrent" }, "currentInputs": ["t"],
                "elementOverride": { "kind": "ownEvaluation", "reason": "r", "reference": "x", "by": "A. Reviewer", "date": "2026-01-01" } }),
        ],
    ));
    let facts = element(&found, "elected");
    assert!(facts.determined.applied && facts.determined.election);
    assert!(facts.missing.is_empty() && facts.diagnostics.is_empty());
    assert_eq!(
        row(facts),
        (Some(9), Some(C::GeneratorSide), Some(A::GsuSync))
    );

    let facts = element(&found, "units");
    assert!(facts.determined.applied && !facts.determined.election);
    assert_eq!(ids(&facts.units_behind), ["g1", "g2"]);
    assert_eq!(ids(&facts.units_in_effect), ["g2"]);
    // The units of the calculation stay those of the zone (item 17).
    assert_eq!(ids(&facts.relevant_units), ["g1", "g2"]);
    assert!(facts
        .configurations
        .iter()
        .all(|c| c.summary.in_service.iter().any(|u| u.id == "g2")));

    for (id, path) in [
        ("family", "elementOverride.option"),
        ("type", "elementOverride.application"),
    ] {
        let facts = element(&found, id);
        assert!(!facts.determined.applied, "{id}");
        let raised: Vec<_> = (facts.diagnostics.iter())
            .filter(|d| d.code == D::OverrideInvalid)
            .collect();
        assert_eq!(raised.len(), 1, "{id}");
        assert_eq!(raised[0].at.as_ref().unwrap().path, path, "{id}");
        // Not applied: the application the tool derives.
        assert_eq!(facts.application, Some(A::GsuSync), "{id}");
        assert_eq!(ids(&facts.units_in_effect), ["g1", "g2"]);
    }
    let facts = element(&found, "unit");
    let paths: Vec<&str> = (facts.diagnostics.iter())
        .filter(|d| d.code == D::OverrideInvalid)
        .map(|d| d.at.as_ref().unwrap().path.as_str())
        .collect();
    assert_eq!(
        paths,
        [
            "elementOverride.unitsBehind[0]",
            "elementOverride.unitsBehind[2]"
        ]
    );

    let facts = element(&found, "own");
    assert!(!facts.determined.applied && facts.diagnostics.is_empty() && facts.missing.is_empty());
    assert_eq!(
        row(facts),
        (Some(9), Some(C::GeneratorSide), Some(A::GsuSync))
    );
}

// ---------------------------------------------------------------------------
// The zones and what is listed with the generation behind
// ---------------------------------------------------------------------------

/// A three-winding GSU with a unit on each low-voltage winding: the
/// generator zone of an element at one unit ends at the transformer, the
/// calculation zone holds the zones of both low-voltage windings
/// (architecture 5.4, item 5, and 8.5).
#[test]
fn the_zones_at_a_three_winding_gsu() {
    let nodes = vec![
        grid("grid"),
        ct("cth"),
        transformer3("t3", "gsu"),
        ct("ct1"),
        sync("g1"),
        ct("ct2"),
        sync("g2"),
        relay(
            "r",
            &["h", "a", "b"],
            vec![
                e51("eh", &["h"]),
                e51("ea", &["a"]),
                e51("sum", &["a", "b"]),
            ],
        ),
    ];
    let found = located(&plant(
        nodes,
        "grid.t-cth.a cth.b-t3.w1 t3.w2-ct1.a ct1.b-g1.t t3.w3-ct2.a ct2.b-g2.t cth.s~r.h ct1.s~r.a ct2.s~r.b",
    ));
    let high = element(&found, "eh");
    assert_eq!(
        row(high),
        (
            Some(6),
            Some(C::Interconnection),
            Some(A::InterconnectionSync)
        )
    );
    assert_eq!(ids(&high.units_behind), ["g1", "g2"]);
    // The cell of the interconnection holds no option with a calculated
    // voltage: the relevant units are the units behind.
    assert_eq!(ids(&high.relevant_units), ["g1", "g2"]);
    let transformers = &high.derivation.as_ref().unwrap().transformers;
    assert!(
        transformers.is_empty(),
        "no transformer between the high side and the grid"
    );

    let low = element(&found, "ea");
    assert_eq!(
        row(low),
        (Some(8), Some(C::GeneratorSide), Some(A::SyncGenerator))
    );
    let derivation = low.derivation.as_ref().unwrap();
    assert_eq!(derivation.zone_unit_ids, ["g1"]);
    assert_eq!(ids(&low.units_behind), ["g1"]);
    assert_eq!(ids(&low.calculation_gsus), ["t3"]);
    assert_eq!(ids(&low.calculation_units), ["g1", "g2"]);
    assert_eq!(ids(&low.relevant_units), ["g1", "g2"]);
    assert_eq!(derivation.transformers.len(), 1);
    let on_path = &derivation.transformers[0];
    assert_eq!(
        (
            on_path.id.as_str(),
            on_path.relay_side_port.as_str(),
            on_path.grid_side_port.as_str()
        ),
        ("t3", "w2", "w1")
    );
    let path: Vec<&str> = derivation
        .path_to_grid
        .iter()
        .map(|n| n.id.as_str())
        .collect();
    assert_eq!(path, ["t3", "cth", "grid"]);
    // The CTs of two windings of one transformer lie in two voltage
    // levels: the windings are not joined.
    assert_eq!(
        codes(element(&found, "sum")),
        vec![D::SummedCtsDifferentVoltageLevel]
    );
}

/// The reactive devices in the part behind are listed with the generation
/// behind (architecture 5.6, item 1), and a reactive device beside the
/// unit ends "the unit alone" (5.4, item 6).
#[test]
fn reactive_devices_in_the_part_behind() {
    let found = located(&with_wires(
        with_nodes(both_sides(), vec![reactive("rx")]),
        "rx.t-g1.t",
    ));
    let low = element(&found, "el");
    assert_eq!(ids(&low.reactive_devices), ["rx"]);
    assert_eq!(
        row(low),
        (Some(9), Some(C::GeneratorSide), Some(A::GsuSync))
    );
    assert_eq!(ids(&element(&found, "eh").reactive_devices), ["rx"]);
    // On the high-voltage bus it is behind neither element.
    let found = located(&with_wires(
        with_nodes(both_sides(), vec![reactive("rx")]),
        "rx.t-bh.p2",
    ));
    assert!(element(&found, "el").reactive_devices.is_empty());
    assert!(element(&found, "eh").reactive_devices.is_empty());
    assert_eq!(row(element(&found, "el")).0, Some(8));
}

/// What the inputs of an element report: the CTs wired, the ratio as
/// installed and as programmed, and whether the two differ.
#[test]
fn the_inputs_as_reported() {
    let mut plant_json = both_sides();
    plant_json["nodes"][2] = ct_of("cth", 1200.0);
    let found = located(&plant_json);
    let high = &element(&found, "eh")
        .derivation
        .as_ref()
        .unwrap()
        .current_inputs;
    assert_eq!(high.len(), 1);
    assert_eq!(high[0].input_id, "h");
    assert_eq!(high[0].sources.len(), 1);
    assert_eq!(high[0].sources[0].id, "cth");
    assert!(high[0].mismatch);
    let low = &element(&found, "el")
        .derivation
        .as_ref()
        .unwrap()
        .current_inputs;
    assert!(!low[0].mismatch);
}
