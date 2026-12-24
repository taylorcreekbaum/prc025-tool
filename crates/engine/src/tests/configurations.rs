//! The operating configurations (architecture 7), asserted through the
//! functions of `crate::configurations` on small plants built here: the
//! worked plants of the rules, the entries kept when the plant changes, the
//! invalid dependences, the changes that cannot be applied, the Real Power
//! of a unit in a state, the entry of the basis record, and a property test
//! over generated plants.
//!
//! The units behind an element (`B`) and its relevant units (`R`) are given
//! by the tests, as each row of the rules names them: the derivation that
//! will supply them is not built.

use std::collections::{BTreeMap, BTreeSet};

use super::{flat, rules_between, samples};
use crate::catalog::{BasisOrigin, DiagnosticCode, MAX_COMBINATIONS, MAX_GROUP_UNITS};
use crate::configurations::{
    element_configurations, generate, Aggregate, ElementConfiguration, ElementConfigurations,
    Generated, RealPower, State,
};
use crate::model::*;
use crate::result::{
    BasisEntry, BasisKind, BasisSource, ConfigurationBasis, Diagnostic, NodeRef, RefTarget,
    Severity, StateRealPower,
};
use crate::{evaluate, new_project};

// ---------------------------------------------------------------------------
// Plants
// ---------------------------------------------------------------------------

fn s(text: &str) -> String {
    text.to_string()
}

fn ids(list: &[&str]) -> Vec<String> {
    list.iter().map(|id| s(id)).collect()
}

fn node(id: &str, name: &str, component: Component) -> Node {
    Node {
        id: s(id),
        name: s(name),
        x: 0.0,
        y: 0.0,
        rotation: 0,
        size: None,
        notes: String::new(),
        component,
    }
}

/// A synchronous unit with this reported gross Real Power, its Real Power
/// basis. Its name is its id in capitals.
fn sync(id: &str, mw: f64) -> Node {
    let unit = SyncGenerator {
        gross_mw_reported: Some(mw),
        ..SyncGenerator::default()
    };
    node(id, &id.to_uppercase(), Component::SyncGenerator(unit))
}

/// An asynchronous resource symbol. Its name is its id in capitals.
fn resource(id: &str) -> Node {
    node(
        id,
        &id.to_uppercase(),
        Component::AsyncResource(AsyncResource::default()),
    )
}

fn named(mut node: Node, name: &str) -> Node {
    node.name = s(name);
    node
}

/// A project with these nodes, in this file order, and these entries "runs
/// only when at least one of these units is in service".
fn plant(nodes: Vec<Node>, dependences: &[(&str, &[&str])]) -> Project {
    let mut project = new_project();
    project.nodes = nodes;
    project.operating_configurations.dependences = (dependences.iter())
        .map(|(unit, with)| UnitDependence {
            unit: s(unit),
            runs_only_with: ids(with),
        })
        .collect();
    project
}

/// The 2x1 plant of the worked example: the STG runs only with CTG1 or
/// CTG2. Each combustion turbine 50 MW, the steam turbine 100 MW.
fn two_on_one() -> Project {
    plant(
        vec![sync("ctg1", 50.0), sync("ctg2", 50.0), sync("stg", 100.0)],
        &[("stg", &["ctg1", "ctg2"])],
    )
}

/// The 3x1 plant: the STG runs only with CTG1, CTG2 or CTG3.
fn three_on_one() -> Project {
    plant(
        vec![
            sync("ctg1", 50.0),
            sync("ctg2", 50.0),
            sync("ctg3", 50.0),
            sync("stg", 100.0),
        ],
        &[("stg", &["ctg1", "ctg2", "ctg3"])],
    )
}

/// Unit 1, a coal-fired steam unit, and a 2x1 block of CTG2, CTG3 and STG4.
fn mixed_site() -> Project {
    plant(
        vec![
            named(sync("u1", 300.0), "Unit 1"),
            sync("ctg2", 50.0),
            sync("ctg3", 50.0),
            sync("stg4", 60.0),
        ],
        &[("stg4", &["ctg2", "ctg3"])],
    )
}

/// A change that de-selects the state with these units in service.
fn off(in_service: &[&str], out_of_service: &[&str], reason: &str) -> ConfigurationChange {
    ConfigurationChange {
        in_service: ids(in_service),
        out_of_service: ids(out_of_service),
        evaluated: false,
        reason: s(reason),
        real_power: Vec::new(),
    }
}

fn item(unit: &str, mw: f64, reference: &str) -> UnitRealPower {
    UnitRealPower {
        unit: s(unit),
        mw,
        reference: s(reference),
    }
}

/// A change that enters Real Power for units of a state that stays
/// evaluated.
fn at_mw(
    in_service: &[&str],
    out_of_service: &[&str],
    real_power: Vec<UnitRealPower>,
) -> ConfigurationChange {
    ConfigurationChange {
        in_service: ids(in_service),
        out_of_service: ids(out_of_service),
        real_power,
        ..ConfigurationChange::default()
    }
}

fn with_changes(mut project: Project, changes: Vec<ConfigurationChange>) -> Project {
    project.operating_configurations.changes = changes;
    project
}

// ---------------------------------------------------------------------------
// Reading what was generated
// ---------------------------------------------------------------------------

/// The names of the states, group by group.
fn names(generated: &Generated) -> Vec<Vec<&str>> {
    (generated.groups.iter())
        .map(|group| {
            (group.states.iter())
                .map(|state| state.summary.name.as_str())
                .collect()
        })
        .collect()
}

/// The ids of the states, group by group.
fn state_ids(generated: &Generated) -> Vec<Vec<&str>> {
    (generated.groups.iter())
        .map(|group| {
            (group.states.iter())
                .map(|state| state.summary.id.as_str())
                .collect()
        })
        .collect()
}

fn all_states(generated: &Generated) -> impl Iterator<Item = &State> {
    generated.groups.iter().flat_map(|group| &group.states)
}

/// The state with this id.
fn state<'a>(generated: &'a Generated, id: &str) -> &'a State {
    all_states(generated)
        .find(|state| state.summary.id == id)
        .unwrap_or_else(|| panic!("no state {id} is generated"))
}

/// The ids of the states that are not evaluated.
fn not_evaluated(generated: &Generated) -> Vec<&str> {
    all_states(generated)
        .filter(|state| !state.summary.evaluated)
        .map(|state| state.summary.id.as_str())
        .collect()
}

/// The configurations of an element with these units behind it and these
/// relevant units, and what the Warning of item 14 is formed from.
fn formed(
    generated: &Generated,
    behind: &[&str],
    relevant: &[&str],
) -> (Vec<ElementConfiguration>, Aggregate) {
    match element_configurations(generated, behind, relevant) {
        ElementConfigurations::Formed {
            configurations,
            aggregate,
        } => (configurations, aggregate),
        other => panic!("no configuration is formed for {behind:?} in {relevant:?}: {other:?}"),
    }
}

/// A configuration as a line: its name and, where it stands for further
/// combinations, their names: "Simple cycle CTG1 [also 1x1 with CTG1]".
fn line(configuration: &ElementConfiguration) -> String {
    let summary = &configuration.summary;
    if summary.also_stands_for.is_empty() {
        return summary.name.clone();
    }
    let also: Vec<&str> = (summary.also_stands_for.iter())
        .map(|other| other.name.as_str())
        .collect();
    format!("{} [also {}]", summary.name, also.join(", "))
}

/// The configurations of an element, each as a line, in their order.
fn configurations(generated: &Generated, behind: &[&str], relevant: &[&str]) -> Vec<String> {
    formed(generated, behind, relevant)
        .0
        .iter()
        .map(line)
        .collect()
}

fn unit_ids(units: &[NodeRef]) -> Vec<&str> {
    units.iter().map(|unit| unit.id.as_str()).collect()
}

/// Where the diagnostics with this code are: the path of one at the
/// project, the id of the node of one at a node.
fn places(diagnostics: &[Diagnostic], code: DiagnosticCode) -> Vec<String> {
    (diagnostics.iter())
        .filter(|diagnostic| diagnostic.code == code)
        .map(|diagnostic| {
            let at = diagnostic.at.as_ref().expect("a diagnostic at an input");
            match at.target {
                RefTarget::Project => at.path.clone(),
                RefTarget::Node => {
                    assert_eq!(at.path, "", "{:?}", diagnostic);
                    at.node_id.clone().expect("the id of the node")
                }
                other => panic!("{other:?}: {diagnostic:?}"),
            }
        })
        .collect()
}

fn entry(project: &Project) -> BasisEntry {
    (evaluate(project).basis.into_iter())
        .find(|entry| entry.key == "configurations")
        .expect("the record always holds the entry of the configurations")
}

const NOT_APPLIED: DiagnosticCode = DiagnosticCode::ConfigurationEntryNotApplied;
const NEVER: DiagnosticCode = DiagnosticCode::UnitNeverInService;
const INVALID: DiagnosticCode = DiagnosticCode::UnitDependenceInvalid;
const OUT_OF_RANGE: DiagnosticCode = DiagnosticCode::ValueOutOfRange;

const ALL: &str =
    "Every operating configuration that the units and their dependences allow was evaluated.";
const SELECTED: &str =
    "Only the operating configurations left selected by the user were evaluated.";
const REAL_POWER: &str =
    "A Real Power entered by the user was used in place of the Real Power basis of a unit.";
const NONE_FORMED: &str = "No operating configuration was formed: a unit dependence is invalid.";
const DEFAULT_REFERENCE: &str = "Design rules, section 7, items 3, 4 and 8 (design decision D2)";

// ---------------------------------------------------------------------------
// The worked plants (architecture 7, table "Worked plants")
// ---------------------------------------------------------------------------

/// Rows "One unit G1" and "1x1 on one GSU" of the worked plants.
///
/// Fails when a project with one group gains a state out of service, when
/// the unit of a group of one is not named by its own name, when the STG of
/// a 1x1 is a state without its CTG, when the two states are not named
/// "Simple cycle CTG" and "1x1" in this order, when a relay of the 1x1 is
/// evaluated in a state without a unit behind it, and when the
/// configuration with more relevant units in service does not come first.
#[test]
fn one_unit_and_a_one_on_one() {
    let generated = generate(&plant(vec![sync("g1", 100.0)], &[]));
    assert!(!generated.invalid && generated.diagnostics.is_empty());
    assert_eq!(names(&generated), [["G1"]]);
    assert_eq!(state_ids(&generated), [["g1"]]);
    assert_eq!(unit_ids(&generated.groups[0].units), ["g1"]);
    // Every relay: "G1".
    assert_eq!(configurations(&generated, &["g1"], &["g1"]), ["G1"]);
    let (configuration, aggregate) = formed(&generated, &["g1"], &["g1"]);
    assert_eq!(configuration[0].summary.id, "g1");
    assert_eq!(unit_ids(&configuration[0].summary.in_service), ["g1"]);
    assert_eq!(aggregate, Aggregate::Evaluated);
    // A unit without a name is named by its id.
    let unnamed = generate(&plant(vec![named(sync("g1", 100.0), " ")], &[]));
    assert_eq!(names(&unnamed), [["g1"]]);

    // 1x1 on one GSU: the STG runs only with the CTG.
    let generated = generate(&plant(
        vec![sync("ctg", 50.0), sync("stg", 30.0)],
        &[("stg", &["ctg"])],
    ));
    assert_eq!(names(&generated), [["Simple cycle CTG", "1x1"]]);
    assert_eq!(state_ids(&generated), [["ctg", "ctg+stg"]]);
    let both = ["ctg", "stg"];
    // The CTG relay and a relay that carries both units; the two units
    // share the GSU, so both are relevant to each relay.
    for behind in [&["ctg"][..], &both] {
        assert_eq!(
            configurations(&generated, behind, &both),
            ["1x1", "Simple cycle CTG"]
        );
    }
    // The STG relay: with the CTG relevant or not.
    for relevant in [&["stg"][..], &both] {
        assert_eq!(configurations(&generated, &["stg"], relevant), ["1x1"]);
    }
}

/// The relay locations of the worked example of the 2x1 plant, each with
/// the units behind it and its relevant units, as its row of the table of
/// the rules gives them.
const CTG1_RELAY: (&[&str], &[&str]) = (&["ctg1"], &["ctg1", "ctg2"]);
const CTG2_RELAY: (&[&str], &[&str]) = (&["ctg2"], &["ctg1", "ctg2"]);
/// Between bus A and GSU-A, and the high side of GSU-A.
const GSU_A_RELAY: (&[&str], &[&str]) = (&["ctg1", "ctg2"], &["ctg1", "ctg2"]);
/// The STG terminals, between bus B and GSU-B, and the high side of GSU-B.
const STG_RELAY: (&[&str], &[&str]) = (&["stg"], &["stg"]);
const TIE_LINE_RELAY: (&[&str], &[&str]) = (&["ctg1", "ctg2", "stg"], &["ctg1", "ctg2", "stg"]);
const TWO_ON_ONE_RELAYS: [(&[&str], &[&str]); 5] = [
    CTG1_RELAY,
    CTG2_RELAY,
    GSU_A_RELAY,
    STG_RELAY,
    TIE_LINE_RELAY,
];

