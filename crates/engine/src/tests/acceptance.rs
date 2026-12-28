//! The acceptance harness: every case file against what the layers of the
//! calculation find for its project.
//!
//! For every case the harness loads the project, runs the layers
//! (`eval::element_facts`), writes what they found in the form of the case
//! file ([`found_in_case_form`]) and compares it with the block `expected`,
//! key by key ([`compare_case`]).
//!
//! The harness grows with the calculation. One table names every key of the
//! case form with the stage that holds it ([`ELEMENT_KEYS`], [`TOP_KEYS`]),
//! one every diagnostic code ([`DIAGNOSTIC_CODES`]) and one every "not
//! supported" reason ([`NOT_SUPPORTED_CODES`]). A key or a code is compared
//! from the stage that holds it on. To take over a key, a stage sets
//! [`REACHED`], writes the key in [`element_form`] (or in
//! [`found_in_case_form`] for a key of the study) and, where its value is
//! no plain list or text, adds its comparison in [`compare_element`]. A key
//! that is held and not written fails every case that states it, so a stage
//! cannot be reached in name only. At the last stage [`left_for_later`] is
//! empty: no key and no code is left out.
//!
//! The harness calls nothing of the derivation that the contract tests
//! keep of their own (`branches`, `grid_terminals`, `reached_from`,
//! `part_behind`, `unplaced_units`, `neutral_side_cts` in `tests/mod.rs`):
//! the two read the rules independently, and each is held against the
//! cases.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::{json, Map, Value};

use super::{loaded_case, stated_configurations, strings, CASES};
use crate::catalog::{DiagnosticCode, NotSupportedCode};
use crate::model::Project;
use crate::result::{Diagnostic, RefTarget};
use crate::{basis_record, configurations, eval};

/// The stages in which the calculation is built.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Stage {
    /// From the diagram to the application and the operating
    /// configurations of every element (architecture 3 to 7, 16.3).
    Location,
    /// The voltage, the load and the limit of every option (architecture 8
    /// and 9).
    Limits,
    /// The settings, the tests, the verdict, the statuses and the result
    /// contract (architecture 10 to 17, 21 and 22): workflow B.
    WorkflowB,
}

/// The stage the calculation has reached. Every key and every code held by
/// this stage or an earlier one is compared.
pub(super) const REACHED: Stage = Stage::Location;

use Stage::{Limits, Location, WorkflowB};

/// Every key of `expected.elements.<element id>` of the case form with the
/// stage that holds it. The lists `diagnostics`, `diagnosticsAbsent` and
/// `diagnosticsAt` are compared code by code ([`DIAGNOSTIC_CODES`]), the
/// lists `notSupported` and `notSupportedLifted` reason by reason
/// ([`NOT_SUPPORTED_CODES`]).
pub(super) const ELEMENT_KEYS: &[(&str, Stage)] = &[
    // The cut and the two sides (architecture 5.1 to 5.3).
    ("cutDeviceIds", Location),
    ("split", Location),
    ("relayLocationNodeIds", Location),
    // The units behind, the zone and the part behind (5.4).
    ("unitsBehind", Location),
    ("zoneUnitIds", Location),
    ("uats", Location),
    // Class and application (5.5, 6, 16.4).
    ("locationClass", Location),
    ("applicationRule", Location),
    ("application", Location),
    // The operating configurations of the element (7).
    ("relevantUnits", Location),
    ("configurations", Location),
    // The place of a simulation (8.7).
    ("simulationLocation", Location),
    // Not supported (16.3), reason by reason.
    ("notSupported", Location),
    ("notSupportedLifted", Location),
    // Diagnostics (18), code by code.
    ("diagnostics", Location),
    ("diagnosticsAbsent", Location),
    ("diagnosticsAt", Location),
    ("diagnosticsComplete", Location),
    // The voltage, the load and the limit of every option (8 and 9).
    ("inputs", Limits),
    ("options", Limits),
    ("impedanceUsed", Limits),
    ("measurement", Limits),
    ("capabilityCurrent", Limits),
    ("missing", Limits),
    // Settings, tests, verdict and status (10 to 17).
    ("settings", WorkflowB),
    ("orientation", WorkflowB),
    ("reachAtLoadAngle", WorkflowB),
    ("optionsMet", WorkflowB),
    ("governingOption", WorkflowB),
    ("governingBasis", WorkflowB),
    ("extendsTable1", WorkflowB),
    ("exclusion", WorkflowB),
    ("supervisedElement", WorkflowB),
    ("overrideResult", WorkflowB),
    ("byOverride", WorkflowB),
    ("basis", WorkflowB),
    ("status", WorkflowB),
    ("statusCode", WorkflowB),
    ("statusText", WorkflowB),
];

