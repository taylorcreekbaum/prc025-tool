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
//! A key is held for the elements that state it. A case need not state
//! every key for every element, and what the layers return under a key
//! that an element does not state is compared with nothing: the options,
//! `missing`, `impedanceUsed`, `split` and the other keys of the
//! derivation alike. [`RETURNED_AND_NOT_STATED`] gives, by key, the number
//! of elements for which that is so, and the comparison holds that it
//! does not grow.
//!
//! The options of an element are compared key by key as well
//! ([`OPTION_KEYS`], [`OUTCOME_KEYS`], [`compare_options`]). From the
//! stage `Settings` on an option is written as it stands after the
//! comparison of the setting with its limit (`ElementFacts.compared`): its
//! state is the state the case states, its numbers are those of its
//! governing configuration, and every missing input of an element is
//! looked for.
//!
//! Where a value of the case form depends on a stage after the one
//! reached, the table says which part is held:
//!
//! - `orientation`, `reachAtLoadAngle` and `capabilityCurrent` of an
//!   element are those of its governing option, which the verdict names.
//!   Here each is held as the value of one of the options of the element
//!   that were compared: a stated value that no option has is a
//!   difference ([`among_the_options`]).
//! - `optionsMet` is held for every element the case gives a verdict by
//!   Table 1; for an element whose verdict comes from an exclusion, a
//!   statement or a determination of the user the verdict decides whether
//!   the list is reported.
//! - `settings`: the setting a case states is compared number by number;
//!   a setting that shapes a characteristic or is reported for
//!   information is returned and stated by no case.
//! - `value-out-of-range` is raised here for the values the limits, the
//!   conversions and the tests read, and by the validation of all fields
//!   at the stage `Results` for every other field ([`RAISED_IN_PART`]).
//! - `characteristic-reshaped` is raised for the governing option
//!   (section 12.3) and is a code of the verdict; whether an option that
//!   is met is reshaped is returned with the option.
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
use crate::result::{Availability, Diagnostic, Quantity, RefTarget, Unit};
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
    /// The settings as programmed and as installed, the limit at the relay
    /// and in the unit of the setting, the comparison, the margin and the
    /// governing configuration of every option (architecture 10.1, 10.2
    /// and 11 to 14).
    Settings,
    /// The verdict of an element, the exclusions, the statuses, the
    /// override and the user's determination (architecture 9.1, 10.3, 12.3
    /// and 15 to 17).
    Verdict,
    /// The result contract: the basis record, the validation of every
    /// field, the plot data and the summary (architecture 17 to 22).
    Results,
}

/// The stage the calculation has reached. Every key and every code held by
/// this stage or an earlier one is compared.
pub(super) const REACHED: Stage = Stage::Settings;

/// The last stage: at it nothing is left for later.
pub(super) const LAST: Stage = Stage::Results;

use Stage::{Limits, Location, Results, Settings, Verdict};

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
    // The voltage, the load and the limit of every option (8 and 9), the
    // measurement of the UATs (9.4) and the missing inputs (10.1).
    ("options", Limits),
    ("impedanceUsed", Limits),
    ("measurement", Limits),
    ("missing", Limits),
    // The inputs with their installed and programmed ratios (11.3, 11.4)
    // and the settings as programmed and as installed (11.1, 11.2).
    ("inputs", Settings),
    ("settings", Settings),
    // The options whose comparison is met (10.2).
    ("optionsMet", Settings),
    // Values of the governing option, which the verdict names. Held here
    // as the value of one of the options compared (12.1, 12.2, 14.3).
    ("capabilityCurrent", Settings),
    ("orientation", Settings),
    ("reachAtLoadAngle", Settings),
    // Verdict and status (9.1, 10.3, 15 to 17).
    ("governingOption", Verdict),
    ("governingBasis", Verdict),
    ("extendsTable1", Verdict),
    ("exclusion", Verdict),
    ("supervisedElement", Verdict),
    ("overrideResult", Verdict),
    ("byOverride", Verdict),
    ("status", Verdict),
    ("statusCode", Verdict),
    ("statusText", Verdict),
    // The basis record of the element (22).
    ("basis", Results),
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
    ("basis", Results),
    ("notes", Results),
    ("orphanNotes", Results),
    ("summary", Results),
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
        // Section 11: the ratios, the connections and the conversions.
        (D::CtRatioMismatch, Settings),
        (D::VtRatioMismatch, Settings),
        (D::CtConnectionMismatch, Settings),
        (D::CtProgrammedEqualsFullRatio, Settings),
        (D::RatioMismatchUnverified, Settings),
        (D::RatioBasisUnverified, Settings),
        (D::DeltaCtConversionEntered, Settings),
        (D::DeltaCtConversionNotUsed, Settings),
        (D::VoltageBasisInconsistent, Settings),
        // Section 12.1: a distance element without a stated direction.
        (D::DistanceOrientationNotStated, Settings),
        // Sections 13.1 and 10.3, rule 2: the restraint data and the two
        // readings of a compliance choice.
        (D::RestraintDataNotEntered, Settings),
        (D::ChoiceChangesOutcome, Settings),
        // Section 14: the time curve and the capability curve.
        (D::CustomCurveStartsAbovePickup, Settings),
        (D::CustomCurveTooShort, Settings),
        (D::CapabilityCurveInvalid, Settings),
        // Sections 9.1, 10.3, 12.3, 15 and 16.4: the verdict.
        (D::ElementKindInvalidForDevice, Verdict),
        (D::DirectionInvalidForLocation, Verdict),
        (D::OvercurrentKindContradictsCurve, Verdict),
        (D::CharacteristicReshaped, Verdict),
        (D::MorePreciseOptionFails, Verdict),
        (D::ElectedOptionNotMetOtherOptionMet, Verdict),
        (D::OverrideInvalid, Verdict),
        (D::OverrideLessRestrictive, Verdict),
        (D::SupervisedElementInvalid, Verdict),
        (D::Exclusion8NotClaimable, Verdict),
        (D::ExclusionNotApplicableToElement, Verdict),
        (D::ExclusionCheckFailed, Verdict),
        (D::ExclusionNotVerified, Verdict),
        (D::Exclusion3SupervisionNotVerified, Verdict),
        // Identity, the validation of every field and the contract.
        (D::EngineNotImplemented, Results),
        (D::DuplicateId, Results),
        (D::DuplicateName, Results),
        (D::ValueOutOfRange, Results),
        (D::ValueUnusual, Results),
        (D::AggregateExceedsDeviceRating, Results),
        (D::CtRatioImplausible, Results),
        (D::VtRatioImplausible, Results),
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