/// Row "2x1, the worked example" with the table of its relay locations, the
/// two paragraphs on a Real Power entered for the STG, and the rows "2x1
/// whose combustion turbines export apart from the steam turbine" and "The
/// 2x1 with every state de-selected except 2x1".
///
/// Fails when the six states are not generated in the order and under the
/// names and ids of the rules, when the STG alone is a state, when a relay
/// is evaluated in a state without a unit behind it, when a unit behind a
/// relay counts as relevant only where the list of the relevant units
/// names it, when states that are
/// equal for the relevant units of a relay are not one configuration under
/// the first of them with the others listed, when the tie line relay does
/// not have all six in the order of the rules, when 95 MW in the two 1x1
/// states is merged with the full basis of the 2x1 or raises the Warning of
/// item 14, when a lower Real Power in the 2x1 itself leaves the tie line
/// relay without that Warning or puts it on the STG relay, and when the
/// most typical case alone leaves another configuration than "2x1" or
/// raises a Warning.
#[test]
fn two_on_one_worked_example() {
    let project = two_on_one();
    let generated = generate(&project);
    assert!(!generated.invalid && generated.diagnostics.is_empty());
    assert_eq!(
        names(&generated),
        [[
            "Simple cycle CTG1",
            "Simple cycle CTG2",
            "Simple cycle CTG1 + CTG2",
            "1x1 with CTG1",
            "1x1 with CTG2",
            "2x1"
        ]]
    );
    // The STG alone is no state; one group, so no state out of service.
    assert_eq!(
        state_ids(&generated),
        [[
            "ctg1",
            "ctg2",
            "ctg1+ctg2",
            "ctg1+stg",
            "ctg2+stg",
            "ctg1+ctg2+stg"
        ]]
    );
    assert_eq!(
        unit_ids(&generated.groups[0].units),
        ["ctg1", "ctg2", "stg"]
    );
    assert_eq!(
        unit_ids(&state(&generated, "ctg2+stg").summary.in_service),
        ["ctg2", "stg"]
    );
    assert_eq!(generated.dependences.len(), 1);
    assert_eq!(generated.dependences[0].unit.name, "STG");
    assert_eq!(
        unit_ids(&generated.dependences[0].runs_only_with),
        ["ctg1", "ctg2"]
    );

    // The table of the relay locations.
    let of = |relay: (&[&str], &[&str])| configurations(&generated, relay.0, relay.1);
    const BOTH: &str = "Simple cycle CTG1 + CTG2 [also 2x1]";
    const ALONE_1: &str = "Simple cycle CTG1 [also 1x1 with CTG1]";
    const ALONE_2: &str = "Simple cycle CTG2 [also 1x1 with CTG2]";
    assert_eq!(of(CTG1_RELAY), [BOTH, ALONE_1]);
    assert_eq!(of(CTG2_RELAY), [BOTH, ALONE_2]);
    assert_eq!(of(GSU_A_RELAY), [BOTH, ALONE_1, ALONE_2]);
    assert_eq!(of(STG_RELAY), ["1x1 with CTG1 [also 1x1 with CTG2, 2x1]"]);
    assert_eq!(
        of(TIE_LINE_RELAY),
        [
            "2x1",
            "Simple cycle CTG1 + CTG2",
            "1x1 with CTG1",
            "1x1 with CTG2",
            "Simple cycle CTG1",
            "Simple cycle CTG2"
        ]
    );
    // Item 7: the units behind an element are relevant to it, whether the
    // list of the relevant units names them or not.
    assert_eq!(
        element_configurations(&generated, &["ctg1"], &["ctg2"]),
        element_configurations(&generated, CTG1_RELAY.0, CTG1_RELAY.1)
    );
    assert_eq!(
        element_configurations(&generated, &["stg"], &[]),
        element_configurations(&generated, STG_RELAY.0, STG_RELAY.1)
    );
    // A configuration carries the id of the first combination it stands
    // for, the relevant units in service and the ids of the others.
    let (ctg1, _) = formed(&generated, CTG1_RELAY.0, CTG1_RELAY.1);
    assert_eq!(ctg1[0].summary.id, "ctg1+ctg2");
    assert_eq!(unit_ids(&ctg1[0].summary.in_service), ["ctg1", "ctg2"]);
    assert_eq!(ctg1[0].summary.also_stands_for[0].id, "ctg1+ctg2+stg");
    assert_eq!(unit_ids(&ctg1[1].summary.in_service), ["ctg1"]);
    let (stg, _) = formed(&generated, STG_RELAY.0, STG_RELAY.1);
    assert_eq!(stg[0].summary.id, "ctg1+stg");
    assert_eq!(unit_ids(&stg[0].summary.in_service), ["stg"]);
    // 2x1 whose combustion turbines export apart from the steam turbine:
    // the relays on the path of the turbines have {CTG1, CTG2}, {CTG1} and
    // {CTG2}, those on the path of the STG one configuration, and no relay
    // has the three units behind it.
    let (turbines, _) = formed(&generated, GSU_A_RELAY.0, GSU_A_RELAY.1);
    let in_service: Vec<Vec<&str>> = (turbines.iter())
        .map(|configuration| unit_ids(&configuration.summary.in_service))
        .collect();
    assert_eq!(
        in_service,
        [vec!["ctg1", "ctg2"], vec!["ctg1"], vec!["ctg2"]]
    );
    assert_eq!(stg.len(), 1);
    // With every state checked each relay is held against all its units at
    // their full basis: item 14 is raised on none.
    for relay in TWO_ON_ONE_RELAYS {
        assert_eq!(formed(&generated, relay.0, relay.1).1, Aggregate::Evaluated);
    }
    assert!(generated.never_in_service().is_empty());

    // 95 MW entered for the STG in the two 1x1 states.
    let reported = "Capability reported to the TP, 1x1 operation";
    let entered = generate(&with_changes(
        project.clone(),
        vec![
            at_mw(
                &["ctg1", "stg"],
                &["ctg2"],
                vec![item("stg", 95.0, reported)],
            ),
            at_mw(
                &["ctg2", "stg"],
                &["ctg1"],
                vec![item("stg", 95.0, reported)],
            ),
        ],
    ));
    assert!(entered.diagnostics.is_empty());
    let (stg, aggregate) = formed(&entered, STG_RELAY.0, STG_RELAY.1);
    let lines: Vec<String> = stg.iter().map(line).collect();
    assert_eq!(lines, ["1x1 with CTG1 [also 1x1 with CTG2]", "2x1"]);
    assert_eq!(stg[0].real_power[0].real_power(), RealPower::Mw(95.0));
    assert_eq!(stg[1].real_power[0].real_power(), RealPower::Mw(100.0));
    assert_eq!(aggregate, Aggregate::Evaluated);
    // The Warning of item 14 is raised on no relay: the 2x1 is evaluated
    // at the full basis. The turbine relays are not changed by the entry.
    for relay in TWO_ON_ONE_RELAYS {
        assert_eq!(formed(&entered, relay.0, relay.1).1, Aggregate::Evaluated);
    }
    assert_eq!(
        configurations(&entered, CTG1_RELAY.0, CTG1_RELAY.1),
        [BOTH, ALONE_1]
    );
    assert_eq!(
        formed(&entered, TIE_LINE_RELAY.0, TIE_LINE_RELAY.1).0.len(),
        6
    );

    // A lower Real Power entered for the STG in the 2x1 itself.
    let lower = generate(&with_changes(
        project.clone(),
        vec![at_mw(
            &["ctg1", "ctg2", "stg"],
            &[],
            vec![item("stg", 90.0, reported)],
        )],
    ));
    let stg_unit = lower.units[2].clone();
    assert_eq!(stg_unit.name, "STG");
    assert_eq!(
        formed(&lower, TIE_LINE_RELAY.0, TIE_LINE_RELAY.1).1,
        Aggregate::EnteredRealPower {
            units: vec![stg_unit]
        }
    );
    // The STG relay does not carry it: its unit is at the full basis in
    // the 1x1 states. Nor do the relays of the turbines.
    let (stg, aggregate) = formed(&lower, STG_RELAY.0, STG_RELAY.1);
    let lines: Vec<String> = stg.iter().map(line).collect();
    assert_eq!(lines, ["1x1 with CTG1 [also 1x1 with CTG2]", "2x1"]);
    assert_eq!(aggregate, Aggregate::Evaluated);
    for relay in [CTG1_RELAY, CTG2_RELAY, GSU_A_RELAY] {
        assert_eq!(formed(&lower, relay.0, relay.1).1, Aggregate::Evaluated);
    }

    // The most typical case alone: the five other states de-selected.
    let reason =
        "The plant is dispatched as a 2x1 (statement of the CEA on the most typical case).";
    let typical = with_changes(
        project,
        vec![
            off(&["ctg1"], &["ctg2", "stg"], reason),
            off(&["ctg2"], &["ctg1", "stg"], reason),
            off(&["ctg1", "ctg2"], &["stg"], reason),
            off(&["ctg1", "stg"], &["ctg2"], reason),
            off(&["ctg2", "stg"], &["ctg1"], reason),
        ],
    );
    let generated = generate(&typical);
    assert!(generated.diagnostics.is_empty());
    // Six states, five of them not evaluated, each with its reason.
    assert_eq!(generated.groups[0].states.len(), 6);
    assert_eq!(
        not_evaluated(&generated),
        ["ctg1", "ctg2", "ctg1+ctg2", "ctg1+stg", "ctg2+stg"]
    );
    for state in all_states(&generated) {
        let expected = if state.summary.evaluated { "" } else { reason };
        assert_eq!(state.summary.reason, expected, "{}", state.summary.id);
    }
    // Every relay: "2x1" alone, and no Warning of item 14, because every
    // unit behind each relay is in service in the 2x1 at its full basis.
    for relay in TWO_ON_ONE_RELAYS {
        assert_eq!(configurations(&generated, relay.0, relay.1), ["2x1"]);
        assert_eq!(formed(&generated, relay.0, relay.1).1, Aggregate::Evaluated);
    }
    assert!(generated.never_in_service().is_empty());
    // The record lists the five states as not evaluated, with their
    // reasons.
    let record = entry(&typical);
    assert_eq!(
        record.state,
        "dep:stg=ctg1+ctg2; off:ctg1; off:ctg2; off:ctg1+ctg2; off:ctg1+stg; off:ctg2+stg"
    );
    assert_eq!(record.statement, SELECTED);
    assert_eq!(record.reference.matches(reason).count(), 5);
}

/// The order of the configurations of an element (item 8) where the unit
/// with the dependence stands first in the file: the 2x1 plant with the
/// file order STG, CTG1, CTG2.
///
/// Fails when the configurations with equally many relevant units in
/// service are not ordered by the positions of those units in the file
/// (the second key of the order): by the order of the states alone, the
/// third key, "Simple cycle CTG1 + CTG2" would come before the two 1x1
/// states. Fails also when the states of the group are not in the order of
/// item 4, which does not follow the file order of the dependent unit.
#[test]
fn configurations_are_ordered_by_the_positions_of_their_units() {
    let project = plant(
        vec![sync("stg", 100.0), sync("ctg1", 50.0), sync("ctg2", 50.0)],
        &[("stg", &["ctg1", "ctg2"])],
    );
    let generated = generate(&project);
    assert!(!generated.invalid && generated.diagnostics.is_empty());
    // Item 4: the states without the STG first, whatever its place in the
    // file.
    assert_eq!(
        names(&generated),
        [[
            "Simple cycle CTG1",
            "Simple cycle CTG2",
            "Simple cycle CTG1 + CTG2",
            "1x1 with CTG1",
            "1x1 with CTG2",
            "2x1"
        ]]
    );
    assert_eq!(
        state_ids(&generated),
        [[
            "ctg1",
            "ctg2",
            "ctg1+ctg2",
            "stg+ctg1",
            "stg+ctg2",
            "stg+ctg1+ctg2"
        ]]
    );
    // Item 8, the tie line relay: three units; then two units, by their
    // positions in the file, (STG, CTG1), (STG, CTG2), (CTG1, CTG2); then
    // one unit.
    let all = ["stg", "ctg1", "ctg2"];
    assert_eq!(
        configurations(&generated, &all, &all),
        [
            "2x1",
            "1x1 with CTG1",
            "1x1 with CTG2",
            "Simple cycle CTG1 + CTG2",
            "Simple cycle CTG1",
            "Simple cycle CTG2"
        ]
    );
}

/// Row "3x1" of the worked plants.
///
/// Fails when the group does not have its 14 states, when the simple-cycle
/// sets do not come first, fewer units first and then by file position,
/// when "1x1" and "2x1", each the name of three states, do not carry the
/// turbines in service, when "3x1", the name of one state, carries them,
/// and when the tie line relay does not have all 14.
#[test]
fn three_on_one_has_fourteen_states() {
    let generated = generate(&three_on_one());
    assert_eq!(
        names(&generated),
        [[
            "Simple cycle CTG1",
            "Simple cycle CTG2",
            "Simple cycle CTG3",
            "Simple cycle CTG1 + CTG2",
            "Simple cycle CTG1 + CTG3",
            "Simple cycle CTG2 + CTG3",
            "Simple cycle CTG1 + CTG2 + CTG3",
            "1x1 with CTG1",
            "1x1 with CTG2",
            "1x1 with CTG3",
            "2x1 with CTG1 + CTG2",
            "2x1 with CTG1 + CTG3",
            "2x1 with CTG2 + CTG3",
            "3x1"
        ]]
    );
    assert_eq!(state_ids(&generated)[0][10], "ctg1+ctg2+stg");
    assert_eq!(state_ids(&generated)[0][13], "ctg1+ctg2+ctg3+stg");
    let all = ["ctg1", "ctg2", "ctg3", "stg"];
    let (tie_line, aggregate) = formed(&generated, &all, &all);
    assert_eq!(tie_line.len(), 14);
    assert_eq!(line(&tie_line[0]), "3x1");
    assert!((tie_line.iter()).all(|configuration| configuration.summary.also_stands_for.is_empty()));
    assert_eq!(aggregate, Aggregate::Evaluated);
}

/// Row "Unit 1 a coal-fired steam unit, units 2 to 4 a 2x1" of the worked
/// plants.
///
/// Fails when the steam unit without an entry is not a group of its own,
/// when a group lacks its state out of service although the project has two
/// groups, when the page does not have nine lines, when a relay of unit 1
/// or of the block is evaluated with the states of the other group, when
/// the tie line relay does not have 2 x 7 - 1 = 13 configurations from
/// "Unit 1; 2x1" down to each state alone, when the states of two groups
/// are not joined by "; ", and when the combination with both groups out of
/// service is evaluated.
#[test]
fn mixed_site_groups_and_combinations() {
    let generated = generate(&mixed_site());
    assert_eq!(
        names(&generated),
        [
            vec!["Unit 1", "Unit 1 out of service"],
            vec![
                "Simple cycle CTG2",
                "Simple cycle CTG3",
                "Simple cycle CTG2 + CTG3",
                "1x1 with CTG2",
                "1x1 with CTG3",
                "2x1",
                "CTG2 + CTG3 + STG4 out of service"
            ]
        ]
    );
    assert_eq!(
        state_ids(&generated),
        [
            vec!["u1", "out:u1"],
            vec![
                "ctg2",
                "ctg3",
                "ctg2+ctg3",
                "ctg2+stg4",
                "ctg3+stg4",
                "ctg2+ctg3+stg4",
                "out:ctg2+ctg3+stg4"
            ]
        ]
    );
    assert_eq!(all_states(&generated).count(), 9, "nine lines on the page");
    assert!(state(&generated, "out:u1").summary.in_service.is_empty());

    // A relay of unit 1, and relays of the block as in the 2x1.
    assert_eq!(configurations(&generated, &["u1"], &["u1"]), ["Unit 1"]);
    assert_eq!(
        configurations(&generated, &["ctg2"], &["ctg2", "ctg3"]),
        [
            "Simple cycle CTG2 + CTG3 [also 2x1]",
            "Simple cycle CTG2 [also 1x1 with CTG2]"
        ]
    );
    assert_eq!(
        configurations(&generated, &["stg4"], &["stg4"]),
        ["1x1 with CTG2 [also 1x1 with CTG3, 2x1]"]
    );
    // The tie line relay.
    let all = ["u1", "ctg2", "ctg3", "stg4"];
    let (tie_line, aggregate) = formed(&generated, &all, &all);
    let lines: Vec<String> = tie_line.iter().map(line).collect();
    assert_eq!(
        lines,
        [
            "Unit 1; 2x1",
            "Unit 1; Simple cycle CTG2 + CTG3",
            "Unit 1; 1x1 with CTG2",
            "Unit 1; 1x1 with CTG3",
            "2x1",
            "Unit 1; Simple cycle CTG2",
            "Unit 1; Simple cycle CTG3",
            "Simple cycle CTG2 + CTG3",
            "1x1 with CTG2",
            "1x1 with CTG3",
            "Unit 1",
            "Simple cycle CTG2",
            "Simple cycle CTG3"
        ]
    );
    assert_eq!(tie_line.len(), 2 * 7 - 1);
    // The states out of service add nothing to an id or a name.
    assert_eq!(tie_line[0].summary.id, "u1+ctg2+ctg3+stg4");
    assert_eq!(tie_line[4].summary.id, "ctg2+ctg3+stg4");
    assert_eq!(tie_line[10].summary.id, "u1");
    assert_eq!(aggregate, Aggregate::Evaluated);
}

/// The two 2x1 blocks on one tie line (row "Two 2x1 blocks" of the worked
/// plants).
///
/// Fails when the names are told apart inside a group only, so that two
/// states of the project are named "2x1" or "1x1 with ..." alike, when a
/// state is named "1x1" or "2x1" alone, when two states share an id or a
/// name, when the tie line relay does not have 7 x 7 - 1 = 48
/// configurations with the two 2x1 states first, and when the relay of
/// STG1 does not stand for the three states of its block alone.
#[test]
fn two_blocks_are_told_apart_over_the_project() {
    let generated = generate(&plant(
        vec![
            sync("ctg1", 50.0),
            sync("ctg2", 50.0),
            sync("stg1", 60.0),
            sync("ctg3", 50.0),
            sync("ctg4", 50.0),
            sync("stg2", 60.0),
        ],
        &[("stg1", &["ctg1", "ctg2"]), ("stg2", &["ctg3", "ctg4"])],
    ));
    assert_eq!(
        names(&generated),
        [
            [
                "Simple cycle CTG1",
                "Simple cycle CTG2",
                "Simple cycle CTG1 + CTG2",
                "1x1 with CTG1",
                "1x1 with CTG2",
                "2x1 with CTG1 + CTG2",
                "CTG1 + CTG2 + STG1 out of service"
            ],
            [
                "Simple cycle CTG3",
                "Simple cycle CTG4",
                "Simple cycle CTG3 + CTG4",
                "1x1 with CTG3",
                "1x1 with CTG4",
                "2x1 with CTG3 + CTG4",
                "CTG3 + CTG4 + STG2 out of service"
            ]
        ]
    );
    let every: Vec<&State> = all_states(&generated).collect();
    for unique in [
        every
            .iter()
            .map(|state| &state.summary.id)
            .collect::<BTreeSet<_>>(),
        every
            .iter()
            .map(|state| &state.summary.name)
            .collect::<BTreeSet<_>>(),
    ] {
        assert_eq!(unique.len(), 14);
    }
    let all = ["ctg1", "ctg2", "stg1", "ctg3", "ctg4", "stg2"];
    let (tie_line, _) = formed(&generated, &all, &all);
    assert_eq!(tie_line.len(), 7 * 7 - 1);
    assert_eq!(
        line(&tie_line[0]),
        "2x1 with CTG1 + CTG2; 2x1 with CTG3 + CTG4"
    );
    assert_eq!(tie_line[0].summary.id, "ctg1+ctg2+stg1+ctg3+ctg4+stg2");
    assert_eq!(
        configurations(&generated, &["stg1"], &["stg1"]),
        ["1x1 with CTG1 [also 1x1 with CTG2, 2x1 with CTG1 + CTG2]"]
    );
}