/// Every key of `expected` of the case form with the stage that holds it.
pub(super) const TOP_KEYS: &[(&str, Stage)] = &[
    ("elements", Location),
    // `Evaluation.configurations` (architecture 7, item 16).
    ("configurations", Location),
    // The codes of `Evaluation.diagnostics`, code by code.
    ("diagnostics", Location),
    // Codes expected somewhere, or nowhere, in the evaluation.
    ("anywhere", Location),
    ("basis", WorkflowB),
    ("notes", WorkflowB),
    ("orphanNotes", WorkflowB),
    ("summary", WorkflowB),
];

/// Every diagnostic code of the catalogue with the stage that raises it. A
/// code is compared, on the elements and for the study, from that stage
/// on. The stage `Location` holds the codes that sections 3 to 7 and 16.3
/// of the rules raise, the Warning of the statement on a line (16.4, which
/// reads the split and `B` alone) and the two codes of the basis record of
/// the study, which is formed without a calculation.
pub(super) const DIAGNOSTIC_CODES: &[(DiagnosticCode, Stage)] = {
    use DiagnosticCode as D;
    &[
        // Section 3.3: the validity of the diagram.
        (D::EdgeDangling, Location),
        (D::EdgeKindMismatch, Location),
        (D::SignalWiringInvalid, Location),
        // Section 4: units and transformer roles.
        (D::GeneratingUnitNotConnected, Location),
        (D::TransformerRoleMissing, Location),
        (D::TransformerRoleSuspect, Location),
        (D::TransformerWindingOrder, Location),
        // Section 5: the inputs, the cut, the sides, the voltage input.
        (D::RelayInputUnknown, Location),
        (D::CtNotInSeries, Location),
        (D::SummedCtRatioMismatch, Location),
        (D::SummedCtsDifferentVoltageLevel, Location),
        (D::CtVtDifferentVoltageLevel, Location),
        (D::VtOnOtherBus, Location),
        (D::OpenDeviceBoundsElement, Location),
        (D::NoGsuOnPath, Location),
        (D::TwoGsuInSeries, Location),
        // Section 6: rows 1 and 2.
        (D::NoGridNode, Location),
        (D::NoPathToTransmission, Location),
        // Section 7: the operating configurations.
        (D::UnitDependenceInvalid, Location),
        (D::ConfigurationEntryNotApplied, Location),
        (D::NoConfigurationWithUnitBehind, Location),
        (D::UnitNeverInService, Location),
        (D::AggregateConfigurationNotEvaluated, Location),
        // Section 16.4, kind `notSubject`, item 3.
        (D::StatementOnOnlyPath, Location),
        // Section 22.4: raised by the basis record of the study.
        (D::BasisNoteStale, Location),
        (D::UserAssumptionIncomplete, Location),
        // Sections 4.1, 5.6, 8 and 9: values, voltages and loads.
        (D::ElectedBelowReported, Limits),
        (D::ReportedBelowNameplate, Limits),
        (D::AssociatedUnitInvalid, Limits),
        (D::TapWindingInvalid, Limits),
        (D::DetcAndLtcSameWinding, Limits),
        (D::VoltageLevelInconsistent, Limits),
        (D::NominalVoltageConflict, Limits),
        (D::ReactiveDeviceNotInSynchronousCriterion, Limits),
        (D::SimulationNotUsable, Limits),
        (D::MeasurementNotUsable, Limits),
        (D::TypicalXrOutOfRange, Limits),
        (D::VoltageSolutionInfeasible, Limits),
        (D::ParallelFlowNotDetermined, Limits),
        (D::VoltageSolutionNotConverged, Limits),
        (D::CapabilityCurveInvalid, Limits),
        // Identity, ranges, settings, tests, verdict and status.
        (D::EngineNotImplemented, WorkflowB),
        (D::DuplicateId, WorkflowB),
        (D::DuplicateName, WorkflowB),
        (D::ValueOutOfRange, WorkflowB),
        (D::ValueUnusual, WorkflowB),
        (D::ElementKindInvalidForDevice, WorkflowB),
        (D::AggregateExceedsDeviceRating, WorkflowB),
        (D::DirectionInvalidForLocation, WorkflowB),
        (D::OvercurrentKindContradictsCurve, WorkflowB),
        (D::DistanceOrientationNotStated, WorkflowB),
        (D::OverrideInvalid, WorkflowB),
        (D::OverrideLessRestrictive, WorkflowB),
        (D::SupervisedElementInvalid, WorkflowB),
        (D::Exclusion8NotClaimable, WorkflowB),
        (D::ExclusionNotApplicableToElement, WorkflowB),
        (D::ExclusionCheckFailed, WorkflowB),
        (D::ExclusionNotVerified, WorkflowB),
        (D::Exclusion3SupervisionNotVerified, WorkflowB),
        (D::CtRatioMismatch, WorkflowB),
        (D::VtRatioMismatch, WorkflowB),
        (D::CtConnectionMismatch, WorkflowB),
        (D::DeltaCtConversionEntered, WorkflowB),
        (D::DeltaCtConversionNotUsed, WorkflowB),
        (D::RatioMismatchUnverified, WorkflowB),
        (D::RatioBasisUnverified, WorkflowB),
        (D::CtProgrammedEqualsFullRatio, WorkflowB),
        (D::CtRatioImplausible, WorkflowB),
        (D::VtRatioImplausible, WorkflowB),
        (D::VoltageBasisInconsistent, WorkflowB),
        (D::CharacteristicReshaped, WorkflowB),
        (D::CustomCurveStartsAbovePickup, WorkflowB),
        (D::CustomCurveTooShort, WorkflowB),
        (D::MorePreciseOptionFails, WorkflowB),
        (D::ElectedOptionNotMetOtherOptionMet, WorkflowB),
        (D::ChoiceChangesOutcome, WorkflowB),
        (D::RestraintDataNotEntered, WorkflowB),
    ]
};

