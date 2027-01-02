//! Every fixed text of the two documents, in one place.
//!
//! Three kinds of text stand here and nowhere else in the crate:
//!
//! 1. The texts that the rules fix word for word: the status texts, the
//!    marks, the labels of the basis record, the headline of the summary
//!    and the sentences of architecture 21.1, 21.3, 21.4 and 22. Each names
//!    its rule.
//! 2. The framing: titles of sections, captions, column titles and labels
//!    of fields. A framing text names what stands beside it and states
//!    nothing about the plant or about compliance.
//! 3. The names of the contract that the report reads (the form of a key
//!    of the basis record, two field paths) and the ids of its sections.
//!
//! Statuses, verdicts and notices are never worded here beyond the table
//! of architecture 21.1: every other sentence of a document is a text of
//! the evaluation or of the catalogue. No number is formatted: a whole
//! number is printed as it is ([`whole`]), every other figure is a text of
//! the evaluation.

use prc025_engine::catalog::BasisOrigin;
use prc025_engine::model::OverrideKind;
use prc025_engine::result::{BasisSource, OverrideResult, Status, Summary};
use serde::Serialize;

// ---------------------------------------------------------------------------
// Texts the rules fix
// ---------------------------------------------------------------------------

/// Title of the document of architecture 21.4, item 1.
pub(crate) const RECOMMENDATIONS: &str = "Recommendations";
/// Architecture 21.1, rule 1 of the basis of the study: a group without an
/// entry.
pub(crate) const NONE: &str = "None.";
/// Architecture 21.1, status texts, rule 1.
pub(crate) const EXTENDS_TABLE_1: &str = "extends Table 1";
/// Architecture 21.1, rule 2 of the basis of the study; 22.4, rule 7.
pub(crate) const USERS_WORDING: &str = "User's wording";
/// Architecture 21.1, status texts, rules 2 and 3.
pub(crate) const DETERMINED_BY_THE_TOOL: &str = "determined by the tool";
/// Architecture 21.1, status texts, rule 3.
pub(crate) const SET_BY_THE_USER: &str = "set by the user";
/// Architecture 21.1, group 2 of the basis of the study.
pub(crate) const NOT_EVALUATED: &str = "not evaluated";
/// Architecture 21.1, group 5 of the basis of the study; 22.4, rule 4.
pub(crate) const INCOMPLETE: &str = "incomplete";
/// Architecture 21.1, group 7 of the basis of the study.
pub(crate) const LIFTED_BY_AN_OVERRIDE: &str = "lifted by an override";
pub(crate) const ANSWERED_BY_AN_OWN_EVALUATION: &str = "answered by an own evaluation";
pub(crate) const OPEN: &str = "open";
/// Architecture 21.1, content table, "Exclusions".
pub(crate) const CLAIMED_NOT_VERIFIED: &str = "claimed, not verified by the tool";
/// Architecture 21.4, item 4: the labels of a bound on a setting.
pub(crate) const AT_LEAST: &str = "at least";
pub(crate) const AT_MOST: &str = "at most";
/// Architecture 21.4, item 4.
pub(crate) const ALLOWS_THE_MOST: &str = "allows the most";
/// Architecture 21.4, item 3.
pub(crate) const NO_ELEMENT_IS_NON_COMPLIANT: &str = "No element is non-compliant.";

/// The eight groups of the basis of the study (architecture 21.1 and
/// 22.5), in their order.
pub(crate) const COMPLIANCE_CHOICES: &str = "Compliance choices";
pub(crate) const OPERATING_CONFIGURATIONS: &str = "Operating configurations";
pub(crate) const ASSUMPTIONS_OF_THE_SOFTWARE: &str =
    "Assumptions of the software that were applied";
pub(crate) const SELECTIONS_THROUGH_INPUTS: &str = "Selections made through inputs";
pub(crate) const ASSUMPTIONS_OF_THE_USER: &str = "Assumptions of the user";
pub(crate) const DETERMINATIONS_PER_ELEMENT: &str = "Determinations per element";
pub(crate) const ELEMENTS_NOT_SUPPORTED: &str = "Elements not supported";
pub(crate) const STALE_AND_ORPHAN_NOTES: &str = "Stale and orphan notes";

/// The status of an element without a part in brackets (architecture
/// 21.1, status texts, rule 4).
const COMPLIANT: &str = "Compliant";
const NON_COMPLIANT: &str = "Non-compliant";
const INCOMPLETE_STATUS: &str = "Incomplete";
const NOT_SUPPORTED: &str = "Not supported";
const EVALUATED_BY_THE_USER: &str = "Evaluated by the user";
const EXCLUDED: &str = "Excluded";
const NOT_APPLICABLE: &str = "Not applicable";
/// The status texts that say on what a status rests (architecture 21.1,
/// table of the status texts).
const COMPLIANT_OVERRIDE: &str = "Compliant (override)";
const NON_COMPLIANT_OVERRIDE: &str = "Non-compliant (override)";
const NOT_APPLICABLE_OVERRIDE: &str = "Not applicable (override)";
const NOT_APPLICABLE_STATEMENT: &str = "Not applicable (user's statement)";
const EXCLUDED_OVERRIDE: &str = "Excluded (override)";

/// The text of a status without a part in brackets.
fn status_word(status: Status) -> &'static str {
    match status {
        Status::Compliant => COMPLIANT,
        Status::NonCompliant => NON_COMPLIANT,
        Status::Incomplete => INCOMPLETE_STATUS,
        Status::NotSupported => NOT_SUPPORTED,
        Status::EntityEvaluated => EVALUATED_BY_THE_USER,
        Status::Excluded => EXCLUDED,
        Status::NotApplicable => NOT_APPLICABLE,
    }
}