/// Rows "Four units, each with its own GSU and export line" and "Twelve
/// hydro units on one bus with one GSU" of the worked plants, and the bound
/// of item 9 with the one action of the page.
///
/// Fails when independent units are joined into one group, when a relay of
/// one unit is evaluated with the states of the others, when more than 256
/// combinations are formed or a reduced set is chosen in their place, when
/// exactly 256 combinations are refused, when the twelve de-selections of
/// the one action do not leave the one configuration with all twelve units
/// in service, and when four of them do not leave 256.
#[test]
fn independent_units_and_the_bound() {
    let four: Vec<Node> = (1..=4).map(|k| sync(&format!("g{k}"), 20.0)).collect();
    let generated = generate(&plant(four, &[]));
    assert_eq!(
        names(&generated),
        [
            ["G1", "G1 out of service"],
            ["G2", "G2 out of service"],
            ["G3", "G3 out of service"],
            ["G4", "G4 out of service"]
        ]
    );
    assert_eq!(state_ids(&generated)[2], ["g3", "out:g3"]);
    // Every relay: its own unit, one configuration.
    for unit in ["g1", "g2", "g3", "g4"] {
        let (own, aggregate) = formed(&generated, &[unit], &[unit]);
        assert_eq!(own.len(), 1);
        assert_eq!(own[0].summary.id, unit);
        assert_eq!(aggregate, Aggregate::Evaluated);
    }

    // Twelve hydro units on one bus with one GSU.
    let hydro: Vec<String> = (1..=12).map(|k| format!("h{k}")).collect();
    let hydro: Vec<&str> = hydro.iter().map(String::as_str).collect();
    let twelve = plant(hydro.iter().map(|id| sync(id, 10.0)).collect(), &[]);
    let generated = generate(&twelve);
    assert_eq!(generated.groups.len(), 12);
    assert!((generated.groups.iter()).all(|group| group.states.len() == 2));
    // 4096 combinations: above the bound, nothing is formed.
    assert_eq!(
        element_configurations(&generated, &hydro, &hydro),
        ElementConfigurations::AboveBound
    );
    // A relay with three of the twelve relevant is not concerned: the
    // number of units of the project plays no part (item 7).
    assert_eq!(formed(&generated, &hydro[..3], &hydro[..3]).0.len(), 7);
    // The bound itself: eight relevant units have 256 combinations, which
    // are formed; nine have 512, which are not.
    assert_eq!(MAX_COMBINATIONS, 256);
    assert_eq!(formed(&generated, &hydro[..8], &hydro[..8]).0.len(), 255);
    assert_eq!(
        element_configurations(&generated, &hydro[..9], &hydro[..9]),
        ElementConfigurations::AboveBound
    );

    // The one action: the state out of service of every relevant group is
    // de-selected, with the reason the user enters once.
    let always = |units: &[&str]| -> Vec<ConfigurationChange> {
        (units.iter())
            .map(|unit| off(&[], &[unit], "Always in service."))
            .collect()
    };
    let action = with_changes(twelve.clone(), always(&hydro));
    let generated = generate(&action);
    assert!(generated.diagnostics.is_empty());
    assert_eq!(not_evaluated(&generated).len(), 12);
    let (one, aggregate) = formed(&generated, &hydro, &hydro);
    assert_eq!(one.len(), 1);
    assert_eq!(unit_ids(&one[0].summary.in_service), hydro);
    assert_eq!(
        one[0].summary.name,
        "H1; H2; H3; H4; H5; H6; H7; H8; H9; H10; H11; H12"
    );
    assert_eq!(aggregate, Aggregate::Evaluated);
    // It is the user's de-selection and is recorded as one.
    let record = entry(&action);
    assert_eq!(record.source, BasisSource::UserSelected);
    assert_eq!(record.statement, SELECTED);
    assert!(record.state.starts_with("off:out:h1; off:out:h2; "));

    // De-selecting the state out of service of four units instead leaves
    // 256 combinations.
    let generated = generate(&with_changes(twelve.clone(), always(&hydro[..4])));
    assert_eq!(formed(&generated, &hydro, &hydro).0.len(), 256);

    // A relevant group without an evaluated state leaves no combination,
    // however many the other groups have: the product is 0, which is not
    // above the bound, and the element has its own Error (item 8).
    let generated = generate(&with_changes(
        twelve,
        vec![
            off(&["h12"], &[], "Retired."),
            off(&[], &["h12"], "Retired."),
        ],
    ));
    assert_eq!(
        element_configurations(&generated, &hydro, &hydro),
        ElementConfigurations::NoneLeft
    );
}

/// Row "Two synchronous units and three asynchronous resource symbols" of
/// the worked plants, and the group of the resources (item 3).
///
/// Fails when the resource symbols are not one group that is in or out of
/// service as a whole, when a part of the resources is a state, when the
/// group is not named "Asynchronous resources" for several symbols and by
/// the name of the symbol for one, when a resource carries a Real Power
/// record, and when the relay that carries the plant does not have
/// 2 x 2 x 2 - 1 = 7 configurations with every unit in service first.
#[test]
fn hybrid_plant_and_the_resources() {
    let generated = generate(&plant(
        vec![
            sync("g1", 100.0),
            sync("g2", 100.0),
            resource("pv1"),
            resource("pv2"),
            resource("pv3"),
        ],
        &[],
    ));
    assert_eq!(
        names(&generated),
        [
            ["G1", "G1 out of service"],
            ["G2", "G2 out of service"],
            [
                "Asynchronous resources",
                "Asynchronous resources out of service"
            ]
        ]
    );
    assert_eq!(state_ids(&generated)[2], ["pv1+pv2+pv3", "out:pv1+pv2+pv3"]);
    assert!(state(&generated, "pv1+pv2+pv3")
        .summary
        .real_power
        .is_empty());
    let all = ["g1", "g2", "pv1", "pv2", "pv3"];
    assert_eq!(
        configurations(&generated, &all, &all),
        [
            "G1; G2; Asynchronous resources",
            "G1; Asynchronous resources",
            "G2; Asynchronous resources",
            "Asynchronous resources",
            "G1; G2",
            "G1",
            "G2"
        ]
    );
    // A relay of one feeder: the resources are in service together, so the
    // one configuration is that of the group, read for its own symbol.
    let (feeder, _) = formed(&generated, &["pv2"], &["pv2"]);
    assert_eq!(feeder.len(), 1);
    assert_eq!(feeder[0].summary.id, "pv1+pv2+pv3");
    assert_eq!(unit_ids(&feeder[0].summary.in_service), ["pv2"]);

    // One symbol: its own name. An asynchronous plant is one
    // configuration, whatever the number of feeder symbols.
    let generated = generate(&plant(vec![resource("pv1")], &[]));
    assert_eq!(names(&generated), [["PV1"]]);
    let feeders: Vec<String> = (1..=12).map(|k| format!("f{k}")).collect();
    let feeders: Vec<&str> = feeders.iter().map(String::as_str).collect();
    let generated = generate(&plant(feeders.iter().map(|id| resource(id)).collect(), &[]));
    assert_eq!(names(&generated), [["Asynchronous resources"]]);
    assert_eq!(formed(&generated, &feeders, &feeders).0.len(), 1);
}

// ---------------------------------------------------------------------------
// Entries kept when the plant changes (architecture 7, item 5)
// ---------------------------------------------------------------------------

/// The six rows of the table "Entries kept when the plant changes".
///
/// Fails when an entry is carried over to a state of a group that was
/// split (the state would stand for more than the entry did), when an
/// entry that is not applied goes without its Warning at the entry or
/// still de-selects a state or lowers a Real Power, when an entry no
/// longer applies after its group has grown or after a unit it lists as out
/// of service was deleted, when the states that came with a new unit are
/// not evaluated, when the unit that is left in no evaluated state is
/// not named by `unit-never-in-service`, and when an entry of a file that
/// does not hold `outOfService` is read otherwise than with an empty list
/// (item 5: it is matched as an entry made while its units in service
/// were the whole group, and its de-selection is applied and recorded).
#[test]
fn entries_are_kept_when_the_plant_changes() {
    let reason = "Not operated.";
    let at_entry = [s("operatingConfigurations.changes[0]")];

    // 1. 2x1, "Simple cycle CTG1" de-selected; the dependence is removed.
    let stored = vec![off(&["ctg1"], &["ctg2", "stg"], reason)];
    let before = generate(&with_changes(two_on_one(), stored.clone()));
    assert_eq!(not_evaluated(&before), ["ctg1"]);
    assert!(before.diagnostics.is_empty());
    let mut changed = with_changes(two_on_one(), stored);
    changed.operating_configurations.dependences.clear();
    let after = generate(&changed);
    assert_eq!(
        names(&after),
        [
            ["CTG1", "CTG1 out of service"],
            ["CTG2", "CTG2 out of service"],
            ["STG", "STG out of service"]
        ]
    );
    assert_eq!(places(&after.diagnostics, NOT_APPLIED), at_entry);
    assert_eq!(after.diagnostics[0].severity, Severity::Warning);
    assert!(not_evaluated(&after).is_empty(), "\"CTG1\" is evaluated");
    assert!(state(&after, "ctg1").summary.reason.is_empty());
    // The same entry in a file that does not hold `outOfService`: the
    // absent list is an empty list, the entry says that CTG1 was the whole
    // group, and it is matched so. The de-selection is applied and shown.
    let file = serde_json::json!({ "inService": ["ctg1"], "evaluated": false, "reason": reason });
    let without_list: ConfigurationChange = serde_json::from_value(file).unwrap();
    assert_eq!(without_list, off(&["ctg1"], &[], reason));
    let mut changed = with_changes(two_on_one(), vec![without_list]);
    assert_eq!(not_evaluated(&generate(&changed)), ["ctg1"]);
    changed.operating_configurations.dependences.clear();
    let after = generate(&changed);
    assert!(after.diagnostics.is_empty());
    assert_eq!(not_evaluated(&after), ["ctg1"]);
    assert_eq!(entry(&changed).state, "off:ctg1");

    // 2. 3x1, "2x1 with CTG1 + CTG2" de-selected; the STG then names CTG1
    // and CTG2 only.
    let narrowed = |changes: Vec<ConfigurationChange>| {
        let mut project = with_changes(three_on_one(), changes);
        project.operating_configurations.dependences[0].runs_only_with = ids(&["ctg1", "ctg2"]);
        project
    };
    let stored = vec![off(&["ctg1", "ctg2", "stg"], &["ctg3"], reason)];
    let before = generate(&with_changes(three_on_one(), stored.clone()));
    assert_eq!(not_evaluated(&before), ["ctg1+ctg2+stg"]);
    assert_eq!(
        state(&before, "ctg1+ctg2+stg").summary.name,
        "2x1 with CTG1 + CTG2"
    );
    let after = generate(&narrowed(stored));
    // CTG3 is a group of its own; the state "2x1" of the block now also
    // stands for CTG3 in service.
    assert_eq!(after.groups.len(), 2);
    assert_eq!(unit_ids(&after.groups[1].units), ["ctg3"]);
    assert_eq!(state(&after, "ctg1+ctg2+stg").summary.name, "2x1");
    assert_eq!(places(&after.diagnostics, NOT_APPLIED), at_entry);
    assert!(not_evaluated(&after).is_empty());
    // It is evaluated in every combination: with CTG3 in and out of
    // service.
    let all = ["ctg1", "ctg2", "ctg3", "stg"];
    let lines = configurations(&after, &all, &all);
    assert!(lines.contains(&s("2x1; CTG3")) && lines.contains(&s("2x1")));

    // 3. The same state with 95 MW entered for the STG; the same change.
    let stored = vec![at_mw(
        &["ctg1", "ctg2", "stg"],
        &["ctg3"],
        vec![item("stg", 95.0, "TP report")],
    )];
    let before = generate(&with_changes(three_on_one(), stored.clone()));
    let power = &state(&before, "ctg1+ctg2+stg").summary.real_power[2];
    assert_eq!(
        power.mw.as_ref().map(|mw| mw.text.as_str()),
        Some("95.00 MW")
    );
    assert!(power.entered);
    let after = generate(&narrowed(stored));
    assert_eq!(places(&after.diagnostics, NOT_APPLIED), at_entry);
    // The STG is taken at its full Real Power basis.
    let block = state(&after, "ctg1+ctg2+stg");
    assert_eq!(block.real_power[2].real_power(), RealPower::Mw(100.0));
    let power = &block.summary.real_power[2];
    assert_eq!(
        power.mw.as_ref().map(|mw| mw.text.as_str()),
        Some("100.00 MW")
    );
    assert!(!power.entered && power.reference.is_empty());

    // 4. 2x1, "2x1" de-selected with no unit out of service; CTG3 is added
    // and the STG names it too.
    let stored = vec![off(&["ctg1", "ctg2", "stg"], &[], reason)];
    let before = generate(&with_changes(two_on_one(), stored.clone()));
    assert_eq!(not_evaluated(&before), ["ctg1+ctg2+stg"]);
    assert_eq!(state(&before, "ctg1+ctg2+stg").summary.name, "2x1");
    let mut grown = with_changes(two_on_one(), stored);
    grown.nodes.push(sync("ctg3", 50.0));
    grown.operating_configurations.dependences[0].runs_only_with = ids(&["ctg1", "ctg2", "ctg3"]);
    let after = generate(&grown);
    assert!(after.diagnostics.is_empty());
    // It applies to "2x1 with CTG1 + CTG2" of the 3x1: the same units in
    // service, CTG3 out of service.
    assert_eq!(not_evaluated(&after), ["ctg1+ctg2+stg"]);
    let applied = state(&after, "ctg1+ctg2+stg");
    assert_eq!(applied.summary.name, "2x1 with CTG1 + CTG2");
    assert_eq!(applied.summary.reason, reason);
    // The states with CTG3 are new and evaluated.
    assert_eq!(after.groups[0].states.len(), 14);
    assert!(all_states(&after)
        .filter(|state| unit_ids(&state.summary.in_service).contains(&"ctg3"))
        .all(|state| state.summary.evaluated));

    // 5. 2x1, "1x1 with CTG1" de-selected; CTG2 is deleted (the editor
    // takes its id out of the dependence).
    let stored = vec![off(&["ctg1", "stg"], &["ctg2"], reason)];
    let before = generate(&with_changes(two_on_one(), stored.clone()));
    assert_eq!(not_evaluated(&before), ["ctg1+stg"]);
    assert!(before.never_in_service().is_empty());
    let deleted = with_changes(
        plant(
            vec![sync("ctg1", 50.0), sync("stg", 100.0)],
            &[("stg", &["ctg1"])],
        ),
        stored,
    );
    let after = generate(&deleted);
    assert!(after.diagnostics.is_empty());
    // It applies to "1x1", the state with CTG1 and the STG in service.
    assert_eq!(names(&after), [["Simple cycle CTG1", "1x1"]]);
    assert_eq!(not_evaluated(&after), ["ctg1+stg"]);
    // The STG is then in service in no evaluated state.
    let never: Vec<&str> = (after.never_in_service().iter())
        .map(|unit| unit.id.as_str())
        .collect();
    assert_eq!(never, ["stg"]);
    let evaluation = evaluate(&deleted);
    assert_eq!(places(&evaluation.diagnostics, NEVER), ["stg"]);
    assert_eq!(
        element_configurations(&after, &["stg"], &["stg"]),
        ElementConfigurations::NoneLeft
    );

    // 6. Unit 1 and a 2x1, the state out of service of the block
    // de-selected; STG4 then names CTG2 only.
    let stored = vec![off(&[], &["ctg2", "ctg3", "stg4"], reason)];
    let before = generate(&with_changes(mixed_site(), stored.clone()));
    assert_eq!(not_evaluated(&before), ["out:ctg2+ctg3+stg4"]);
    let mut split = with_changes(mixed_site(), stored);
    split.operating_configurations.dependences[0].runs_only_with = ids(&["ctg2"]);
    let after = generate(&split);
    // CTG3 is a group of its own, so the three units are no longer one
    // group.
    assert_eq!(after.groups.len(), 3);
    assert_eq!(places(&after.diagnostics, NOT_APPLIED), at_entry);
    assert!(not_evaluated(&after).is_empty());
}