/// Every "not supported" reason with the stage that raises it and the
/// stage from which its mark `lifted` is compared (architecture 16.3).
/// `parallel-gsu` compares in-service ratios (section 8.3); the reason
/// `shared-uat-feeder` is lifted under Option 13b by a usable measurement
/// (section 9.4).
pub(super) const NOT_SUPPORTED_CODES: &[(NotSupportedCode, Stage, Stage)] = {
    use NotSupportedCode as N;
    &[
        (N::ParallelPaths, Location, Location),
        (N::ParallelGsu, Limits, Limits),
        (N::NoTable1Criterion, Location, Location),
        (N::SharedUatFeeder, Location, Limits),
        (N::SummedInputsDifferentRatio, Location, Location),
        (N::GenerationBehindUat, Location, Location),
    ]
};

/// The stage of a key of a table; a key the table does not name is an
/// error of the case or of the table.
fn stage_of(table: &[(&str, Stage)], key: &str) -> Option<Stage> {
    (table.iter())
        .find(|(name, _)| *name == key)
        .map(|(_, stage)| *stage)
}

fn text_of<T: serde::Serialize>(value: T) -> String {
    match serde_json::to_value(value) {
        Ok(Value::String(text)) => text,
        other => panic!("not a name of the contract: {other:?}"),
    }
}

/// True when the diagnostic code, by its name in the contract, is compared
/// at the stage reached.
fn code_held(code: &str) -> bool {
    DIAGNOSTIC_CODES
        .iter()
        .any(|(held, stage)| text_of(held) == code && *stage <= REACHED)
}

/// True when the reason is raised (`lifted`: is marked as lifted) by the
/// stage reached or an earlier one.
fn reason_held(code: &str, lifted: bool) -> bool {
    NOT_SUPPORTED_CODES.iter().any(|(held, raised, lifts)| {
        text_of(held) == code && *(if lifted { lifts } else { raised }) <= REACHED
    })
}