/// The status text of an element (architecture 21.1, table of the status
/// texts): it follows from the status and, where the element has an
/// `overrideResult`, from its kind and from the status of the run without
/// the override. A combination the table does not have reads as the
/// status alone.
pub(crate) fn status_text(status: Status, over: Option<&OverrideResult>) -> &'static str {
    let kind = over.map(|over| over.kind);
    let other_without = over.is_some_and(|over| over.without_override.status != status);
    match (status, kind) {
        (Status::Compliant, Some(OverrideKind::Calculation)) => COMPLIANT_OVERRIDE,
        (Status::NonCompliant, Some(OverrideKind::Calculation)) => NON_COMPLIANT_OVERRIDE,
        (Status::NotApplicable, Some(OverrideKind::NotSubject)) => NOT_APPLICABLE_STATEMENT,
        (Status::NotApplicable, Some(OverrideKind::Calculation)) if other_without => {
            NOT_APPLICABLE_OVERRIDE
        }
        (Status::Excluded, Some(OverrideKind::Calculation)) if other_without => EXCLUDED_OVERRIDE,
        _ => status_word(status),
    }
}

/// Whether the status that the tool determines without the override is
/// shown beside the status text (architecture 21.1, status texts, rule
/// 2): beside "Not applicable (user's statement)", "Not applicable
/// (override)", "Excluded (override)" and "Evaluated by the user".
pub(crate) fn names_the_status_of_the_tool(status: Status, over: &OverrideResult) -> bool {
    match (status, over.kind) {
        (Status::NotApplicable, OverrideKind::NotSubject) => true,
        (Status::EntityEvaluated, OverrideKind::OwnEvaluation) => true,
        (Status::NotApplicable | Status::Excluded, OverrideKind::Calculation) => {
            over.without_override.status != status
        }
        _ => false,
    }
}

/// What the tool determines without the override, after "determined by
/// the tool" (architecture 21.1, status texts, rule 2): "Compliant, Option
/// 1a, margin +12.4 %" or "Not supported". The margin is the text of the
/// evaluation.
pub(crate) fn status_of_the_tool(
    status: &str,
    option: Option<&str>,
    margin: Option<&str>,
) -> String {
    let mut text = status.to_string();
    if let Some(option) = option {
        text.push_str(&format!(", Option {option}"));
    }
    if let Some(margin) = margin {
        text.push_str(&format!(", margin {margin}"));
    }
    text
}

/// The roll-up of a relay or trip unit (architecture 21.1, status texts,
/// rule 4): the text of its worst status without a part in brackets and,
/// when `byOverride` is not 0, the number: "Compliant, 2 by override".
/// Nothing for a device without an enabled element.
pub(crate) fn roll_up(status: Option<Status>, by_override: u32) -> String {
    let Some(status) = status else {
        return String::new();
    };
    if by_override == 0 {
        status_word(status).to_string()
    } else {
        format!(
            "{}, {} by override",
            status_word(status),
            whole(by_override)
        )
    }
}

/// The headline of the summary (architecture 21.1, status texts, rule 5):
/// the counts of `Summary` one by one in the order of the rule, a count of
/// 0 left out except the first, then the number of verdicts that extend
/// Table 1 when it is not 0. The counts are those of the evaluation:
/// nothing is added up here.
pub(crate) fn headline(summary: &Summary) -> String {
    let mut parts = vec![format!("{} compliant", whole(summary.compliant))];
    for (count, words) in [
        (
            summary.compliant_by_override,
            "compliant by the user's override",
        ),
        (summary.non_compliant, "non-compliant"),
        (
            summary.non_compliant_by_override,
            "non-compliant by the user's override",
        ),
        (summary.incomplete, "incomplete"),
        (summary.not_supported, "not supported"),
        (summary.entity_evaluated, "evaluated by the user"),
        (summary.excluded, "excluded"),
    ] {
        if count != 0 {
            parts.push(format!("{} {words}", whole(count)));
        }
    }
    if summary.not_applicable != 0 {
        let mut part = format!("{} not applicable", whole(summary.not_applicable));
        if summary.not_applicable_by_statement != 0 {
            part.push_str(&format!(
                " ({} by the user's statement)",
                whole(summary.not_applicable_by_statement)
            ));
        }
        parts.push(part);
    }
    let mut text = parts.join(LIST);
    if summary.extended_beyond_table1 != 0 {
        text.push_str(&format!(
            "; {} of the verdicts extend Table 1",
            whole(summary.extended_beyond_table1)
        ));
    }
    text
}

/// Architecture 21.3, item 8, with the name and the date of the
/// confirmation record of the project.
pub(crate) fn confirmed(by: &str, date: &str) -> String {
    format!("Plant information confirmed by {by} on {date}.")
}

/// Architecture 21.1, rule 2 of the basis of the study; 22.4, rule 9: the
/// label of a note that is not current.
pub(crate) fn users_wording_written_for(written_for: &str) -> String {
    format!("User's wording, written for: {written_for}")
}

/// `BasisEntry.source` as it is shown (architecture 22).
pub(crate) fn source_label(source: BasisSource) -> &'static str {
    match source {
        BasisSource::SoftwareDefault => "default of the software",
        BasisSource::UserSelected => "selected by the user",
    }
}

/// `BasisEntry.origin` as it is shown (architecture 22).
pub(crate) fn origin_label(origin: BasisOrigin) -> &'static str {
    match origin {
        BasisOrigin::StandardText => "text of the standard",
        BasisOrigin::StandardWorkedExample => "worked example",
        BasisOrigin::EngineeringJudgement => "engineering judgement",
        BasisOrigin::UserChoice => "choice of the user",
    }
}

// ---------------------------------------------------------------------------
// Values of the contract as they are printed
// ---------------------------------------------------------------------------

/// A whole number of the evaluation, printed as it is (architecture 17.4,
/// item 1). The one place where a number becomes text in this crate.
pub(crate) fn whole(number: u32) -> String {
    number.to_string()
}