// ---------------------------------------------------------------------------
// Dependences (architecture 7, item 2)
// ---------------------------------------------------------------------------

/// The 2x1 with further nodes that are no synchronous units: a resource
/// symbol and a bus.
fn two_on_one_with(dependences: &[(&str, &[&str])]) -> Project {
    let mut project = plant(Vec::new(), dependences);
    project.nodes = two_on_one().nodes;
    project.nodes.push(resource("pv1"));
    project
        .nodes
        .push(node("bus1", "BUS1", Component::Bus(Bus::default())));
    project
}

/// The four cases of `unit-dependence-invalid`, each with its `at`, and
/// what stands while one of them does.
///
/// Fails when one of the four cases is accepted, is raised at another
/// place than its row of the table of item 2 names, or is raised twice;
/// when the bound of a group is raised at another entry than the first of
/// that group in file order whose list names a unit (an entry with an
/// empty list joins nothing) or without the units of the group; when eight
/// units in one group are refused; when a state, a dependence or a group is
/// generated while an Error stands; when the Warnings of items 5 and 13 are
/// raised then; and when the record says anything but that no
/// configuration was formed.
#[test]
fn invalid_dependences_generate_nothing() {
    let invalid = |dependences: &[(&str, &[&str])]| -> Vec<String> {
        let generated = generate(&two_on_one_with(dependences));
        assert!(generated.invalid);
        // Nothing is generated.
        assert!(generated.groups.is_empty() && generated.dependences.is_empty());
        assert!(generated.units.is_empty());
        for diagnostic in &generated.diagnostics {
            assert_eq!(
                (diagnostic.code, diagnostic.severity),
                (INVALID, Severity::Error)
            );
        }
        places(&generated.diagnostics, INVALID)
    };
    const DEPENDENCES: &str = "operatingConfigurations.dependences";
    let valid: (&str, &[&str]) = ("stg", &["ctg1", "ctg2"]);

    // 1. `unit` is not the id of a synchronous generating unit: no node, a
    // resource symbol, a bus; also where the list is empty.
    for unit in ["gone", "pv1", "bus1"] {
        assert_eq!(
            invalid(&[valid, (unit, &["ctg1"])]),
            [format!("{DEPENDENCES}[1].unit")]
        );
        assert_eq!(invalid(&[(unit, &[])]), [format!("{DEPENDENCES}[0].unit")]);
    }
    // 2. An id of `runsOnlyWith` is not the id of a synchronous generating
    // unit, or is the unit of the entry itself.
    for named in ["gone", "pv1", "bus1", "stg"] {
        assert_eq!(
            invalid(&[("stg", &["ctg1", named])]),
            [format!("{DEPENDENCES}[0].runsOnlyWith[1]")]
        );
    }
    // An id listed twice counts once: one Error, at its first place.
    assert_eq!(
        invalid(&[("stg", &["gone", "ctg1", "gone"])]),
        [format!("{DEPENDENCES}[0].runsOnlyWith[0]")]
    );
    // 3. An entry is the second for one unit: at the later entry, also
    // where the two say the same.
    assert_eq!(
        invalid(&[("stg", &["ctg1"]), ("ctg2", &["ctg1"]), ("stg", &["ctg2"])]),
        [format!("{DEPENDENCES}[2]")]
    );
    assert_eq!(invalid(&[valid, valid]), [format!("{DEPENDENCES}[1]")]);
    // Each case is raised once, and all of them are.
    assert_eq!(
        invalid(&[("pv1", &["gone"]), ("stg", &["stg"]), ("stg", &["ctg1"])]),
        [
            format!("{DEPENDENCES}[0].unit"),
            format!("{DEPENDENCES}[0].runsOnlyWith[0]"),
            format!("{DEPENDENCES}[1].runsOnlyWith[0]"),
            format!("{DEPENDENCES}[2]")
        ]
    );

    // 4. The dependences join more than eight units into one group: at the
    // first entry of that group in file order, with the units of the group.
    assert_eq!(MAX_GROUP_UNITS, 8);
    let chain = |count: usize| -> Project {
        let mut nodes = vec![sync("a", 10.0), sync("b", 10.0)];
        nodes.extend((1..=count).map(|k| sync(&format!("u{k}"), 10.0)));
        let mut project = plant(nodes, &[("b", &["a"])]);
        // The entries of the chain stand in the file from its far end.
        for k in (2..=count).rev() {
            (project.operating_configurations.dependences).push(UnitDependence {
                unit: format!("u{k}"),
                runs_only_with: vec![format!("u{}", k - 1)],
            });
        }
        project
    };
    let eight = generate(&chain(8));
    assert!(!eight.invalid && eight.diagnostics.is_empty());
    assert_eq!(eight.groups[1].units.len(), 8);
    // A chain has one state for each number of units in service.
    assert_eq!(eight.groups[1].states.len(), 8 + 1);
    let nine = generate(&chain(9));
    assert!(nine.invalid && nine.groups.is_empty());
    assert_eq!(
        places(&nine.diagnostics, INVALID),
        [format!("{DEPENDENCES}[1]")]
    );
    let related: Vec<&str> = (nine.diagnostics[0].related.iter())
        .map(|unit| {
            assert_eq!(unit.target, RefTarget::Node);
            unit.node_id.as_deref().expect("a unit of the group")
        })
        .collect();
    assert_eq!(
        related,
        ["u1", "u2", "u3", "u4", "u5", "u6", "u7", "u8", "u9"]
    );
    // An entry with an empty list joins nothing: it is not that place,
    // although its unit is in the group and it stands first in the file.
    let mut led = chain(9);
    led.operating_configurations.dependences.insert(
        0,
        UnitDependence {
            unit: s("u1"),
            runs_only_with: Vec::new(),
        },
    );
    assert_eq!(
        places(&generate(&led).diagnostics, INVALID),
        [format!("{DEPENDENCES}[2]")]
    );

    // While an Error stands: no state, no dependence and no group in the
    // result, the record says so, and the Warnings of items 5 and 13 are
    // not raised, whatever the changes hold.
    let mut project = two_on_one_with(&[valid, ("stg", &["ctg1"])]);
    project.operating_configurations.changes = vec![
        off(&["ctg1"], &["ctg2", "stg"], "Not operated."),
        off(&["ctg1", "stg"], &["ctg2"], "Not operated."),
        off(&["ctg2", "stg"], &["ctg1"], "Not operated."),
        off(&["ctg1", "ctg2", "stg"], &[], "Not operated."),
        off(&["gone"], &[], "Names no state."),
        at_mw(&["ctg2"], &[], vec![item("ctg2", 500.0, "")]),
    ];
    let evaluation = evaluate(&project);
    assert_eq!(evaluation.configurations, ConfigurationBasis::default());
    let codes: Vec<DiagnosticCode> = (evaluation.diagnostics.iter())
        .map(|diagnostic| diagnostic.code)
        .collect();
    assert_eq!(codes, [INVALID, DiagnosticCode::EngineNotImplemented]);
    let record = entry(&project);
    assert_eq!(
        (record.source, record.origin),
        (BasisSource::UserSelected, BasisOrigin::UserChoice)
    );
    assert_eq!(record.statement, NONE_FORMED);
    assert_eq!(record.state, "invalid");
    assert_eq!(record.reference, "");
    // With the second entry removed the same changes are read.
    project.operating_configurations.dependences.pop();
    let evaluation = evaluate(&project);
    assert_eq!(
        places(&evaluation.diagnostics, INVALID),
        Vec::<String>::new()
    );
    assert_eq!(evaluation.configurations.groups.len(), 2);
    assert_eq!(
        places(&evaluation.diagnostics, OUT_OF_RANGE),
        ["operatingConfigurations.changes[5].realPower[0].mw"]
    );
    assert_eq!(
        places(&evaluation.diagnostics, NOT_APPLIED),
        ["operatingConfigurations.changes[4]"]
    );
    assert_eq!(places(&evaluation.diagnostics, NEVER), ["stg"]);
}

/// A circle of dependences, an id listed twice and an entry with an empty
/// list (item 2).
///
/// Fails when a circle is refused or gives another state than the two
/// units together, when an id listed twice is an Error, counts twice in
/// the result or in the record, or changes the states, and when an entry
/// that names no unit is a dependence in effect.
#[test]
fn a_circle_and_a_repeated_id_are_read_as_entered() {
    // A runs only with B and B only with A: they always run together.
    let circle = plant(
        vec![sync("a", 10.0), sync("b", 10.0), sync("c", 10.0)],
        &[("a", &["b"]), ("b", &["a"])],
    );
    let generated = generate(&circle);
    assert!(!generated.invalid && generated.diagnostics.is_empty());
    assert_eq!(
        names(&generated),
        [["A + B", "A + B out of service"], ["C", "C out of service"]]
    );
    assert_eq!(state_ids(&generated)[0], ["a+b", "out:a+b"]);
    assert_eq!(entry(&circle).state, "dep:a=b; dep:b=a");

    // An id listed twice counts once.
    let twice = plant(two_on_one().nodes, &[("stg", &["ctg2", "ctg1", "ctg2"])]);
    let generated = generate(&twice);
    assert!(!generated.invalid && generated.diagnostics.is_empty());
    assert_eq!(state_ids(&generated), state_ids(&generate(&two_on_one())));
    // The units it names, each once, as entered.
    assert_eq!(
        unit_ids(&generated.dependences[0].runs_only_with),
        ["ctg2", "ctg1"]
    );
    assert_eq!(entry(&twice).state, "dep:stg=ctg2+ctg1");

    // An entry with an empty list is no dependence in effect: the unit is
    // independent and the record stays the default of the software.
    let empty = plant(two_on_one().nodes, &[("stg", &[])]);
    let generated = generate(&empty);
    assert!(generated.dependences.is_empty() && generated.diagnostics.is_empty());
    assert_eq!(generated.groups.len(), 3);
    let record = entry(&empty);
    assert_eq!(
        (record.source, record.state.as_str()),
        (BasisSource::SoftwareDefault, "generated")
    );
}

/// The last rule of the names (item 4), and the units of a project with a
/// name or an id written twice.
///
/// Fails when two states whose units differ in name carry one name, when
/// the states that would carry one name are not each named by their units
/// in service, when a state that needs no telling apart loses its name,
/// when the states of two units with one name share an id, and when both
/// of two symbols with one id are units, so that two states carry one id.
#[test]
fn names_are_told_apart_by_the_units_in_service() {
    // Two steam turbines on one combustion turbine: "1x1 with CTG1" would
    // name two states.
    let generated = generate(&plant(
        vec![sync("ctg1", 50.0), sync("stg1", 30.0), sync("stg2", 30.0)],
        &[("stg1", &["ctg1"]), ("stg2", &["ctg1"])],
    ));
    assert_eq!(
        names(&generated),
        [["Simple cycle CTG1", "CTG1 + STG1", "CTG1 + STG2", "1x2"]]
    );
    assert_eq!(
        state_ids(&generated),
        [["ctg1", "ctg1+stg1", "ctg1+stg2", "ctg1+stg1+stg2"]]
    );

    // Two states carry one name only where two units do; their ids differ.
    let generated = generate(&plant(
        vec![
            named(sync("g1", 10.0), "Unit"),
            named(sync("g2", 10.0), "Unit"),
        ],
        &[],
    ));
    assert_eq!(
        names(&generated),
        [
            ["Unit", "Unit out of service"],
            ["Unit", "Unit out of service"]
        ]
    );
    assert_eq!(state_ids(&generated), [["g1", "out:g1"], ["g2", "out:g2"]]);

    // Of two symbols with one id the first is the unit (`duplicate-id` is
    // raised by the checks of the model).
    let generated = generate(&plant(
        vec![
            sync("g1", 10.0),
            named(sync("g1", 20.0), "Copy"),
            sync("g2", 10.0),
        ],
        &[],
    ));
    assert_eq!(unit_ids(&generated.units), ["g1", "g2"]);
    assert_eq!(
        names(&generated),
        [["G1", "G1 out of service"], ["G2", "G2 out of service"]]
    );
    assert_eq!(
        state(&generated, "g1").real_power[0].real_power(),
        RealPower::Mw(10.0)
    );
}

// ---------------------------------------------------------------------------
// Changes (architecture 7, item 5)
// ---------------------------------------------------------------------------

/// The 2x1 and an independent unit G4: two groups, so that each has a
/// state out of service.
fn block_and_unit() -> Project {
    let mut project = two_on_one();
    project.nodes.push(sync("g4", 20.0));
    project
}

/// The entries that name no state, the second entry for one state, and the
/// entries that still apply.
///
/// Fails when an entry that names no state, or the second for one state,
/// is applied, goes without `configuration-entry-not-applied` at the entry,
/// or removes a configuration; when the second of two entries wins; when an
/// entry is matched by the order or the number of times an id is written;
/// when a unit of `outOfService` that no longer exists stops an entry from
/// applying; and when an entry for a part of a group that has grown no
/// longer applies.
#[test]
fn changes_that_name_no_state_are_reported_and_not_applied() {
    let reason = "Not operated.";
    let read =
        |changes: Vec<ConfigurationChange>| generate(&with_changes(block_and_unit(), changes));
    let change = |n: usize| format!("operatingConfigurations.changes[{n}]");

    // Each of these names no state.
    let none: Vec<ConfigurationChange> = vec![
        // Both lists empty.
        off(&[], &[], reason),
        // An id in both lists.
        off(&["ctg1"], &["ctg1", "ctg2", "stg"], reason),
        // No generated state has exactly these units in service: the STG
        // alone, a unit that does not exist, units of two groups.
        off(&["stg"], &["ctg1", "ctg2"], reason),
        off(&["ctg1", "gone"], &["ctg2", "stg"], reason),
        off(&["ctg1", "g4"], &[], reason),
        // A unit of `outOfService` that still exists is in another group.
        off(&["ctg1"], &["ctg2", "stg", "g4"], reason),
        off(&[], &["ctg1", "g4"], reason),
        // No unit of `outOfService` is still a generating unit.
        off(&[], &["gone"], reason),
    ];
    let generated = read(none.clone());
    assert_eq!(
        places(&generated.diagnostics, NOT_APPLIED),
        (0..none.len()).map(change).collect::<Vec<_>>()
    );
    assert_eq!(generated.diagnostics.len(), none.len());
    for diagnostic in &generated.diagnostics {
        assert_eq!(diagnostic.severity, Severity::Warning);
    }
    // Nothing is de-selected and no reason is shown.
    assert!(not_evaluated(&generated).is_empty());
    assert!(all_states(&generated).all(|state| state.summary.reason.is_empty()));
    assert!(generated.never_in_service().is_empty());
    assert_eq!(
        entry(&with_changes(block_and_unit(), none)).state,
        "dep:stg=ctg1+ctg2"
    );
    // A project with one group has no state out of service to name.
    let one_group = generate(&with_changes(
        two_on_one(),
        vec![off(&[], &["ctg1", "ctg2", "stg"], reason)],
    ));
    assert_eq!(places(&one_group.diagnostics, NOT_APPLIED), [change(0)]);

    // Of two entries that name one state the first applies.
    let generated = read(vec![
        off(&["ctg1"], &["ctg2", "stg"], "The first."),
        ConfigurationChange {
            reason: s("The second."),
            ..at_mw(&["ctg1"], &[], vec![item("ctg1", 40.0, "TP report")])
        },
        off(&["ctg1"], &["ctg2"], "The third."),
    ]);
    assert_eq!(
        places(&generated.diagnostics, NOT_APPLIED),
        [change(1), change(2)]
    );
    let first = state(&generated, "ctg1");
    assert!(!first.summary.evaluated);
    assert_eq!(first.summary.reason, "The first.");
    // The Real Power of the second entry is not applied with it.
    assert_eq!(first.real_power[0].real_power(), RealPower::Mw(50.0));
    assert!(!first.summary.real_power[0].entered);

    // These apply: both lists are sets, a unit that no longer exists is
    // not held against the entry, and a group that has grown still matches
    // (CTG2 is not listed as out of service; the state out of service is
    // named by a part of its group).
    let generated = read(vec![
        off(&["stg", "ctg1", "stg"], &["ctg2", "ctg2"], reason),
        off(&["ctg2"], &["ctg1", "stg", "gone"], reason),
        off(&["ctg1", "ctg2", "stg"], &[], reason),
        off(&[], &["stg", "gone"], reason),
        off(&["g4"], &[], reason),
    ]);
    assert!(
        generated.diagnostics.is_empty(),
        "{:?}",
        generated.diagnostics
    );
    assert_eq!(
        not_evaluated(&generated),
        [
            "ctg2",
            "ctg1+stg",
            "ctg1+ctg2+stg",
            "out:ctg1+ctg2+stg",
            "g4"
        ]
    );
    assert!(all_states(&generated)
        .all(|state| state.summary.evaluated == state.summary.reason.is_empty()));
    // G4 is in service in no evaluated state; the STG still is ("1x1 with
    // CTG2").
    let never: Vec<&str> = (generated.never_in_service().iter())
        .map(|unit| unit.id.as_str())
        .collect();
    assert_eq!(never, ["g4"]);
    // An applied entry that neither de-selects its state nor holds a Real
    // Power changes nothing; its reason is returned as entered.
    let kept = with_changes(
        two_on_one(),
        vec![ConfigurationChange {
            reason: s("Checked again."),
            ..at_mw(&["ctg1"], &["ctg2", "stg"], Vec::new())
        }],
    );
    let generated = generate(&kept);
    assert!(generated.diagnostics.is_empty());
    assert!(state(&generated, "ctg1").summary.evaluated);
    assert_eq!(state(&generated, "ctg1").summary.reason, "Checked again.");
    assert_eq!(entry(&kept).state, "dep:stg=ctg1+ctg2");
}