/// The keys and the codes that are not compared yet: those held by a stage
/// after [`REACHED`]. Empty at the last stage.
pub(super) fn left_for_later() -> Vec<String> {
    let keys = |table: &[(&str, Stage)], what: &str| -> Vec<String> {
        (table.iter())
            .filter(|(_, stage)| *stage > REACHED)
            .map(|(key, _)| format!("{what} {key}"))
            .collect()
    };
    let mut left = keys(ELEMENT_KEYS, "element key");
    left.extend(keys(TOP_KEYS, "key"));
    left.extend(
        (DIAGNOSTIC_CODES.iter())
            .filter(|(_, stage)| *stage > REACHED)
            .map(|(code, _)| format!("diagnostic {}", text_of(code))),
    );
    left.extend(
        (NOT_SUPPORTED_CODES.iter())
            .filter(|(_, raised, lifts)| *raised > REACHED || *lifts > REACHED)
            .map(|(code, _, _)| format!("reason {}", text_of(code))),
    );
    left
}

// ---------------------------------------------------------------------------
// What the layers found, in the form of the case file
// ---------------------------------------------------------------------------

/// The codes of a list of diagnostics, each once, in the order raised.
fn codes_of(diagnostics: &[Diagnostic]) -> Vec<String> {
    let mut codes: Vec<String> = Vec::new();
    for diagnostic in diagnostics {
        let code = text_of(diagnostic.code);
        if !codes.contains(&code) {
            codes.push(code);
        }
    }
    codes
}

/// `expected.elements.<element id>` as the layers find it: every key this
/// stage and the stages before it hold, whether a case states it or not.
fn element_form(facts: &eval::ElementFacts) -> Value {
    let ids = |units: &[crate::result::NodeRef]| -> Vec<String> {
        units.iter().map(|unit| unit.id.clone()).collect()
    };
    let derivation = facts.derivation.as_ref();
    let mut found = Map::new();
    let mut put = |key: &str, value: Value| {
        found.insert(key.to_string(), value);
    };
    put(
        "cutDeviceIds",
        json!(derivation.map_or_else(Vec::new, |d| d.cut_device_ids.clone())),
    );
    put("split", json!(derivation.and_then(|d| d.split)));
    put(
        "relayLocationNodeIds",
        json!(derivation.map_or_else(Vec::new, |d| d.relay_location_node_ids.clone())),
    );
    put("unitsBehind", json!(ids(&facts.units_in_effect)));
    put(
        "zoneUnitIds",
        json!(derivation.map_or_else(Vec::new, |d| d.zone_unit_ids.clone())),
    );
    put("uats", json!(ids(&facts.uats)));
    put("locationClass", json!(derivation.and_then(|d| d.location_class)));
    put(
        "applicationRule",
        json!(derivation.and_then(|d| d.application_rule)),
    );
    put("application", json!(facts.application));
    put("relevantUnits", json!(ids(&facts.relevant_units)));
    let configurations: Vec<Value> = (facts.configurations.iter())
        .map(|configuration| {
            let summary = &configuration.summary;
            json!({
                "id": summary.id,
                "name": summary.name,
                "inService": ids(&summary.in_service),
                "alsoStandsFor": summary.also_stands_for,
            })
        })
        .collect();
    put("configurations", json!(configurations));
    put(
        "simulationLocation",
        json!(derivation.and_then(|d| d.simulation_location)),
    );
    let reasons = |lifted_only: bool| -> Vec<String> {
        (facts.not_supported.iter())
            .filter(|reason| reason.lifted || !lifted_only)
            .map(|reason| text_of(reason.code))
            .collect()
    };
    put("notSupported", json!(reasons(false)));
    put("notSupportedLifted", json!(reasons(true)));
    put("diagnostics", json!(codes_of(&facts.diagnostics)));
    // The paths of the diagnostics located at fields of the element.
    let mut located: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for diagnostic in &facts.diagnostics {
        let Some(at) = &diagnostic.at else {
            continue;
        };
        if at.target == RefTarget::Element && at.element_id.as_deref() == Some(&facts.element_id) {
            let paths = located.entry(text_of(diagnostic.code)).or_default();
            if !paths.contains(&at.path) {
                paths.push(at.path.clone());
            }
        }
    }
    put("diagnosticsAt", json!(located));
    Value::Object(found)
}

/// The block `expected` of a case as the layers find it for its project.
pub(super) fn found_in_case_form(project: &Project) -> Value {
    let generated = configurations::generate(project);
    let located = eval::element_facts(project, &generated);
    let record = basis_record::study_record(project, &generated);
    let mut elements = Map::new();
    for facts in &located.elements {
        elements.insert(facts.element_id.clone(), element_form(facts));
    }
    // `Evaluation.diagnostics`: what concerns no element, and what the
    // basis record of the study raises.
    let mut study = located.diagnostics.clone();
    study.extend(record.diagnostics);
    let study = codes_of(&study);
    json!({
        "elements": elements,
        "configurations": stated_configurations(&generated.basis()),
        "diagnostics": study,
    })
}