/// An enumerated value of the contract by the name the contract writes
/// for it, for example `generatorSide`. The rules give a display text for
/// statuses, sources and origins only; for every other value the report
/// prints the name of the contract and words nothing itself.
pub(crate) fn name_of<T: Serialize>(value: &T) -> String {
    match serde_json::to_value(value) {
        Ok(serde_json::Value::String(name)) => name,
        _ => String::new(),
    }
}

/// The footer of every page: the fingerprint and both versions
/// (architecture 21.2).
pub(crate) fn footer(standard: &str, engine: &str, report: &str, fingerprint: &str) -> String {
    format!("{standard} | engine {engine} | report {report} | {fingerprint}")
}

/// Relay or trip unit and element as one name.
pub(crate) fn element_title(device: &str, element: &str) -> String {
    match (device.trim().is_empty(), element.trim().is_empty()) {
        (false, false) => format!("{device} {element}"),
        (false, true) => device.to_string(),
        (true, _) => element.to_string(),
    }
}

/// A diagnostic: its code and its message.
pub(crate) fn coded(code: &str, message: &str) -> String {
    format!("{code}: {message}")
}

/// A caption that belongs to one option of an element.
pub(crate) fn of_the_option(option: &str, what: &str) -> String {
    format!("Option {option}: {what}")
}

/// The caption of the conversion of a setting.
pub(crate) fn conversion_of(setting: &str) -> String {
    format!("Conversion of the setting: {setting}")
}

/// The caption of the states of a group of units.
pub(crate) fn states_of_the_group(units: &str) -> String {
    format!("States of the group of units: {units}")
}

/// The caption of the Real Power of the units of a group.
pub(crate) fn real_power_in_the_group(units: &str) -> String {
    format!("Real Power by state, group of units: {units}")
}

// ---------------------------------------------------------------------------
// Names of the contract and ids of sections
// ---------------------------------------------------------------------------

/// The key of an assumption of the user is `user:<id>` (architecture 22).
pub(crate) const KEY_OF_A_USER_ASSUMPTION: &str = "user:";
/// `assumptions[<id>]`: the path of an assumption of the user
/// (architecture 19.1, item 5).
pub(crate) const PATH_OF_THE_USER_ASSUMPTIONS: &str = "assumptions[";
pub(crate) const END_OF_AN_ID: &str = "]";
/// `operatingConfigurations.changes[n].realPower[m].mw`: where a Real
/// Power of a unit in a configuration is entered (architecture 19.2).
pub(crate) const PATH_OF_THE_CONFIGURATION_CHANGES: &str = "operatingConfigurations.changes[";
pub(crate) const PATH_END_OF_A_REAL_POWER: &str = "].mw";

pub(crate) const ID_IDENTIFICATION: &str = "identification";
pub(crate) const ID_WHAT_WAS_EVALUATED: &str = "what-was-evaluated";
pub(crate) const ID_DIAGRAM: &str = "diagram";
pub(crate) const ID_SUMMARY: &str = "summary";
pub(crate) const ID_COMPLIANCE_CHOICES: &str = "basis-compliance-choices";
pub(crate) const ID_OPERATING_CONFIGURATIONS: &str = "basis-operating-configurations";
pub(crate) const ID_ASSUMPTIONS_OF_THE_SOFTWARE: &str = "basis-assumptions-of-the-software";
pub(crate) const ID_SELECTIONS_THROUGH_INPUTS: &str = "basis-selections-through-inputs";
pub(crate) const ID_ASSUMPTIONS_OF_THE_USER: &str = "basis-assumptions-of-the-user";
pub(crate) const ID_DETERMINATIONS: &str = "basis-determinations-per-element";
pub(crate) const ID_NOT_SUPPORTED: &str = "basis-elements-not-supported";
pub(crate) const ID_STALE_AND_ORPHAN_NOTES: &str = "basis-stale-and-orphan-notes";
pub(crate) const ID_EXCLUSIONS: &str = "exclusions";
pub(crate) const ID_DIAGNOSTICS_OF_THE_STUDY: &str = "diagnostics-of-the-study";
pub(crate) const ID_DIAGNOSTICS_OF_THE_ELEMENTS: &str = "diagnostics-of-the-elements";
pub(crate) const ID_MISSING_INPUTS: &str = "missing-inputs";
/// Added to the id of a section until no earlier section has it: two
/// elements with one id are an Error of the project (`duplicate-id`), and
/// their sections still have ids of their own.
pub(crate) const ID_OF_A_FURTHER_SECTION: &str = "-again";

/// The id of the section of an element in the report.
pub(crate) fn id_of_an_element(element_id: &str) -> String {
    format!("element-{element_id}")
}

/// The id of the entry of an element in the document "Recommendations".
pub(crate) fn id_of_a_recommendation(element_id: &str) -> String {
    format!("recommendation-{element_id}")
}

// ---------------------------------------------------------------------------
// Framing: titles, captions, labels and column titles
// ---------------------------------------------------------------------------

pub(crate) const NOTHING: &str = "";
pub(crate) const LIST: &str = ", ";
pub(crate) const LIST_OF_TITLES: &str = "; ";

pub(crate) const TITLE_OF_THE_REPORT: &str = "Relay loadability evaluation";
pub(crate) const IDENTIFICATION: &str = "Identification";
pub(crate) const WHAT_WAS_EVALUATED: &str = "What was evaluated";
pub(crate) const ONE_LINE_DIAGRAM: &str = "One-line diagram";
pub(crate) const SUMMARY: &str = "Summary";
pub(crate) const EXCLUSIONS: &str = "Exclusions";
pub(crate) const DIAGNOSTICS_OF_THE_STUDY: &str = "Diagnostics of the study";
pub(crate) const DIAGNOSTICS_OF_THE_ELEMENTS: &str = "Diagnostics of the elements";
pub(crate) const MISSING_INPUTS: &str = "Missing inputs";