/// The codes that a stage before the one that holds them raises in part.
/// `value-out-of-range` is raised by the limits, the conversions and the
/// tests for every value they read (architecture 19.3, item 1: "a
/// calculation examines the values it reads") and by the validation of
/// all fields at the stage `Results`. Until
/// then such a code that is raised on an element must be stated by its
/// case, and one that is stated need not be raised yet.
pub(super) const RAISED_IN_PART: &[DiagnosticCode] = &[DiagnosticCode::ValueOutOfRange];

/// Every key of `expected.elements.<id>.options.<option>` of the case form
/// with the stage that holds it (the module comment says how
/// `availability` and `limit` are shared with the last stage).
pub(super) const OPTION_KEYS: &[(&str, Stage)] = &[
    // The option, its rows of Table 1 and its state (9.2, 10.1).
    ("availability", Limits),
    ("rows", Limits),
    // The limit in primary quantities with its unit (9.4).
    ("limit", Limits),
    ("unit", Limits),
    // An option evaluated once: its voltage (8.8) and whether its
    // criterion was entered (9.4).
    ("voltageKv", Limits),
    ("enteredCriterion", Limits),
    // The configurations it is calculated for (7, item 10).
    ("configurations", Limits),
    ("outcomes", Limits),
    // The limit at the relay and in the unit of the setting, the
    // comparison, the margin and the governing configuration (10.2, 12 to
    // 14).
    ("limitSecondary", Settings),
    ("limitInSettingUnit", Settings),
    ("met", Settings),
    ("marginPercent", Settings),
    ("clearancePercent", Settings),
    ("restraintVoltagePu", Settings),
    ("restraintMultiplier", Settings),
    ("effectivePickup", Settings),
    ("governingConfigurationId", Settings),
    // Which option governs the element and which is the least
    // restrictive (10.3).
    ("governing", Verdict),
    ("leastRestrictive", Verdict),
];

/// Every key of an entry of `outcomes` of an option with the stage that
/// holds it.
pub(super) const OUTCOME_KEYS: &[(&str, Stage)] = &[
    ("configurationId", Limits),
    ("voltageKv", Limits),
    ("voltagePu", Limits),
    ("load", Limits),
    ("limit", Limits),
    // The outcome of the configuration and whether it governs its option
    // (10.2).
    ("met", Settings),
    ("marginPercent", Settings),
    ("clearancePercent", Settings),
    ("governing", Settings),
];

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
    left.extend(keys(OPTION_KEYS, "option key"));
    left.extend(keys(OUTCOME_KEYS, "outcome key"));
    if REACHED < LAST {
        left.extend(
            (RAISED_IN_PART.iter()).map(|code| format!("diagnostic {} in part", text_of(code))),
        );
    }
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
    let diagnostics = facts.all_diagnostics();
    put("diagnostics", json!(codes_of(&diagnostics)));
    // The paths of the diagnostics located at fields of the element.
    let mut located: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for diagnostic in &diagnostics {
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
    let options: Map<String, Value> = (facts.options.iter())
        .zip(&facts.compared)
        .map(|(limits, compared)| (limits.result.option.clone(), option_form(limits, compared)))
        .collect();
    put("options", Value::Object(options));
    // The inputs of the element with their ratios (11.3, 11.4).
    put("inputs", json!(facts.inputs));
    // The settings as programmed and as installed (11.1): the three
    // numbers of every setting that was converted.
    let mut settings = Map::new();
    let mut tested: Vec<&str> = Vec::new();
    for setting in &facts.settings {
        if setting.role == crate::result::SettingRole::Tested {
            tested.push(&setting.id);
        }
        let (Some(secondary), Some(actual), Some(programmed)) = (
            &setting.relay_secondary,
            &setting.actual_primary,
            &setting.programmed_primary,
        ) else {
            continue;
        };
        settings.insert(
            setting.id.clone(),
            json!({
                "relaySecondary": printed(secondary),
                "actualPrimary": printed(actual),
                "programmedPrimary": printed(programmed),
            }),
        );
    }
    put("settings", Value::Object(settings));
    // Not a key of the case form: the settings that are tested, for the
    // comparison of `settings`.
    put("testedSettings", json!(tested));
    // The options whose comparison is met in every configuration (10.2).
    let available = |option: &&eval::comparison::OptionCompared| {
        option.result.availability == Availability::Available
    };
    let met: Vec<&str> = (facts.compared.iter())
        .filter(available)
        .filter(|option| option.result.pass == Some(true))
        .map(|option| option.result.option.as_str())
        .collect();
    put("optionsMet", json!(met));
    // The values that the verdict reports of the governing option, for
    // every option compared that has one (12.1, 12.2, 14.3).
    let characteristics = || {
        (facts.compared.iter())
            .filter(available)
            .filter_map(|option| option.result.characteristic.as_ref())
    };
    let orientations: Vec<Value> = characteristics()
        .filter_map(|outcome| outcome.orientation)
        .map(|orientation| json!(orientation))
        .collect();
    put("orientation", json!(orientations));
    let reaches: Vec<Value> = characteristics()
        .filter_map(|outcome| outcome.reach_at_load_angle.as_ref())
        .map(printed)
        .collect();
    put("reachAtLoadAngle", json!(reaches));
    let capabilities: Vec<Value> = characteristics()
        .filter_map(|outcome| {
            Some(json!({
                "arithmetic": printed(outcome.capability_arithmetic.as_ref()?),
                "vector": printed(outcome.capability_vector.as_ref()?),
                "limitingTimeS": printed(outcome.limiting_time_s.as_ref()?),
            }))
        })
        .collect();
    put("capabilityCurrent", json!(capabilities));
    // `ImpedanceUsed` of the transformers on the path (8.4).
    let impedances: Vec<Value> = (derivation.into_iter())
        .flat_map(|derivation| &derivation.transformers)
        .filter_map(|transformer| {
            let used = transformer.impedance.as_ref()?;
            let mut form = Map::new();
            form.insert("transformer".to_string(), json!(transformer.id));
            form.insert("source".to_string(), json!(used.source));
            form.insert("rPu".to_string(), printed(&used.r_pu));
            form.insert("xPu".to_string(), printed(&used.x_pu));
            form.insert("outOfRange".to_string(), json!(used.out_of_range));
            if let Some(lookup) = &used.lookup_mva {
                form.insert("lookupMva".to_string(), printed(lookup));
            }
            if let Some(x_over_r) = &used.x_over_r {
                form.insert("xOverR".to_string(), printed(x_over_r));
            }
            Some(Value::Object(form))
        })
        .collect();
    put("impedanceUsed", json!(impedances));
    // The measurement of the UATs of the element (9.4): the state they
    // share, or the first that is not usable.
    let states: Vec<Value> = (facts.uat_uses.iter())
        .map(|uat| json!(uat.measurement))
        .collect();
    if let Some(first) = states.first() {
        let state = (states.iter())
            .find(|state| **state != json!("usable"))
            .unwrap_or(first);
        put("measurement", state.clone());
    }
    let missing: Vec<Value> = (facts.all_missing().iter())
        .map(|input| {
            let at = match input.at.target {
                RefTarget::Element => input.at.element_id.clone(),
                RefTarget::Node => input.at.node_id.clone(),
                _ => Some("project".to_string()),
            };
            json!({ "at": at, "path": input.at.path })
        })
        .collect();
    put("missing", json!(missing));
    Value::Object(found)
}