// ---------------------------------------------------------------------------
// Real Power of a unit in a state (architecture 7, item 6)
// ---------------------------------------------------------------------------

/// The 2x1 with a fourth unit of the block whose Real Power basis is not
/// entered, and CTG2 with an elected capability above the reported one.
fn block_with_open_basis() -> Project {
    let mut project = two_on_one();
    if let Component::SyncGenerator(ctg2) = &mut project.nodes[1].component {
        ctg2.elected_mw = Some(55.0);
    }
    let open = node(
        "ctg3",
        "CTG3",
        Component::SyncGenerator(SyncGenerator::default()),
    );
    project.nodes.push(open);
    project.nodes.push(resource("pv1"));
    project.operating_configurations.dependences[0].runs_only_with = ids(&["ctg1", "ctg2", "ctg3"]);
    project
}

fn shown(power: &StateRealPower) -> (Option<&str>, bool, &str) {
    (
        power.mw.as_ref().map(|mw| mw.text.as_str()),
        power.entered,
        power.reference.as_str(),
    )
}

/// The Real Power of every synchronous unit in service in every state, the
/// items that are not applied, and the range rule.
///
/// Fails when a unit in service is not taken at its Real Power basis
/// (`electedMw` before `grossMwReported`) without an entry, when an applied
/// entry is not used, when an item for a unit that is not a synchronous
/// unit in service in the state, or one of two items for one unit, is
/// applied or goes without its Warning at the item, when the rest of such
/// an entry is not applied, when a value at or below 0 or above the basis
/// is used, is replaced by the basis or goes without `value-out-of-range`
/// at `mw`, when a value equal to the basis is refused, when the range is
/// checked or the value is read where the basis of the unit is not
/// entered, when a value without a reference is used, when a value on a
/// de-selected state is dropped from the result, and when a value out of
/// range on such a state goes without its Error.
#[test]
fn real_power_of_a_unit_in_a_state() {
    let project = block_with_open_basis();
    let item_at =
        |n: usize, m: usize| format!("operatingConfigurations.changes[{n}].realPower[{m}]");
    let mw_at = |n: usize, m: usize| format!("{}.mw", item_at(n, m));

    // Without an entry: every synchronous unit in service, in file order,
    // at its Real Power basis; the resources have no record.
    let generated = generate(&project);
    assert!(generated.diagnostics.is_empty());
    for state in all_states(&generated) {
        let synchronous: Vec<&str> = unit_ids(&state.summary.in_service)
            .into_iter()
            .filter(|id| *id != "pv1")
            .collect();
        let listed: Vec<&str> = (state.summary.real_power.iter())
            .map(|power| power.unit.id.as_str())
            .collect();
        assert_eq!(listed, synchronous, "{}", state.summary.id);
        for (power, record) in state.real_power.iter().zip(&state.summary.real_power) {
            let basis = match power.unit.id.as_str() {
                "ctg1" => Some(50.0),
                // The elected capability before the reported one.
                "ctg2" => Some(55.0),
                "stg" => Some(100.0),
                _ => None,
            };
            match basis {
                Some(basis) => {
                    assert_eq!(power.real_power(), RealPower::Mw(basis));
                    let text = format!("{basis:.2} MW");
                    assert_eq!(shown(record), (Some(text.as_str()), false, ""));
                }
                // The basis of CTG3 is not entered: no value can be used.
                None => {
                    assert_eq!(power.real_power(), RealPower::BasisNotEntered);
                    assert_eq!(shown(record), (None, false, ""));
                }
            }
        }
    }

    // Items that are not applied; the rest of their entry is.
    let generated = generate(&with_changes(
        project.clone(),
        vec![
            ConfigurationChange {
                evaluated: false,
                reason: s("Not operated."),
                ..at_mw(
                    &["ctg1", "stg"],
                    &["ctg2", "ctg3"],
                    vec![
                        // Not in service in the state; no unit; a resource.
                        item("ctg2", 40.0, "r"),
                        item("gone", 40.0, "r"),
                        item("pv1", 40.0, "r"),
                        item("ctg1", 45.0, "TP report, CTG1"),
                    ],
                )
            },
            at_mw(
                &["ctg1", "ctg2", "stg"],
                &["ctg3"],
                vec![
                    // Two items for one unit, a third between them.
                    item("stg", 95.0, "r"),
                    item("ctg2", 52.0, "TP report, CTG2"),
                    item("stg", 90.0, "r"),
                ],
            ),
            // The state out of service has no unit in service.
            at_mw(&[], &["pv1"], vec![item("pv1", 1.0, "r")]),
            // A resource in service in its state is no synchronous unit.
            at_mw(&["pv1"], &[], vec![item("pv1", 1.0, "r")]),
        ],
    ));
    assert_eq!(
        places(&generated.diagnostics, NOT_APPLIED),
        [
            item_at(0, 0),
            item_at(0, 1),
            item_at(0, 2),
            item_at(1, 0),
            item_at(1, 2),
            item_at(2, 0),
            item_at(3, 0)
        ]
    );
    assert_eq!(generated.diagnostics.len(), 7);
    assert!(state(&generated, "pv1").summary.real_power.is_empty());
    let first = state(&generated, "ctg1+stg");
    assert!(!first.summary.evaluated, "the rest of the entry is applied");
    assert_eq!(
        shown(&first.summary.real_power[0]),
        (Some("45.00 MW"), true, "TP report, CTG1")
    );
    assert_eq!(
        shown(&first.summary.real_power[1]),
        (Some("100.00 MW"), false, "")
    );
    let second = state(&generated, "ctg1+ctg2+stg");
    // Neither of the two items for the STG is applied: its full basis.
    assert_eq!(second.real_power[2].real_power(), RealPower::Mw(100.0));
    assert_eq!(
        shown(&second.summary.real_power[2]),
        (Some("100.00 MW"), false, "")
    );
    assert_eq!(second.real_power[1].real_power(), RealPower::Mw(52.0));
    assert_eq!(
        shown(&second.summary.real_power[1]),
        (Some("52.00 MW"), true, "TP report, CTG2")
    );

    // The range: above 0 and not above the Real Power basis of the unit.
    let in_state = |mw: f64, reference: &str| {
        generate(&with_changes(
            project.clone(),
            vec![at_mw(
                &["ctg2", "stg"],
                &["ctg1", "ctg3"],
                vec![item("ctg2", mw, reference)],
            )],
        ))
    };
    for outside in [0.0, -10.0, 55.01, 700.0] {
        let generated = in_state(outside, "TP report");
        assert_eq!(places(&generated.diagnostics, OUT_OF_RANGE), [mw_at(0, 0)]);
        assert_eq!(generated.diagnostics.len(), 1);
        assert_eq!(generated.diagnostics[0].severity, Severity::Error);
        let unit = &state(&generated, "ctg2+stg");
        // Not usable, and the basis is not put in its place.
        assert_eq!(
            unit.real_power[0].real_power(),
            RealPower::OutOfRange { change: 0, item: 0 }
        );
        assert_eq!(
            shown(&unit.summary.real_power[0]),
            (None, true, "TP report"),
            "{outside}"
        );
        // The other states of the unit are not concerned.
        assert_eq!(
            state(&generated, "ctg2").real_power[0].real_power(),
            RealPower::Mw(55.0)
        );
    }
    for inside in [0.01, 54.99, 55.0] {
        let generated = in_state(inside, "TP report");
        assert!(generated.diagnostics.is_empty(), "{inside}");
        assert_eq!(
            state(&generated, "ctg2+stg").real_power[0].real_power(),
            RealPower::Mw(inside)
        );
    }
    // Without its reference the value is not usable either: the missing
    // input is formed by the calculation at `reference`. The result shows
    // the value as entered.
    for reference in ["", " \t"] {
        let generated = in_state(40.0, reference);
        assert!(generated.diagnostics.is_empty());
        let unit = state(&generated, "ctg2+stg");
        assert_eq!(
            unit.real_power[0].real_power(),
            RealPower::ReferenceMissing { change: 0, item: 0 }
        );
        assert_eq!(
            shown(&unit.summary.real_power[0]),
            (Some("40.00 MW"), true, reference)
        );
    }
    // Where the basis of the unit is not entered the value is not read and
    // its range is not checked: the missing input at the unit stands.
    for mw in [10.0, -10.0] {
        let generated = generate(&with_changes(
            project.clone(),
            vec![at_mw(
                &["ctg3", "stg"],
                &["ctg1", "ctg2"],
                vec![item("ctg3", mw, "TP report")],
            )],
        ));
        assert!(generated.diagnostics.is_empty());
        let unit = state(&generated, "stg+ctg3");
        assert_eq!(unit.real_power[1].real_power(), RealPower::BasisNotEntered);
        assert_eq!(
            shown(&unit.summary.real_power[1]),
            (None, true, "TP report")
        );
    }

    // A value on a de-selected state stays in the result and in the
    // record, and no configuration is formed with it.
    let on_deselected = with_changes(
        two_on_one(),
        vec![ConfigurationChange {
            evaluated: false,
            ..at_mw(
                &["ctg1", "stg"],
                &["ctg2"],
                vec![item("stg", 95.0, "TP report")],
            )
        }],
    );
    let generated = generate(&on_deselected);
    assert!(generated.diagnostics.is_empty());
    let deselected = state(&generated, "ctg1+stg");
    assert!(!deselected.summary.evaluated);
    assert_eq!(
        shown(&deselected.summary.real_power[1]),
        (Some("95.00 MW"), true, "TP report")
    );
    let record = entry(&on_deselected);
    assert_eq!(
        record.state,
        "dep:stg=ctg1+ctg2; off:ctg1+stg; mw:ctg1+stg:stg=95.00 MW"
    );
    assert_eq!(record.statement, SELECTED);
    let (stg, aggregate) = formed(&generated, STG_RELAY.0, STG_RELAY.1);
    let lines: Vec<String> = stg.iter().map(line).collect();
    assert_eq!(lines, ["1x1 with CTG2 [also 2x1]"]);
    assert_eq!(stg[0].real_power[0].real_power(), RealPower::Mw(100.0));
    assert_eq!(aggregate, Aggregate::Evaluated);
    // Its range is checked all the same (the reading taken where the rules
    // are silent): the Error stands at the value, which would be read as
    // soon as the state is checked again.
    let outside = generate(&with_changes(
        two_on_one(),
        vec![ConfigurationChange {
            evaluated: false,
            ..at_mw(
                &["ctg1", "stg"],
                &["ctg2"],
                vec![item("stg", 120.0, "TP report")],
            )
        }],
    ));
    assert_eq!(places(&outside.diagnostics, OUT_OF_RANGE), [mw_at(0, 0)]);
    assert_eq!(
        shown(&state(&outside, "ctg1+stg").summary.real_power[1]),
        (None, true, "TP report")
    );
}

/// How a Real Power is printed (architecture 17.4): two decimals, rounded
/// half away from zero, and what is rounded is the number as the user
/// entered it.
///
/// Fails when a value whose third decimal is 5 or more is not rounded up
/// (1.005 printed "1.00 MW" by the binary number behind it, or 95.555 cut
/// to "95.55 MW"), when a value below the half is rounded up, when a carry
/// is lost, when the text of the result and the `mw:` item of the state of
/// the record entry differ, when the raw value is not kept beside the
/// text, and when the message of `value-out-of-range` prints the entered
/// value and the Real Power basis with the same text although they differ.
#[test]
fn real_power_is_printed_half_away_from_zero() {
    let entered = |basis: f64, mw: f64| {
        with_changes(
            plant(vec![sync("g1", basis)], &[]),
            vec![at_mw(&["g1"], &[], vec![item("g1", mw, "TP report")])],
        )
    };
    for (mw, text) in [
        (1.005, "1.01 MW"),
        (0.285, "0.29 MW"),
        (2.675, "2.68 MW"),
        (0.125, "0.13 MW"),
        (8.345, "8.35 MW"),
        (95.555, "95.56 MW"),
        (95.554999, "95.55 MW"),
        (9.995, "10.00 MW"),
        (99.996, "100.00 MW"),
        (0.004, "0.00 MW"),
        (0.0000001, "0.00 MW"),
        (20.0, "20.00 MW"),
        (20.1, "20.10 MW"),
    ] {
        let project = entered(100.0, mw);
        let generated = generate(&project);
        assert!(generated.diagnostics.is_empty(), "{mw}");
        let power = &state(&generated, "g1").summary.real_power[0];
        let quantity = power.mw.as_ref().expect("a value that can be used");
        assert_eq!(quantity.text, text, "{mw}");
        assert_eq!(quantity.value, mw);
        // The record holds the same text, which a note of the user is
        // compared with character for character.
        assert_eq!(entry(&project).state, format!("mw:g1:g1={text}"), "{mw}");
    }

    // The range Error: the entered value and the basis are told apart.
    let message = |mw: f64| -> String {
        let generated = generate(&entered(20.0, mw));
        assert_eq!(
            places(&generated.diagnostics, OUT_OF_RANGE),
            ["operatingConfigurations.changes[0].realPower[0].mw"]
        );
        generated.diagnostics[0].message.clone()
    };
    let sentence = |value: &str, basis: &str| {
        format!(
            "The Real Power of G1 in \"G1\", {value}, is outside its range: above 0 and not above the Real Power basis of the unit, {basis}. It is not used, and the Real Power basis is not put in its place."
        )
    };
    assert_eq!(message(25.0), sentence("25.00 MW", "20.00 MW"));
    assert_eq!(message(0.0), sentence("0.00 MW", "20.00 MW"));
    assert_eq!(message(20.004), sentence("20.004 MW", "20.000 MW"));
    assert_eq!(message(20.000001), sentence("20.000001 MW", "20.000000 MW"));
    // Up to nine decimals, and no further.
    assert_eq!(
        message(20.0000000004),
        sentence("20.000000000 MW", "20.000000000 MW")
    );
}