// Identification.
pub(crate) const ENTITY: &str = "Entity";
pub(crate) const FACILITY: &str = "Facility";
pub(crate) const NCR_ID: &str = "NCR id";
pub(crate) const FUNCTIONS: &str = "Functions";
pub(crate) const REGION: &str = "Regional Entity";
pub(crate) const TRANSMISSION_PLANNER: &str = "Transmission Planner";
pub(crate) const CAPABILITY_REFERENCE: &str = "Capability reference";
pub(crate) const DOCUMENT_NUMBER: &str = "Document number";
pub(crate) const REVISION: &str = "Revision";
pub(crate) const STUDY_DATE: &str = "Study date";
pub(crate) const PREPARED_BY: [&str; 3] = ["Prepared by", "Prepared by, title", "Prepared on"];
pub(crate) const REVIEWED_BY: [&str; 3] = ["Reviewed by", "Reviewed by, title", "Reviewed on"];
pub(crate) const APPROVED_BY: [&str; 3] = ["Approved by", "Approved by, title", "Approved on"];
pub(crate) const NOTES: &str = "Notes";
pub(crate) const REVISION_HISTORY: &str = "Revision history";
pub(crate) const DATE: &str = "Date";
pub(crate) const DESCRIPTION: &str = "Description";
pub(crate) const AUTHOR: &str = "Author";
pub(crate) const REVISION_HISTORY_COLUMNS: &[&str] = &[REVISION, DATE, DESCRIPTION, AUTHOR];

// What was evaluated.
pub(crate) const STANDARD: &str = "Standard";
pub(crate) const ENGINE_VERSION: &str = "Engine version";
pub(crate) const FILE_FORMAT_VERSION: &str = "File format version";
pub(crate) const FINGERPRINT: &str = "Fingerprint of the study data";

// Summary and devices.
pub(crate) const DEVICE: &str = "Relay or trip unit";
pub(crate) const DEVICE_KIND: &str = "Kind of device";
pub(crate) const MANUFACTURER: &str = "Manufacturer";
pub(crate) const MODEL: &str = "Model";
pub(crate) const RESPONSIBLE_ENTITY: &str = "Responsible entity";
pub(crate) const SETTINGS_REFERENCE: &str = "Settings reference";
pub(crate) const SETTINGS_FILE: &str = "Settings file";
pub(crate) const SETTINGS_REVISION: &str = "Settings revision";
pub(crate) const SETTINGS_DATE: &str = "Settings date";
pub(crate) const ROLL_UP: &str = "Roll-up";
pub(crate) const INPUTS_OF_THE_DEVICE: &str = "Inputs of the device";
pub(crate) const INPUT: &str = "Input";
pub(crate) const WIRED_TO: &str = "Wired to";
pub(crate) const INSTALLED_RATIO: &str = "Installed ratio";
pub(crate) const PROGRAMMED_RATIO: &str = "Programmed ratio";
pub(crate) const MARK: &str = "Mark";
pub(crate) const INPUT_COLUMNS: &[&str] =
    &[INPUT, WIRED_TO, INSTALLED_RATIO, PROGRAMMED_RATIO, MARK];
/// An element that is not enabled: it has a line and a page, and is
/// counted in no count of the headline (architecture 17.2).
pub(crate) const DISABLED: &str = "disabled";
pub(crate) const RATIOS_DIFFER: &str = "installed and programmed ratio differ";
pub(crate) const REFERENCE_INPUT: &str = "reference input";
pub(crate) const TCC_OF_THE_DEVICE: &str = "Time-current characteristics of the device";
pub(crate) const ELEMENTS_OF_THE_DEVICE: &str = "Elements of the device";
pub(crate) const ELEMENTS_WITHOUT_A_DEVICE: &str = "Elements of no listed device";
pub(crate) const ELEMENT: &str = "Element";
pub(crate) const ELEMENT_TYPE: &str = "Element type";
pub(crate) const STATUS: &str = "Status";
pub(crate) const GOVERNING_OPTION: &str = "Governing option";
pub(crate) const MARGIN: &str = "Margin";
pub(crate) const SUMMARY_COLUMNS: &[&str] = &[
    ELEMENT,
    ELEMENT_TYPE,
    STATUS,
    MARK,
    DETERMINED_BY_THE_TOOL,
    GOVERNING_OPTION,
    MARGIN,
];

// Entries of the basis record.
pub(crate) const ENTRY: &str = "Entry";
pub(crate) const STATEMENT: &str = "Statement";
pub(crate) const IN_EFFECT: &str = "In effect";
pub(crate) const SET_BY: &str = "Set by";
pub(crate) const ORIGIN: &str = "Origin";
pub(crate) const REFERENCE: &str = "Reference";
pub(crate) const EFFECT: &str = "Effect";
pub(crate) const HOW_TO_CHANGE: &str = "How to change";
pub(crate) const APPLIES_TO: &str = "Applies to";
pub(crate) const AUTHOR_OF_THE_WORDING: &str = "User's wording, author";
pub(crate) const DATE_OF_THE_WORDING: &str = "User's wording, date";
pub(crate) const WRITTEN_FOR: &str = "Written for";
pub(crate) const PRESENT_STATE: &str = "Present state of the entry";
pub(crate) const ENTRY_NO_LONGER_IN_EFFECT: &str = "Entry no longer in effect";

// Operating configurations.
pub(crate) const UNIT_DEPENDENCES: &str = "Unit dependences";
pub(crate) const UNIT: &str = "Unit";
pub(crate) const RUNS_ONLY_WITH: &str = "Runs only with";
pub(crate) const DEPENDENCE_COLUMNS: &[&str] = &[UNIT, RUNS_ONLY_WITH];
pub(crate) const STATE: &str = "State";
pub(crate) const UNITS_IN_SERVICE: &str = "Units in service";
pub(crate) const REASON: &str = "Reason";
pub(crate) const STATE_COLUMNS: &[&str] = &[STATE, UNITS_IN_SERVICE, MARK, REASON];
pub(crate) const REAL_POWER: &str = "Real Power";
pub(crate) const STATE_REAL_POWER_COLUMNS: &[&str] = &[STATE, UNIT, REAL_POWER, MARK, REFERENCE];
pub(crate) const ENTERED_BY_THE_USER: &str = "entered by the user";

