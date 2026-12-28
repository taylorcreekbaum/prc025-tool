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
    put(
        "locationClass",
        json!(derivation.and_then(|d| d.location_class)),
    );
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

/// Two numbers of the case form are the same number when they differ by
/// less than a billionth of their size. The case states a number with the
/// decimals of its unit (architecture 17.4, at most five), and a stage
/// writes what it found with the same decimals, from the `Quantity` of the
/// result: two different numbers of the form differ by at least 0.00001,
/// and two writings of one number by no more than the last bit.
fn same_number(expected: f64, found: f64) -> bool {
    (expected - found).abs() <= 1e-9 * expected.abs().max(1.0)
}

/// Every difference between a stated value and the value found, each with
/// its place: lists entry by entry and of the same length, objects key by
/// key with the same keys, numbers by [`same_number`], everything else as
/// it is written.
fn differences(at: &str, expected: &Value, found: &Value, wrong: &mut Vec<String>) {
    match (expected, found) {
        (Value::Number(stated), Value::Number(written)) => {
            let same = match (stated.as_f64(), written.as_f64()) {
                (Some(stated), Some(written)) => same_number(stated, written),
                _ => stated == written,
            };
            if !same {
                wrong.push(format!("{at}: expected {stated}, found {written}"));
            }
        }
        (Value::Array(stated), Value::Array(written)) => {
            if stated.len() != written.len() {
                wrong.push(format!("{at}: expected {expected}, found {found}"));
                return;
            }
            for (position, (stated, written)) in stated.iter().zip(written).enumerate() {
                differences(&format!("{at}[{position}]"), stated, written, wrong);
            }
        }
        (Value::Object(stated), Value::Object(written)) => {
            for (key, value) in stated {
                match written.get(key) {
                    Some(written) => differences(&format!("{at}.{key}"), value, written, wrong),
                    None => wrong.push(format!("{at}.{key}: expected {value}, not written")),
                }
            }
            for (key, value) in written {
                if !stated.contains_key(key) {
                    wrong.push(format!(
                        "{at}.{key}: found {value}, and the case does not state it"
                    ));
                }
            }
        }
        _ => {
            if expected != found {
                wrong.push(format!("{at}: expected {expected}, found {found}"));
            }
        }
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
                    wrong.push(format!(
                        "{at}: diagnostic {code} is expected and not raised"
                    ));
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
                    wrong.push(format!(
                        "{at}: {key}: expected {stated:?}, found {raised:?}"
                    ));
                }
            }
            _ => differences(&format!("{at}: {key}"), value, found_value, wrong),
        }
    }
    // Codes the case expects absent from the element.
    let raised = held_codes(found.get("diagnostics"));
    for code in held_codes(expected.get("diagnosticsAbsent")) {
        if raised.contains(&code) {
            wrong.push(format!(
                "{at}: diagnostic {code} is raised and expected absent"
            ));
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
pub(super) fn compare_case(
    name: &str,
    case: &Value,
    found: &Value,
    tally: &mut Tally,
) -> Vec<String> {
    let mut wrong = Vec::new();
    let Some(expected) = case["expected"].as_object() else {
        return vec![format!("{name}: no block expected")];
    };
    for (key, value) in expected {
        let Some(stage) = stage_of(TOP_KEYS, key) else {
            wrong.push(format!(
                "{name}: the key {key} is in no table of the harness"
            ));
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
            "configurations" => differences(
                &format!("{name}: expected.configurations"),
                value,
                &found["configurations"],
                &mut wrong,
            ),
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
                tally
                    .compared
                    .get(&format!("expected.{key}"))
                    .copied()
                    .unwrap_or(0)
                    > 0,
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
    once(
        ELEMENT_KEYS
            .iter()
            .map(|(key, _)| key.to_string())
            .collect(),
        "element keys",
    );
    once(
        TOP_KEYS.iter().map(|(key, _)| key.to_string()).collect(),
        "keys",
    );
    once(
        DIAGNOSTIC_CODES
            .iter()
            .map(|(code, _)| text_of(code))
            .collect(),
        "diagnostic codes",
    );
    once(
        NOT_SUPPORTED_CODES
            .iter()
            .map(|(code, _, _)| text_of(code))
            .collect(),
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
        for key in [
            "element key split",
            "element key configurations",
            "key configurations",
        ] {
            assert!(!left.contains(&key.to_string()), "{key}");
        }
    }
}

// ---------------------------------------------------------------------------
// The harness can fail
// ---------------------------------------------------------------------------

/// Another value for a stated value of a key that this stage holds; none
/// where the key has no alteration that must be found (a code taken out of
/// a list the case does not call complete, a code expected absent that is
/// not raised).
fn altered(
    key: &str,
    value: &Value,
    expected: &Value,
    found: &Value,
) -> Vec<(&'static str, Value)> {
    let other_of = |names: &[&str]| -> Value {
        let other = names.iter().find(|name| json!(name) != *value);
        json!(other)
    };
    let raised = held_codes(found.get("diagnostics"));
    let not_raised = (DIAGNOSTIC_CODES.iter())
        .filter(|(_, stage)| *stage <= REACHED)
        .map(|(code, _)| text_of(code))
        .find(|code| !raised.contains(code));
    let with = |entry: Value| -> Value {
        let mut list = value.as_array().cloned().unwrap_or_default();
        list.push(entry);
        json!(list)
    };
    let without_last = || -> Option<Value> {
        let mut list = value.as_array().cloned()?;
        list.pop()?;
        Some(json!(list))
    };
    let mut list: Vec<(&'static str, Value)> = Vec::new();
    match key {
        "cutDeviceIds"
        | "relayLocationNodeIds"
        | "unitsBehind"
        | "zoneUnitIds"
        | "uats"
        | "relevantUnits" => {
            list.push(("an id more", with(json!("zz"))));
            list.extend(without_last().map(|shorter| ("an id fewer", shorter)));
        }
        "split" => list.push((
            "another outcome",
            other_of(&["split", "bothSidesReachGrid", "neitherSideReachesGrid"]),
        )),
        "locationClass" => {
            list.push((
                "another class",
                other_of(&["generatorSide", "interconnection", "uat"]),
            ));
        }
        "application" => {
            list.push((
                "another application",
                other_of(&["gsuSync", "interconnectionSync", "uat"]),
            ));
        }
        "simulationLocation" => {
            list.push(("another place", other_of(&["generatorBus", "gsuHighSide"])));
            if !value.is_null() {
                list.push(("no place", Value::Null));
            }
        }
        "applicationRule" => {
            list.push((
                "another row",
                json!(value.as_u64().map_or(6, |row| row % 11 + 1)),
            ));
        }
        "configurations" => {
            let mut entries = value.as_array().cloned().unwrap_or_default();
            if let Some(first) = entries.first_mut() {
                first["name"] = json!(format!("{} x", first["name"].as_str().unwrap_or_default()));
                list.push(("another name", json!(entries)));
                let mut entries = value.as_array().cloned().unwrap_or_default();
                entries[0]["inService"] = json!(["zz"]);
                list.push(("other units in service", json!(entries)));
                let mut entries = value.as_array().cloned().unwrap_or_default();
                entries[0]["alsoStandsFor"] = json!([{ "id": "zz", "name": "zz" }]);
                list.push(("another combination stood for", json!(entries)));
            }
            list.push((
                "a configuration more",
                with(json!({ "id": "zz", "name": "zz", "inService": ["zz"], "alsoStandsFor": [] })),
            ));
            list.extend(without_last().map(|shorter| ("a configuration fewer", shorter)));
        }
        "notSupported" | "notSupportedLifted" => {
            list.push(("a reason more", with(json!("parallel-paths"))));
            let lifted = key == "notSupportedLifted";
            let held: Vec<Value> = (value.as_array().into_iter().flatten())
                .filter(|code| code.as_str().is_some_and(|code| reason_held(code, lifted)))
                .cloned()
                .collect();
            if !held.is_empty() {
                let kept: Vec<Value> = (value.as_array().into_iter().flatten())
                    .filter(|code| !held.contains(code))
                    .cloned()
                    .collect();
                list.push(("no reason of this stage", json!(kept)));
            }
        }
        "diagnostics" => {
            list.extend(not_raised.map(|code| ("a code that is not raised", with(json!(code)))));
            let complete = expected.get("diagnosticsComplete") == Some(&json!(true));
            let kept: Vec<Value> = (value.as_array().into_iter().flatten())
                .filter(|code| !code.as_str().is_some_and(code_held))
                .cloned()
                .collect();
            if complete && kept.len() < value.as_array().map_or(0, Vec::len) {
                list.push((
                    "a complete list without the codes of this stage",
                    json!(kept),
                ));
            }
        }
        "diagnosticsAbsent" => {
            list.extend(
                raised
                    .iter()
                    .next()
                    .map(|code| ("a code that is raised", with(json!(code)))),
            );
        }
        "diagnosticsAt" => {
            let mut places = value.as_object().cloned().unwrap_or_default();
            let mut changed = false;
            for (code, paths) in &mut places {
                if code_held(code) {
                    *paths = json!(["zz"]);
                    changed = true;
                }
            }
            if changed {
                list.push(("another path", Value::Object(places)));
            }
        }
        _ => {}
    }
    list
}

/// The harness can fail. Every value that a case states under a key of
/// this stage is replaced by another, one at a time, and every such
/// expectation is found to differ from what the layers return; so is a
/// case with an element more or an element fewer, with another list of
/// configurations or of diagnostics of the study, and a case whose plant
/// has lost the wires of its relays. An alteration that the harness lets
/// pass fails this test and is named.
#[test]
fn an_altered_case_does_not_pass() {
    let mut passed: Vec<String> = Vec::new();
    let mut made: BTreeMap<String, usize> = BTreeMap::new();
    for (name, _) in CASES {
        let (case, project) = loaded_case(name);
        let found = found_in_case_form(&project);
        let mut tally = Tally::default();
        assert!(
            compare_case(name, &case, &found, &mut tally).is_empty(),
            "{name}"
        );
        let expected = &case["expected"];
        // The keys of the elements.
        for (id, expectation) in expected["elements"].as_object().unwrap() {
            let found_element = &found["elements"][id];
            for (key, value) in expectation.as_object().unwrap() {
                if stage_of(ELEMENT_KEYS, key).is_none_or(|stage| stage > REACHED) {
                    continue;
                }
                for (what, other) in altered(key, value, expectation, found_element) {
                    let mut changed = expectation.clone();
                    changed[key] = other;
                    let mut wrong = Vec::new();
                    compare_element("", &changed, found_element, &mut tally, &mut wrong);
                    *made.entry(format!("{key}: {what}")).or_default() += 1;
                    if wrong.is_empty() {
                        passed.push(format!("{name}, element {id}: {key}: {what}"));
                    }
                }
            }
            // A list called complete that leaves out a code that is raised.
            let raised = held_codes(found_element.get("diagnostics"));
            if !raised.is_empty() && expectation.get("diagnostics").is_some() {
                let mut changed = expectation.clone();
                changed["diagnostics"] = json!([]);
                changed["diagnosticsComplete"] = json!(true);
                let mut wrong = Vec::new();
                compare_element("", &changed, found_element, &mut tally, &mut wrong);
                *made
                    .entry("diagnosticsComplete: set on a shorter list".to_string())
                    .or_default() += 1;
                if wrong.is_empty() {
                    passed.push(format!("{name}, element {id}: diagnosticsComplete"));
                }
            }
        }
        // The keys of the study.
        let mut study: Vec<(&str, Value)> = Vec::new();
        let mut put = |what: &'static str, key: &str, value: Value| {
            let mut changed = json!({ "expected": {} });
            changed["expected"][key] = value;
            study.push((what, changed));
        };
        let elements = expected["elements"].as_object().unwrap();
        if let Some(first) = elements.keys().next() {
            let mut fewer = elements.clone();
            fewer.remove(first);
            put(
                "elements: an element fewer",
                "elements",
                Value::Object(fewer),
            );
        }
        let mut more = elements.clone();
        more.insert("zz".to_string(), json!({}));
        put("elements: an element more", "elements", Value::Object(more));
        if let Some(stated) = expected.get("configurations") {
            let state = &stated["groups"][0]["states"][0];
            if state.is_object() {
                let mut other = stated.clone();
                other["groups"][0]["states"][0]["name"] = json!("zz");
                put(
                    "expected.configurations: another name",
                    "configurations",
                    other,
                );
                let mut other = stated.clone();
                other["groups"][0]["states"][0]["evaluated"] =
                    json!(state["evaluated"] != json!(true));
                put(
                    "expected.configurations: a state de-selected or selected",
                    "configurations",
                    other,
                );
                let mut other = stated.clone();
                if let Some(states) = other["groups"][0]["states"].as_array_mut() {
                    states.pop();
                }
                put(
                    "expected.configurations: a state fewer",
                    "configurations",
                    other,
                );
            }
            // A Real Power that differs in its last stated decimal.
            if let Some(mw) = state["realPower"][0]["mw"].as_f64() {
                let mut other = stated.clone();
                other["groups"][0]["states"][0]["realPower"][0]["mw"] = json!(mw + 0.01);
                put(
                    "expected.configurations: another Real Power",
                    "configurations",
                    other,
                );
            }
            let mut other = stated.clone();
            if let Some(dependences) = other["dependences"].as_array_mut() {
                dependences.push(json!({ "unit": "zz", "runsOnlyWith": [] }));
            }
            put(
                "expected.configurations: a dependence more",
                "configurations",
                other,
            );
        }
        let raised = held_codes(found.get("diagnostics"));
        if let Some(stated) = expected.get("diagnostics") {
            let mut more = stated.as_array().cloned().unwrap_or_default();
            more.push(json!("edge-kind-mismatch"));
            if !raised.contains("edge-kind-mismatch") {
                put(
                    "expected.diagnostics: a code more",
                    "diagnostics",
                    json!(more),
                );
            }
            if !held_codes(Some(stated)).is_empty() {
                put("expected.diagnostics: no code", "diagnostics", json!([]));
            }
        }
        let mut everywhere = raised.clone();
        for element in found["elements"].as_object().unwrap().values() {
            everywhere.extend(held_codes(element.get("diagnostics")));
        }
        if !everywhere.contains("edge-kind-mismatch") {
            put(
                "expected.anywhere: a code that is raised nowhere",
                "anywhere",
                json!({ "diagnostics": ["edge-kind-mismatch"] }),
            );
        }
        if let Some(code) = everywhere.iter().next() {
            put(
                "expected.anywhere: a code that is raised, expected nowhere",
                "anywhere",
                json!({ "diagnosticsAbsent": [code] }),
            );
        }
        put("a key of no table", "zz", json!(1));
        for (what, changed) in study {
            *made.entry(what.to_string()).or_default() += 1;
            if compare_case(name, &changed, &found, &mut tally).is_empty() {
                passed.push(format!("{name}: {what}"));
            }
        }
        // The plant: without the wires of its relays no element has a CT.
        let states_a_cut = (elements.values()).any(|element| {
            element
                .get("cutDeviceIds")
                .is_some_and(|cut| *cut != json!([]))
        });
        if states_a_cut {
            let mut plant = project.clone();
            plant
                .edges
                .retain(|edge| edge.kind != crate::model::EdgeKind::Signal);
            *made
                .entry("the plant without its signal wires".to_string())
                .or_default() += 1;
            if compare_case(name, &case, &found_in_case_form(&plant), &mut tally).is_empty() {
                passed.push(format!("{name}: the plant without its signal wires"));
            }
        }
    }
    assert!(
        passed.is_empty(),
        "the harness let pass:\n{}",
        passed.join("\n")
    );
    // Every key of this stage was altered at least once.
    for (key, stage) in ELEMENT_KEYS {
        if *stage <= REACHED {
            assert!(
                made.keys().any(|what| what.starts_with(&format!("{key}:"))),
                "no alteration of the key {key}"
            );
        }
    }
    for what in [
        "elements: an element fewer",
        "elements: an element more",
        "expected.configurations: another name",
        "expected.configurations: a state de-selected or selected",
        "expected.configurations: a state fewer",
        "expected.configurations: another Real Power",
        "expected.configurations: a dependence more",
        "expected.diagnostics: a code more",
        "expected.diagnostics: no code",
        "expected.anywhere: a code that is raised nowhere",
        "expected.anywhere: a code that is raised, expected nowhere",
        "the plant without its signal wires",
    ] {
        assert!(made.contains_key(what), "no alteration: {what}");
    }
    println!("alterations made, each found: {made:#?}");
}

/// Two numbers that print alike are one number, two that differ in the
/// last stated decimal are not.
#[test]
fn numbers_are_compared_as_stated() {
    // The sum is not the same `f64` as 0.3, and it is the same number.
    assert!(0.1 + 0.2 != 0.3 && same_number(0.3, 0.1 + 0.2));
    assert!(same_number(21.896, 21.896));
    assert!(!same_number(0.99961, 0.99962));
    assert!(!same_number(13058.0, 13059.0));
    let mut wrong = Vec::new();
    differences(
        "x",
        &json!({ "a": [1.0, { "b": 2.5 }], "c": "t" }),
        &json!({ "a": [1.0, { "b": 2.6 }], "d": "t" }),
        &mut wrong,
    );
    assert_eq!(
        wrong,
        [
            "x.a[1].b: expected 2.5, found 2.6",
            "x.c: expected \"t\", not written",
            "x.d: found \"t\", and the case does not state it"
        ]
    );
}