// ---------------------------------------------------------------------------
// The comparison
// ---------------------------------------------------------------------------

/// The comparisons made, by key: no key that this stage holds may go
/// through all cases without being compared once.
#[derive(Default)]
pub(super) struct Tally {
    compared: BTreeMap<String, usize>,
    skipped: BTreeMap<String, usize>,
}

impl Tally {
    fn count(&mut self, key: &str, held: bool) {
        let counts = if held {
            &mut self.compared
        } else {
            &mut self.skipped
        };
        *counts.entry(key.to_string()).or_default() += 1;
    }
}

fn held_codes(value: Option<&Value>) -> BTreeSet<String> {
    (value.map_or_else(Vec::new, strings).into_iter())
        .filter(|code| code_held(code))
        .collect()
}

/// One element of a case against what was found for it. Every difference
/// is one line of `wrong`.
fn compare_element(
    at: &str,
    expected: &Value,
    found: &Value,
    tally: &mut Tally,
    wrong: &mut Vec<String>,
) {
    let Some(stated) = expected.as_object() else {
        wrong.push(format!("{at}: the expectation is no object"));
        return;
    };
    for (key, value) in stated {
        let Some(stage) = stage_of(ELEMENT_KEYS, key) else {
            wrong.push(format!("{at}: the key {key} is in no table of the harness"));
            continue;
        };
        tally.count(key, stage <= REACHED);
        if stage > REACHED {
            continue;
        }
        let Some(found_value) = found.get(key) else {
            // `diagnosticsComplete` is a mark of the case, read with the
            // list it belongs to.
            if key != "diagnosticsAbsent" && key != "diagnosticsComplete" {
                wrong.push(format!(
                    "{at}: the key {key} is held by the stage {stage:?} and the harness does not write it"
                ));
            }
            continue;
        };
        match key.as_str() {
            "diagnostics" => {
                let stated = held_codes(Some(value));
                let raised = held_codes(Some(found_value));
                let complete = expected.get("diagnosticsComplete") == Some(&json!(true));
                for code in stated.difference(&raised) {
                    wrong.push(format!("{at}: diagnostic {code} is expected and not raised"));
                }
                if complete {
                    for code in raised.difference(&stated) {
                        wrong.push(format!(
                            "{at}: diagnostic {code} is raised and the complete list of the case does not hold it"
                        ));
                    }
                }
            }
            "diagnosticsAt" => {
                for (code, paths) in value.as_object().into_iter().flatten() {
                    if !code_held(code) {
                        continue;
                    }
                    let raised_at = found_value.get(code).map_or_else(Vec::new, strings);
                    for path in strings(paths) {
                        if !raised_at.contains(&path) {
                            wrong.push(format!(
                                "{at}: diagnostic {code} is expected at {path}; it is raised at {raised_at:?}"
                            ));
                        }
                    }
                }
            }
            "notSupported" | "notSupportedLifted" => {
                let lifted = key == "notSupportedLifted";
                let held = |list: &Value| -> Vec<String> {
                    (strings(list).into_iter())
                        .filter(|code| reason_held(code, lifted))
                        .collect()
                };
                let (stated, raised) = (held(value), held(found_value));
                if stated != raised {
                    wrong.push(format!("{at}: {key}: expected {stated:?}, found {raised:?}"));
                }
            }
            _ => {
                if value != found_value {
                    wrong.push(format!("{at}: {key}: expected {value}, found {found_value}"));
                }
            }
        }
    }
    // Codes the case expects absent from the element.
    let raised = held_codes(found.get("diagnostics"));
    for code in held_codes(expected.get("diagnosticsAbsent")) {
        if raised.contains(&code) {
            wrong.push(format!("{at}: diagnostic {code} is raised and expected absent"));
        }
    }
    // A reason is lifted only where the case says so.
    if expected.get("notSupported").is_some() && expected.get("notSupportedLifted").is_none() {
        let lifted: Vec<String> = (found.get("notSupportedLifted"))
            .map_or_else(Vec::new, strings)
            .into_iter()
            .filter(|code| reason_held(code, true))
            .collect();
        if !lifted.is_empty() {
            wrong.push(format!(
                "{at}: {lifted:?} found lifted, and the case states no lifted reason"
            ));
        }
    }
}