// Determinations and elements not supported.
pub(crate) const STATUS_CODE_OF_THE_TOOL: &str = "Status code without the override";
pub(crate) const APPLICATION_OF_THE_TOOL: &str = "Application without the override";
pub(crate) const NOT_SUPPORTED_FOR_THE_TOOL: &str = "Not supported without the override";
pub(crate) const ERRORS_OF_THE_TOOL: &str = "Errors without the override";
pub(crate) const MESSAGE: &str = "Message";
pub(crate) const EQUIPMENT_CONCERNED: &str = "Equipment concerned";
pub(crate) const RESOLVED: &str = "Resolved";

// The element and its status.
pub(crate) const DIRECTION: &str = "Direction";
pub(crate) const SETTING_GROUP: &str = "Setting group";
pub(crate) const STATUS_CODE: &str = "Status code";
pub(crate) const GOVERNING_BASIS: &str = "Why the option governs";
pub(crate) const OPTIONS_MET: &str = "Options met";
pub(crate) const ELECTED_OPTION: &str = "Elected option";

// Location and application.
pub(crate) const APPLICATION: &str = "Application";
pub(crate) const APPLICATION_RULE: &str =
    "Row of the table of applications that decided (design rules, section 6)";
pub(crate) const APPLICATION_SET_BY_THE_USER: &str = "Application set by the user";
pub(crate) const LOCATION_CLASS: &str = "Class of the location";
pub(crate) const GENERATION_TYPE: &str = "Type of generation";
pub(crate) const OUTCOME_OF_THE_CUT: &str = "Outcome of the cut";
pub(crate) const DEVICES_OF_THE_CUT: &str = "Devices of the cut";
pub(crate) const RELAY_LOCATION: &str = "Relay location";
pub(crate) const BEHIND_THE_ELEMENT: &str = "Behind the element";
pub(crate) const GRID_REACHED: &str = "Grid reached";
pub(crate) const UNITS_OF_THE_ZONE: &str = "Generating units of the generator zone";
pub(crate) const PATH_TO_THE_GRID: &str = "Path to the grid";
pub(crate) const NOMINAL_VOLTAGE: &str = "Nominal voltage";
pub(crate) const NOMINAL_VOLTAGE_READ_AT: &str = "Nominal voltage read at";
pub(crate) const SIMULATION_LOCATION: &str = "Location of a simulation result";
pub(crate) const CURRENT_INPUTS: &str = "Current inputs of the element";
pub(crate) const VOLTAGE_INPUT: &str = "Voltage input of the element";
pub(crate) const TRANSFORMERS_ON_THE_PATH: &str = "Transformers on the path to the grid";
pub(crate) const TRANSFORMER: &str = "Transformer";
pub(crate) const ROLE: &str = "Role";
pub(crate) const RELAY_SIDE: &str = "Relay side";
pub(crate) const GRID_SIDE: &str = "Grid side";
pub(crate) const RELAY_SIDE_VOLTAGE: &str = "Relay-side voltage";
pub(crate) const GRID_SIDE_VOLTAGE: &str = "Grid-side voltage";
pub(crate) const RATIO: &str = "Ratio";
pub(crate) const TAP_BASIS: &str = "Tap basis";
pub(crate) const TRANSFORMER_COLUMNS: &[&str] = &[
    TRANSFORMER,
    ROLE,
    RELAY_SIDE,
    GRID_SIDE,
    RELAY_SIDE_VOLTAGE,
    GRID_SIDE_VOLTAGE,
    RATIO,
    TAP_BASIS,
    MARK,
];
pub(crate) const IN_THE_RATIO_CHAIN: &str = "in the ratio chain";
pub(crate) const IMPEDANCE_OF: &str = "Impedance of";
pub(crate) const IMPEDANCE_USED: &str = "Impedance used";
pub(crate) const WINDING_PAIR: &str = "Winding pair";
pub(crate) const IMPEDANCE_BASE: &str = "Base";
pub(crate) const RESISTANCE: &str = "Resistance";
pub(crate) const REACTANCE: &str = "Reactance";
pub(crate) const X_OVER_R: &str = "X/R";
pub(crate) const IMPEDANCE_SOURCE: &str = "Source of the impedance";
pub(crate) const TYPICAL_CURVE_READ_AT: &str = "Typical X/R curve read at";
pub(crate) const END_VALUE_OF_THE_CURVE_HELD: &str = "end value of the typical curve held";
pub(crate) const UNIT_AUXILIARY_TRANSFORMERS: &str = "Unit auxiliary transformers of the element";
pub(crate) const MAXIMUM_RATING: &str = "Maximum nameplate rating";
pub(crate) const RATED_CURRENT: &str = "Current at that rating";
pub(crate) const ASSOCIATED_UNITS: &str = "Associated units";
pub(crate) const ASSOCIATED_REAL_POWER: &str = "Real Power basis of the associated units";
pub(crate) const MEASURED_CURRENT: &str = "Measured current";
pub(crate) const MEASUREMENT_REAL_POWER: &str = "Real Power at the measurement";
pub(crate) const MEASUREMENT: &str = "Measurement";
pub(crate) const UAT_COLUMNS: &[&str] = &[
    TRANSFORMER,
    MAXIMUM_RATING,
    RATED_CURRENT,
    ASSOCIATED_UNITS,
    ASSOCIATED_REAL_POWER,
    MEASURED_CURRENT,
    MEASUREMENT_REAL_POWER,
    MEASUREMENT,
];