/// What an entered Real Power does to the configurations of an element
/// (items 8 and 14): what is merged, and what the Warning is formed from.
///
/// Fails when combinations with different Real Power of a relevant unit
/// are merged, when a combination with a value that cannot be used (out of
/// range, or without its reference) is merged with another, when a Real
/// Power of a unit that is not relevant keeps combinations apart, when the
/// Warning of item 14 is not formed although no configuration has every
/// unit behind the element in service at its full basis, when it names
/// the wrong cause or the wrong units, when it is formed for a value
/// that equals the basis, when a Real Power entered for a relevant unit
/// that is not behind the element brings it about, and when a value
/// entered for a unit whose Real Power basis is not entered does.
#[test]
fn entered_real_power_in_the_configurations_of_an_element() {
    let both_1x1 = |mw_1: f64, mw_2: f64, reference: &str| {
        generate(&with_changes(
            two_on_one(),
            vec![
                at_mw(
                    &["ctg1", "stg"],
                    &["ctg2"],
                    vec![item("stg", mw_1, reference)],
                ),
                at_mw(
                    &["ctg2", "stg"],
                    &["ctg1"],
                    vec![item("stg", mw_2, reference)],
                ),
            ],
        ))
    };
    let stg_lines = |generated: &Generated| configurations(generated, STG_RELAY.0, STG_RELAY.1);
    // Different values in the two 1x1 states: three configurations.
    assert_eq!(
        stg_lines(&both_1x1(95.0, 90.0, "TP report")),
        ["1x1 with CTG1", "1x1 with CTG2", "2x1"]
    );
    // Values that cannot be used are merged with no other, although they
    // are equal: out of range, and without the reference.
    assert_eq!(
        stg_lines(&both_1x1(120.0, 120.0, "TP report")),
        ["1x1 with CTG1", "1x1 with CTG2", "2x1"]
    );
    assert_eq!(
        stg_lines(&both_1x1(95.0, 95.0, "")),
        ["1x1 with CTG1", "1x1 with CTG2", "2x1"]
    );
    // A value equal to the basis is the basis.
    let at_basis = both_1x1(100.0, 100.0, "TP report");
    assert_eq!(
        stg_lines(&at_basis),
        ["1x1 with CTG1 [also 1x1 with CTG2, 2x1]"]
    );
    // The Real Power of the STG plays no part for a relay of the turbines:
    // the STG is not relevant to it.
    assert_eq!(
        configurations(
            &both_1x1(95.0, 90.0, "TP report"),
            CTG1_RELAY.0,
            CTG1_RELAY.1
        ),
        [
            "Simple cycle CTG1 + CTG2 [also 2x1]",
            "Simple cycle CTG1 [also 1x1 with CTG1]"
        ]
    );

    // Item 14. A value in every state that has all units behind the relay
    // in service: the units for which it is used, in file order.
    let everywhere = generate(&with_changes(
        two_on_one(),
        vec![at_mw(
            &["ctg1", "ctg2", "stg"],
            &[],
            vec![
                item("stg", 90.0, "TP report"),
                item("ctg1", 45.0, "TP report"),
            ],
        )],
    ));
    let unit = |index: usize| everywhere.units[index].clone();
    assert_eq!(
        formed(&everywhere, TIE_LINE_RELAY.0, TIE_LINE_RELAY.1).1,
        Aggregate::EnteredRealPower {
            units: vec![unit(0), unit(2)]
        }
    );
    // The relays of the turbines do not carry it: "Simple cycle CTG1 +
    // CTG2" has both at their full basis. The value of CTG1 keeps the 2x1
    // apart from that state, because CTG1 is relevant to them.
    for relay in [CTG1_RELAY, CTG2_RELAY, GSU_A_RELAY] {
        assert_eq!(
            formed(&everywhere, relay.0, relay.1).1,
            Aggregate::Evaluated
        );
    }
    assert_eq!(
        configurations(&everywhere, GSU_A_RELAY.0, GSU_A_RELAY.1),
        [
            "Simple cycle CTG1 + CTG2",
            "2x1",
            "Simple cycle CTG1 [also 1x1 with CTG1]",
            "Simple cycle CTG2 [also 1x1 with CTG2]"
        ]
    );
    // With the value of CTG1 in both states that have the two turbines in
    // service, the relay behind which they are carries it. Only the units
    // behind the element are named: the STG is not behind this relay.
    let both_states = generate(&with_changes(
        two_on_one(),
        vec![
            at_mw(
                &["ctg1", "ctg2", "stg"],
                &[],
                vec![
                    item("stg", 90.0, "TP report"),
                    item("ctg1", 45.0, "TP report"),
                ],
            ),
            at_mw(
                &["ctg1", "ctg2"],
                &["stg"],
                vec![item("ctg1", 45.0, "TP report")],
            ),
        ],
    ));
    assert_eq!(
        formed(&both_states, GSU_A_RELAY.0, GSU_A_RELAY.1).1,
        Aggregate::EnteredRealPower {
            units: vec![unit(0)]
        }
    );
    // The relay of each turbine has its own unit at the full basis in the
    // state with that turbine alone.
    for relay in [CTG1_RELAY, CTG2_RELAY] {
        assert_eq!(
            formed(&both_states, relay.0, relay.1).1,
            Aggregate::Evaluated
        );
    }
    // The value equal to the basis brings no Warning about.
    assert_eq!(
        formed(&at_basis, STG_RELAY.0, STG_RELAY.1).1,
        Aggregate::Evaluated
    );
    // Only the units behind the element count. A 1x1 whose simple cycle is
    // de-selected, with 60 MW entered for the STG in "1x1": the relay of
    // the CTG has its one unit in service at its full basis, although the
    // STG, relevant to it and not behind it, is taken at an entered value.
    let one_on_one = generate(&with_changes(
        plant(
            vec![sync("ctg", 50.0), sync("stg", 100.0)],
            &[("stg", &["ctg"])],
        ),
        vec![
            off(&["ctg"], &["stg"], "Not operated."),
            at_mw(&["ctg", "stg"], &[], vec![item("stg", 60.0, "TP report")]),
        ],
    ));
    assert!(one_on_one.diagnostics.is_empty());
    let (ctg, aggregate) = formed(&one_on_one, &["ctg"], &["ctg", "stg"]);
    assert_eq!(ctg.len(), 1);
    assert_eq!(ctg[0].real_power[1].real_power(), RealPower::Mw(60.0));
    assert_eq!(aggregate, Aggregate::Evaluated);
    // The relay of the STG, and one with both units behind it, carry it.
    for behind in [&["stg"][..], &["ctg", "stg"]] {
        assert_eq!(
            formed(&one_on_one, behind, &["ctg", "stg"]).1,
            Aggregate::EnteredRealPower {
                units: vec![one_on_one.units[1].clone()]
            }
        );
    }
    // A unit whose Real Power basis is not entered counts as at its basis:
    // the value entered for it is not read (item 6), and the missing input
    // at the unit stands.
    let open_basis = generate(&with_changes(
        plant(
            vec![node(
                "g1",
                "G1",
                Component::SyncGenerator(SyncGenerator::default()),
            )],
            &[],
        ),
        vec![at_mw(&["g1"], &[], vec![item("g1", 10.0, "TP report")])],
    ));
    assert!(open_basis.diagnostics.is_empty());
    let (g1, aggregate) = formed(&open_basis, &["g1"], &["g1"]);
    assert_eq!(g1[0].real_power[0].real_power(), RealPower::BasisNotEntered);
    assert_eq!(aggregate, Aggregate::Evaluated);
    // A value that cannot be used leaves the unit short of its basis.
    let unusable = generate(&with_changes(
        two_on_one(),
        vec![at_mw(
            &["ctg1", "ctg2", "stg"],
            &[],
            vec![item("stg", 0.0, "r")],
        )],
    ));
    assert_eq!(
        formed(&unusable, TIE_LINE_RELAY.0, TIE_LINE_RELAY.1).1,
        Aggregate::EnteredRealPower {
            units: vec![unusable.units[2].clone()]
        }
    );

    // A de-selection: no configuration has all units behind the relay in
    // service; the largest number of them in service together.
    let without_2x1 = generate(&with_changes(
        two_on_one(),
        vec![off(&["ctg1", "ctg2", "stg"], &[], "Not operated.")],
    ));
    assert_eq!(
        formed(&without_2x1, TIE_LINE_RELAY.0, TIE_LINE_RELAY.1).1,
        Aggregate::NotAllInService { largest: 2 }
    );
    // The relays with one or two of the units behind them still have a
    // configuration with all of them in service.
    for relay in [CTG1_RELAY, CTG2_RELAY, GSU_A_RELAY, STG_RELAY] {
        assert_eq!(
            formed(&without_2x1, relay.0, relay.1).1,
            Aggregate::Evaluated
        );
    }
    let one_at_a_time = generate(&with_changes(
        two_on_one(),
        vec![
            off(&["ctg1", "ctg2"], &["stg"], "Not operated."),
            off(&["ctg1", "ctg2", "stg"], &[], "Not operated."),
        ],
    ));
    assert_eq!(
        formed(&one_at_a_time, GSU_A_RELAY.0, GSU_A_RELAY.1).1,
        Aggregate::NotAllInService { largest: 1 }
    );

    // No combination is left: a relevant group without an evaluated state,
    // or no combination with a unit behind the element in service.
    let none = generate(&with_changes(
        block_and_unit(),
        vec![
            off(&["g4"], &[], "Retired."),
            off(&[], &["g4"], "Retired."),
            off(&["ctg1", "stg"], &["ctg2"], "Not operated."),
            off(&["ctg2", "stg"], &["ctg1"], "Not operated."),
            off(&["ctg1", "ctg2", "stg"], &[], "Not operated."),
        ],
    ));
    for (behind, relevant) in [
        (&["stg"][..], &["stg"][..]),
        (&["g4"], &["g4"]),
        (&["ctg1"], &["ctg1", "g4"]),
        (&[], &[]),
        (&[], &["ctg1"]),
    ] {
        assert_eq!(
            element_configurations(&none, behind, relevant),
            ElementConfigurations::NoneLeft,
            "{behind:?} in {relevant:?}"
        );
    }
    assert_eq!(configurations(&none, &["ctg1"], &["ctg1"]).len(), 1);
}

// ---------------------------------------------------------------------------
// The entry of the basis record (architecture 7, item 15; 22)
// ---------------------------------------------------------------------------

/// The entry `configurations` in each of its forms, word for word.
///
/// Fails when the entry is missing, when it is marked as selected by the
/// user although nothing is in effect (also with stored entries that are
/// not applied or change nothing), when it stays a default of the software
/// with a dependence in effect, a de-selected state or an applied Real
/// Power, when a statement differs from the rules or says that every
/// configuration was evaluated although a state is de-selected, when the
/// sentence on the Real Power is written for a value on a state that is
/// not evaluated or for a value that cannot be used (out of range, without
/// its reference, or for a unit whose Real Power basis is not entered),
/// when such a value is left out of the entry, when the sentence is
/// missing although one value was used, when the items of the state are
/// not in the order of the
/// rules or the reference does not follow them, and when the entry says
/// that configurations were evaluated while a dependence is invalid.
#[test]
fn record_entry_in_each_of_its_forms() {
    let default = |record: &BasisEntry| {
        assert_eq!(
            (record.source, record.origin),
            (
                BasisSource::SoftwareDefault,
                BasisOrigin::EngineeringJudgement
            )
        );
        assert_eq!(record.state, "generated");
        assert_eq!(record.statement, ALL);
        assert_eq!(record.reference, DEFAULT_REFERENCE);
    };
    let selected = |project: &Project| {
        let record = entry(project);
        assert_eq!(
            (record.source, record.origin),
            (BasisSource::UserSelected, BasisOrigin::UserChoice)
        );
        (record.state, record.statement, record.reference)
    };
    let text =
        |state: &str, statement: &str, reference: &str| (s(state), s(statement), s(reference));
    // The texts are those of the rules, word for word.
    let rules = flat(rules_between("## 7. ", "## 8. "));
    let kinds = flat(rules_between("## 22. ", "### 22.1 "));
    for sentence in [ALL, SELECTED, REAL_POWER, NONE_FORMED] {
        assert!(rules.contains(sentence), "section 7 lacks: {sentence}");
        assert!(kinds.contains(sentence), "section 22 lacks: {sentence}");
    }
    assert!(kinds.contains(DEFAULT_REFERENCE));

    // Nothing in effect: without a unit, and with independent units.
    let record = entry(&new_project());
    default(&record);
    assert_eq!(record.key, "configurations");
    assert_eq!(record.kind, BasisKind::OperatingConfigurations);
    assert_eq!(record.title, "Operating configurations");
    assert_eq!(record.how_to_change, "operatingConfigurations");
    assert!(!record.extends_table1 && record.effect.is_none());
    assert!(record.by.is_empty() && record.date.is_empty() && record.applies_to.is_empty());
    let independent = plant(two_on_one().nodes, &[]);
    default(&entry(&independent));

    // A dependence only.
    assert_eq!(selected(&two_on_one()), text("dep:stg=ctg1+ctg2", ALL, ""));

    // A de-selection, with its reason and without one.
    let reason = "CTG1 does not run without the STG.";
    assert_eq!(
        selected(&with_changes(
            two_on_one(),
            vec![off(&["ctg1"], &["ctg2", "stg"], reason)]
        )),
        text(
            "dep:stg=ctg1+ctg2; off:ctg1",
            SELECTED,
            &format!("Simple cycle CTG1: {reason}")
        )
    );
    assert_eq!(
        selected(&with_changes(
            independent.clone(),
            vec![off(&[], &["ctg2"], " ")]
        )),
        text("off:out:ctg2", SELECTED, "CTG2 out of service")
    );

    // An applied Real Power.
    let reported = "Capability reported to the TP, 1x1 operation";
    let entered = at_mw(
        &["ctg1", "stg"],
        &["ctg2"],
        vec![item("stg", 95.0, reported)],
    );
    assert_eq!(
        selected(&with_changes(two_on_one(), vec![entered.clone()])),
        text(
            "dep:stg=ctg1+ctg2; mw:ctg1+stg:stg=95.00 MW",
            &format!("{ALL} {REAL_POWER}"),
            &format!("1x1 with CTG1, STG: {reported}")
        )
    );
    // The form the rules give as their example.
    let mut capitals = with_changes(two_on_one(), vec![entered.clone()]);
    let upper = |id: &mut String| *id = id.to_uppercase();
    for node in &mut capitals.nodes {
        upper(&mut node.id);
    }
    let stored = &mut capitals.operating_configurations;
    upper(&mut stored.dependences[0].unit);
    stored.dependences[0]
        .runs_only_with
        .iter_mut()
        .for_each(upper);
    stored.changes[0].in_service.iter_mut().for_each(upper);
    stored.changes[0].out_of_service.iter_mut().for_each(upper);
    upper(&mut stored.changes[0].real_power[0].unit);
    assert!(kinds.contains("(`mw:CTG1+STG:STG=95.00 MW`)"));
    assert!(entry(&capitals)
        .state
        .ends_with("; mw:CTG1+STG:STG=95.00 MW"));

    // All three: the dependences in file order, then the de-selected
    // states and then the Real Power, each in the order of the states and
    // not of the file, the units of a state in file order; a Real Power on
    // a de-selected state is listed, and the sentence is written because
    // one is applied in a state that is evaluated.
    let mixed = with_changes(
        two_on_one(),
        vec![
            at_mw(
                &["ctg1", "ctg2", "stg"],
                &[],
                vec![item("stg", 98.0, "ref C"), item("ctg1", 48.0, "ref B")],
            ),
            ConfigurationChange {
                evaluated: false,
                reason: s("second reason"),
                ..at_mw(
                    &["ctg2", "stg"],
                    &["ctg1"],
                    vec![item("stg", 95.0, "ref A")],
                )
            },
            off(&["ctg2"], &["ctg1", "stg"], "first reason"),
        ],
    );
    assert_eq!(
        selected(&mixed),
        text(
            "dep:stg=ctg1+ctg2; off:ctg2; off:ctg2+stg; mw:ctg2+stg:stg=95.00 MW; mw:ctg1+ctg2+stg:ctg1=48.00 MW; mw:ctg1+ctg2+stg:stg=98.00 MW",
            &format!("{SELECTED} {REAL_POWER}"),
            "Simple cycle CTG2: first reason; 1x1 with CTG2: second reason; 1x1 with CTG2, STG: ref A; 2x1, CTG1: ref B; 2x1, STG: ref C"
        )
    );
    // A Real Power on a state that is not evaluated alone: listed, and the
    // sentence is not written, because no option read it.
    let (state, statement, _) = selected(&with_changes(
        independent.clone(),
        vec![ConfigurationChange {
            evaluated: false,
            ..at_mw(&["stg"], &[], vec![item("stg", 95.0, reported)])
        }],
    ));
    assert_eq!(state, "off:stg; mw:stg:stg=95.00 MW");
    assert_eq!(statement, SELECTED);

    // A Real Power that cannot be used is listed, with its reference, and
    // the sentence is not written: no option read it. Out of range (the
    // Error of the same evaluation says that it is not used), without its
    // reference, and for a unit whose Real Power basis is not entered.
    let in_one_on_ones = |mw: f64, reference: &str| {
        with_changes(
            two_on_one(),
            vec![
                at_mw(
                    &["ctg1", "stg"],
                    &["ctg2"],
                    vec![item("stg", mw, reference)],
                ),
                at_mw(
                    &["ctg2", "stg"],
                    &["ctg1"],
                    vec![item("stg", mw, reference)],
                ),
            ],
        )
    };
    let out_of_range = in_one_on_ones(0.0, reported);
    assert_eq!(
        places(&generate(&out_of_range).diagnostics, OUT_OF_RANGE).len(),
        2
    );
    assert_eq!(
        selected(&out_of_range),
        text(
            "dep:stg=ctg1+ctg2; mw:ctg1+stg:stg=0.00 MW; mw:ctg2+stg:stg=0.00 MW",
            ALL,
            &format!("1x1 with CTG1, STG: {reported}; 1x1 with CTG2, STG: {reported}")
        )
    );
    assert_eq!(
        selected(&in_one_on_ones(95.0, " ")),
        text(
            "dep:stg=ctg1+ctg2; mw:ctg1+stg:stg=95.00 MW; mw:ctg2+stg:stg=95.00 MW",
            ALL,
            "1x1 with CTG1, STG; 1x1 with CTG2, STG"
        )
    );
    let open_basis = with_changes(
        plant(
            vec![node(
                "g1",
                "G1",
                Component::SyncGenerator(SyncGenerator::default()),
            )],
            &[],
        ),
        vec![at_mw(&["g1"], &[], vec![item("g1", 10.0, reported)])],
    );
    assert_eq!(
        selected(&open_basis),
        text("mw:g1:g1=10.00 MW", ALL, &format!("G1, G1: {reported}"))
    );
    // One value that can be used beside one that cannot: the sentence is
    // written.
    let mut one_usable = in_one_on_ones(0.0, reported);
    one_usable.operating_configurations.changes[1].real_power[0].mw = 95.0;
    assert_eq!(selected(&one_usable).1, format!("{ALL} {REAL_POWER}"));

    // Entries stored but none applied: the entries of the 2x1 after its
    // dependence was removed, an item that is not applied, and an applied
    // entry that changes nothing.
    let stale = with_changes(
        independent,
        vec![
            off(&["ctg1"], &["ctg2", "stg"], reason),
            entered,
            at_mw(&["stg"], &[], vec![item("ctg1", 40.0, reported)]),
            at_mw(&["ctg2"], &[], Vec::new()),
        ],
    );
    default(&entry(&stale));
    let evaluation = evaluate(&stale);
    assert_eq!(
        places(&evaluation.diagnostics, NOT_APPLIED),
        [
            "operatingConfigurations.changes[0]",
            "operatingConfigurations.changes[1]",
            "operatingConfigurations.changes[2].realPower[0]"
        ]
    );

    // Under the Error.
    let invalid = with_changes(
        plant(two_on_one().nodes, &[("stg", &["ctg1", "stg"])]),
        vec![off(&["ctg1"], &["ctg2", "stg"], reason)],
    );
    assert_eq!(selected(&invalid), text("invalid", NONE_FORMED, ""));
}