/// A case against what the layers found for its project: every difference
/// in one line. An empty list is a case that passes.
pub(super) fn compare_case(name: &str, case: &Value, found: &Value, tally: &mut Tally) -> Vec<String> {
    let mut wrong = Vec::new();
    let Some(expected) = case["expected"].as_object() else {
        return vec![format!("{name}: no block expected")];
    };
    for (key, value) in expected {
        let Some(stage) = stage_of(TOP_KEYS, key) else {
            wrong.push(format!("{name}: the key {key} is in no table of the harness"));
            continue;
        };
        tally.count(&format!("expected.{key}"), stage <= REACHED);
        if stage > REACHED {
            continue;
        }
        match key.as_str() {
            "elements" => {
                let stated = value.as_object().cloned().unwrap_or_default();
                let found_elements = found["elements"].as_object().cloned().unwrap_or_default();
                for (id, expectation) in &stated {
                    let at = format!("{name}, element {id}");
                    match found_elements.get(id) {
                        Some(found) => compare_element(&at, expectation, found, tally, &mut wrong),
                        None => wrong.push(format!("{at}: the layers return no entry for it")),
                    }
                }
                // One entry for every protective element, and no other.
                for id in found_elements.keys() {
                    if !stated.contains_key(id) {
                        wrong.push(format!(
                            "{name}, element {id}: found by the layers and not in the case"
                        ));
                    }
                }
            }
            "configurations" => {
                if *value != found["configurations"] {
                    wrong.push(format!(
                        "{name}: expected.configurations: expected {value}, found {}",
                        found["configurations"]
                    ));
                }
            }
            // The codes of `Evaluation.diagnostics`, all of them, each
            // once.
            "diagnostics" => {
                let (stated, raised) =
                    (held_codes(Some(value)), held_codes(found.get("diagnostics")));
                if stated != raised {
                    wrong.push(format!(
                        "{name}: expected.diagnostics: expected {stated:?}, found {raised:?}"
                    ));
                }
            }
            "anywhere" => {
                let mut everywhere: BTreeSet<String> = held_codes(found.get("diagnostics"));
                for element in found["elements"].as_object().into_iter().flatten() {
                    everywhere.extend(held_codes(element.1.get("diagnostics")));
                }
                for code in held_codes(value.get("diagnostics")) {
                    if !everywhere.contains(&code) {
                        wrong.push(format!("{name}: diagnostic {code} is expected somewhere and raised nowhere"));
                    }
                }
                for code in held_codes(value.get("diagnosticsAbsent")) {
                    if everywhere.contains(&code) {
                        wrong.push(format!("{name}: diagnostic {code} is expected nowhere and is raised"));
                    }
                }
            }
            other => wrong.push(format!(
                "{name}: the key {other} is held by the stage {stage:?} and the harness does not compare it"
            )),
        }
    }
    wrong
}

/// Every case of the list against the layers.
#[test]
fn every_case_agrees_with_the_layers() {
    let mut tally = Tally::default();
    let mut wrong: Vec<String> = Vec::new();
    for (name, _) in CASES {
        let (case, project) = loaded_case(name);
        let found = found_in_case_form(&project);
        wrong.extend(compare_case(name, &case, &found, &mut tally));
    }
    assert!(
        wrong.is_empty(),
        "{} differences between the cases and the layers:\n{}",
        wrong.len(),
        wrong.join("\n")
    );
    assert_eq!(CASES.len(), 84, "the number of cases");
    // No key of this stage went through all cases without a comparison.
    for (key, stage) in ELEMENT_KEYS {
        if *stage <= REACHED {
            assert!(
                tally.compared.get(*key).copied().unwrap_or(0) > 0,
                "no case states the key {key}: the harness never compared it"
            );
        } else {
            assert!(!tally.compared.contains_key(*key), "{key}");
        }
    }
    for (key, stage) in TOP_KEYS {
        if *stage <= REACHED {
            assert!(
                tally.compared.get(&format!("expected.{key}")).copied().unwrap_or(0) > 0,
                "no case states the key expected.{key}"
            );
        }
    }
}