/// The number that a `Quantity` prints (architecture 17.4): the case form
/// states a number as the result prints it.
fn printed(quantity: &Quantity) -> Value {
    let number = quantity.text.split(' ').next().unwrap_or_default();
    json!(number
        .parse::<f64>()
        .unwrap_or_else(|_| panic!("\"{}\" does not start with a number", quantity.text)))
}

/// `expected.elements.<id>.options.<option>` as the layers find it after
/// the comparison of the setting with the limit: the state, the limit of
/// the governing configuration in primary quantities, at the relay and in
/// the unit of the setting, the outcome and the margin, and every
/// configuration in `outcomes`. `limits` is the option as the layer of the
/// limits left it, for the angle of each limit.
fn option_form(
    limits: &eval::options::OptionLimits,
    compared: &eval::comparison::OptionCompared,
) -> Value {
    let result = &compared.result;
    let mut form = Map::new();
    form.insert("availability".to_string(), json!(result.availability));
    let rows: Vec<&str> = result.rows.iter().map(|row| row.option.as_str()).collect();
    form.insert("rows".to_string(), json!(rows));
    form.insert(
        "enteredCriterion".to_string(),
        json!(result.entered_criterion),
    );
    form.insert(
        "configurations".to_string(),
        json!(result.configurations.len()),
    );
    if result.availability != Availability::Available {
        return Value::Object(form);
    }
    // Option 5b has a clearance where the other options have a margin.
    let clearance = result
        .characteristic
        .as_ref()
        .and_then(|outcome| outcome.clearance_percent.as_ref());
    let margin_key = if clearance.is_some() {
        "clearancePercent"
    } else {
        "marginPercent"
    };
    if let Some(limit) = &result.limit {
        if let Some(primary) = &limit.primary {
            form.insert("limit".to_string(), printed(primary));
            form.insert("unit".to_string(), json!(primary.unit));
        }
        if let Some(secondary) = &limit.secondary {
            form.insert("limitSecondary".to_string(), printed(secondary));
        }
        if !limit.in_setting_unit.is_empty() {
            let number = limit.in_setting_unit.split(' ').next().unwrap_or_default();
            form.insert(
                "limitInSettingUnit".to_string(),
                json!(number.parse::<f64>().unwrap_or_else(|_| panic!(
                    "\"{}\" does not start with a number",
                    limit.in_setting_unit
                ))),
            );
        }
    }
    if result.configurations.is_empty() {
        if let Some(voltage) = result.voltage.as_ref().and_then(|v| v.voltage_kv.as_ref()) {
            form.insert("voltageKv".to_string(), printed(voltage));
        }
    }
    if let Some(met) = result.pass {
        form.insert("met".to_string(), json!(met));
    }
    if let Some(margin) = &result.margin_percent {
        form.insert(margin_key.to_string(), printed(margin));
    }
    if let Some(restraint) = &result.restraint {
        if let Some(v) = &restraint.restraint_voltage_pu {
            form.insert("restraintVoltagePu".to_string(), printed(v));
        }
        if let Some(m) = &restraint.restraint_multiplier {
            form.insert("restraintMultiplier".to_string(), printed(m));
        }
        if let Some(effective) = &restraint.effective_pickup {
            form.insert("effectivePickup".to_string(), printed(effective));
        }
    }
    if let Some(id) = &result.governing_configuration_id {
        form.insert("governingConfigurationId".to_string(), json!(id));
    }
    let outcomes: Vec<Value> = (result.configurations.iter())
        .map(|outcome| {
            let mut entry = Map::new();
            entry.insert(
                "configurationId".to_string(),
                json!(outcome.configuration_id),
            );
            if let Some(voltage) = &outcome.voltage_kv {
                entry.insert("voltageKv".to_string(), printed(voltage));
            }
            if let Some(per_unit) = &outcome.voltage_pu {
                entry.insert("voltagePu".to_string(), printed(per_unit));
            }
            if let Some(load) = &outcome.load {
                // A limit in ohms is given along the load angle (9.4). The
                // case states the angle once, with the load: it is read
                // here from the limit where the limit has one, so that the
                // angle of the limit is held too. That the two agree is
                // held for every case by the tests of the limits.
                let of_the_limit = (limits.details.iter())
                    .find(|detail| detail.configuration_id == outcome.configuration_id)
                    .and_then(|detail| detail.limit.as_ref())
                    .and_then(|limit| limit.load_angle_deg.as_ref());
                entry.insert(
                    "load".to_string(),
                    json!({
                        "pMw": printed(&load.p_mw),
                        "qMvar": printed(&load.q_mvar),
                        "sMva": printed(&load.s_mva),
                        "angleDeg": printed(of_the_limit.unwrap_or(&load.angle_deg)),
                    }),
                );
            }
            if let Some(limit) = &outcome.limit {
                entry.insert("limit".to_string(), printed(limit));
                form.insert("unit".to_string(), json!(limit.unit));
            }
            if let Some(met) = outcome.pass {
                entry.insert("met".to_string(), json!(met));
            }
            if let Some(margin) = &outcome.margin_percent {
                entry.insert(margin_key.to_string(), printed(margin));
            }
            if outcome.calculated {
                entry.insert("governing".to_string(), json!(outcome.governing));
            }
            Value::Object(entry)
        })
        .collect();
    if !outcomes.is_empty() {
        form.insert("outcomes".to_string(), json!(outcomes));
    }
    Value::Object(form)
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
    /// By key of this stage: the elements for which the layers return a
    /// value and the case states none. Such a value is compared with
    /// nothing.
    not_stated: BTreeMap<String, usize>,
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

/// How much of a key the cases do not hold: for each key of this stage,
/// the number of elements, over the 84 cases, for which the layers return
/// a value and the case states none. Such a value is compared with
/// nothing. The numbers are a ceiling: a case that states more lowers
/// them, and a new case that leaves a value unstated, or a layer that
/// returns a value where it returned none, is seen here. A key that is
/// not in the list is stated wherever the layers return it: the reasons
/// (`notSupported`) and the diagnostics of an element among them.
const RETURNED_AND_NOT_STATED: &[(&str, usize)] = &[
    ("application", 27),
    ("applicationRule", 3),
    ("capabilityCurrent", 3),
    ("configurations", 119),
    ("cutDeviceIds", 133),
    ("diagnosticsAt", 18),
    ("impedanceUsed", 117),
    ("inputs", 307),
    ("locationClass", 41),
    ("measurement", 12),
    ("missing", 189),
    ("options", 29),
    ("optionsMet", 89),
    ("orientation", 66),
    ("reachAtLoadAngle", 63),
    ("relayLocationNodeIds", 294),
    ("relevantUnits", 119),
    ("settings", 142),
    ("simulationLocation", 204),
    ("split", 264),
    ("uats", 4),
    ("unitsBehind", 109),
    ("zoneUnitIds", 33),
];

/// A value that the verdict reports of the governing option of an
/// element (`orientation`, `reachAtLoadAngle`, `capabilityCurrent`)
/// against the values of the options that were compared: the stated value
/// is that of one of them. Which of them governs is held by the stage
/// `Verdict`.
fn among_the_options(at: &str, stated: &Value, candidates: &Value, wrong: &mut Vec<String>) {
    let same = |candidate: &Value| {
        let mut own = Vec::new();
        differences(at, stated, candidate, &mut own);
        own.is_empty()
    };
    if !candidates.as_array().into_iter().flatten().any(same) {
        wrong.push(format!(
            "{at}: expected {stated}, and no option compared has that value (found {candidates})"
        ));
    }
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
                // A code raised in part: what is raised is stated.
                if REACHED < LAST {
                    let all_stated = strings(value);
                    for code in strings(found_value) {
                        let in_part = RAISED_IN_PART.iter().any(|part| text_of(part) == code);
                        if in_part && !all_stated.contains(&code) {
                            wrong.push(format!(
                                "{at}: diagnostic {code} is raised and the case does not state it"
                            ));
                        }
                    }
                }
            }
            "options" => compare_options(at, value, found_value, tally, wrong),
            "missing" => {
                let place = |input: &Value| {
                    format!(
                        "{} {}",
                        input["at"].as_str().unwrap_or_default(),
                        input["path"].as_str().unwrap_or_default()
                    )
                };
                let list = |value: &Value| -> Vec<String> {
                    value.as_array().into_iter().flatten().map(place).collect()
                };
                let (stated, found_list) = (list(value), list(found_value));
                for input in value.as_array().into_iter().flatten() {
                    if !found_list.contains(&place(input)) {
                        wrong.push(format!(
                            "{at}: missing: {} is expected and not found",
                            place(input)
                        ));
                    }
                }
                for input in &found_list {
                    if !stated.contains(input) {
                        wrong.push(format!(
                            "{at}: missing: {input} is found, and the case does not state it"
                        ));
                    }
                }
            }
            // The setting a case states, number by number. A tested
            // setting that is found is stated.
            "settings" => {
                for (id, numbers) in value.as_object().into_iter().flatten() {
                    match found_value.get(id) {
                        Some(written) => {
                            differences(&format!("{at}: settings.{id}"), numbers, written, wrong);
                        }
                        None => wrong.push(format!(
                            "{at}: settings.{id}: expected {numbers}, and the setting is not converted"
                        )),
                    }
                }
                for id in found.get("testedSettings").map_or_else(Vec::new, strings) {
                    if value.get(&id).is_none() {
                        wrong.push(format!(
                            "{at}: settings.{id}: the tested setting is found, and the case does not state it"
                        ));
                    }
                }
            }
            // The inputs in the order of the element, each with the keys
            // the case states.
            "inputs" => {
                let (stated, written) = (
                    value.as_array().cloned().unwrap_or_default(),
                    found_value.as_array().cloned().unwrap_or_default(),
                );
                if stated.len() != written.len() {
                    wrong.push(format!(
                        "{at}: inputs: {} are expected and {} found",
                        stated.len(),
                        written.len()
                    ));
                }
                for (position, (stated, written)) in stated.iter().zip(&written).enumerate() {
                    for (key, expected) in stated.as_object().into_iter().flatten() {
                        differences(
                            &format!("{at}: inputs[{position}].{key}"),
                            expected,
                            &written[key],
                            wrong,
                        );
                    }
                }
            }
            // Values of the governing option: held as the value of one of
            // the options compared.
            "orientation" | "reachAtLoadAngle" | "capabilityCurrent" => {
                among_the_options(&format!("{at}: {key}"), value, found_value, wrong);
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
    // What the layers return under a key of this stage that the element
    // does not state.
    for (key, stage) in ELEMENT_KEYS {
        let empty = |value: &Value| match value {
            Value::Null | Value::Bool(false) => true,
            Value::Array(items) => items.is_empty(),
            Value::Object(object) => object.is_empty(),
            Value::String(text) => text.is_empty(),
            _ => false,
        };
        let returned = found.get(*key).is_some_and(|value| !empty(value));
        if *stage <= REACHED && returned && !stated.contains_key(*key) {
            *tally.not_stated.entry((*key).to_string()).or_default() += 1;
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

/// The options that a case states for an element against those found
/// ([`OPTION_KEYS`], [`OUTCOME_KEYS`]). A case need not state every option
/// of the cell; an option it states is found, and every key of it that
/// this stage holds is compared.
fn compare_options(
    at: &str,
    stated: &Value,
    found: &Value,
    tally: &mut Tally,
    wrong: &mut Vec<String>,
) {
    for (option, expectation) in stated.as_object().into_iter().flatten() {
        let at = format!("{at}: option {option}");
        let Some(written) = found.get(option) else {
            wrong.push(format!("{at}: the layers return no such option"));
            continue;
        };
        for (key, value) in expectation.as_object().into_iter().flatten() {
            let Some(stage) = stage_of(OPTION_KEYS, key) else {
                wrong.push(format!("{at}: the key {key} is in no table of the harness"));
                continue;
            };
            tally.count(&format!("options.{key}"), stage <= REACHED);
            if stage > REACHED {
                continue;
            }
            let here = format!("{at}: {key}");
            match key.as_str() {
                "availability" => {
                    if written["availability"] != *value {
                        wrong.push(format!(
                            "{here}: expected {value}, found {}",
                            written["availability"]
                        ));
                    }
                }
                "configurations" => {
                    differences(&here, value, &written["configurations"], wrong);
                }
                "outcomes" => {
                    let (Some(stated), Some(found)) =
                        (value.as_array(), written["outcomes"].as_array())
                    else {
                        wrong.push(format!(
                            "{here}: expected {value}, found {}",
                            written["outcomes"]
                        ));
                        continue;
                    };
                    if stated.len() != found.len() {
                        wrong.push(format!(
                            "{here}: {} outcomes are expected and {} found",
                            stated.len(),
                            found.len()
                        ));
                        continue;
                    }
                    for (stated, found) in stated.iter().zip(found) {
                        let here = format!("{here} of {}", stated["configurationId"]);
                        for (key, value) in stated.as_object().into_iter().flatten() {
                            let Some(stage) = stage_of(OUTCOME_KEYS, key) else {
                                wrong.push(format!(
                                    "{here}: the key {key} is in no table of the harness"
                                ));
                                continue;
                            };
                            tally.count(&format!("outcomes.{key}"), stage <= REACHED);
                            if stage > REACHED {
                                continue;
                            }
                            match found.get(key) {
                                Some(found) => {
                                    differences(&format!("{here}: {key}"), value, found, wrong)
                                }
                                None => wrong
                                    .push(format!("{here}: {key}: expected {value}, not found")),
                            }
                        }
                        for (key, value) in found.as_object().into_iter().flatten() {
                            if stated.get(key).is_none() {
                                wrong.push(format!(
                                    "{here}: {key}: found {value}, and the case does not state it"
                                ));
                            }
                        }
                    }
                }
                // The limit of the governing configuration: held through
                // the configuration the case names, or where every
                // configuration has the same limit.
                "limit" if written.get("limit").is_none() && written.get("outcomes").is_some() => {
                    let outcomes = written["outcomes"].as_array().cloned().unwrap_or_default();
                    let named = expectation.get("governingConfigurationId");
                    let of_named = named.and_then(|id| {
                        (outcomes.iter()).find(|outcome| outcome["configurationId"] == *id)
                    });
                    let first = outcomes.first().map(|outcome| &outcome["limit"]);
                    let all_alike = outcomes
                        .iter()
                        .all(|outcome| Some(&outcome["limit"]) == first);
                    match (of_named, first) {
                        (Some(outcome), _) => differences(&here, value, &outcome["limit"], wrong),
                        (None, Some(first)) if all_alike && named.is_none() => {
                            differences(&here, value, first, wrong);
                        }
                        (None, _) if named.is_some() => wrong.push(format!(
                            "{here}: the governing configuration {} is not among the outcomes found",
                            named.unwrap_or(&Value::Null)
                        )),
                        // Several limits and no configuration named: one
                        // of them is the limit of the option.
                        _ => {
                            let mut none = vec![String::new()];
                            for outcome in &outcomes {
                                let mut own = Vec::new();
                                differences(&here, value, &outcome["limit"], &mut own);
                                if own.is_empty() {
                                    none.clear();
                                }
                            }
                            if !none.is_empty() {
                                wrong.push(format!(
                                    "{here}: expected {value}, and no configuration found has that limit"
                                ));
                            }
                            tally.count("options.limit among the outcomes", true);
                        }
                    }
                }
                _ => match written.get(key) {
                    Some(found) => differences(&here, value, found, wrong),
                    None => wrong.push(format!("{here}: expected {value}, not found")),
                },
            }
        }
        // What is found and the case leaves out of an option it states in
        // full: a criterion that was entered, a voltage of an option
        // evaluated once.
        if written["enteredCriterion"] == json!(true)
            && expectation.get("enteredCriterion").is_none()
        {
            wrong.push(format!(
                "{at}: the criterion is found entered, and the case does not state it"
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
                // The ids of the project: its nodes and their elements.
                let nodes = case["project"]["nodes"].as_array();
                let mut ids: Vec<&str> = Vec::new();
                for node in nodes.into_iter().flatten() {
                    ids.extend(node["id"].as_str());
                    let elements = node["component"]["elements"].as_array();
                    for element in elements.into_iter().flatten() {
                        ids.extend(element["id"].as_str());
                    }
                }
                for (id, expectation) in &stated {
                    let at = format!("{name}, element {id}");
                    match found_elements.get(id) {
                        Some(found) => compare_element(&at, expectation, found, tally, &mut wrong),
                        None => wrong.push(format!("{at}: the layers return no entry for it")),
                    }
                    // A missing input of the last stage is not looked for
                    // yet; it names a place of the project all the same.
                    for input in expectation["missing"].as_array().into_iter().flatten() {
                        let place = input["at"].as_str().unwrap_or_default();
                        if !ids.contains(&place) {
                            wrong.push(format!(
                                "{at}: missing: {place} is no node and no element of the project"
                            ));
                        }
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
    // What was compared and what waits, by key (shown with `--nocapture`).
    for (key, count) in &tally.compared {
        println!("compared {count:5}  {key}");
    }
    for (key, count) in &tally.skipped {
        println!("left     {count:5}  {key}");
    }
    for (key, count) in &tally.not_stated {
        println!("returned and not stated {count:5}  {key}");
        let ceiling = (RETURNED_AND_NOT_STATED.iter())
            .find(|(other, _)| other == key)
            .map_or(0, |(_, ceiling)| *ceiling);
        assert!(
            *count <= ceiling,
            "{key}: the layers return a value for {count} elements whose case states none; \
             at most {ceiling} are known ([`RETURNED_AND_NOT_STATED`])"
        );
    }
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
        assert!(used.contains(*key), "the key {key} is used by no case");
    }
}

/// At the last stage nothing is left for later: every key of the case form
/// and every code is compared. Before it, the keys left are those of the
/// later stages and no key of the stage reached.
#[test]
fn the_last_stage_leaves_no_key() {
    let left = left_for_later();
    if REACHED == LAST {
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
        "options" => list.extend(altered_options(value, found)),
        "impedanceUsed" => {
            let entries = value.as_array().cloned().unwrap_or_default();
            let mut put = |what: &'static str, key: &str, other: Option<Value>| {
                let mut changed = entries.clone();
                if let (Some(first), Some(other)) = (changed.first_mut(), other) {
                    first[key] = other;
                    list.push((what, json!(changed)));
                }
            };
            let first = entries.first().cloned().unwrap_or_default();
            let next = |key: &str, step: f64| first[key].as_f64().map(|value| json!(value + step));
            put("another transformer", "transformer", Some(json!("zz")));
            put("another source", "source", {
                let other = ["pureReactance", "typicalXOverR", "enteredRAndX"]
                    .into_iter()
                    .find(|name| json!(name) != first["source"]);
                Some(json!(other))
            });
            put("another R", "rPu", next("rPu", 0.00001));
            put("another X", "xPu", next("xPu", 0.00001));
            put(
                "another MVA of the lookup",
                "lookupMva",
                next("lookupMva", 0.01),
            );
            put("another X/R", "xOverR", next("xOverR", 0.0001));
            put(
                "the end value held or not",
                "outOfRange",
                first["outOfRange"].as_bool().map(|held| json!(!held)),
            );
            list.extend(without_last().map(|shorter| ("a transformer fewer", shorter)));
        }
        "measurement" => list.push((
            "another state",
            other_of(&["usable", "notEntered", "incomplete", "notUsable"]),
        )),
        "missing" => {
            list.push((
                "an input more",
                with(json!({ "at": "zz", "path": "component.zz" })),
            ));
            // Without an input that is found: the list no longer holds it.
            list.extend(without_last().map(|shorter| ("an input fewer", shorter)));
        }
        "settings" => {
            let mut more = value.clone();
            more["zz"] = json!({ "relaySecondary": 1.0 });
            list.push(("a setting that is not converted", more));
            for (id, numbers) in value.as_object().into_iter().flatten() {
                for (what, part) in [
                    ("another value at the relay", "relaySecondary"),
                    ("another primary value through the installed ratios", "actualPrimary"),
                    ("another primary value through the programmed ratios", "programmedPrimary"),
                ] {
                    if let Some(number) = numbers.get(part).and_then(Value::as_f64) {
                        let mut changed = value.clone();
                        changed[id][part] = json!(number + 0.0001);
                        list.push((what, changed));
                    }
                }
            }
            // The tested setting left out.
            let tested = found.get("testedSettings").map_or_else(Vec::new, strings);
            let mut fewer = value.as_object().cloned().unwrap_or_default();
            if tested.iter().any(|id| fewer.remove(id).is_some()) {
                list.push(("without the tested setting", Value::Object(fewer)));
            }
        }
        "inputs" => {
            list.push(("an input more", with(json!({ "inputId": "zz" }))));
            list.extend(without_last().map(|shorter| ("an input fewer", shorter)));
            let entries = value.as_array().cloned().unwrap_or_default();
            let first = entries.first().cloned().unwrap_or_default();
            let mut put = |what: &'static str, key: &str, other: Option<Value>| {
                let mut changed = entries.clone();
                if let (Some(first), Some(other)) = (changed.first_mut(), other) {
                    if first.get(key).is_some() {
                        first[key] = other;
                        list.push((what, json!(changed)));
                    }
                }
            };
            let text = |key: &str| first[key].as_str().map(|text| json!(format!("{text}x")));
            let flag = |key: &str| first[key].as_bool().map(|flag| json!(!flag));
            put("another input", "inputId", Some(json!("zz")));
            put("another installed ratio", "installedRatio", text("installedRatio"));
            put("another programmed ratio", "programmedRatio", text("programmedRatio"));
            put("the mismatch found or not", "mismatch", flag("mismatch"));
            put("the reference input or not", "reference", flag("reference"));
            put("another source", "sources", Some(json!([{ "id": "zz", "name": "zz" }])));
        }
        "optionsMet" => {
            list.push(("an option more", with(json!("zz"))));
            list.extend(without_last().map(|shorter| ("an option fewer", shorter)));
        }
        // A value that no option compared has.
        "orientation" => {
            let candidates = found.get("orientation").map_or_else(Vec::new, strings);
            let other = ["asEntered", "reversed"]
                .into_iter()
                .find(|name| !candidates.iter().any(|candidate| candidate == name));
            list.extend(other.map(|other| ("an orientation of no option", json!(other))));
        }
        "reachAtLoadAngle" => {
            let candidates = found.get("reachAtLoadAngle").and_then(Value::as_array);
            let other = value.as_f64().map(|reach| reach + 0.001).filter(|other| {
                !(candidates.into_iter().flatten())
                    .any(|candidate| candidate.as_f64().is_some_and(|c| same_number(c, *other)))
            });
            list.extend(other.map(|other| ("a reach of no option", json!(other))));
        }
        "capabilityCurrent" => {
            for (what, part, step) in [
                ("another arithmetic sum", "arithmetic", 0.1),
                ("another vector sum", "vector", 0.1),
                ("another limiting time", "limitingTimeS", 0.1),
            ] {
                if let Some(number) = value.get(part).and_then(Value::as_f64) {
                    let mut changed = value.clone();
                    changed[part] = json!(number + step);
                    list.push((what, changed));
                }
            }
        }
        _ => {}
    }
    list
}

/// The step in the last decimal of a number of a unit of the case form
/// (architecture 17.4): the smallest change a case can state.
fn last_decimal(unit: &Value, value: f64) -> f64 {
    let decimals = (serde_json::from_value::<Unit>(unit.clone()).ok())
        .map_or(5, |unit| super::decimals_of(unit, value));
    (0..decimals).fold(1.0, |step, _| step / 10.0)
}

/// Other values for the options an element states ([`OPTION_KEYS`],
/// [`OUTCOME_KEYS`]): every key of this stage of every option, one at a
/// time, each by the smallest change the case form can state.
fn altered_options(stated: &Value, found: &Value) -> Vec<(&'static str, Value)> {
    let mut list: Vec<(&'static str, Value)> = Vec::new();
    let mut more = stated.clone();
    more["zz"] = json!({ "availability": "available" });
    list.push(("an option the cell does not have", more));
    for (option, expectation) in stated.as_object().into_iter().flatten() {
        let mut put = |what: &'static str, key: &str, other: Option<Value>| {
            if let Some(other) = other {
                let mut changed = stated.clone();
                changed[option][key] = other;
                list.push((what, changed));
            }
        };
        let written = &found["options"][option];
        // A state that the case does not state and the layers do not find.
        let other = [
            "available",
            "missingInputs",
            "invalidInputs",
            "notAvailable",
        ]
        .into_iter()
        .map(|state| json!({ "availability": state }))
        .find(|altered| {
            altered["availability"] != expectation["availability"]
                && altered["availability"] != written["availability"]
        });
        put(
            "another state",
            "availability",
            other.map(|altered| altered["availability"].clone()),
        );
        if expectation["availability"] != written["availability"] {
            continue;
        }
        let number = |key: &str| expectation.get(key).and_then(Value::as_f64);
        let unit = expectation.get("unit").cloned().unwrap_or_default();
        if let Some(rows) = expectation.get("rows").and_then(Value::as_array) {
            let mut longer = rows.clone();
            longer.push(json!("zz"));
            put("a row more", "rows", Some(json!(longer)));
            put("no row", "rows", Some(json!([])));
        }
        put(
            "another limit",
            "limit",
            number("limit").map(|limit| json!(limit + last_decimal(&unit, limit))),
        );
        if expectation.get("unit").is_some() {
            let other = ["ohmPrimary", "aPrimary", "kv"]
                .into_iter()
                .find(|name| json!(name) != unit);
            put("another unit", "unit", Some(json!(other)));
        }
        put(
            "another voltage",
            "voltageKv",
            number("voltageKv").map(|voltage| json!(voltage + 0.001)),
        );
        put(
            "the criterion entered or not",
            "enteredCriterion",
            (expectation.get("enteredCriterion").and_then(Value::as_bool))
                .map(|entered| json!(!entered)),
        );
        put(
            "another number of configurations",
            "configurations",
            (expectation.get("configurations").and_then(Value::as_u64))
                .map(|count| json!(count + 1)),
        );
        // The limit at the relay and in the unit of the setting, the
        // comparison, the margin and the governing configuration.
        put(
            "another limit at the relay",
            "limitSecondary",
            number("limitSecondary").map(|limit| json!(limit + 0.001)),
        );
        // The decimals of the bound follow the unit of the setting
        // (17.4), which the case form does not name: from five decimals
        // for a per-unit value to none for 10 000 A and more.
        put(
            "another limit in the unit of the setting",
            "limitInSettingUnit",
            number("limitInSettingUnit").map(|limit| {
                let step = if limit < 100.0 {
                    0.00001
                } else if limit < 10_000.0 {
                    0.001
                } else {
                    1.0
                };
                json!(limit + step)
            }),
        );
        let flag = |key: &str| expectation.get(key).and_then(Value::as_bool);
        put("met or not", "met", flag("met").map(|met| json!(!met)));
        put(
            "another margin",
            "marginPercent",
            number("marginPercent").map(|margin| json!(margin + 0.1)),
        );
        put(
            "another clearance",
            "clearancePercent",
            number("clearancePercent").map(|clearance| json!(clearance + 0.1)),
        );
        put(
            "another restraint voltage",
            "restraintVoltagePu",
            number("restraintVoltagePu").map(|v| json!(v + 0.00001)),
        );
        put(
            "another restraint multiplier",
            "restraintMultiplier",
            number("restraintMultiplier").map(|m| json!(m + 0.0001)),
        );
        put(
            "another effective pickup",
            "effectivePickup",
            number("effectivePickup")
                .map(|pickup| json!(pickup + last_decimal(&json!("aPrimary"), pickup))),
        );
        if expectation.get("governingConfigurationId").is_some() {
            put(
                "another governing configuration",
                "governingConfigurationId",
                Some(json!("zz")),
            );
        }
        let Some(outcomes) = expectation.get("outcomes").and_then(Value::as_array) else {
            continue;
        };
        let mut shorter = outcomes.clone();
        shorter.pop();
        put("an outcome fewer", "outcomes", Some(json!(shorter)));
        let mut longer = outcomes.clone();
        longer.push(json!({ "configurationId": "zz" }));
        put("an outcome more", "outcomes", Some(json!(longer)));
        let Some(last) = outcomes.len().checked_sub(1) else {
            continue;
        };
        let mut in_last = |what: &'static str, change: &dyn Fn(&mut Value) -> bool| {
            let mut changed = outcomes.clone();
            if changed.get_mut(last).is_some_and(change) {
                put(what, "outcomes", Some(json!(changed)));
            }
        };
        let step = |outcome: &mut Value, key: &str, step: f64| -> bool {
            let Some(value) = outcome.get(key).and_then(Value::as_f64) else {
                return false;
            };
            outcome[key] = json!(value + step);
            true
        };
        in_last("another configuration", &|outcome| {
            outcome["configurationId"] = json!("zz");
            true
        });
        in_last("another voltage of a configuration", &|outcome| {
            step(outcome, "voltageKv", 0.001)
        });
        in_last("another voltage in per unit", &|outcome| {
            step(outcome, "voltagePu", 0.00001)
        });
        in_last("another limit of a configuration", &|outcome| {
            let size = outcome["limit"].as_f64().unwrap_or_default();
            step(outcome, "limit", last_decimal(&unit, size))
        });
        for (what, part) in [
            ("another Real Power of the criterion", "pMw"),
            ("another Reactive Power of the criterion", "qMvar"),
            ("another apparent power of the criterion", "sMva"),
            ("another angle of the criterion", "angleDeg"),
        ] {
            in_last(what, &|outcome| match outcome.get_mut("load") {
                Some(load) => step(load, part, 0.01),
                None => false,
            });
        }
        in_last("a configuration met or not", &|outcome| {
            let Some(met) = outcome.get("met").and_then(Value::as_bool) else {
                return false;
            };
            outcome["met"] = json!(!met);
            true
        });
        in_last("another margin of a configuration", &|outcome| {
            step(outcome, "marginPercent", 0.1)
        });
        in_last("another clearance of a configuration", &|outcome| {
            step(outcome, "clearancePercent", 0.1)
        });
        in_last("a configuration governing or not", &|outcome| {
            let Some(governing) = outcome.get("governing").and_then(Value::as_bool) else {
                return false;
            };
            outcome["governing"] = json!(!governing);
            true
        });
        in_last("a criterion that is not found", &|outcome| {
            let stated = outcome.get("load").is_some();
            if !stated {
                outcome["load"] =
                    json!({ "pMw": 1.0, "qMvar": 1.0, "sMva": 1.41, "angleDeg": 45.0 });
            }
            !stated
        });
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
        "options: an option the cell does not have",
        "options: another state",
        "options: a row more",
        "options: no row",
        "options: another limit",
        "options: another unit",
        "options: another voltage",
        "options: the criterion entered or not",
        "options: another number of configurations",
        "options: an outcome fewer",
        "options: an outcome more",
        "options: another configuration",
        "options: another voltage of a configuration",
        "options: another voltage in per unit",
        "options: another limit of a configuration",
        "options: another Real Power of the criterion",
        "options: another Reactive Power of the criterion",
        "options: another apparent power of the criterion",
        "options: another angle of the criterion",
        "options: a criterion that is not found",
        "impedanceUsed: another transformer",
        "impedanceUsed: another source",
        "impedanceUsed: another R",
        "impedanceUsed: another X",
        "impedanceUsed: another MVA of the lookup",
        "impedanceUsed: another X/R",
        "impedanceUsed: the end value held or not",
        "impedanceUsed: a transformer fewer",
        "measurement: another state",
        "missing: an input more",
        "missing: an input fewer",
        "options: another limit at the relay",
        "options: another limit in the unit of the setting",
        "options: met or not",
        "options: another margin",
        "options: another clearance",
        "options: another restraint voltage",
        "options: another restraint multiplier",
        "options: another effective pickup",
        "options: another governing configuration",
        "options: a configuration met or not",
        "options: another margin of a configuration",
        "options: another clearance of a configuration",
        "options: a configuration governing or not",
        "settings: a setting that is not converted",
        "settings: another value at the relay",
        "settings: another primary value through the installed ratios",
        "settings: another primary value through the programmed ratios",
        "settings: without the tested setting",
        "inputs: an input more",
        "inputs: an input fewer",
        "inputs: another input",
        "inputs: another installed ratio",
        "inputs: another programmed ratio",
        "inputs: the mismatch found or not",
        "inputs: the reference input or not",
        "inputs: another source",
        "optionsMet: an option more",
        "optionsMet: an option fewer",
        "orientation: an orientation of no option",
        "reachAtLoadAngle: a reach of no option",
        "capabilityCurrent: another arithmetic sum",
        "capabilityCurrent: another vector sum",
        "capabilityCurrent: another limiting time",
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