// Generation behind.
pub(crate) const GENERATION_BEHIND: &str = "Generation behind the element";
pub(crate) const SYNCHRONOUS_REAL_POWER: &str = "Real Power basis of the synchronous units";
pub(crate) const SYNCHRONOUS_NAMEPLATE_REAL_POWER: &str =
    "Nameplate Real Power of the synchronous units";
pub(crate) const ASYNCHRONOUS_APPARENT_POWER: &str = "MVA basis of the asynchronous resources";
pub(crate) const REACTIVE_DEVICES_RATING: &str = "Rating of the reactive devices";
pub(crate) const REACTIVE_DEVICES: &str = "Reactive devices";
pub(crate) const PART_OF_THE_CRITERION: &str = "part of the criterion";
pub(crate) const NOT_PART_OF_THE_CRITERION: &str = "not part of the criterion";
pub(crate) const SYNCHRONOUS_UNITS: &str = "Synchronous units: ratings";
pub(crate) const NAMEPLATE: &str = "Nameplate";
pub(crate) const RATED_POWER_FACTOR: &str = "Rated power factor";
pub(crate) const RATED_VOLTAGE: &str = "Rated voltage";
pub(crate) const NAMEPLATE_REAL_POWER: &str = "Nameplate Real Power";
pub(crate) const SYNCHRONOUS_RATING_COLUMNS: &[&str] = &[
    UNIT,
    NAMEPLATE,
    RATED_POWER_FACTOR,
    RATED_VOLTAGE,
    NAMEPLATE_REAL_POWER,
];
pub(crate) const SYNCHRONOUS_UNITS_BASIS: &str = "Synchronous units: Real Power basis";
pub(crate) const REPORTED: &str = "Reported";
pub(crate) const ELECTED_REAL_POWER: &str = "Elected";
pub(crate) const BASIS_USED: &str = "Basis used";
pub(crate) const CAPABILITY_DATE: &str = "Capability date";
pub(crate) const SYNCHRONOUS_BASIS_COLUMNS: &[&str] = &[
    UNIT,
    REPORTED,
    ELECTED_REAL_POWER,
    BASIS_USED,
    CAPABILITY_REFERENCE,
    CAPABILITY_DATE,
    MARK,
];
pub(crate) const FIELD_FORCING_RESULT_ENTERED: &str = "field-forcing result entered";
pub(crate) const ASYNCHRONOUS_RESOURCES: &str = "Asynchronous resources: ratings";
pub(crate) const UNIT_RATING: &str = "Rating of one unit";
pub(crate) const NUMBER_OF_UNITS: &str = "Number of units";
pub(crate) const ASYNCHRONOUS_RATING_COLUMNS: &[&str] = &[
    UNIT,
    UNIT_RATING,
    NUMBER_OF_UNITS,
    RATED_POWER_FACTOR,
    RATED_VOLTAGE,
    NAMEPLATE,
];
pub(crate) const ASYNCHRONOUS_RESOURCES_BASIS: &str = "Asynchronous resources: MVA basis";
pub(crate) const ASYNCHRONOUS_BASIS_COLUMNS: &[&str] = &[
    UNIT,
    REPORTED,
    BASIS_USED,
    CAPABILITY_REFERENCE,
    CAPABILITY_DATE,
    MARK,
];
pub(crate) const CAPABILITY_CURVE_ENTERED: &str = "capability curve entered";
pub(crate) const KIND: &str = "Kind";
pub(crate) const RATING: &str = "Rating";
pub(crate) const REACTIVE_DEVICE_COLUMNS: &[&str] = &[UNIT, KIND, RATING];

// Inputs and settings.
pub(crate) const INPUTS: &str = "Inputs with provenance";
pub(crate) const SYMBOL: &str = "Symbol";
pub(crate) const VALUE: &str = "Value";
pub(crate) const ENTERED_AT: &str = "Entered at";
pub(crate) const INPUT_VALUE_COLUMNS: &[&str] = &[INPUT, SYMBOL, VALUE, ENTERED_AT, REFERENCE];
pub(crate) const SETTINGS: &str = "Settings";
pub(crate) const SETTING: &str = "Setting";
pub(crate) const AS_ENTERED: &str = "As entered";
pub(crate) const AT_THE_RELAY: &str = "At the relay";
pub(crate) const ANGLE: &str = "Angle";
pub(crate) const PRIMARY_INSTALLED: &str = "Primary, installed ratios";
pub(crate) const PRIMARY_PROGRAMMED: &str = "Primary, programmed ratios";
pub(crate) const SETTING_COLUMNS: &[&str] = &[
    SETTING,
    ROLE,
    AS_ENTERED,
    AT_THE_RELAY,
    ANGLE,
    PRIMARY_INSTALLED,
    PRIMARY_PROGRAMMED,
    MARK,
];
pub(crate) const CT_RATIOS_DIFFER: &str = "installed and programmed CT ratio differ";
pub(crate) const VT_RATIOS_DIFFER: &str = "installed and programmed VT ratio differ";

// Configurations and options.
pub(crate) const CONFIGURATIONS_EVALUATED: &str = "Configurations evaluated";
pub(crate) const CONFIGURATION: &str = "Configuration";
pub(crate) const CONFIGURATION_COLUMNS: &[&str] = &[CONFIGURATION, UNITS_IN_SERVICE];
pub(crate) const COMBINATIONS_ALSO_STOOD_FOR: &str =
    "Combinations that a configuration also stands for";