/// The tables name every key the cases use, every diagnostic code and
/// every "not supported" reason of the catalogue, each once.
#[test]
fn the_tables_of_the_harness_are_complete() {
    let once = |names: Vec<String>, what: &str| {
        let unique: BTreeSet<&String> = names.iter().collect();
        assert_eq!(unique.len(), names.len(), "{what}: a name is listed twice");
    };
    once(ELEMENT_KEYS.iter().map(|(key, _)| key.to_string()).collect(), "element keys");
    once(TOP_KEYS.iter().map(|(key, _)| key.to_string()).collect(), "keys");
    once(
        DIAGNOSTIC_CODES.iter().map(|(code, _)| text_of(code)).collect(),
        "diagnostic codes",
    );
    once(
        NOT_SUPPORTED_CODES.iter().map(|(code, _, _)| text_of(code)).collect(),
        "reasons",
    );
    for code in DiagnosticCode::ALL {
        assert!(
            DIAGNOSTIC_CODES.iter().any(|(held, _)| held == code),
            "the diagnostic code {} has no stage",
            text_of(code)
        );
    }
    assert_eq!(DIAGNOSTIC_CODES.len(), DiagnosticCode::ALL.len());
    for code in NotSupportedCode::ALL {
        assert!(
            NOT_SUPPORTED_CODES.iter().any(|(held, _, _)| held == code),
            "the reason {} has no stage",
            text_of(code)
        );
    }
    assert_eq!(NOT_SUPPORTED_CODES.len(), NotSupportedCode::ALL.len());
    // A reason is not marked as lifted before it is raised.
    for (code, raised, lifts) in NOT_SUPPORTED_CODES {
        assert!(raised <= lifts, "{}", text_of(code));
    }
    // Every key of every case is in a table, and every key of a table is
    // used by a case or is a key the contract test of the cases accepts.
    let mut used: BTreeSet<String> = BTreeSet::new();
    for (name, _) in CASES {
        let (case, _) = loaded_case(name);
        for key in case["expected"].as_object().unwrap().keys() {
            assert!(stage_of(TOP_KEYS, key).is_some(), "{name}: expected.{key}");
        }
        for (id, element) in case["expected"]["elements"].as_object().unwrap() {
            for key in element.as_object().unwrap().keys() {
                assert!(stage_of(ELEMENT_KEYS, key).is_some(), "{name}, {id}: {key}");
                used.insert(key.clone());
            }
        }
    }
    for (key, _) in ELEMENT_KEYS {
        assert!(
            used.contains(*key) || *key == "inputs",
            "the key {key} is used by no case"
        );
    }
}

/// At the last stage nothing is left for later: every key of the case form
/// and every code is compared. Before it, the keys left are those of the
/// later stages and no key of the stage reached.
#[test]
fn the_last_stage_leaves_no_key() {
    let left = left_for_later();
    if REACHED == Stage::WorkflowB {
        assert!(left.is_empty(), "left out: {left:?}");
    } else {
        assert!(!left.is_empty());
        for key in ["element key split", "element key configurations", "key configurations"] {
            assert!(!left.contains(&key.to_string()), "{key}");
        }
    }
}

#[test]
fn zz_dump() {
    let mut tally = Tally::default();
    for (name, _) in CASES {
        let (case, project) = loaded_case(name);
        let found = found_in_case_form(&project);
        let _ = compare_case(name, &case, &found, &mut tally);
        if std::env::var("DUMP").ok().as_deref() == Some(*name) {
            println!("{}", serde_json::to_string_pretty(&found).unwrap());
        }
        // Reasons and diagnostics found where the case states none.
        for (id, element) in found["elements"].as_object().unwrap() {
            let expected = &case["expected"]["elements"][id];
            for key in ["notSupported", "application", "locationClass", "applicationRule", "split", "configurations", "unitsBehind", "relevantUnits", "uats", "simulationLocation"] {
                let empty = element[key].is_null() || element[key] == json!([]);
                if expected.get(key).is_none() && !empty {
                    println!("UNSTATED {name} {id} {key} = {} (status {})", element[key], expected["status"]);
                }
            }
            if expected.get("diagnostics").is_none() && element["diagnostics"] != json!([]) {
                println!("UNSTATED-DIAG {name} {id} {} (status {})", element["diagnostics"], expected["status"]);
            }
        }
    }
    println!("compared {:?}", tally.compared);
    println!("skipped {:?}", tally.skipped);
}