// ---------------------------------------------------------------------------
// What `evaluate` returns
// ---------------------------------------------------------------------------

/// `evaluate` returns the whole list and the diagnostics of the study that
/// are formed from it (items 13 and 16; 17.3, item 2).
///
/// Fails when `Evaluation.configurations` is not the generated list, when a
/// state that is not evaluated is left out of it, when a diagnostic of the
/// configurations is dropped, when the Errors do not stand before the
/// Warnings and these before the Info, when the order raised is not kept
/// within a severity, when `unit-never-in-service` is raised for a unit
/// that is in service in an evaluated state or is missing for one that is
/// not, and when the record of the confirmation changes the result.
#[test]
fn evaluate_lists_the_configurations_and_their_diagnostics() {
    let mut project = with_changes(
        block_and_unit(),
        vec![
            // Not applied: names no state.
            off(&["stg"], &[], "The STG alone."),
            // Applied, with a value out of range and an item not applied.
            at_mw(
                &["ctg1", "ctg2", "stg"],
                &[],
                vec![item("stg", 101.0, "r"), item("g4", 5.0, "r")],
            ),
            // G4 is in service in no evaluated state.
            off(&["g4"], &[], "Retired."),
            // The resources are de-selected as a whole.
            off(&["pv1", "pv2"], &[], "Not built."),
        ],
    );
    project.nodes.push(resource("pv1"));
    project.nodes.push(resource("pv2"));
    let generated = generate(&project);
    let evaluation = evaluate(&project);
    assert_eq!(evaluation.configurations, generated.basis());
    let list = &evaluation.configurations;
    assert_eq!(list.dependences.len(), 1);
    let groups: Vec<Vec<&str>> = (list.groups.iter())
        .map(|group| unit_ids(&group.units))
        .collect();
    assert_eq!(
        groups,
        [vec!["ctg1", "ctg2", "stg"], vec!["g4"], vec!["pv1", "pv2"]]
    );
    // The whole list, whether a state is evaluated or not.
    let states: Vec<(&str, bool)> = (list.groups.iter())
        .flat_map(|group| &group.states)
        .filter(|state| !state.evaluated || state.id.starts_with("out:"))
        .map(|state| (state.id.as_str(), state.evaluated))
        .collect();
    assert_eq!(
        states,
        [
            ("out:ctg1+ctg2+stg", true),
            ("g4", false),
            ("out:g4", true),
            ("pv1+pv2", false),
            ("out:pv1+pv2", true)
        ]
    );
    let deselected = &list.groups[2].states[0];
    assert_eq!(
        (deselected.name.as_str(), deselected.reason.as_str()),
        ("Asynchronous resources", "Not built.")
    );

    // Errors, Warnings, the Info; within a severity in the order raised.
    let listed: Vec<(DiagnosticCode, String)> = (evaluation.diagnostics.iter())
        .filter(|diagnostic| diagnostic.at.is_some())
        .map(|diagnostic| {
            (
                diagnostic.code,
                places(std::slice::from_ref(diagnostic), diagnostic.code).remove(0),
            )
        })
        .collect();
    assert_eq!(
        listed,
        [
            (
                OUT_OF_RANGE,
                s("operatingConfigurations.changes[1].realPower[0].mw")
            ),
            (NOT_APPLIED, s("operatingConfigurations.changes[0]")),
            (
                NOT_APPLIED,
                s("operatingConfigurations.changes[1].realPower[1]")
            ),
            (NEVER, s("g4")),
            (NEVER, s("pv1")),
            (NEVER, s("pv2")),
        ]
    );
    let severities: Vec<Severity> = (evaluation.diagnostics.iter())
        .map(|diagnostic| diagnostic.severity)
        .collect();
    assert_eq!(
        severities,
        [
            Severity::Error,
            Severity::Warning,
            Severity::Warning,
            Severity::Warning,
            Severity::Warning,
            Severity::Warning,
            Severity::Info
        ]
    );
    for diagnostic in &evaluation.diagnostics {
        assert!(!diagnostic.message.is_empty());
        assert!(
            !diagnostic.message.to_lowercase().contains("engineer"),
            "{}",
            diagnostic.message
        );
    }
    // The Error names the unit beside the value.
    let related = &evaluation.diagnostics[0].related;
    assert_eq!(related.len(), 1);
    assert_eq!(related[0].node_id.as_deref(), Some("stg"));

    // `evaluate` does not read the record of the confirmation.
    let mut confirmed = project.clone();
    confirmed.confirmation = Some(Confirmation {
        by: s("A. Engineer"),
        date: s("2026-12-21"),
        fingerprint: evaluation.input_fingerprint.clone(),
        engine_version: evaluation.engine_version.clone(),
        states: vec![s("no such state")],
    });
    assert_eq!(evaluate(&confirmed), evaluation);
}

/// The configurations of the sample evaluation, which were worked out by
/// hand from the rules, are those the generating code forms for the study
/// of the sample.
///
/// Fails when the sample and the code differ in a configuration of an
/// element: in its id, its name, its units in service, the combinations it
/// stands for, or the order.
#[test]
fn sample_configurations_are_those_of_the_generating_code() {
    let generated = generate(&samples::sample_study());
    assert!(
        generated.diagnostics.is_empty(),
        "{:?}",
        generated.diagnostics
    );
    assert!(generated.never_in_service().is_empty());
    for (behind, relevant, expected) in samples::sample_configurations() {
        let (configurations, _) = formed(&generated, &behind, &relevant);
        let summaries: Vec<_> = (configurations.into_iter())
            .map(|configuration| configuration.summary)
            .collect();
        assert_eq!(summaries, expected, "{behind:?} in {relevant:?}");
    }
    // G3 at 20 MW with G1 alone and at its basis in the 2x1.
    let (zone, aggregate) = formed(&generated, &["g3"], &["g3", "pv1", "bess1"]);
    assert_eq!(zone[0].real_power[0].real_power(), RealPower::Mw(20.0));
    assert_eq!(zone[1].real_power[0].real_power(), RealPower::Mw(32.0));
    assert_eq!(aggregate, Aggregate::Evaluated);
}

/// The two cases of verification finding V-15: three independent units
/// behind one relay, and what the selection of the user leaves of them.
/// `v15-compliant-on-the-configurations-left-selected` is the pass that
/// rests on that selection, with its trace.
///
/// Fails when no case expects a Compliant element that carries the
/// Warnings `aggregate-configuration-not-evaluated` and
/// `unit-never-in-service`, when the generating code forms another list
/// for the units of the zone of a case than the configurations whose
/// governing limit the case states (one unit: G1 alone; two units: G1 with
/// G2 first), and when it does not give the facts the two Warnings are
/// formed from.
#[test]
fn cases_v15_rest_on_the_configurations_left_selected() {
    // The name of a case, the status and its code, whether the option is
    // met, the configurations of the zone, the largest number of units in
    // service together and the units never in service.
    type Case<'a> = (
        &'a str,
        [&'a str; 2],
        bool,
        &'a [&'a str],
        usize,
        &'a [&'a str],
    );
    let cases: [Case; 2] = [
        (
            "v15-configurations-without-aggregate",
            ["nonCompliant", "meets-no-option"],
            false,
            &["G1; G2", "G1", "G2"],
            2,
            &["g3"],
        ),
        (
            "v15-compliant-on-the-configurations-left-selected",
            ["compliant", "meets-option"],
            true,
            &["G1"],
            1,
            &["g2", "g3"],
        ),
    ];
    for (name, status, met, list, largest, never_in_service) in cases {
        let (_, text) = (super::CASES.iter())
            .find(|(case, _)| *case == name)
            .unwrap_or_else(|| panic!("{name} is not stored"));
        let case: serde_json::Value = serde_json::from_str(text).unwrap();
        let expected = &case["expected"]["elements"]["rt-51"];
        assert_eq!(expected["status"], status[0], "{name}");
        assert_eq!(expected["statusCode"], status[1], "{name}");
        assert_eq!(expected["options"]["8a"]["met"], met, "{name}");
        assert_eq!(
            expected["diagnostics"],
            serde_json::json!([
                "aggregate-configuration-not-evaluated",
                "unit-never-in-service"
            ]),
            "{name}"
        );
        let zone: Vec<&str> = (expected["zoneUnitIds"].as_array().unwrap().iter())
            .map(|id| id.as_str().unwrap())
            .collect();
        assert_eq!(zone, ["g1", "g2", "g3"], "{name}");

        let project = crate::parse_project(&case["project"].to_string()).unwrap();
        let generated = generate(&project);
        assert!(generated.diagnostics.is_empty(), "{name}");
        // The configurations left selected, the governing one first.
        assert_eq!(configurations(&generated, &zone, &zone), list, "{name}");
        // Never all three units in service together.
        assert_eq!(
            formed(&generated, &zone, &zone).1,
            Aggregate::NotAllInService { largest },
            "{name}"
        );
        let never: Vec<&str> = (generated.never_in_service().iter())
            .map(|unit| unit.id.as_str())
            .collect();
        assert_eq!(never, never_in_service, "{name}");
    }
}

// ---------------------------------------------------------------------------
// Generated plants
// ---------------------------------------------------------------------------

/// A small deterministic generator of numbers (xorshift), so that the
/// plants of the property test are the same on every run.
struct Numbers(u64);

impl Numbers {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    /// A number below `bound`.
    fn below(&mut self, bound: usize) -> usize {
        (self.next() % bound as u64) as usize
    }

    /// True in `percent` of 100 cases.
    fn chance(&mut self, percent: usize) -> bool {
        self.below(100) < percent
    }
}

/// What the test knows of a generated plant, formed here without the code
/// under test.
struct Model {
    project: Project,
    /// Synchronous or not, by unit, in file order.
    synchronous: Vec<bool>,
    /// The units a unit runs only with; empty for an independent unit.
    needs: Vec<Vec<usize>>,
    /// The groups in the order of their first units.
    groups: Vec<Vec<usize>>,
    /// The Real Power entered for a unit in a state, by the units in
    /// service of the state and the unit: the value, and whether it can be
    /// used.
    entered: BTreeMap<(Vec<usize>, usize), (f64, bool)>,
    /// The states that are de-selected, each by its units in service; the
    /// state out of service of a group by the units of the group and
    /// `false`.
    deselected: BTreeSet<(Vec<usize>, bool)>,
}

const BASIS_MW: f64 = 100.0;

impl Model {
    fn id(&self, unit: usize) -> &str {
        &self.project.nodes[unit].id
    }

    fn ids(&self, units: &[usize]) -> Vec<String> {
        units.iter().map(|unit| s(self.id(*unit))).collect()
    }

    /// Whether a set of units of one group is a state: every unit with a
    /// dependence has one of the units it names in service.
    fn allowed(&self, in_service: &[usize]) -> bool {
        in_service.iter().all(|unit| {
            self.needs[*unit].is_empty()
                || self.needs[*unit]
                    .iter()
                    .any(|named| in_service.contains(named))
        })
    }

    /// The sets of units of a group that are states with a unit in service.
    fn states_of(&self, group: &[usize]) -> Vec<Vec<usize>> {
        if !self.synchronous[group[0]] {
            return vec![group.to_vec()];
        }
        (1u32..(1 << group.len()))
            .map(|set| {
                (group.iter().enumerate())
                    .filter(|(bit, _)| set & (1 << bit) != 0)
                    .map(|(_, unit)| *unit)
                    .collect::<Vec<usize>>()
            })
            .filter(|in_service| self.allowed(in_service))
            .collect()
    }

    /// The same states in the order of item 4: those without a unit that
    /// has a dependence first; among these and among the others fewer units
    /// first; among equal numbers by the positions of the units in the file.
    fn states_in_order(&self, group: &[usize]) -> Vec<Vec<usize>> {
        let mut states = self.states_of(group);
        states.sort_by_key(|in_service| {
            let dependent = in_service.iter().any(|unit| !self.needs[*unit].is_empty());
            (dependent, in_service.len(), in_service.clone())
        });
        states
    }
}