pub(crate) const ALSO_STANDS_FOR: &str = "Also stands for";
pub(crate) const ALSO_STANDS_FOR_COLUMNS: &[&str] = &[CONFIGURATION, ALSO_STANDS_FOR];
pub(crate) const OPTIONS: &str = "Options";
pub(crate) const OPTION: &str = "Option";
pub(crate) const PRECISION_RANK: &str = "Precision rank";
pub(crate) const AVAILABILITY: &str = "Availability";
pub(crate) const GOVERNING_CONFIGURATION: &str = "Governing configuration";
pub(crate) const COMPARISON: &str = "Comparison";
pub(crate) const OPTION_COLUMNS: &[&str] = &[
    OPTION,
    PRECISION_RANK,
    AVAILABILITY,
    REASON,
    MARK,
    GOVERNING_CONFIGURATION,
    COMPARISON,
    MARGIN,
];
pub(crate) const ELECTED: &str = "elected";
pub(crate) const GOVERNING: &str = "governing";
pub(crate) const CRITERION_ENTERED_BY_THE_USER: &str = "criterion entered by the user";
pub(crate) const MET: &str = "met";
pub(crate) const NOT_MET: &str = "not met";
pub(crate) const NOT_CALCULATED: &str = "not calculated";
pub(crate) const ROWS_OF_TABLE_1: &str = "Rows of Table 1 applied";
pub(crate) const ROW: &str = "Row";
pub(crate) const TABLE_1_APPLICATION: &str = "Application";
pub(crate) const TABLE_1_RELAY_TYPE: &str = "Relay Type";
pub(crate) const TABLE_1_BUS_VOLTAGE: &str = "Bus Voltage";
pub(crate) const TABLE_1_CRITERIA: &str = "Pickup Setting Criteria";
pub(crate) const TABLE_1_COLUMNS: &[&str] = &[
    OPTION,
    ROW,
    TABLE_1_APPLICATION,
    TABLE_1_RELAY_TYPE,
    TABLE_1_BUS_VOLTAGE,
    TABLE_1_CRITERIA,
];
pub(crate) const VOLTAGE_BASIS: &str = "Voltage basis";
pub(crate) const VOLTAGE_KIND: &str = "Kind of voltage";
pub(crate) const VOLTAGE: &str = "Voltage";
pub(crate) const VOLTAGE_PER_UNIT: &str = "Voltage, per unit";
pub(crate) const NOMINAL_VOLTAGE_SOURCE: &str = "Nominal voltage taken from";
pub(crate) const RATIO_PRODUCT: &str = "Ratio product";
pub(crate) const TRANSFORMERS_OF_THE_RATIO: &str = "Transformers of the ratio product";
pub(crate) const VOLTAGE_METHOD: &str = "Method of the calculated voltage";
pub(crate) const ITERATIONS: &str = "Iterations";
pub(crate) const SIMULATION_REFERENCE: &str = "Simulation reference";
pub(crate) const REACTIVE_POWER: &str = "Reactive Power";
pub(crate) const APPARENT_POWER: &str = "Apparent power";
pub(crate) const LOAD_ANGLE: &str = "Angle of the load";
pub(crate) const REQUIREMENT: &str = "Requirement";
pub(crate) const LIMIT_KIND: &str = "Kind of limit";
pub(crate) const LIMIT_PRIMARY: &str = "Limit of Table 1, primary";
pub(crate) const LIMIT_AT_THE_RELAY: &str = "Limit of Table 1, at the relay";
pub(crate) const BOUND_ON_THE_SETTING: &str = "Bound on the setting, in its unit";
pub(crate) const LIMIT_LOAD_ANGLE: &str = "Angle of the load at the limit";
pub(crate) const LARGEST_REACH_AT_THE_TORQUE_ANGLE: &str =
    "Largest reach at the maximum torque angle";
pub(crate) const SETTING_COMPARED: &str = "Setting compared";
pub(crate) const BASIS_ENTRIES_APPLIED: &str = "Basis entries applied";
pub(crate) const NOTE: &str = "Note";
pub(crate) const OPERATING_INTERVALS: &str = "operating intervals on the load-angle ray";
pub(crate) const FROM: &str = "From";
pub(crate) const TO: &str = "To";
pub(crate) const INTERVAL_COLUMNS: &[&str] = &[FROM, TO];
pub(crate) const CALCULATION: &str = "calculation";
pub(crate) const DECIDING_COMPARISON: &str = "Deciding comparison";
pub(crate) const FULL_RESTRAINT_VOLTAGE: &str = "Full restraint voltage";
pub(crate) const RESTRAINT_VOLTAGE: &str = "Restraint voltage";
pub(crate) const RESTRAINT_MULTIPLIER: &str = "Pickup multiplier";
pub(crate) const EFFECTIVE_PICKUP: &str = "Effective pickup";
pub(crate) const AT_FULL_VOLTAGE: &str = "Comparison at full voltage";
pub(crate) const MARGIN_AT_FULL_VOLTAGE: &str = "Margin at full voltage";
pub(crate) const AT_THE_VOLTAGE_OF_THE_OPTION: &str = "Comparison at the voltage of the option";
pub(crate) const MARGIN_AT_THE_VOLTAGE_OF_THE_OPTION: &str = "Margin at the voltage of the option";
pub(crate) const CHARACTERISTIC_TEST: &str = "Characteristic test";
pub(crate) const REACH_AT_THE_LOAD_ANGLE: &str = "Reach at the load angle";
pub(crate) const ORIENTATION: &str = "Orientation tested";
pub(crate) const CLEARANCE: &str = "Clearance";
pub(crate) const LIMITING_TIME: &str = "Limiting time";
pub(crate) const LIMITING_CURRENT: &str = "Capability current before that time";
pub(crate) const CAPABILITY_ARITHMETIC_SUM: &str = "Capability current, arithmetic sum";
pub(crate) const CAPABILITY_VECTOR_SUM: &str = "Capability current, vector sum";
pub(crate) const OUTCOME_BY_CONFIGURATION: &str = "outcome by configuration";
pub(crate) const LIMIT: &str = "Limit";
pub(crate) const OUTCOME_COLUMNS: &[&str] = &[CONFIGURATION, LIMIT, COMPARISON, MARGIN, MARK, NOTE];
pub(crate) const UNITS_BY_CONFIGURATION: &str = "units in service by configuration";
pub(crate) const UNITS_BEHIND: &str = "Units in service behind the element";
pub(crate) const UNITS_THROUGH_THE_TRANSFORMER: &str =
    "Units in service through the transformer of the voltage calculation";