/// A plant with up to ten synchronous units and up to three resource
/// symbols in a mixed file order, with dependences, de-selections and
/// entered Real Power chosen by `numbers`.
fn generated_plant(numbers: &mut Numbers) -> Model {
    let count = 1 + numbers.below(10);
    let resources = numbers.below(4);
    let mut synchronous: Vec<bool> = vec![true; count];
    for _ in 0..resources {
        let at = numbers.below(synchronous.len() + 1);
        synchronous.insert(at, false);
    }
    let nodes: Vec<Node> = (synchronous.iter().enumerate())
        .map(|(unit, synchronous)| {
            if *synchronous {
                sync(&format!("u{unit}"), BASIS_MW)
            } else {
                resource(&format!("r{unit}"))
            }
        })
        .collect();
    // Dependences: a unit names one or two other synchronous units.
    let units: Vec<usize> = (0..synchronous.len())
        .filter(|unit| synchronous[*unit])
        .collect();
    let mut needs: Vec<Vec<usize>> = vec![Vec::new(); synchronous.len()];
    let dependent = [0, 15, 30, 60, 95][numbers.below(5)];
    if units.len() > 1 {
        for unit in &units {
            if !numbers.chance(dependent) {
                continue;
            }
            for _ in 0..1 + numbers.below(2) {
                let other = units[numbers.below(units.len())];
                if other != *unit && !needs[*unit].contains(&other) {
                    needs[*unit].push(other);
                }
            }
        }
    }
    // Groups: the units joined by dependences; the resources together.
    let mut label: Vec<usize> = (0..synchronous.len()).collect();
    let first_resource = synchronous.iter().position(|synchronous| !synchronous);
    let mut pairs: Vec<(usize, usize)> = Vec::new();
    for (unit, named) in needs.iter().enumerate() {
        pairs.extend(named.iter().map(|other| (unit, *other)));
    }
    for (unit, synchronous) in synchronous.iter().enumerate() {
        if let (false, Some(first)) = (*synchronous, first_resource) {
            pairs.push((first, unit));
        }
    }
    let mut changed = true;
    while changed {
        changed = false;
        for (one, other) in &pairs {
            let low = label[*one].min(label[*other]);
            if label[*one] != low || label[*other] != low {
                (label[*one], label[*other]) = (low, low);
                changed = true;
            }
        }
    }
    let groups: Vec<Vec<usize>> = (0..synchronous.len())
        .filter(|first| label[*first] == *first)
        .map(|first| {
            (0..synchronous.len())
                .filter(|unit| label[*unit] == first)
                .collect()
        })
        .collect();

    let mut project = plant(nodes, &[]);
    let id = |unit: usize| project.nodes[unit].id.clone();
    let mut dependences = Vec::new();
    for (unit, named) in needs.iter().enumerate() {
        if !named.is_empty() {
            dependences.push(UnitDependence {
                unit: id(unit),
                runs_only_with: named.iter().map(|other| id(*other)).collect(),
            });
        }
    }
    project.operating_configurations.dependences = dependences;
    let mut model = Model {
        project,
        synchronous,
        needs,
        groups,
        entered: BTreeMap::new(),
        deselected: BTreeSet::new(),
    };
    if model
        .groups
        .iter()
        .any(|group| group.len() > MAX_GROUP_UNITS)
    {
        // Above the bound of a group nothing is generated: no change is
        // written.
        return model;
    }

    // Changes: de-selections and entered Real Power, one entry for a state.
    let deselect = [0, 10, 25][numbers.below(3)];
    let mut changes = Vec::new();
    for group in model.groups.clone() {
        for in_service in model.states_of(&group) {
            let others: Vec<usize> = (group.iter().copied())
                .filter(|unit| !in_service.contains(unit))
                .collect();
            let mut change = at_mw(&[], &[], Vec::new());
            change.in_service = model.ids(&in_service);
            change.out_of_service = model.ids(&others);
            if numbers.chance(deselect) {
                change.evaluated = false;
                model.deselected.insert((in_service.clone(), true));
            }
            let unit = in_service[numbers.below(in_service.len())];
            if model.synchronous[unit] && numbers.chance(20) {
                // One of two values that can be used, a value out of
                // range, or a value without its reference.
                let (mw, reference) = match numbers.below(8) {
                    0 => (BASIS_MW + 1.0, "r"),
                    1 => (60.0, ""),
                    2..=4 => (60.0, "r"),
                    _ => (80.0, "r"),
                };
                change.real_power = vec![item(model.id(unit), mw, reference)];
                let usable = mw <= BASIS_MW && !reference.is_empty();
                model
                    .entered
                    .insert((in_service.clone(), unit), (mw, usable));
            }
            if !change.evaluated || !change.real_power.is_empty() {
                changes.push(change);
            }
        }
        if model.groups.len() >= 2 && numbers.chance(deselect) {
            let mut change = off(&[], &[], "");
            change.out_of_service = model.ids(&group);
            changes.push(change);
            model.deselected.insert((group.clone(), false));
        }
    }
    model.project.operating_configurations.changes = changes;
    model
}

/// What the rules give for the configurations of an element of a generated
/// plant, formed here without the code under test: `None` above the bound,
/// otherwise the configurations in the order of item 8, each the ids of the
/// combinations that are one configuration, the first of them first.
fn expected_classes(
    model: &Model,
    behind: &[usize],
    relevant: &[usize],
) -> Option<Vec<Vec<String>>> {
    // The evaluated states of every relevant group in the order of item 4;
    // `None` stands for the state out of service, the last.
    let mut groups: Vec<Vec<Option<Vec<usize>>>> = Vec::new();
    for group in &model.groups {
        if !group.iter().any(|unit| relevant.contains(unit)) {
            continue;
        }
        let mut states: Vec<Option<Vec<usize>>> = (model.states_in_order(group).into_iter())
            .filter(|in_service| !model.deselected.contains(&(in_service.clone(), true)))
            .map(Some)
            .collect();
        if model.groups.len() >= 2 && !model.deselected.contains(&(group.clone(), false)) {
            states.push(None);
        }
        groups.push(states);
    }
    // The product of their numbers: 0 leaves no combination, and above the
    // bound none is formed.
    let product: usize = groups.iter().map(Vec::len).product();
    if product == 0 {
        return Some(Vec::new());
    }
    if product > MAX_COMBINATIONS {
        return None;
    }
    // One state of every relevant group, each by its place in the list of
    // its group.
    let mut combinations: Vec<Vec<usize>> = vec![Vec::new()];
    for states in &groups {
        combinations = (combinations.iter())
            .flat_map(|chosen| {
                (0..states.len()).map(move |state| {
                    let mut longer = chosen.clone();
                    longer.push(state);
                    longer
                })
            })
            .collect();
    }
    // What a combination is for the element: the relevant units in service
    // and the Real Power of each synchronous one; `None` where a value
    // cannot be used.
    type Key = (Vec<usize>, Vec<(usize, u64)>);
    struct Read {
        id: String,
        in_service: Vec<usize>,
        key: Option<Key>,
        chosen: Vec<usize>,
    }
    let mut read: Vec<Read> = Vec::new();
    for chosen in combinations {
        let mut in_service: Vec<usize> = Vec::new();
        let mut powers: Vec<(usize, u64)> = Vec::new();
        let mut usable = true;
        let mut id: Vec<String> = Vec::new();
        let states =
            (groups.iter().zip(&chosen)).filter_map(|(states, state)| states[*state].as_ref());
        for state in states {
            id.push(model.ids(state).join("+"));
            for unit in state.iter().filter(|unit| relevant.contains(unit)) {
                in_service.push(*unit);
                if !model.synchronous[*unit] {
                    continue;
                }
                match model.entered.get(&(state.clone(), *unit)) {
                    Some((mw, true)) => powers.push((*unit, mw.to_bits())),
                    Some((_, false)) => usable = false,
                    None => powers.push((*unit, BASIS_MW.to_bits())),
                }
            }
        }
        if !in_service.iter().any(|unit| behind.contains(unit)) {
            continue;
        }
        let id = id.join("+");
        // The same id never names two combinations.
        assert!(read.iter().all(|other| other.id != id), "{id}");
        in_service.sort();
        powers.sort();
        read.push(Read {
            id,
            key: usable.then_some((in_service.clone(), powers)),
            in_service,
            chosen,
        });
    }
    // The order of item 8: more relevant units in service first; among
    // equal numbers by the positions of those units in the file; among
    // combinations equal in both by the order of their states, the first
    // relevant group deciding first.
    read.sort_by(|one, other| {
        (other.in_service.len().cmp(&one.in_service.len()))
            .then_with(|| one.in_service.cmp(&other.in_service))
            .then_with(|| one.chosen.cmp(&other.chosen))
    });
    let mut classes: Vec<(Option<Key>, Vec<String>)> = Vec::new();
    for combination in read {
        let key = combination.key;
        match (classes.iter_mut()).find(|(other, _)| key.is_some() && *other == key) {
            Some((_, ids)) => ids.push(combination.id),
            None => classes.push((key, vec![combination.id])),
        }
    }
    Some(classes.into_iter().map(|(_, ids)| ids).collect())
}

/// The rules of items 3, 4, 8 and 9 hold on generated plants.
///
/// Fails when a generated state has a unit in service without one of the
/// units it runs only with, when two states of a project share an id or a
/// name, when a non-empty set of a group that respects the dependences is
/// no state or a state is generated twice, when a group is not what the
/// dependences join, when a project with two groups lacks a state out of
/// service or a project with one group has one, when more than eight units
/// in a group generate anything, when two configurations of an element
/// are equal in the relevant units in service and in every Real Power,
/// when a combination with a unit behind the element in service is
/// accounted for by no configuration or by two, when a combination
/// without such a unit, or with a de-selected state, is accounted for, when
/// combinations that differ for the element are merged, when the
/// configurations of an element or the combinations one of them stands for
/// are not in the order of item 8 by each of its three keys (more relevant
/// units in service, the positions of those units in the file, the order
/// of the states), and when anything is formed above 256 combinations.
#[test]
fn generated_plants_keep_the_rules() {
    let mut numbers = Numbers(0x2545_F491_4F6C_DD1D);
    let (mut invalid, mut above, mut none_left, mut merged, mut elements) = (0, 0, 0, 0, 0);
    for round in 0..400 {
        let model = generated_plant(&mut numbers);
        let generated = generate(&model.project);
        let too_large = model
            .groups
            .iter()
            .any(|group| group.len() > MAX_GROUP_UNITS);
        assert_eq!(generated.invalid, too_large, "plant {round}");
        if too_large {
            assert!(generated.groups.is_empty());
            invalid += 1;
            continue;
        }
        // The one diagnostic the generated changes raise: the Error for
        // each value above the basis.
        let out_of_range = (model.entered.values())
            .filter(|(mw, _)| *mw > BASIS_MW)
            .count();
        assert_eq!(
            places(&generated.diagnostics, OUT_OF_RANGE).len(),
            out_of_range,
            "plant {round}"
        );
        assert_eq!(
            generated.diagnostics.len(),
            out_of_range,
            "plant {round}: {:?}",
            generated.diagnostics
        );

        // The groups, in the order of their first units.
        let groups: Vec<Vec<String>> = (generated.groups.iter())
            .map(|group| group.units.iter().map(|unit| unit.id.clone()).collect())
            .collect();
        let expected: Vec<Vec<String>> = (model.groups.iter())
            .map(|group| model.ids(group))
            .collect();
        assert_eq!(groups, expected, "plant {round}");

        let position = |id: &str| {
            (model.project.nodes.iter())
                .position(|node| node.id == id)
                .expect("a unit of the plant")
        };
        let mut seen_ids = BTreeSet::new();
        let mut seen_names = BTreeSet::new();
        for (group, units) in generated.groups.iter().zip(&model.groups) {
            let mut in_service_states: Vec<Vec<usize>> = Vec::new();
            for state in &group.states {
                let summary = &state.summary;
                // No two states of the project share an id or a name.
                assert!(
                    seen_ids.insert(&summary.id),
                    "plant {round}: {}",
                    summary.id
                );
                assert!(
                    seen_names.insert(&summary.name),
                    "plant {round}: {}",
                    summary.name
                );
                let in_service: Vec<usize> = (summary.in_service.iter())
                    .map(|unit| position(&unit.id))
                    .collect();
                if in_service.is_empty() {
                    assert!(summary.id.starts_with("out:"));
                    // The state out of service is the last of its group.
                    assert!(std::ptr::eq(state, group.states.last().unwrap()));
                    assert_eq!(
                        summary.evaluated,
                        !model.deselected.contains(&(units.clone(), false))
                    );
                    continue;
                }
                // Every state respects every dependence, and has units of
                // its group alone, in file order.
                assert!(model.allowed(&in_service), "plant {round}: {}", summary.id);
                assert!(in_service.iter().all(|unit| units.contains(unit)));
                assert!(in_service.windows(2).all(|pair| pair[0] < pair[1]));
                assert_eq!(
                    summary.evaluated,
                    !model.deselected.contains(&(in_service.clone(), true)),
                    "plant {round}: {}",
                    summary.id
                );
                in_service_states.push(in_service);
            }
            // Every non-empty set of the group that respects the
            // dependences is a state, once.
            let mut allowed = model.states_of(units);
            allowed.sort();
            let mut listed = in_service_states.clone();
            listed.sort();
            assert_eq!(listed, allowed, "plant {round}");
            // One further state where the project has two or more groups.
            let out = usize::from(model.groups.len() >= 2);
            assert_eq!(group.states.len(), allowed.len() + out, "plant {round}");
        }

        // Three elements: units behind them and further relevant units.
        let units = model.project.nodes.len();
        for _ in 0..3 {
            let mut behind: Vec<usize> = (0..units).filter(|_| numbers.chance(35)).collect();
            if behind.is_empty() {
                behind.push(numbers.below(units));
            }
            let mut relevant = behind.clone();
            relevant.extend((0..units).filter(|unit| !behind.contains(unit) && numbers.chance(30)));
            let behind_ids = model.ids(&behind);
            let relevant_ids = model.ids(&relevant);
            let behind_ids: Vec<&str> = behind_ids.iter().map(String::as_str).collect();
            let relevant_ids: Vec<&str> = relevant_ids.iter().map(String::as_str).collect();
            let found = element_configurations(&generated, &behind_ids, &relevant_ids);
            let expected = expected_classes(&model, &behind, &relevant);
            elements += 1;
            let Some(expected) = expected else {
                assert_eq!(found, ElementConfigurations::AboveBound, "plant {round}");
                above += 1;
                continue;
            };
            if expected.is_empty() {
                assert_eq!(found, ElementConfigurations::NoneLeft, "plant {round}");
                none_left += 1;
                continue;
            }
            let ElementConfigurations::Formed { configurations, .. } = found else {
                panic!("plant {round}: {found:?} for {behind_ids:?} in {relevant_ids:?}");
            };
            // Together with what each also stands for, the configurations
            // account for every combination with a unit behind the element
            // in service, each once, merged as the rules merge them and in
            // the order of the rules.
            let mut classes: Vec<Vec<String>> = Vec::new();
            for configuration in &configurations {
                let summary = &configuration.summary;
                let mut class = vec![summary.id.clone()];
                class.extend(summary.also_stands_for.iter().map(|other| other.id.clone()));
                merged += usize::from(!summary.also_stands_for.is_empty());
                classes.push(class);
            }
            assert_eq!(
                classes, expected,
                "plant {round}: {behind_ids:?} in {relevant_ids:?}"
            );
            // The configurations are distinct in the relevant units in
            // service or in a Real Power, unless a value cannot be used.
            for (index, one) in configurations.iter().enumerate() {
                let powers = |configuration: &ElementConfiguration| -> Vec<RealPower> {
                    (configuration.real_power.iter())
                        .map(|power| power.real_power())
                        .collect()
                };
                let usable = |configuration: &ElementConfiguration| {
                    (powers(configuration).iter()).all(|power| matches!(power, RealPower::Mw(_)))
                };
                for other in &configurations[index + 1..] {
                    assert!(
                        one.summary.in_service != other.summary.in_service
                            || powers(one) != powers(other)
                            || !usable(one)
                            || !usable(other),
                        "plant {round}: {} and {}",
                        one.summary.id,
                        other.summary.id
                    );
                }
                // The units in service are relevant units, in file order,
                // one of them behind the element; more of them first.
                let in_service = unit_ids(&one.summary.in_service);
                assert!(in_service.iter().all(|unit| relevant_ids.contains(unit)));
                assert!(in_service.iter().any(|unit| behind_ids.contains(unit)));
                let places: Vec<usize> = in_service.iter().map(|id| position(id)).collect();
                assert!(places.windows(2).all(|pair| pair[0] < pair[1]));
                if let Some(next) = configurations.get(index + 1) {
                    assert!(next.summary.in_service.len() <= in_service.len());
                }
            }
        }
    }
    // The generator reaches every outcome.
    assert!(
        invalid >= 3 && above > 5 && none_left > 5 && merged > 50 && elements > 500,
        "{invalid} invalid plants, {above} elements above the bound, {none_left} without a configuration, {merged} merged configurations, {elements} elements"
    );
}