pub(crate) const UNITS_IN_SERVICE_COLUMNS: &[&str] =
    &[CONFIGURATION, UNITS_BEHIND, UNITS_THROUGH_THE_TRANSFORMER];
pub(crate) const LOAD_BY_CONFIGURATION: &str = "load and voltage by configuration";
pub(crate) const LOAD_COLUMNS: &[&str] = &[
    CONFIGURATION,
    REAL_POWER,
    REACTIVE_POWER,
    APPARENT_POWER,
    ANGLE,
    VOLTAGE,
    VOLTAGE_PER_UNIT,
];
pub(crate) const FLOWS_BY_CONFIGURATION: &str = "flow through the GSU by configuration";
pub(crate) const FLOW_COLUMNS: &[&str] = &[CONFIGURATION, TRANSFORMER, REAL_POWER, REACTIVE_POWER];
pub(crate) const RESTRAINT_BY_CONFIGURATION: &str = "voltage restraint by configuration";
pub(crate) const RESTRAINT_COLUMNS: &[&str] = &[
    CONFIGURATION,
    DECIDING_COMPARISON,
    FULL_RESTRAINT_VOLTAGE,
    RESTRAINT_VOLTAGE,
    RESTRAINT_MULTIPLIER,
    EFFECTIVE_PICKUP,
];
pub(crate) const RESTRAINT_COMPARISONS: &str = "comparisons of the voltage restraint";
pub(crate) const RESTRAINT_COMPARISON_COLUMNS: &[&str] = &[
    CONFIGURATION,
    AT_FULL_VOLTAGE,
    MARGIN_AT_FULL_VOLTAGE,
    AT_THE_VOLTAGE_OF_THE_OPTION,
    MARGIN_AT_THE_VOLTAGE_OF_THE_OPTION,
];

// Plots, the override and the basis of an element.
pub(crate) const RX_DIAGRAM: &str = "R-X diagram";
pub(crate) const TIME_CURRENT_DIAGRAM: &str = "Time-current diagram";
pub(crate) const DETERMINATION_OF_THE_USER: &str = "Determination of the user";
pub(crate) const FIELD: &str = "Field";
pub(crate) const OVERRIDE_COLUMNS: &[&str] =
    &[FIELD, DETERMINED_BY_THE_TOOL, SET_BY_THE_USER, RATIO];
pub(crate) const KIND_OF_THE_OVERRIDE: &str = "Kind of the override";
pub(crate) const STATEMENT_OF_THE_USER: &str = "Statement of the user";
pub(crate) const ENTERS_EVERY_QUANTITY: &str = "enters every quantity of the limit";
pub(crate) const REASON_OF_THE_OVERRIDE: &str = "Reason of the override";
pub(crate) const BASIS_ENTRIES_THAT_APPLY: &str = "Basis entries that apply";
pub(crate) const BASIS_COLUMNS: &[&str] = &[ENTRY, MARK, STATEMENT];

// Exclusions, diagnostics and missing inputs.
pub(crate) const EXCLUSION: &str = "Exclusion";
pub(crate) const TEXT_OF_THE_EXCLUSION: &str = "Text of the exclusion";
pub(crate) const JUSTIFICATION: &str = "Justification";
pub(crate) const EVIDENCE: &str = "Evidence";
pub(crate) const CHECK: &str = "Check by the tool";
pub(crate) const WHAT_WAS_CHECKED: &str = "What was checked";
pub(crate) const SUPERVISED_ELEMENT: &str = "Supervised element";
pub(crate) const STATUS_OF_THE_SUPERVISED_ELEMENT: &str = "Status of the supervised element";
pub(crate) const MISSING_FOR_A_VERDICT: &str = "Inputs without which an element has no verdict";
pub(crate) const MISSING_FOR_FURTHER_OPTIONS: &str =
    "Inputs that only keep further options unavailable";
pub(crate) const NODE: &str = "At";
pub(crate) const EXPECTED: &str = "Expected";
pub(crate) const NEEDED_BY: &str = "Needed by the options";
pub(crate) const MISSING_COLUMNS: &[&str] = &[ELEMENT, NODE, INPUT, EXPECTED, KIND, NEEDED_BY];

// The document "Recommendations".
pub(crate) const PRESENT_SETTING: &str = "Present setting";
pub(crate) const PRIMARY: &str = "In primary quantities";
pub(crate) const PRESENT_SETTING_COLUMNS: &[&str] = &[SETTING, AS_ENTERED, AT_THE_RELAY, PRIMARY];
pub(crate) const LIMITS: &str = "Limit of every available option";
pub(crate) const BOUND: &str = "Bound";
pub(crate) const LIMIT_COLUMNS: &[&str] = &[OPTION, BOUND, LIMIT, GOVERNING_CONFIGURATION, MARK];
pub(crate) const REQUIREMENTS: &str = "Requirements that are no single number";
pub(crate) const REQUIREMENT_COLUMNS: &[&str] = &[OPTION, REQUIREMENT];
pub(crate) const OPTIONS_THAT_INPUTS_WOULD_OPEN: &str = "Options that further inputs would open";
pub(crate) const OPENING_INPUT_COLUMNS: &[&str] = &[OPTION, NODE, INPUT, EXPECTED];
pub(crate) const REAL_POWER_ENTERED_BY_THE_USER: &str =
    "Real Power entered by the user that the element used";
pub(crate) const ENTERED_REAL_POWER_COLUMNS: &[&str] = &[INPUT, VALUE, REFERENCE];
