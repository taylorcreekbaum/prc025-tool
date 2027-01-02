//! Tests of the content of the two documents (architecture 21.1 and
//! 21.4), over the evaluations of `samples`.
//!
//! The two central tests read the rules a second time, apart from the
//! builders: one walks an evaluation and counts, for every text in it, how
//! often the report prints it against how often the content table places
//! it; the other walks a document and finds, for every text in it, its
//! source in the evaluation, the catalogue, the project or the fixed texts
//! of the crate.

use std::collections::{BTreeMap, BTreeSet};

use prc025_engine::model::OverrideKind;
use prc025_engine::result::{
    BasisKind, BasisSource, ElementResult, Evaluation, ExclusionCheck, OverrideField, Severity,
    Status,
};
use prc025_engine::{catalog, evaluate, new_project};
use serde_json::Value;
use ts_rs::TS;

use crate::samples::{
    asynchronous_plant, cases, hybrid_plant, multi_unit_plant, plant_with, single_synchronous_unit,
    Case,
};
use crate::{
    build_recommendations, build_report, build_report_json, ReportAssets, ReportBlock, ReportError,
    ReportField, ReportModel, ReportSection, ReportSectionKind,
};

fn report(case: &Case) -> ReportModel {
    build_report(&case.project, &case.evaluation, &ReportAssets::default())
        .unwrap_or_else(|error| panic!("{}: {error}", case.name))
}

fn recommendations(case: &Case) -> ReportModel {
    build_recommendations(&case.project, &case.evaluation)
        .unwrap_or_else(|error| panic!("{}: {error}", case.name))
}

// ---------------------------------------------------------------------------
// The evaluations of the tests
// ---------------------------------------------------------------------------

/// The evaluations of the tests hold, among them, everything the report
/// prints: what the other tests find in the documents is there to be
/// found.
///
/// Fails when the four evaluations lose a status, a status code, a state
/// of an option, a severity, a kind of entry of the basis record, an entry
/// of the software or of the user in a group, a note, a plot, a claim or
/// an override that the tests of the content rest on, and when a text
/// that must be unique stands in two places of one evaluation.
#[test]
fn the_evaluations_of_the_tests_hold_what_the_report_prints() {
    use prc025_engine::catalog::StatusCode;
    use prc025_engine::result::Availability;

    let cases = cases();
    assert_eq!(
        cases.iter().map(|case| case.name).collect::<Vec<_>>(),
        [
            "single synchronous unit",
            "multi-unit plant",
            "asynchronous plant",
            "hybrid plant"
        ]
    );
    let elements: Vec<&ElementResult> = (cases.iter())
        .flat_map(|case| case.evaluation.elements.iter())
        .collect();
    // Every status code of the catalogue, and with them every status.
    let codes: BTreeSet<&str> = (elements.iter())
        .map(|element| element.status_code.as_str())
        .collect();
    assert_eq!(
        codes,
        StatusCode::ALL.iter().map(|code| code.as_str()).collect()
    );
    for info in catalog().status_codes {
        assert!(
            (elements.iter()).any(|element| {
                element.status_code == info.code && element.status == info.status
            }),
            "{}",
            info.code
        );
    }
    let statuses: BTreeSet<String> = (elements.iter())
        .map(|element| format!("{:?}", element.status))
        .collect();
    assert_eq!(statuses.len(), 7, "{statuses:?}");
    // Every state of an option.
    let options = || elements.iter().flat_map(|element| element.options.iter());
    for (availability, pass) in [
        (Availability::Available, Some(true)),
        (Availability::Available, Some(false)),
        (Availability::MissingInputs, None),
        (Availability::InvalidInputs, None),
        (Availability::NotAvailable, None),
    ] {
        assert!(
            options().any(|option| option.availability == availability && option.pass == pass),
            "{availability:?} {pass:?}"
        );
    }
    // A governing option with its margin, an elected option, calculation
    // steps, a pair of options, a restraint, a characteristic.
    assert!(options().any(|option| option.governing && option.margin_percent.is_some()));
    assert!(options().any(|option| option.elected && option.pass == Some(false)));
    assert!(options().any(|option| option.steps.len() > 1));
    assert!(options().any(|option| option.rows.len() == 2));
    assert!(options().any(|option| option.restraint.is_some()));
    assert!(options().any(|option| option.characteristic.is_some()));
    assert!(options().any(|option| option.least_restrictive));
    assert!(options()
        .any(|option| { (option.configurations.iter()).any(|outcome| !outcome.calculated) }));
    // Settings whose programmed and installed ratios differ, with the two
    // primary values apart.
    assert!(elements.iter().any(|element| {
        (element.settings.iter()).any(|setting| {
            setting.ct_mismatch && setting.actual_primary != setting.programmed_primary
        })
    }));
    // Exclusions: verified, claimed and not verified, set aside, and one
    // that names a supervised element.
    let claims = || {
        elements
            .iter()
            .filter_map(|element| element.exclusion.as_ref())
    };
    assert!(claims().any(|claim| claim.check == ExclusionCheck::Verified && claim.effective));
    assert!(claims().any(|claim| claim.check == ExclusionCheck::NotCheckable && claim.effective));
    assert!(claims().any(|claim| claim.check == ExclusionCheck::Failed && !claim.effective));
    assert!(claims().any(|claim| claim.supervised_element.is_some()));
    assert_eq!(
        claims().map(|claim| claim.number).collect::<BTreeSet<_>>(),
        (1..=8).collect()
    );
    // Overrides of every kind, each beside what the tool determines
    // without it; one with every field.
    let overrides = || {
        elements
            .iter()
            .filter_map(|element| element.override_result.as_ref())
    };
    for kind in [
        OverrideKind::Calculation,
        OverrideKind::NotSubject,
        OverrideKind::OwnEvaluation,
    ] {
        assert!(overrides().any(|over| over.kind == kind), "{kind:?}");
    }
    assert!(overrides().any(|over| over.fields.len() == 5));
    assert!(overrides().any(|over| over.without_override.margin_percent.is_some()));
    assert!(overrides().any(|over| !over.without_override.not_supported.is_empty()));
    assert!(overrides().any(|over| !over.without_override.errors.is_empty()));
    // Extends Table 1, not supported (open and lifted), a disabled
    // element, a unit auxiliary transformer, a trip unit.
    assert!(elements.iter().any(|element| element.extends_table1));
    let reasons = || {
        elements
            .iter()
            .flat_map(|element| element.not_supported.iter())
    };
    assert!(reasons().any(|reason| reason.lifted));
    assert!(reasons().any(|reason| !reason.lifted));
    assert!(elements.iter().any(|element| !element.enabled));
    assert!(elements.iter().any(|element| !element.uats.is_empty()));
    assert!(elements
        .iter()
        .any(|element| element.device_kind == prc025_engine::result::DeviceKind::TripUnit));
    // Diagnostics of every severity, of the study and of an element.
    for severity in [Severity::Error, Severity::Warning, Severity::Info] {
        assert!(cases.iter().any(|case| {
            (case.evaluation.diagnostics.iter()).any(|entry| entry.severity == severity)
        }));
        assert!(elements.iter().any(|element| {
            (element.diagnostics.iter()).any(|entry| entry.severity == severity)
        }));
    }
    // Missing inputs, required and not required.
    let missing = || elements.iter().flat_map(|element| element.missing.iter());
    assert!(missing().any(|input| input.required));
    assert!(missing().any(|input| !input.required));
    // Every kind of entry of the basis record; entries of the software and
    // of the user; notes current and stale; orphan notes.
    let entries = || cases.iter().flat_map(|case| case.evaluation.basis.iter());
    for kind in [
        BasisKind::Choice,
        BasisKind::OperatingConfigurations,
        BasisKind::SoftwareAssumption,
        BasisKind::InputSelection,
        BasisKind::UserAssumption,
        BasisKind::ElectedOption,
        BasisKind::ElementOverride,
        BasisKind::Exclusion,
    ] {
        assert!(entries().any(|entry| entry.kind == kind), "{kind:?}");
    }
    for source in [BasisSource::SoftwareDefault, BasisSource::UserSelected] {
        assert!(entries().any(|entry| entry.source == source));
        assert!(entries().any(|entry| {
            entry.kind == BasisKind::OperatingConfigurations && entry.source == source
        }));
    }
    assert!(entries().any(|entry| entry.extends_table1));
    assert!(entries().any(|entry| entry.note.as_ref().is_some_and(|note| note.current)));
    assert!(entries().any(|entry| entry.note.as_ref().is_some_and(|note| !note.current)));
    assert!(cases
        .iter()
        .any(|case| case.evaluation.orphan_notes.len() > 1));
    // Configurations: a dependence, a state that is not evaluated, a Real
    // Power entered by the user.
    let groups = || (cases.iter()).flat_map(|case| case.evaluation.configurations.groups.iter());
    assert!(cases
        .iter()
        .any(|case| !case.evaluation.configurations.dependences.is_empty()));
    assert!(groups().any(|group| group.states.iter().any(|state| !state.evaluated)));
    assert!(groups().any(|group| {
        (group.states.iter()).any(|state| state.real_power.iter().any(|power| power.entered))
    }));
    // Both kinds of plot data, of an element and of a device.
    assert!(elements.iter().any(|element| element.rx_plot.is_some()));
    assert!(elements.iter().any(|element| element.tcc_plot.is_some()));
    assert!(cases
        .iter()
        .all(|case| { (case.evaluation.devices.iter()).any(|device| device.tcc_plot.is_some()) }));
    // Every kind of plant, and a synchronous, an asynchronous and a
    // reactive unit behind an element.
    let kinds: Vec<String> = (cases.iter())
        .map(|case| {
            let generation = case.evaluation.elements[0].generation.as_ref().unwrap();
            format!("{:?}", generation.generation_type)
        })
        .collect();
    assert_eq!(
        kinds,
        ["Synchronous", "Synchronous", "Asynchronous", "Hybrid"]
    );
    assert!(cases[1].evaluation.elements[0].configurations.len() > 2);
    // The texts that stand in one place are unique, so that a count of
    // one in a document means one place.
    for case in &cases {
        let mut seen = BTreeMap::new();
        for leaf in leaves(&serde_json::to_value(&case.evaluation).unwrap()) {
            if leaf.text.ends_with(']') && leaf.text.contains(" [") {
                *seen.entry(leaf.text).or_insert(0) += 1;
            }
        }
        assert!(seen.len() > 100, "{}: {}", case.name, seen.len());
        let repeated: Vec<_> = (seen.iter())
            .filter(|(_, times)| **times > 1)
            .map(|(text, _)| text.as_str())
            // A note that is current was written for the present state,
            // an input that two elements used has one reference, and the
            // missing inputs of an option are among those of its element.
            .filter(|text| {
                !text.starts_with("State of the entry")
                    && !text.starts_with("Reference of the entered Real Power")
                    && !text.starts_with("What is expected there")
                    && !text.starts_with("What is missing")
            })
            .collect();
        assert!(repeated.is_empty(), "{}: {repeated:?}", case.name);
    }
}

// ---------------------------------------------------------------------------
// Reading a document
// ---------------------------------------------------------------------------

/// A text of a JSON value: the keys on the way to it, the positions in
/// the lists on the way to it, and the text.
struct Leaf {
    keys: String,
    at: Vec<usize>,
    text: String,
}

/// Every text and every whole number of a JSON value.
fn leaves(value: &Value) -> Vec<Leaf> {
    fn walk(value: &Value, keys: &mut Vec<String>, at: &mut Vec<usize>, out: &mut Vec<Leaf>) {
        match value {
            Value::String(text) => out.push(Leaf {
                keys: keys.join("."),
                at: at.clone(),
                text: text.clone(),
            }),
            Value::Number(number) if number.is_u64() => out.push(Leaf {
                keys: format!("{}#", keys.join(".")),
                at: at.clone(),
                text: number.to_string(),
            }),
            Value::Array(items) => {
                for (position, item) in items.iter().enumerate() {
                    at.push(position);
                    walk(item, keys, at, out);
                    at.pop();
                }
            }
            Value::Object(fields) => {
                for (key, field) in fields {
                    keys.push(key.clone());
                    walk(field, keys, at, out);
                    keys.pop();
                }
            }
            _ => {}
        }
    }
    let mut out = Vec::new();
    walk(value, &mut Vec::new(), &mut Vec::new(), &mut out);
    out
}

/// Every text of a document, in one string: each text between two marks
/// that no text holds.
fn printed_texts(model: &ReportModel) -> String {
    let mut all = String::from("\u{0}");
    for leaf in leaves(&serde_json::to_value(model).unwrap()) {
        if !leaf.keys.ends_with('#') {
            all.push_str(&leaf.text);
            all.push('\u{0}');
        }
    }
    all
}

fn section<'a>(model: &'a ReportModel, id: &str) -> &'a ReportSection {
    (model.sections.iter())
        .find(|section| section.id == id)
        .unwrap_or_else(|| panic!("no section {id}"))
}

/// The rows of every table of a section with this caption.
fn rows<'a>(section: &'a ReportSection, caption: &str) -> Vec<&'a Vec<String>> {
    (section.blocks.iter())
        .filter_map(|block| match block {
            ReportBlock::Table {
                caption: found,
                rows,
                ..
            } if found == caption => Some(rows.iter()),
            _ => None,
        })
        .flatten()
        .collect()
}

/// The cells under one column title in every table of a section with this
/// caption.
fn column<'a>(section: &'a ReportSection, caption: &str, title: &str) -> Vec<&'a str> {
    (section.blocks.iter())
        .filter_map(|block| match block {
            ReportBlock::Table {
                caption: found,
                columns,
                rows,
            } if found == caption => {
                let at = (columns.iter())
                    .position(|column| column == title)
                    .unwrap_or_else(|| panic!("{caption} has no column {title}"));
                Some(rows.iter().map(move |row| row[at].as_str()))
            }
            _ => None,
        })
        .flatten()
        .collect()
}

/// Every label and value of the `fields` blocks of a section.
fn field_rows(section: &ReportSection) -> Vec<&ReportField> {
    (section.blocks.iter())
        .filter_map(|block| match block {
            ReportBlock::Fields { rows } => Some(rows.iter()),
            _ => None,
        })
        .flatten()
        .collect()
}

/// The value under a label in the `fields` blocks of a section.
fn value<'a>(section: &'a ReportSection, label: &str) -> Option<&'a str> {
    (field_rows(section).into_iter())
        .find(|row| row.label == label)
        .map(|row| row.value.as_str())
}

fn notices(section: &ReportSection) -> Vec<(Severity, &str)> {
    (section.blocks.iter())
        .filter_map(|block| match block {
            ReportBlock::Notice { severity, text } => Some((*severity, text.as_str())),
            _ => None,
        })
        .collect()
}

fn paragraphs(section: &ReportSection) -> Vec<&str> {
    (section.blocks.iter())
        .filter_map(|block| match block {
            ReportBlock::Paragraph { text } => Some(text.as_str()),
            _ => None,
        })
        .collect()
}

// ---------------------------------------------------------------------------
// Every fact, where the table puts it
// ---------------------------------------------------------------------------

/// How often the content table of architecture 21.1 places a text of an
/// evaluation in the report.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Placed {
    /// Exactly this often.
    Times(usize),
    /// A name: wherever what it names is shown, at least once.
    AtLeastOnce,
    /// No text of its own in the report: an id, an address, an enumerated
    /// value (printed by a text of the rules or by its name), plot data.
    NotCounted,
}

/// Where the report has no text for a part of an evaluation, and why.
const NOT_PRINTED_PARTS: &[&str] = &[
    // Addresses of inputs for the interface (architecture 19).
    "at", "related", // Plot data: carried whole in a plot block and drawn (17.5).
    "rxPlot", "tccPlot", // Roll-ups of the diagram for the interface (17.2).
    "nodes",
    // The echo of the choices as entered: the option in effect is in the
    // entries of group 1 (result contract, `Evaluation.study`).
    "study", // Whole numbers: the headline has a test of its own.
    "summary",
];

/// Keys that hold an id of the contract.
const IDS: &[&str] = &[
    "id",
    "deviceId",
    "elementId",
    "nodeId",
    "inputId",
    "configurationId",
    "governingConfigurationId",
    "comparedSetting",
    "key",
    "cutDeviceIds",
    "behindNodeIds",
    "gridNodeIds",
    "relayLocationNodeIds",
    "zoneUnitIds",
    "elementIds",
    "inServiceBehind",
    "inServiceThroughTransformer",
    "ratioTransformerIds",
    "appliesTo",
    "basis",
    "neededBy",
    "optionsMet",
    "option",
    "governingOption",
    "electedOption",
    "pair",
    "relaySidePort",
    "gridSidePort",
    "symbol",
];

/// Keys that hold an enumerated value.
const ENUMERATED: &[&str] = &[
    "status",
    "statusCode",
    "severity",
    "code",
    "kind",
    "function",
    "direction",
    "application",
    "role",
    "source",
    "origin",
    "effect",
    "unit",
    "check",
    "exclusion",
    "field",
    "measurement",
    "generationType",
    "locationClass",
    "split",
    "simulationLocation",
    "nominalSource",
    "method",
    "deciding",
    "orientation",
    "governingBasis",
    "deviceKind",
    "statementType",
    "functions",
    "availability",
    "notSupported",
    "errors",
];

/// Keys that hold a name, a date or a version: shown wherever what they
/// name is shown.
const NAMES: &[&str] = &[
    "name",
    "deviceName",
    "elementLabel",
    "functionText",
    "settingGroup",
    "configurationName",
    "nodeName",
    "sourceName",
    "by",
    "date",
    "quantity",
    "standard",
    "engineVersion",
    "inputFingerprint",
];

/// Whether the statement of an entry is printed in full with every
/// element it applies to (architecture 21.1, rule 3 of the basis of the
/// study).
fn in_full(entry: &prc025_engine::result::BasisEntry) -> bool {
    entry.extends_table1
        || (entry.kind == BasisKind::OperatingConfigurations
            && entry.source == BasisSource::UserSelected)
}

/// Whether the status the tool determines without the override stands
/// beside the status text in the summary (architecture 21.1, status
/// texts, rule 2).
fn beside_the_status(element: &ElementResult) -> bool {
    element
        .override_result
        .as_ref()
        .is_some_and(|over| match (element.status, over.kind) {
            (Status::NotApplicable, OverrideKind::NotSubject) => true,
            (Status::EntityEvaluated, OverrideKind::OwnEvaluation) => true,
            (Status::NotApplicable | Status::Excluded, OverrideKind::Calculation) => {
                over.without_override.status != element.status
            }
            _ => false,
        })
}

/// The content table of architecture 21.1, read for one text of an
/// evaluation.
fn placed(evaluation: &Evaluation, leaf: &Leaf) -> Placed {
    let keys = leaf.keys.as_str();
    let last = keys.rsplit('.').next().unwrap_or(keys);
    if keys.ends_with('#')
        || keys.split('.').any(|key| NOT_PRINTED_PARTS.contains(&key))
        || IDS.contains(&last)
        || ENUMERATED.contains(&last)
    {
        return Placed::NotCounted;
    }
    let names = |key: &String| {
        let elements = (evaluation.elements.iter())
            .filter(|element| element.basis.contains(key))
            .count();
        let options = (evaluation.elements.iter())
            .flat_map(|element| element.options.iter())
            .filter(|option| option.basis.contains(key))
            .count();
        (elements, options)
    };
    let stale = |entry: &prc025_engine::result::BasisEntry| {
        usize::from(entry.note.as_ref().is_some_and(|note| !note.current))
    };
    match keys {
        // The title of an entry: in its group, with every element and
        // every option that names it, and with a stale note in group 8.
        "basis.title" => {
            let entry = &evaluation.basis[leaf.at[0]];
            let (elements, options) = names(&entry.key);
            Placed::Times(1 + elements + options + stale(entry))
        }
        // The statement: in its group, and in full with every element of
        // an entry that extends Table 1 or of `configurations` as selected
        // by the user.
        "basis.statement" => {
            let entry = &evaluation.basis[leaf.at[0]];
            let pages = if in_full(entry) {
                names(&entry.key).0
            } else {
                0
            };
            Placed::Times(1 + pages)
        }
        // The present state: in its group, and beside a stale note.
        "basis.state" => Placed::Times(1 + stale(&evaluation.basis[leaf.at[0]])),
        // A note: with its entry, and a stale one in group 8 as well, each
        // time with what it was written for. A current note was written
        // for the present state, which is printed as the state.
        "basis.note.text" => Placed::Times(1 + stale(&evaluation.basis[leaf.at[0]])),
        "basis.note.writtenFor" => Placed::Times(2 * stale(&evaluation.basis[leaf.at[0]])),
        // The way forward of a reason is for the interface (16.3).
        "elements.notSupported.wayForward" => Placed::Times(0),
        // The missing inputs of an option are among those of its element
        // and are printed there.
        "elements.options.missing.expects" | "elements.options.missing.description" => {
            Placed::Times(0)
        }
        // An entered field: in the two columns; the application also with
        // the location (content table, "Per element").
        "elements.overrideResult.fields.entered" => {
            let element = &evaluation.elements[leaf.at[0]];
            let field =
                (element.override_result.as_ref()).map(|over| over.fields[leaf.at[1]].field);
            Placed::Times(1 + usize::from(field == Some(OverrideField::Application)))
        }
        // The margin of the run without the override: with the element,
        // in group 6, and in the summary beside the four status texts of
        // rule 2.
        "elements.overrideResult.withoutOverride.marginPercent.text" => {
            let element = &evaluation.elements[leaf.at[0]];
            Placed::Times(2 + usize::from(beside_the_status(element)))
        }
        // The margin of an option: with the option, and in the summary
        // for the option that governs.
        "elements.options.marginPercent.text" => {
            let option = &evaluation.elements[leaf.at[0]].options[leaf.at[1]];
            Placed::Times(1 + usize::from(option.governing))
        }
        _ if NAMES.contains(&last) => Placed::AtLeastOnce,
        _ => Placed::Times(1),
    }
}

/// The section of the report in which the content table of architecture
/// 21.1 places a text of an evaluation: the part of the table that names
/// its source.
fn part_of(evaluation: &Evaluation, leaf: &Leaf) -> String {
    let keys = leaf.keys.as_str();
    let part = keys.split('.').next().unwrap_or(keys);
    let under = |prefix: &str| keys.starts_with(prefix);
    match part {
        "projectInfo" => "identification",
        "devices" => "summary",
        "configurations" => "basis-operating-configurations",
        "orphanNotes" => "basis-stale-and-orphan-notes",
        "diagnostics" => "diagnostics-of-the-study",
        // The basis record: by the kind of the entry (architecture 22.5).
        "basis" => match evaluation.basis[leaf.at[0]].kind {
            BasisKind::Choice => "basis-compliance-choices",
            BasisKind::OperatingConfigurations => "basis-operating-configurations",
            BasisKind::SoftwareAssumption => "basis-assumptions-of-the-software",
            BasisKind::InputSelection => "basis-selections-through-inputs",
            BasisKind::UserAssumption => "basis-assumptions-of-the-user",
            BasisKind::ElectedOption | BasisKind::ElementOverride | BasisKind::Exclusion => {
                "basis-determinations-per-element"
            }
        },
        // Of an element: the reasons in group 7, the claim under
        // "Exclusions", diagnostics and missing inputs in their sections,
        // and everything else on the page of the element.
        "elements" if under("elements.notSupported.") => "basis-elements-not-supported",
        "elements" if under("elements.exclusion.") => "exclusions",
        "elements" if under("elements.diagnostics.") => "diagnostics-of-the-elements",
        "elements" if under("elements.missing.") => "missing-inputs",
        "elements" => {
            return format!("element-{}", evaluation.elements[leaf.at[0]].element_id);
        }
        other => panic!("the content table has no part for {other}"),
    }
    .to_string()
}

/// Architecture 21.1, content table: the report holds every fact of an
/// evaluation where the table puts it, and as often as the table puts it.
///
/// Fails when a text of an evaluation is missing from the report (an
/// input, a reason, a statement, a quantity of an option in a
/// configuration, a diagnostic, a missing input), when it stands in
/// another part than the one the table names for it (a claim on the page
/// of its element in place of "Exclusions", a reason of group 7 among the
/// diagnostics), when one is printed a second time where the table does
/// not place it, when the way forward of a "not supported" reason is
/// printed, and when a name or a date of the evaluation is printed
/// nowhere.
#[test]
fn every_fact_of_an_evaluation_stands_where_the_table_puts_it() {
    for case in cases() {
        let model = report(&case);
        let printed = printed_texts(&model);
        let parts: BTreeMap<&str, String> = (model.sections.iter())
            .map(|section| {
                let texts: Vec<String> = leaves(&serde_json::to_value(section).unwrap())
                    .into_iter()
                    .map(|leaf| leaf.text)
                    .collect();
                (section.id.as_str(), texts.join("\u{0}"))
            })
            .collect();
        let mut expected: BTreeMap<String, (usize, bool, String)> = BTreeMap::new();
        for leaf in leaves(&serde_json::to_value(&case.evaluation).unwrap()) {
            if leaf.text.trim().is_empty() {
                continue;
            }
            let entry = (expected.entry(leaf.text.clone())).or_insert((0, true, leaf.keys.clone()));
            match placed(&case.evaluation, &leaf) {
                Placed::Times(0) => {}
                Placed::Times(times) => {
                    entry.0 += times;
                    let part = part_of(&case.evaluation, &leaf);
                    assert!(
                        parts
                            .get(part.as_str())
                            .is_some_and(|texts| texts.contains(&leaf.text)),
                        "{}: {} `{}` is not in the part {part}",
                        case.name,
                        leaf.keys,
                        leaf.text
                    );
                }
                Placed::AtLeastOnce => {
                    assert!(
                        printed.contains(&leaf.text),
                        "{}: {} `{}` is not printed",
                        case.name,
                        leaf.keys,
                        leaf.text
                    );
                    entry.1 = false;
                }
                Placed::NotCounted => entry.1 = false,
            }
        }
        let mut counted = 0;
        for (text, (times, exact, keys)) in &expected {
            if !exact {
                continue;
            }
            counted += 1;
            assert_eq!(
                printed.matches(text.as_str()).count(),
                *times,
                "{}: {keys} `{text}`",
                case.name
            );
        }
        // The walk is not empty: hundreds of texts are held to their count.
        assert!(counted > 200, "{}: {counted}", case.name);
    }
}

/// The enumerated values and the whole numbers of an evaluation that
/// bear on a verdict are printed, by the text the rules give or by the
/// name of the contract (architecture 17.4, item 1; 21.1).
///
/// Fails when the application, the class of the location, the state of an
/// option, the kind of an override, the row of the table of applications,
/// the number of units of a resource, the iterations of a voltage, the
/// precision rank or the number of an exclusion is not on the page of its
/// element or in its section.
#[test]
fn enumerated_values_and_whole_numbers_are_printed_as_the_contract_writes_them() {
    let case = multi_unit_plant();
    let model = report(&case);
    let page = section(&model, "element-code-meets-option");
    assert_eq!(value(page, "Application"), Some("gsuSync"));
    assert_eq!(value(page, "Class of the location"), Some("generatorSide"));
    assert_eq!(value(page, "Type of generation"), Some("synchronous"));
    assert_eq!(value(page, "Outcome of the cut"), Some("split"));
    assert_eq!(value(page, "Why the option governs"), Some("largestMargin"));
    assert_eq!(value(page, "Status code"), Some("meets-option"));
    assert_eq!(value(page, "Iterations"), Some("3"));
    assert_eq!(
        value(
            page,
            "Row of the table of applications that decided (design rules, section 6)"
        ),
        Some("7")
    );
    let options = rows(page, "Options");
    assert_eq!(options.len(), 2);
    assert_eq!(options[0][..3], ["1a", "2", "available"]);
    assert_eq!(options[0][4], "governing");
    assert_eq!(options[0][6], "met");
    assert_eq!(options[1][4], "");
    assert_eq!(options[1][6], "not met");

    let missing = section(&model, "element-code-inputs-missing");
    let states: Vec<&str> = (rows(missing, "Options").iter())
        .map(|row| row[2].as_str())
        .collect();
    assert_eq!(states, ["missingInputs", "invalidInputs", "notAvailable"]);

    let by_override = section(&model, "element-by-override");
    assert_eq!(
        value(by_override, "Kind of the override"),
        Some("calculation")
    );
    assert_eq!(
        value(by_override, "Mark"),
        Some("extends Table 1"),
        "the mark stands on the page of the element"
    );
    let fields: Vec<&str> = (rows(by_override, "Determination of the user").iter())
        .map(|row| row[0].as_str())
        .collect();
    assert_eq!(
        fields,
        ["application", "option", "unitsBehind", "load", "voltageKv"]
    );
    let statement = section(&model, "element-code-not-subject-by-statement");
    assert_eq!(value(statement, "Kind of the override"), Some("notSubject"));
    assert_eq!(
        value(statement, "Statement of the user"),
        Some("transmissionLine")
    );

    let hybrid = report(&hybrid_plant());
    let pair = section(&hybrid, "element-e51h");
    let resources = rows(pair, "Asynchronous resources: ratings");
    assert_eq!(resources[0][2], "48");
    assert_eq!(
        value(pair, "Reactive devices"),
        Some("part of the criterion")
    );
    // A pair of options has its two rows of Table 1, the synchronous first.
    let table_1: Vec<(&str, &str)> = (rows(pair, "Rows of Table 1 applied").iter())
        .map(|row| (row[0].as_str(), row[1].as_str()))
        .collect();
    assert_eq!(table_1, [("7a+10", "7a"), ("7a+10", "10")]);

    let exclusions = section(&model, "exclusions");
    let numbers: Vec<&str> = (field_rows(exclusions).into_iter())
        .filter(|row| row.label == "Exclusion")
        .map(|row| row.value.as_str())
        .collect();
    assert_eq!(numbers, ["1", "2", "3", "4", "5", "6", "7", "8", "2", "1"]);
}

// ---------------------------------------------------------------------------
// Every text of a document has its source
// ---------------------------------------------------------------------------

/// A Rust source without its comments, and its string literals apart.
fn code_and_literals(source: &str) -> (String, Vec<String>) {
    let mut code = String::new();
    let mut literals = Vec::new();
    let mut chars = source.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '/' && chars.peek() == Some(&'/') {
            for c in chars.by_ref() {
                if c == '\n' {
                    break;
                }
            }
            code.push('\n');
        } else if c == '"' {
            let mut literal = String::new();
            while let Some(c) = chars.next() {
                match c {
                    '"' => break,
                    '\\' => literal.extend(chars.next()),
                    c => literal.push(c),
                }
            }
            literals.push(literal);
            code.push_str("\"\"");
        } else {
            code.push(c);
        }
    }
    (code, literals)
}

/// The part of a source file of the crate that is not a test.
fn source(file: &str) -> String {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join(file);
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let end = ["\n#[cfg(test)]", "\n#[cfg(all(test"]
        .iter()
        .filter_map(|mark| text.find(mark))
        .min();
    text[..end.unwrap_or(text.len())].to_string()
}

/// The source files of the crate, by name.
fn source_files() -> Vec<String> {
    let directory = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut files: Vec<String> = std::fs::read_dir(directory)
        .unwrap()
        .filter_map(|entry| entry.unwrap().file_name().into_string().ok())
        .filter(|name| name.ends_with(".rs"))
        .collect();
    files.sort();
    files
}

/// A format string without its placeholders: the pieces of fixed text.
fn pieces(literal: &str) -> Vec<String> {
    let mut pieces = vec![String::new()];
    let mut inside = false;
    for c in literal.chars() {
        match c {
            '{' => {
                inside = true;
                pieces.push(String::new());
            }
            '}' => inside = false,
            c if !inside => pieces.last_mut().unwrap().push(c),
            _ => {}
        }
    }
    pieces.retain(|piece| !piece.is_empty());
    pieces
}

/// The fixed texts of the crate: every string of `texts.rs`.
fn fixed_texts() -> Vec<String> {
    let (_, literals) = code_and_literals(&source("texts.rs"));
    literals
        .iter()
        .flat_map(|literal| pieces(literal))
        .collect()
}

/// Whether a text is made of these sources, one after the other, with
/// nothing between them.
fn made_of(text: &str, sources: &BTreeMap<u8, Vec<&str>>) -> bool {
    let mut reached = vec![false; text.len() + 1];
    reached[0] = true;
    for start in 0..text.len() {
        if !reached[start] {
            continue;
        }
        let Some(candidates) = sources.get(&text.as_bytes()[start]) else {
            continue;
        };
        for candidate in candidates {
            if text[start..].starts_with(candidate) {
                reached[start + candidate.len()] = true;
            }
        }
    }
    reached[text.len()]
}

/// The texts a document of a case may be made of: those of the
/// evaluation (its whole numbers among them), of the catalogue, the names
/// of the nodes of the project, the name and the date of the confirmation
/// record, the version of the report and the fixed texts of the crate.
fn sources_of(case: &Case, fixed: &[String], catalogue: &[String]) -> BTreeSet<String> {
    let mut texts: BTreeSet<String> = fixed.iter().chain(catalogue).cloned().collect();
    texts.extend(
        leaves(&serde_json::to_value(&case.evaluation).unwrap())
            .into_iter()
            .map(|leaf| leaf.text),
    );
    texts.extend(case.project.nodes.iter().map(|node| node.name.clone()));
    if let Some(confirmation) = &case.project.confirmation {
        texts.extend([confirmation.by.clone(), confirmation.date.clone()]);
    }
    texts.insert(crate::version().to_string());
    texts.remove("");
    texts
}

/// The texts of a document that are none of these sources and not made
/// of them one after the other, and the number of texts read.
fn without_a_source(model: &ReportModel, texts: &BTreeSet<String>) -> (usize, Vec<String>) {
    let mut by_first_byte: BTreeMap<u8, Vec<&str>> = BTreeMap::new();
    for text in texts {
        by_first_byte
            .entry(text.as_bytes()[0])
            .or_default()
            .push(text);
    }
    let printed: BTreeSet<(String, String)> = leaves(&serde_json::to_value(model).unwrap())
        .into_iter()
        // The kinds of sections and blocks are the structure of the model
        // and no text of a page; plot data and steps are carried whole.
        .filter(|leaf| {
            let last = leaf.keys.rsplit('.').next().unwrap_or_default();
            !leaf.keys.ends_with('#') && !["kind", "type", "severity"].contains(&last)
        })
        .map(|leaf| (leaf.text, leaf.keys))
        .collect();
    let missing = (printed.iter())
        .filter(|(text, _)| !texts.contains(text) && !made_of(text, &by_first_byte))
        .map(|(text, keys)| format!("`{text}` ({keys})"))
        .collect();
    (printed.len(), missing)
}

/// The texts of the catalogue.
fn catalogue_texts() -> Vec<String> {
    (leaves(&serde_json::to_value(catalog()).unwrap()).into_iter())
        .filter(|leaf| !leaf.keys.ends_with('#'))
        .map(|leaf| leaf.text)
        .collect()
}

/// Architecture 21.1, item 2: a document holds texts of the evaluation,
/// the fixed texts of the rules and of the catalogue, the name and the
/// date of the confirmation record, and nothing else.
///
/// Fails when a text of a document is not a text of the evaluation, of
/// the catalogue, of the project (a name of a node, the confirmation) or a
/// fixed text of `texts.rs`, or such texts one after the other: a
/// sentence worded in a builder, a number that the evaluation does not
/// hold, a label that is not in the list of fixed texts.
#[test]
fn every_text_of_a_document_has_its_source() {
    let fixed = fixed_texts();
    let catalogue = catalogue_texts();
    for case in cases() {
        let texts = sources_of(&case, &fixed, &catalogue);
        for model in [report(&case), recommendations(&case)] {
            let (read, missing) = without_a_source(&model, &texts);
            assert!(
                missing.is_empty(),
                "{}, {}: no source for {missing:?}",
                case.name,
                model.title
            );
            // The walk is not empty: the shortest document of the tests,
            // "Recommendations" without an entry, has some twenty texts.
            assert!(read > 15, "{}: {read}", case.name);
        }
    }
    // The check is not empty: a word of no source is found.
    let sources = BTreeMap::from([(b'C', vec!["Compliant"]), (b',', vec![", "])]);
    assert!(made_of("Compliant, Compliant", &sources));
    assert!(!made_of("Compliant, fully", &sources));
    assert!(!made_of("Compliant 2", &sources));
    let mut model = report(&single_synchronous_unit());
    model.sections[0].title = "Fully compliant".to_string();
    let texts = sources_of(&single_synchronous_unit(), &fixed, &catalogue);
    assert_eq!(
        without_a_source(&model, &texts).1,
        ["`Fully compliant` (sections.title)"]
    );
}

/// The cases of the engine (`crates/engine/tests/fixtures/cases`): the
/// projects the engine is tested with, each read and evaluated through
/// the public functions of the engine and its plant information
/// confirmed.
fn cases_of_the_engine() -> Vec<Case> {
    let directory =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../engine/tests/fixtures/cases");
    let mut files: Vec<std::path::PathBuf> = std::fs::read_dir(&directory)
        .unwrap_or_else(|e| panic!("{}: {e}", directory.display()))
        .map(|entry| entry.unwrap().path())
        .filter(|path| {
            path.extension()
                .is_some_and(|extension| extension == "json")
        })
        .collect();
    files.sort();
    (files.iter())
        .map(|path| {
            let name = path.file_stem().unwrap().to_string_lossy().into_owned();
            let text = std::fs::read_to_string(path).unwrap();
            let case: Value = serde_json::from_str(&text).unwrap();
            let mut project = prc025_engine::parse_project(&case["project"].to_string())
                .unwrap_or_else(|e| panic!("{name}: {e}"));
            let evaluation = evaluate(&project);
            project.confirmation = Some(prc025_engine::model::Confirmation {
                by: "C. Confirmer".to_string(),
                date: "2026-12-21".to_string(),
                fingerprint: evaluation.input_fingerprint.clone(),
                engine_version: evaluation.engine_version.clone(),
                states: Vec::new(),
            });
            Case {
                name: Box::leak(name.into_boxed_str()),
                project,
                evaluation,
            }
        })
        .collect()
}

/// The evaluations that the engine itself returns give both documents,
/// with every part, every text of the evaluation and no text without a
/// source (architecture 21.1 and 21.4). The evaluations of `samples` are
/// built by hand; these show that the report reads what the engine
/// writes.
///
/// Fails when a builder refuses or panics on an evaluation of the engine,
/// when a part of the report is missing or out of its order, when a text
/// of such an evaluation that the content table places is printed
/// nowhere, when a text of a document has no source, when an element
/// that is non-compliant has no entry in "Recommendations" or another
/// element has one, and when the cases no longer hold elements of several
/// statuses, overrides and exclusions.
#[test]
fn evaluations_of_the_engine_give_both_documents() {
    let fixed = fixed_texts();
    let catalogue = catalogue_texts();
    let cases = cases_of_the_engine();
    let mut statuses = BTreeSet::new();
    let (mut elements, mut overrides, mut exclusions, mut entries) = (0, 0, 0, 0);
    for case in &cases {
        let evaluation = &case.evaluation;
        let model = report(case);
        well_formed(&model, evaluation);
        in_the_order_of_the_table(&model, evaluation, false);
        let printed = printed_texts(&model);
        for leaf in leaves(&serde_json::to_value(evaluation).unwrap()) {
            let placed = placed(evaluation, &leaf);
            if leaf.text.trim().is_empty()
                || placed == Placed::NotCounted
                || placed == Placed::Times(0)
            {
                continue;
            }
            assert!(
                printed.contains(leaf.text.trim()),
                "{}: {} `{}` is not printed",
                case.name,
                leaf.keys,
                leaf.text
            );
        }
        let texts = sources_of(case, &fixed, &catalogue);
        let document = recommendations(case);
        well_formed(&document, evaluation);
        for model in [&model, &document] {
            let (_, missing) = without_a_source(model, &texts);
            assert!(
                missing.is_empty(),
                "{}, {}: no source for {missing:?}",
                case.name,
                model.title
            );
        }
        let non_compliant: Vec<&str> = (evaluation.elements.iter())
            .filter(|element| element.enabled && element.status == Status::NonCompliant)
            .map(|element| element.element_id.as_str())
            .collect();
        let with_an_entry: Vec<&str> = (document.sections.iter())
            .filter_map(|section| section.element_id.as_deref())
            .collect();
        assert_eq!(with_an_entry, non_compliant, "{}", case.name);
        entries += non_compliant.len();
        for element in &evaluation.elements {
            elements += 1;
            statuses.insert(format!("{:?}", element.status));
            overrides += usize::from(element.override_result.is_some());
            exclusions += usize::from(element.exclusion.is_some());
        }
    }
    // The cases are there. What they hold of elements is counted so that
    // a reader of a failure sees what was read; the engine of this
    // revision evaluates no element, and the check then covers the basis
    // record, the configurations and the diagnostics.
    assert!(cases.len() > 20, "{} cases", cases.len());
    let entries_of_the_record: usize = (cases.iter()).map(|case| case.evaluation.basis.len()).sum();
    assert!(
        entries_of_the_record > 1000,
        "{entries_of_the_record} entries, {elements} elements, {statuses:?}, \
         {overrides} overrides, {exclusions} exclusions, {entries} entries of Recommendations"
    );
}

/// What the engine writes for an assumption of the user without an
/// author and for notes of the user is printed as the rules say
/// (architecture 21.1, groups 1, 5 and 8; 22.4): the project is evaluated
/// by the engine, not built by hand, so that the report reads the record
/// and the diagnostic as the engine writes them.
///
/// Fails when the engine's diagnostic for an incomplete assumption no
/// longer marks the assumption in the report, when a complete assumption
/// is marked, when a note written for the present state of a choice is
/// not printed under "User's wording", when a note written for another
/// state is printed as current or is missing from group 8, and when a
/// note for an entry that is not in the record is not printed as an
/// orphan.
#[test]
fn the_record_of_the_engine_is_printed_as_the_engine_writes_it() {
    use prc025_engine::model::{BasisNote, Confirmation, UserAssumption};

    let mut project = new_project();
    let choices: Vec<(String, String, String)> = (evaluate(&project).basis.iter())
        .filter(|entry| entry.kind == BasisKind::Choice)
        .map(|entry| (entry.key.clone(), entry.title.clone(), entry.state.clone()))
        .collect();
    let (current, stale) = (&choices[0], &choices[1]);
    let assumption = |id: &str, by: &str| UserAssumption {
        id: id.to_string(),
        title: format!("Assumption {id}"),
        statement: format!("Statement of the assumption {id}."),
        applies_to: Vec::new(),
        reference: format!("Reference {id}"),
        by: by.to_string(),
        date: "2026-01-15".to_string(),
    };
    // The id of the complete assumption begins the id of the incomplete
    // one: the mark belongs to the assumption the diagnostic names.
    project.assumptions = vec![assumption("ua-1", "B. Author"), assumption("ua-10", "")];
    let note = |entry: &str, text: &str, written_for: &str| BasisNote {
        entry: entry.to_string(),
        text: text.to_string(),
        written_for: written_for.to_string(),
        by: "B. Author".to_string(),
        date: "2026-02-01".to_string(),
    };
    project.basis_notes = vec![
        note(&current.0, "Wording for the present state.", &current.2),
        note(
            &stale.0,
            "Wording for an earlier state.",
            "an earlier state",
        ),
        note(
            "assumption:not-in-the-record",
            "Wording without an entry.",
            "a state",
        ),
    ];
    let evaluation = evaluate(&project);
    project.confirmation = Some(Confirmation {
        by: "C. Confirmer".to_string(),
        date: "2026-12-21".to_string(),
        fingerprint: evaluation.input_fingerprint.clone(),
        engine_version: evaluation.engine_version.clone(),
        states: Vec::new(),
    });
    let case = Case {
        name: "record of the engine",
        project,
        evaluation,
    };
    let model = report(&case);
    well_formed(&model, &case.evaluation);
    let blocks_of = |id: &str| -> Vec<Vec<(String, String)>> {
        (section(&model, id).blocks.iter())
            .filter_map(|block| match block {
                ReportBlock::Fields { rows } => Some(
                    (rows.iter())
                        .map(|row| (row.label.clone(), row.value.clone()))
                        .collect(),
                ),
                _ => None,
            })
            .collect()
    };
    let of = |rows: &[(String, String)], label: &str| -> Option<String> {
        (rows.iter())
            .find(|(found, _)| found == label)
            .map(|(_, value)| value.clone())
    };
    // Group 5: the second assumption has no author.
    let assumptions = blocks_of("basis-assumptions-of-the-user");
    assert_eq!(assumptions.len(), 2);
    assert_eq!(of(&assumptions[0], "Mark"), None);
    assert_eq!(of(&assumptions[1], "Mark").as_deref(), Some("incomplete"));
    assert_eq!(
        of(&assumptions[0], "Statement").as_deref(),
        Some("Statement of the assumption ua-1.")
    );
    assert_eq!(of(&assumptions[0], "Author").as_deref(), Some("B. Author"));
    assert_eq!(
        of(&assumptions[0], "Set by").as_deref(),
        Some("selected by the user")
    );
    assert_eq!(
        of(&assumptions[0], "Origin").as_deref(),
        Some("choice of the user")
    );
    // Group 1: the two notes with their choices.
    let choices = blocks_of("basis-compliance-choices");
    let with = |title: &str| {
        (choices.iter())
            .find(|rows| of(rows, "Entry").as_deref() == Some(title))
            .unwrap_or_else(|| panic!("no choice {title}"))
    };
    assert_eq!(
        of(with(&current.1), "User's wording").as_deref(),
        Some("Wording for the present state.")
    );
    assert_eq!(of(with(&stale.1), "User's wording"), None);
    assert_eq!(
        of(
            with(&stale.1),
            "User's wording, written for: an earlier state"
        )
        .as_deref(),
        Some("Wording for an earlier state.")
    );
    // Group 8: the stale note with the present state, and the orphan.
    let notes = blocks_of("basis-stale-and-orphan-notes");
    assert_eq!(notes.len(), 2);
    assert_eq!(of(&notes[0], "Entry"), Some(stale.1.clone()));
    assert_eq!(
        of(&notes[0], "Present state of the entry"),
        Some(stale.2.clone())
    );
    assert_eq!(
        of(&notes[1], "Entry no longer in effect").as_deref(),
        Some("assumption:not-in-the-record")
    );
    assert_eq!(
        of(&notes[1], "User's wording").as_deref(),
        Some("Wording without an entry.")
    );
    // The diagnostics of the engine on the two are in their section.
    let diagnostics: Vec<&str> = notices(section(&model, "diagnostics-of-the-study"))
        .into_iter()
        .map(|(_, text)| text)
        .collect();
    assert!(
        diagnostics
            .iter()
            .any(|text| text.starts_with("user-assumption-incomplete: ")),
        "{diagnostics:?}"
    );
    assert!(
        diagnostics
            .iter()
            .any(|text| text.starts_with("basis-note-stale: ")),
        "{diagnostics:?}"
    );
}

/// The builders word nothing (architecture 21.1, items 1 and 2): every
/// fixed text of a document stands in `texts.rs`.
///
/// Fails when `content.rs` or `recommendations.rs` holds a string with a
/// letter in it: a label, a sentence or a status text worded beside the
/// block it is printed in.
#[test]
fn the_builders_hold_no_wording_of_their_own() {
    for file in ["content.rs", "recommendations.rs"] {
        let (_, literals) = code_and_literals(&source(file));
        for literal in literals {
            let fixed: String = pieces(&literal).concat();
            assert!(
                !fixed.chars().any(char::is_alphabetic),
                "{file}: the text `{literal}` belongs in texts.rs"
            );
        }
    }
    assert_eq!(pieces("{a}, margin {b} %"), [", margin ", " %"]);
    assert!(fixed_texts().iter().any(|text| text == "None."));
}

/// Architecture 21.1, item 1, and 17.4: the report performs no arithmetic
/// and formats no number. Every source of the crate that reads the
/// evaluation is read here; the two that do not are named with the
/// reason.
///
/// Fails when such a source holds a floating-point type, a numeric cast,
/// an arithmetic operator, a rounding or a counting call, a format
/// specification, a read of the raw value of a quantity or of a plot
/// coordinate, or turns a number into text anywhere but in `whole`.
#[test]
fn no_number_is_computed_or_formatted() {
    // Sources that read no value of an evaluation. `assets.rs` reads the
    // text of the drawing; `typst_world.rs` serves files to the
    // typesetter.
    let not_read = ["assets.rs", "typst_world.rs"];
    let forbidden_code = [
        "f64",
        "f32",
        " as u8",
        " as u16",
        " as u32",
        " as u64",
        " as usize",
        " as i32",
        " as i64",
        " + ",
        " - ",
        " * ",
        " / ",
        " % ",
        "+=",
        "-=",
        "*=",
        "/=",
        "%=",
        ".round(",
        ".floor(",
        ".ceil(",
        ".trunc(",
        ".abs(",
        ".powi(",
        ".powf(",
        ".sqrt(",
        ".sum(",
        ".product(",
        ".count()",
        ".len()",
        ".current_a",
        ".time_s",
        ".secondary_per_primary",
        ".points",
        "parse::<",
    ];
    let mut read = 0;
    for file in source_files() {
        if not_read.contains(&file.as_str()) {
            let text = source(&file);
            assert!(
                !text.contains("prc025_engine") && !text.contains("Evaluation"),
                "{file} reads the evaluation"
            );
            continue;
        }
        read += 1;
        let (code, literals) = code_and_literals(&source(&file));
        for token in forbidden_code {
            assert!(!code.contains(token), "{file} holds `{token}`");
        }
        // The raw value of a quantity is never read: only its text.
        for (at, _) in code.match_indices(".value") {
            assert!(
                code[at..].starts_with(".value.text"),
                "{file} reads a raw value: `{}`",
                &code[at..(at + 40).min(code.len())]
            );
        }
        for literal in &literals {
            assert!(
                !literal.contains("{:"),
                "{file} formats a value: `{literal}`"
            );
        }
        // A number becomes text in one function.
        let conversions = code.matches("number.to_string()").count();
        assert_eq!(conversions, usize::from(file == "texts.rs"), "{file}");
    }
    assert!(read >= 4, "{read}");
    // The check is not empty.
    let (code, literals) = code_and_literals("let a = b.value * 2.0; // x + y\nformat!(\"{:.2}\")");
    assert!(code.contains(" * ") && !code.contains(" + "));
    assert_eq!(literals, ["{:.2}"]);
}

// ---------------------------------------------------------------------------
// The parts of the report
// ---------------------------------------------------------------------------

/// The fixed sections of the report before and after the elements, as
/// kind and title (architecture 21.1, content table and the table of the
/// eight groups).
const BEFORE_THE_ELEMENTS: [(ReportSectionKind, &str); 11] = [
    (ReportSectionKind::Identification, "Identification"),
    (ReportSectionKind::Basis, "What was evaluated"),
    (ReportSectionKind::Summary, "Summary"),
    (ReportSectionKind::Basis, "Compliance choices"),
    (ReportSectionKind::Basis, "Operating configurations"),
    (
        ReportSectionKind::Assumptions,
        "Assumptions of the software that were applied",
    ),
    (ReportSectionKind::Basis, "Selections made through inputs"),
    (ReportSectionKind::Assumptions, "Assumptions of the user"),
    (ReportSectionKind::Basis, "Determinations per element"),
    (ReportSectionKind::NotSupported, "Elements not supported"),
    (ReportSectionKind::Basis, "Stale and orphan notes"),
];
const AFTER_THE_ELEMENTS: [(ReportSectionKind, &str); 4] = [
    (ReportSectionKind::Exclusions, "Exclusions"),
    (ReportSectionKind::Diagnostics, "Diagnostics of the study"),
    (
        ReportSectionKind::Diagnostics,
        "Diagnostics of the elements",
    ),
    (ReportSectionKind::Diagnostics, "Missing inputs"),
];

/// What holds for every document: every section has an id of its own and
/// at least one block, every row of a table has one cell for each column,
/// and the model says what was evaluated.
fn well_formed(model: &ReportModel, evaluation: &Evaluation) {
    assert_eq!(model.standard, evaluation.standard);
    assert_eq!(model.engine_version, evaluation.engine_version);
    assert_eq!(model.report_version, crate::version());
    assert_eq!(model.schema_version, evaluation.schema_version);
    assert_eq!(model.input_fingerprint, evaluation.input_fingerprint);
    for part in [
        &evaluation.input_fingerprint,
        &evaluation.engine_version,
        &model.report_version,
    ] {
        assert!(model.footer.contains(part.as_str()), "{}", model.footer);
    }
    let mut ids = BTreeSet::new();
    for section in &model.sections {
        assert!(ids.insert(&section.id), "two sections {}", section.id);
        assert!(!section.blocks.is_empty(), "{} is empty", section.id);
        assert!(!section.title.is_empty(), "{} has no title", section.id);
        for block in &section.blocks {
            if let ReportBlock::Table {
                caption,
                columns,
                rows,
            } = block
            {
                assert!(!rows.is_empty(), "{}: {caption} has no row", section.id);
                for row in rows {
                    assert_eq!(row.len(), columns.len(), "{}: {caption}", section.id);
                }
            }
        }
    }
}

/// The sections of a report stand in the order of the content table, and
/// every element has one section, in the order of the evaluation.
fn in_the_order_of_the_table(model: &ReportModel, evaluation: &Evaluation, diagram: bool) {
    let mut expected: Vec<(ReportSectionKind, String, Option<String>)> = BEFORE_THE_ELEMENTS
        .iter()
        .map(|(kind, title)| (*kind, title.to_string(), None))
        .collect();
    if diagram {
        expected.insert(
            2,
            (
                ReportSectionKind::Diagram,
                "One-line diagram".to_string(),
                None,
            ),
        );
    }
    expected.extend(evaluation.elements.iter().map(|element| {
        (
            ReportSectionKind::Element,
            format!("{} {}", element.device_name, element.element_label),
            Some(element.element_id.clone()),
        )
    }));
    expected.extend(
        AFTER_THE_ELEMENTS
            .iter()
            .map(|(kind, title)| (*kind, title.to_string(), None)),
    );
    let found: Vec<(ReportSectionKind, String, Option<String>)> = (model.sections.iter())
        .map(|section| {
            (
                section.kind,
                section.title.clone(),
                section.element_id.clone(),
            )
        })
        .collect();
    assert_eq!(found, expected);
}

/// Architecture 21.1, content table: every part of the report, in the
/// order of the table, the eight groups of the basis among them, and one
/// section for every element, enabled or not.
///
/// Fails when a part is missing, stands out of its order or has another
/// kind or title, when an element has no section or two, when a section
/// is empty or two sections have one id, when a row of a table has not
/// one cell for each column, and when the same arguments give another
/// model.
#[test]
fn the_report_has_every_part_in_the_order_of_the_table() {
    for case in cases() {
        let model = report(&case);
        well_formed(&model, &case.evaluation);
        in_the_order_of_the_table(&model, &case.evaluation, false);
        assert_eq!(model.title, "Relay loadability evaluation");
        // In the summary every element stands once.
        let summary = section(&model, "summary");
        let mut listed: Vec<&str> = (rows(summary, "Elements of the device").iter())
            .map(|row| row[0].as_str())
            .collect();
        let mut elements: Vec<&str> = (case.evaluation.elements.iter())
            .map(|element| element.element_label.as_str())
            .collect();
        listed.sort_unstable();
        elements.sort_unstable();
        assert_eq!(listed, elements, "{}", case.name);
        // Deterministic: the same arguments, the same model and the same
        // JSON.
        let again = report(&case);
        assert_eq!(again, model);
        assert_eq!(
            serde_json::to_string(&again).unwrap(),
            serde_json::to_string(&model).unwrap()
        );
        well_formed(&recommendations(&case), &case.evaluation);
    }
}

/// An evaluation with nothing in it, with one element and with 300
/// elements gives both documents (coding rule: the builders are total).
///
/// Fails when a builder refuses or panics on an evaluation without
/// devices, elements, entries and diagnostics; when a group of the basis
/// without an entry is left out or does not say "None." (architecture
/// 21.1, rule 1 of the basis of the study); when an element of 300 has no
/// section or the summary does not list it once.
#[test]
fn an_evaluation_of_any_size_gives_both_documents() {
    // Nothing in it: the evaluation of a new project, with what the engine
    // reports for it taken out as well.
    let mut project = new_project();
    let mut evaluation = evaluate(&project);
    evaluation.basis.clear();
    evaluation.diagnostics.clear();
    evaluation.configurations = Default::default();
    project.confirmation = single_synchronous_unit()
        .project
        .confirmation
        .map(|record| prc025_engine::model::Confirmation {
            fingerprint: evaluation.input_fingerprint.clone(),
            ..record
        });
    let empty = Case {
        name: "nothing in it",
        project,
        evaluation,
    };
    let model = report(&empty);
    well_formed(&model, &empty.evaluation);
    in_the_order_of_the_table(&model, &empty.evaluation, false);
    for section in &model.sections {
        match section.id.as_str() {
            "what-was-evaluated" => assert_eq!(
                paragraphs(section),
                ["Plant information confirmed by C. Confirmer on 2026-12-21."]
            ),
            "summary" => assert_eq!(paragraphs(section), ["0 compliant"]),
            _ => assert_eq!(
                section.blocks,
                [ReportBlock::Paragraph {
                    text: "None.".to_string()
                }],
                "{}",
                section.id
            ),
        }
    }
    let document = recommendations(&empty);
    well_formed(&document, &empty.evaluation);
    assert_eq!(
        paragraphs(section(&document, "summary")),
        ["0 compliant", "No element is non-compliant."]
    );

    // The evaluation of a new project as the engine returns it.
    let project = new_project();
    let evaluation = evaluate(&project);
    let confirmed = Case {
        name: "new project",
        project: prc025_engine::model::Project {
            confirmation: empty.project.confirmation.clone(),
            ..project
        },
        evaluation,
    };
    let model = report(&confirmed);
    well_formed(&model, &confirmed.evaluation);
    in_the_order_of_the_table(&model, &confirmed.evaluation, false);
    let printed = printed_texts(&model);
    for entry in &confirmed.evaluation.basis {
        assert!(printed.contains(&entry.statement), "{}", entry.key);
    }
    for diagnostic in &confirmed.evaluation.diagnostics {
        assert!(printed.contains(&diagnostic.message), "{}", diagnostic.code);
    }

    for count in [1, 300] {
        let case = plant_with(count);
        let model = report(&case);
        well_formed(&model, &case.evaluation);
        in_the_order_of_the_table(&model, &case.evaluation, false);
        let pages = (model.sections.iter())
            .filter(|section| section.kind == ReportSectionKind::Element)
            .count();
        assert_eq!(pages, count);
        let listed = rows(section(&model, "summary"), "Elements of the device");
        assert_eq!(listed.len(), count);
        assert_eq!(
            paragraphs(section(&model, "summary")),
            [format!("{count} compliant")]
        );
        let document = recommendations(&case);
        well_formed(&document, &case.evaluation);
        assert_eq!(document.sections.len(), 2);
    }
}

/// An evaluation that is not consistent in itself still gives a report
/// with every element once (coding rule: the builders are total).
///
/// Fails when the builder panics or drops an element whose device is not
/// listed, when two elements with one id share the id of a section, and
/// when a key of an element that names no entry of the record is not
/// printed.
#[test]
fn an_inconsistent_evaluation_gives_a_report() {
    let mut case = single_synchronous_unit();
    let evaluation = &mut case.evaluation;
    evaluation.devices.clear();
    let mut twin = evaluation.elements[0].clone();
    twin.basis.push("assumption:not-in-the-record".to_string());
    twin.governing_option = Some("9z".to_string());
    evaluation.elements.push(twin);
    let model = report(&case);
    well_formed(&model, &case.evaluation);
    let ids: Vec<&str> = (model.sections.iter())
        .filter(|section| section.kind == ReportSectionKind::Element)
        .map(|section| section.id.as_str())
        .collect();
    assert_eq!(ids, ["element-e21", "element-e51v", "element-e21-again"]);
    let summary = section(&model, "summary");
    assert_eq!(rows(summary, "Elements of no listed device").len(), 3);
    let twin = section(&model, "element-e21-again");
    let named: Vec<&str> = (rows(twin, "Basis entries that apply").iter())
        .map(|row| row[0].as_str())
        .collect();
    assert_eq!(named.last(), Some(&"assumption:not-in-the-record"));
}

/// Architecture 21.1, status texts, rule 5, and 17.2: the headline gives
/// the counts of the evaluation one by one, in the order of the rule, a
/// count of 0 left out except the first.
///
/// Fails when the report counts the elements itself in place of printing
/// the counts of `Summary`, when a count is left out or stands out of its
/// order, when a count of 0 is printed, when the first count is left out,
/// when what rests on the user is added to "compliant", and when the
/// document "Recommendations" prints another headline.
#[test]
fn the_headline_gives_the_counts_of_the_evaluation() {
    let mut case = single_synchronous_unit();
    let headline = |case: &Case| {
        let model = report(case);
        let text = paragraphs(section(&model, "summary"))[0].to_string();
        assert_eq!(
            paragraphs(section(&recommendations(case), "summary"))[0],
            text
        );
        text
    };
    assert_eq!(headline(&case), "2 compliant");
    // Counts that no element of the evaluation gives.
    let summary = &mut case.evaluation.summary;
    summary.compliant = 11;
    summary.compliant_by_override = 12;
    summary.non_compliant = 13;
    summary.non_compliant_by_override = 14;
    summary.incomplete = 15;
    summary.not_supported = 16;
    summary.entity_evaluated = 17;
    summary.excluded = 18;
    summary.not_applicable = 19;
    summary.not_applicable_by_statement = 20;
    summary.extended_beyond_table1 = 21;
    assert_eq!(
        headline(&case),
        "11 compliant, 12 compliant by the user's override, 13 non-compliant, \
         14 non-compliant by the user's override, 15 incomplete, 16 not supported, \
         17 evaluated by the user, 18 excluded, 19 not applicable (20 by the user's statement); \
         21 of the verdicts extend Table 1"
    );
    let summary = &mut case.evaluation.summary;
    *summary = Default::default();
    summary.not_applicable = 5;
    summary.excluded = 1;
    assert_eq!(headline(&case), "0 compliant, 1 excluded, 5 not applicable");

    let multi = multi_unit_plant();
    assert_eq!(
        headline(&multi),
        "2 compliant, 1 compliant by the user's override, 2 non-compliant, 2 incomplete, \
         1 not supported, 1 evaluated by the user, 9 excluded, \
         5 not applicable (1 by the user's statement); 1 of the verdicts extend Table 1"
    );
}

/// The line of an element in the summary, by its label.
fn summary_line<'a>(model: &'a ReportModel, label: &str) -> &'a Vec<String> {
    let summary = section(model, "summary");
    (rows(summary, "Elements of the device").into_iter())
        .find(|row| row[0] == label)
        .unwrap_or_else(|| panic!("no line for {label}"))
}

/// Architecture 21.1, table of the status texts and rules 1 to 4: the
/// status text of every element follows from its status and its override,
/// the mark and what the tool determines without the override stand
/// beside it, and the roll-up of a device names what rests on an
/// override.
///
/// Fails when a row of the table of status texts reads otherwise, when a
/// verdict by override reads as the tool's own, when the status of the
/// tool is missing beside a statement, an own evaluation or an exclusion
/// that rests on an override, when it is printed beside a verdict in the
/// summary, when the mark "extends Table 1" is missing in the summary or
/// on the page, when an element that is not enabled is not marked
/// "disabled" or an enabled one is, and when a roll-up carries a part in
/// brackets or leaves out the number by override.
#[test]
fn status_texts_marks_and_roll_ups_follow_the_rules() {
    let case = multi_unit_plant();
    let model = report(&case);
    let without = |id: &str| {
        let element = (case.evaluation.elements.iter())
            .find(|element| element.element_id == id)
            .unwrap();
        let over = element.override_result.as_ref().unwrap();
        over.without_override
            .margin_percent
            .clone()
            .map(|margin| margin.text)
    };
    let expected: [(&str, &str, &str, String); 12] = [
        ("Element 0", "Compliant", "", String::new()),
        ("Element 1", "Non-compliant", "", String::new()),
        ("Element 2", "Non-compliant", "", String::new()),
        ("Element 3", "Incomplete", "", String::new()),
        ("Element 5", "Excluded", "", String::new()),
        ("Element 13", "Not applicable", "disabled", String::new()),
        (
            "Element 14",
            "Not applicable (user's statement)",
            "",
            format!(
                "Compliant, Option 1a, margin {}",
                without("code-not-subject-by-statement").unwrap()
            ),
        ),
        ("Element 15", "Not applicable", "", String::new()),
        ("Element 19", "Not supported", "", String::new()),
        (
            "Element 20",
            "Evaluated by the user",
            "",
            "Not supported".to_string(),
        ),
        (
            "Element by override",
            "Compliant (override)",
            "extends Table 1",
            String::new(),
        ),
        (
            "Element excluded by override",
            "Excluded (override)",
            "",
            "Incomplete".to_string(),
        ),
    ];
    for (label, status, mark, tool) in expected {
        let line = summary_line(&model, label);
        assert_eq!(line[2], status, "{label}");
        assert_eq!(line[3], mark, "{label}");
        assert_eq!(line[4], tool, "{label}");
    }
    // Governing option and margin of the verdicts.
    let first = &case.evaluation.elements[0];
    let line = summary_line(&model, "Element 0");
    assert_eq!(line[5], "1a");
    assert_eq!(
        line[6],
        first.options[0].margin_percent.as_ref().unwrap().text
    );
    assert_eq!(summary_line(&model, "Element 1")[5], "1b");
    assert_eq!(summary_line(&model, "Element 3")[5..], ["", ""]);

    // On the page of the element the status of the tool stands with every
    // override, and the mark with the status.
    let page = section(&model, "element-by-override");
    assert_eq!(value(page, "Status"), Some("Compliant (override)"));
    assert_eq!(
        value(page, "determined by the tool"),
        Some(
            format!(
                "Non-compliant, Option 1b, margin {}",
                without("by-override").unwrap()
            )
            .as_str()
        )
    );
    let page = section(&model, "element-code-own-evaluation");
    assert_eq!(value(page, "Status"), Some("Evaluated by the user"));
    assert_eq!(value(page, "determined by the tool"), Some("Not supported"));
    let page = section(&model, "element-code-meets-option");
    assert_eq!(value(page, "determined by the tool"), None);
    let page = section(&model, "element-code-element-disabled");
    assert_eq!(value(page, "Status"), Some("Not applicable"));
    assert_eq!(value(page, "Status code"), Some("element-disabled"));
    // The mark beside the status, in the first block of the page.
    let mark_of = |id: &str| match &section(&model, id).blocks[0] {
        ReportBlock::Fields { rows } => (rows.iter())
            .find(|row| row.label == "Mark")
            .map(|row| row.value.clone()),
        other => panic!("{other:?}"),
    };
    assert_eq!(mark_of("element-code-meets-option"), None);
    assert_eq!(
        mark_of("element-code-element-disabled").as_deref(),
        Some("disabled")
    );
    assert_eq!(
        mark_of("element-by-override").as_deref(),
        Some("extends Table 1")
    );

    // Roll-ups: the worst status without a part in brackets, and the
    // number by override where it is not 0.
    let roll_ups: Vec<&str> = (field_rows(section(&model, "summary")).into_iter())
        .filter(|row| row.label == "Roll-up")
        .map(|row| row.value.as_str())
        .collect();
    let expected: Vec<String> = (case.evaluation.devices.iter())
        .map(|device| {
            let word = match device.status.unwrap() {
                Status::NonCompliant => "Non-compliant",
                Status::Incomplete => "Incomplete",
                Status::NotSupported => "Not supported",
                Status::EntityEvaluated => "Evaluated by the user",
                Status::Compliant => "Compliant",
                Status::Excluded => "Excluded",
                Status::NotApplicable => "Not applicable",
            };
            if device.by_override == 0 {
                word.to_string()
            } else {
                format!("{word}, {} by override", device.by_override)
            }
        })
        .collect();
    assert_eq!(roll_ups, expected);
    assert!(
        roll_ups.contains(&"Non-compliant, 2 by override"),
        "{roll_ups:?}"
    );
    assert!(roll_ups.contains(&"Excluded"), "{roll_ups:?}");
}

/// Architecture 21.1, content table, "Per element", and status texts,
/// rule 3: every option under every configuration with the governing one
/// marked, the settings through the installed and through the programmed
/// ratios, and the two columns of an override.
///
/// Fails when a configuration of an option is missing, when a device of
/// the cut, a node of the path or a transformer is printed by its id or
/// left out, when the governing
/// configuration is not marked or another one is, when a configuration
/// that was not calculated is not marked with its note, when an elected
/// option or a criterion entered by the user is not marked, when a
/// setting or an input whose installed and programmed ratios differ is
/// not marked or one whose ratios agree is, when the primary value through
/// the programmed ratios stands under the installed ones, and when the
/// columns "determined by the tool" and "set by the user" are exchanged.
#[test]
fn the_marks_of_an_element_say_what_the_evaluation_flags() {
    let case = multi_unit_plant();
    let model = report(&case);
    let element = &case.evaluation.elements[0];
    let page = section(&model, "element-code-meets-option");
    let option = &element.options[0];
    let outcome = "Option 1a: outcome by configuration";
    let of_the_outcomes = |text: fn(&prc025_engine::result::ConfigurationOutcome) -> String| {
        option.configurations.iter().map(text).collect::<Vec<_>>()
    };
    assert_eq!(
        column(page, outcome, "Configuration"),
        ["CTG1 + CTG2 + STG", "CTG1 + STG", "CTG1"]
    );
    assert_eq!(
        column(page, outcome, "Mark"),
        ["governing", "", "not calculated"]
    );
    assert_eq!(
        column(page, outcome, "Note"),
        ["", "", option.configurations[2].note.as_str()]
    );
    assert_eq!(
        column(page, outcome, "Limit"),
        of_the_outcomes(|outcome| outcome.limit.clone().unwrap().text)
    );
    assert_eq!(
        column(page, outcome, "Margin"),
        of_the_outcomes(|outcome| outcome.margin_percent.clone().unwrap().text)
    );
    assert_eq!(column(page, outcome, "Comparison"), ["met", "met", "met"]);
    assert_eq!(
        column(page, "Option 1b: outcome by configuration", "Comparison"),
        ["not met", "not met", "not met"]
    );
    assert_eq!(
        column(
            page,
            "Option 1a: load and voltage by configuration",
            "Real Power"
        ),
        of_the_outcomes(|outcome| outcome.load.clone().unwrap().p_mw.text)
    );
    assert_eq!(
        column(
            page,
            "Option 1a: units in service by configuration",
            "Units in service behind the element"
        ),
        ["CTG1, CTG2, STG", "CTG1, STG", "CTG1"]
    );
    assert_eq!(
        column(page, "Options", "Governing configuration"),
        ["CTG1 + CTG2 + STG", "CTG1 + CTG2 + STG"]
    );

    // Settings: the two primary values apart, and the mark on the setting
    // whose ratios differ.
    let of_the_settings = |text: fn(&prc025_engine::result::SettingInterpretation) -> String| {
        element.settings.iter().map(text).collect::<Vec<_>>()
    };
    assert_eq!(
        column(page, "Settings", "Primary, installed ratios"),
        of_the_settings(|setting| setting.actual_primary.clone().unwrap().text)
    );
    assert_eq!(
        column(page, "Settings", "Primary, programmed ratios"),
        of_the_settings(|setting| setting.programmed_primary.clone().unwrap().text)
    );
    assert_eq!(
        column(page, "Settings", "As entered"),
        of_the_settings(|setting| setting.entered.clone())
    );
    assert_eq!(
        column(page, "Settings", "Mark"),
        [
            "installed and programmed CT ratio differ, installed and programmed VT ratio differ",
            ""
        ]
    );
    assert_eq!(
        column(page, "Current inputs of the element", "Mark"),
        ["installed and programmed ratio differ, reference input"]
    );
    assert_eq!(column(page, "Voltage input of the element", "Mark"), [""]);
    assert_eq!(
        column(page, "Current inputs of the element", "Wired to"),
        ["CT 1"]
    );

    // What the evaluation names by an id is printed by its name: the two
    // sides of the cut, the path to the grid, the transformers of the
    // ratio, the setting an option compares and the entries it applies.
    for (label, names) in [
        ("Devices of the cut", "CT 1"),
        ("Relay location", "Bus 1"),
        ("Behind the element", "CTG1, CTG2, STG"),
        ("Grid reached", "Grid 1"),
        ("Generating units of the generator zone", "CTG1, CTG2, STG"),
        ("Path to the grid", "Bus 1, GSU 1, Grid 1"),
        ("Nominal voltage read at", "Bus 1"),
        ("Transformers of the ratio product", "GSU 1"),
        ("Setting compared", "Pickup"),
        ("Impedance of", "GSU 1"),
    ] {
        assert_eq!(value(page, label), Some(names), "{label}");
    }
    let applied = (case.evaluation.basis.iter())
        .find(|entry| entry.key == "assumption:verdict-by-any-met-option")
        .unwrap();
    assert_eq!(
        value(page, "Basis entries applied"),
        Some(applied.title.as_str())
    );
    assert_eq!(
        column(page, "Transformers on the path to the grid", "Transformer"),
        ["GSU 1"]
    );
    assert_eq!(
        column(
            page,
            "Combinations that a configuration also stands for",
            "Configuration"
        ),
        ["CTG1 + CTG2 + STG"]
    );
    assert_eq!(
        column(page, "Synchronous units: ratings", "Unit"),
        ["CTG1", "CTG2", "STG"]
    );

    // The elected option, and the criterion the user entered.
    let elected = section(&model, "element-code-does-not-meet-elected-option");
    assert_eq!(
        column(elected, "Options", "Mark"),
        ["", "elected, governing"]
    );
    assert_eq!(value(elected, "Elected option"), Some("1b"));
    assert_eq!(value(elected, "Why the option governs"), Some("elected"));
    assert_eq!(value(elected, "Options met"), Some("1a"));
    assert_eq!(value(elected, "Governing option"), Some("1b"));
    let by_override = section(&model, "element-by-override");
    assert_eq!(
        column(by_override, "Options", "Mark"),
        [
            "governing, criterion entered by the user",
            "criterion entered by the user"
        ]
    );

    // The two columns of an override.
    let over = (case.evaluation.elements.iter())
        .find(|element| element.element_id == "by-override")
        .and_then(|element| element.override_result.as_ref())
        .unwrap();
    let determination = "Determination of the user";
    let of_the_fields = |text: fn(&prc025_engine::result::OverriddenField) -> String| {
        over.fields.iter().map(text).collect::<Vec<_>>()
    };
    assert_eq!(
        column(by_override, determination, "determined by the tool"),
        of_the_fields(|field| field.determined.clone().unwrap())
    );
    assert_eq!(
        column(by_override, determination, "set by the user"),
        of_the_fields(|field| field.entered.clone())
    );
    assert_eq!(
        column(by_override, determination, "Ratio"),
        of_the_fields(|field| field
            .ratio
            .clone()
            .map(|ratio| ratio.text)
            .unwrap_or_default())
    );
    assert_eq!(
        value(by_override, "Reason of the override"),
        Some(over.reason.as_str())
    );
    assert_eq!(value(by_override, "Author"), Some("A. Reviewer"));
    assert_eq!(value(by_override, "Date"), Some("2026-01-15"));
    assert_eq!(
        value(by_override, "Application set by the user"),
        Some(over.fields[0].entered.as_str())
    );
    assert_eq!(
        by_override.blocks.iter().rev().nth(1),
        Some(&ReportBlock::Notice {
            severity: Severity::Warning,
            text: catalog().override_notice
        }),
        "the notice stands below the determination"
    );
}

/// Architecture 21.1, the eight groups and their rules, and 22.5: each
/// group prints the entries of its kinds, the texts as they are.
///
/// Fails when an entry stands in another group or in none, when the
/// entries that extend Table 1 do not stand first in group 3 with the
/// mark, when the source or the origin is not shown by the text of the
/// rules, when a note of the user takes the place of the statement or a
/// stale note is printed as current, when an incomplete assumption of the
/// user is not marked, when a de-selected state is not marked "not
/// evaluated" with its reason or an entered Real Power not marked as the
/// user's with its reference, when a reason of group 7 does not say how it
/// was resolved, when the notice on an override is missing with an
/// override or printed with an election, and when the feature-request
/// sentence is printed.
#[test]
fn the_basis_of_the_study_prints_the_record_in_its_eight_groups() {
    let case = multi_unit_plant();
    let evaluation = &case.evaluation;
    let model = report(&case);
    let entry = |key: &str| {
        (evaluation.basis.iter())
            .find(|entry| entry.key == key)
            .unwrap()
    };
    let titles = |id: &str| -> Vec<String> {
        (field_rows(section(&model, id)).into_iter())
            .filter(|row| row.label == "Entry")
            .map(|row| row.value.clone())
            .collect()
    };
    let of_kinds = |kinds: &[BasisKind]| -> Vec<String> {
        (evaluation.basis.iter())
            .filter(|entry| kinds.contains(&entry.kind))
            .map(|entry| entry.title.clone())
            .collect()
    };
    assert_eq!(
        titles("basis-compliance-choices"),
        of_kinds(&[BasisKind::Choice])
    );
    assert_eq!(
        titles("basis-operating-configurations"),
        of_kinds(&[BasisKind::OperatingConfigurations])
    );
    assert_eq!(
        titles("basis-selections-through-inputs"),
        of_kinds(&[BasisKind::InputSelection])
    );
    assert_eq!(
        titles("basis-assumptions-of-the-user"),
        of_kinds(&[BasisKind::UserAssumption])
    );
    assert_eq!(
        titles("basis-determinations-per-element"),
        of_kinds(&[
            BasisKind::ElectedOption,
            BasisKind::ElementOverride,
            BasisKind::Exclusion
        ])
    );
    // Group 3: the entry that extends Table 1 first, although the record
    // holds it second.
    let extends = entry("assumption:row-of-another-relay-type");
    let plain = entry("assumption:verdict-by-any-met-option");
    assert_eq!(
        titles("basis-assumptions-of-the-software"),
        [extends.title.clone(), plain.title.clone()]
    );
    let software = section(&model, "basis-assumptions-of-the-software");
    let first = match &software.blocks[0] {
        ReportBlock::Fields { rows } => rows,
        other => panic!("{other:?}"),
    };
    let of = |rows: &'_ [ReportField], label: &str| -> Option<String> {
        (rows.iter())
            .find(|row| row.label == label)
            .map(|row| row.value.clone())
    };
    assert_eq!(of(first, "Mark").as_deref(), Some("extends Table 1"));
    assert_eq!(of(first, "Statement"), Some(extends.statement.clone()));
    assert_eq!(
        of(first, "Set by").as_deref(),
        Some("default of the software")
    );
    assert_eq!(
        of(first, "Origin").as_deref(),
        Some("engineering judgement")
    );
    assert_eq!(of(first, "Effect").as_deref(), Some("conservative"));
    assert_eq!(
        of(first, "Applies to").as_deref(),
        Some("Relay 12 Element by override")
    );
    // A stale note: under what it was written for, never as current, and
    // again in group 8 with the present state.
    let stale = extends.note.as_ref().unwrap();
    assert_eq!(
        of(
            first,
            &format!("User's wording, written for: {}", stale.written_for)
        ),
        Some(stale.text.clone())
    );
    assert_eq!(of(first, "User's wording"), None);
    let notes = section(&model, "basis-stale-and-orphan-notes");
    assert_eq!(notes.blocks.len(), 3);
    let first = match &notes.blocks[0] {
        ReportBlock::Fields { rows } => rows,
        other => panic!("{other:?}"),
    };
    assert_eq!(of(first, "Entry"), Some(extends.title.clone()));
    assert_eq!(of(first, "User's wording"), Some(stale.text.clone()));
    assert_eq!(of(first, "Written for"), Some(stale.written_for.clone()));
    assert_eq!(
        of(first, "Present state of the entry"),
        Some(extends.state.clone())
    );
    for (block, orphan) in notes.blocks[1..].iter().zip(&evaluation.orphan_notes) {
        let ReportBlock::Fields { rows } = block else {
            panic!("{block:?}")
        };
        assert_eq!(
            of(rows, "Entry no longer in effect"),
            Some(orphan.entry.clone())
        );
        assert_eq!(of(rows, "User's wording"), Some(orphan.text.clone()));
        assert_eq!(of(rows, "Written for"), Some(orphan.written_for.clone()));
    }
    // A current note: under "User's wording", with the statement.
    let choice = entry("choice:capability-sum");
    let choices = section(&model, "basis-compliance-choices");
    assert_eq!(value(choices, "Statement"), Some(choice.statement.as_str()));
    assert_eq!(
        value(choices, "User's wording"),
        Some(choice.note.as_ref().unwrap().text.as_str())
    );
    assert_eq!(value(choices, "Set by"), Some("default of the software"));

    // Group 5: the incomplete assumption carries the mark, the other none.
    let marks: Vec<Option<String>> = (section(&model, "basis-assumptions-of-the-user")
        .blocks
        .iter())
    .map(|block| match block {
        ReportBlock::Fields { rows } => of(rows, "Mark"),
        other => panic!("{other:?}"),
    })
    .collect();
    assert_eq!(marks, [None, Some("incomplete".to_string())]);

    // Group 2: the whole list of the configurations.
    let configurations = section(&model, "basis-operating-configurations");
    assert_eq!(
        value(configurations, "Set by"),
        Some("selected by the user")
    );
    assert_eq!(
        rows(configurations, "Unit dependences"),
        [&vec!["STG".to_string(), "CTG1, CTG2".to_string()]]
    );
    let group = &evaluation.configurations.groups[0];
    let states = rows(
        configurations,
        "States of the group of units: CTG1, CTG2, STG",
    );
    assert_eq!(states.len(), 4);
    assert_eq!(states[0][..3], ["CTG1 + CTG2 + STG", "CTG1, CTG2, STG", ""]);
    assert_eq!(
        states[3][..],
        [
            "CTG2",
            "CTG2",
            "not evaluated",
            group.states[3].reason.as_str()
        ]
    );
    let real_power = rows(
        configurations,
        "Real Power by state, group of units: CTG1, CTG2, STG",
    );
    let entered = &group.states[1].real_power[1];
    assert_eq!(
        real_power[4][..],
        [
            "CTG1 + STG",
            "STG",
            entered.mw.as_ref().unwrap().text.as_str(),
            "entered by the user",
            entered.reference.as_str()
        ]
    );
    assert_eq!(real_power[0][3..], ["", ""]);
    assert_eq!(real_power.len(), 7);

    // Group 6: with every override what the tool determined without it
    // and the notice; an election and a claim have neither.
    let determinations = section(&model, "basis-determinations-per-element");
    let notice = catalog().override_notice;
    let overrides = (evaluation.elements.iter())
        .filter(|element| element.override_result.is_some())
        .count();
    assert_eq!(overrides, 4);
    assert_eq!(
        notices(determinations),
        vec![(Severity::Warning, notice.as_str()); overrides]
    );
    let tool: Vec<&str> = (field_rows(determinations).into_iter())
        .filter(|row| row.label == "determined by the tool")
        .map(|row| row.value.as_str())
        .collect();
    assert_eq!(tool.len(), overrides);
    assert_eq!(tool[1], "Not supported");
    assert_eq!(
        value(determinations, "Not supported without the override"),
        Some("UAT feeder that supplies other equipment")
    );
    assert_eq!(
        value(determinations, "Errors without the override"),
        Some("generating-unit-not-connected")
    );
    assert_eq!(
        value(determinations, "Status code without the override"),
        Some("meets-option")
    );
    // On the pages: the notice with every override and with no other
    // element.
    for element in &evaluation.elements {
        let page = section(&model, &format!("element-{}", element.element_id));
        let expected = usize::from(element.override_result.is_some());
        assert_eq!(notices(page).len(), expected, "{}", element.element_id);
    }

    // Group 7: every reason with how it was resolved.
    let not_supported = section(&model, "basis-elements-not-supported");
    let resolved: Vec<(&str, &str, &str)> = (not_supported.blocks.iter())
        .map(|block| match block {
            ReportBlock::Fields { rows } => (
                rows[0].value.as_str(),
                rows[1].value.as_str(),
                rows.last().unwrap().value.as_str(),
            ),
            other => panic!("{other:?}"),
        })
        .collect();
    assert_eq!(
        resolved,
        [
            (
                "Relay 12 Element 19",
                "Parallel paths around the element",
                "open"
            ),
            (
                "Relay 12 Element 19",
                "GSU transformers in parallel with different ratios",
                "open"
            ),
            (
                "Relay 13 Element 20",
                "UAT feeder that supplies other equipment",
                "answered by an own evaluation"
            ),
            (
                "Relay 12 Element by override",
                "Parallel paths around the element",
                "lifted by an override"
            ),
        ]
    );
    assert_eq!(
        value(not_supported, "Equipment concerned"),
        Some("GSU 1, CT 2"),
        "the equipment by its names"
    );

    // The feature-request sentence is for the interface only.
    let sentence = catalog().feature_request_sentence;
    let printed = printed_texts(&model);
    if !sentence.is_empty() {
        assert!(!printed.contains(&sentence));
    }
    assert!(!printed.contains("open an issue"));
}

/// Architecture 21.1, rule 3 of the basis of the study: the page of an
/// element prints the titles of the entries that apply to it, the
/// statement in full of an entry that extends Table 1, and the statement
/// of the entry `configurations` where the user selected what is in
/// effect.
///
/// Fails when a title is missing, when the statement of an entry that
/// extends Table 1 or of the user's configurations is not on the page,
/// when the statement of another entry is repeated there, and when the
/// entered Real Power is not among the inputs of the element with its
/// reference.
#[test]
fn the_page_of_an_element_names_the_basis_it_rests_on() {
    let case = multi_unit_plant();
    let evaluation = &case.evaluation;
    let model = report(&case);
    let element = (evaluation.elements.iter())
        .find(|element| element.element_id == "by-override")
        .unwrap();
    let page = section(&model, "element-by-override");
    let applied = rows(page, "Basis entries that apply");
    assert_eq!(applied.len(), element.basis.len());
    for (row, key) in applied.iter().zip(&element.basis) {
        let entry = (evaluation.basis.iter())
            .find(|entry| &entry.key == key)
            .unwrap();
        assert_eq!(row[0], entry.title);
        let full = key == "configurations" || key == "assumption:row-of-another-relay-type";
        assert_eq!(
            row[2],
            if full { entry.statement.as_str() } else { "" },
            "{key}"
        );
        assert_eq!(
            row[1],
            if entry.extends_table1 {
                "extends Table 1"
            } else {
                ""
            }
        );
    }
    // In an evaluation where the software formed the configurations the
    // statement of that entry stays in its group.
    let single = single_synchronous_unit();
    let page_of_single = report(&single);
    let applied = rows(
        section(&page_of_single, "element-e21"),
        "Basis entries that apply",
    );
    assert!(applied.iter().all(|row| row[2].is_empty()));

    let first = section(&model, "element-code-meets-option");
    let entered = &evaluation.configurations.groups[0].states[1].real_power[1];
    let inputs = rows(first, "Inputs with provenance");
    assert_eq!(
        inputs.last().unwrap()[..],
        [
            "Real Power of STG in CTG1 + STG",
            "MW",
            entered.mw.as_ref().unwrap().text.as_str(),
            "STG",
            entered.reference.as_str()
        ]
    );
}

/// Architecture 21.1, content table, "Exclusions": every claim with the
/// text of the exclusion, the justification and the evidence, and the
/// mark where the engine could not check it.
///
/// Fails when a claim is missing or printed for an element without one,
/// when "claimed, not verified by the tool" stands with a claim the engine
/// verified or set aside, or is missing with the one it could not check,
/// and when the supervised element of an Exclusion 3 claim is not named
/// with its status.
#[test]
fn exclusions_say_what_the_tool_verified() {
    let case = multi_unit_plant();
    let model = report(&case);
    let exclusions = section(&model, "exclusions");
    let claims: Vec<&ElementResult> = (case.evaluation.elements.iter())
        .filter(|element| element.exclusion.is_some())
        .collect();
    assert_eq!(claims.len(), 10);
    let mut blocks = exclusions.blocks.iter();
    for element in claims {
        let claim = element.exclusion.as_ref().unwrap();
        let Some(ReportBlock::Fields { rows }) = blocks.next() else {
            panic!("no claim for {}", element.element_id)
        };
        let of = |label: &str| {
            (rows.iter())
                .find(|row| row.label == label)
                .map(|row| row.value.as_str())
        };
        assert_eq!(
            of("Element"),
            Some(format!("{} {}", element.device_name, element.element_label).as_str())
        );
        assert_eq!(of("Text of the exclusion"), Some(claim.text.as_str()));
        assert_eq!(of("Justification"), Some(claim.justification.as_str()));
        assert_eq!(of("Evidence"), Some(claim.evidence_reference.as_str()));
        assert_eq!(of("What was checked"), Some(claim.check_detail.as_str()));
        match claim.check {
            ExclusionCheck::NotCheckable => {
                assert_eq!(of("Check by the tool"), None);
                assert_eq!(
                    blocks.next(),
                    Some(&ReportBlock::Notice {
                        severity: Severity::Warning,
                        text: "claimed, not verified by the tool".to_string()
                    })
                );
            }
            ExclusionCheck::Verified => assert_eq!(of("Check by the tool"), Some("verified")),
            ExclusionCheck::Failed => {
                assert_eq!(of("Check by the tool"), Some("failed"));
                assert_eq!(of("Status"), Some("Compliant"));
            }
        }
        if claim.number == 3 {
            assert_eq!(of("Supervised element"), Some("Relay 11 Element 0"));
            assert_eq!(of("Status of the supervised element"), Some("Compliant"));
        }
        if element.element_id == "excluded-by-override" {
            assert_eq!(of("Status"), Some("Excluded (override)"));
        }
    }
    assert_eq!(blocks.next(), None);
    assert_eq!(notices(exclusions).len(), 1);
    // Without a claim the section says so.
    let none = report(&hybrid_plant());
    assert_eq!(paragraphs(section(&none, "exclusions")), ["None."]);
}

/// Architecture 21.1, content table, "Diagnostics and missing inputs":
/// every diagnostic of the study and of every element once, with its
/// severity and its code, and every missing input by whether an element
/// has no verdict without it.
///
/// Fails when a diagnostic is missing, printed twice or with another
/// severity, when a diagnostic of an element does not stand under the
/// name of its element, and when a required missing input stands among
/// those that only keep further options unavailable, or the other way
/// round.
#[test]
fn diagnostics_and_missing_inputs_are_all_printed() {
    let case = multi_unit_plant();
    let evaluation = &case.evaluation;
    let model = report(&case);
    let expected: Vec<(Severity, String)> = (evaluation.diagnostics.iter())
        .map(|entry| (entry.severity, format!("{}: {}", entry.code, entry.message)))
        .collect();
    let found: Vec<(Severity, String)> = (notices(section(&model, "diagnostics-of-the-study")))
        .into_iter()
        .map(|(severity, text)| (severity, text.to_string()))
        .collect();
    assert_eq!(found, expected);
    assert_eq!(
        found
            .iter()
            .map(|(severity, _)| *severity)
            .collect::<Vec<_>>(),
        [
            Severity::Error,
            Severity::Warning,
            Severity::Warning,
            Severity::Info
        ]
    );
    let of_elements = section(&model, "diagnostics-of-the-elements");
    assert_eq!(paragraphs(of_elements), ["Relay 12 Element 4"]);
    assert_eq!(
        notices(of_elements)
            .iter()
            .map(|(severity, _)| *severity)
            .collect::<Vec<_>>(),
        [Severity::Error, Severity::Warning, Severity::Info]
    );

    let missing = section(&model, "missing-inputs");
    let incomplete = (evaluation.elements.iter())
        .find(|element| element.element_id == "code-inputs-missing")
        .unwrap();
    let required = rows(missing, "Inputs without which an element has no verdict");
    let optional = rows(missing, "Inputs that only keep further options unavailable");
    assert_eq!(required.len(), 1);
    assert_eq!(optional.len(), 1);
    let (first, second) = (&incomplete.missing[0], &incomplete.missing[1]);
    assert!(!first.required && second.required);
    assert_eq!(
        optional[0][..],
        [
            "Relay 11 Element 3",
            "GSU 1",
            first.description.as_str(),
            first.expects.as_str(),
            "value",
            "1a"
        ]
    );
    assert_eq!(required[0][2], second.description);
    assert_eq!(required[0][5], "");
}

// ---------------------------------------------------------------------------
// The one-line diagram
// ---------------------------------------------------------------------------

/// Architecture 21.1, item 4: the one-line diagram is printed as it was
/// handed over, in its place of the content table; without one the section
/// is left out; a drawing that does not meet the requirements is refused
/// with `invalidAssets`, after the three checks.
///
/// Fails when the drawing is changed or stands elsewhere, when a drawing
/// with a `foreignObject`, a script, an event attribute, an external
/// reference or a second document is printed, when a drawing that refers
/// only to its own parts is refused, and when the drawing is read before
/// the confirmation is checked.
#[test]
fn the_one_line_diagram_is_printed_or_refused() {
    let case = single_synchronous_unit();
    let build = |svg: &str| {
        build_report(
            &case.project,
            &case.evaluation,
            &ReportAssets {
                diagram_svg: Some(svg.to_string()),
            },
        )
    };
    let drawing = concat!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!-- one-line -->\n",
        "<svg xmlns=\"http://www.w3.org/2000/svg\" xmlns:xlink=\"http://www.w3.org/1999/xlink\" ",
        "viewBox=\"0 0 120 60\"><defs><linearGradient id=\"g\"/><path id=\"p\" d=\"M 0 0 L 5 5\"/>",
        "</defs><circle cx=\"30\" cy=\"30\" r=\"20\" fill=\"url(#g)\" stroke=\"#000\"/>",
        "<use xlink:href=\"#p\"/><use href='#p'/><svg x=\"1\"><text>G1 on line</text></svg>",
        "<image href=\"data:image/png;base64,AAAA\"/></svg>\n"
    );
    let model = build(drawing).unwrap();
    well_formed(&model, &case.evaluation);
    in_the_order_of_the_table(&model, &case.evaluation, true);
    assert_eq!(
        section(&model, "diagram").blocks,
        [ReportBlock::Diagram {
            caption: "One-line diagram".to_string(),
            svg: drawing.to_string()
        }]
    );
    assert!(build("<svg/>").is_ok());
    assert!(build("<SVG></SVG>").is_ok());
    // Words that only look like what is refused.
    assert!(build(concat!(
        "<svg><path id=\"section\" class=\"icon on\" d=\"M 0 0\"/>",
        "<text>Breaker on = closed; see the description of the script</text></svg>"
    ))
    .is_ok());

    let refused = [
        ("", "not an SVG document"),
        ("<html><svg/></html>", "not an SVG document"),
        ("<svg>", "not a complete SVG document"),
        ("<svg></svg></svg>", "more than one SVG document"),
        ("<svg/><svg/>", "more than one SVG document"),
        ("<svg></svg> text", "more than one SVG document"),
        ("<svg><foreignObject><p>x</p></foreignObject></svg>", "foreignObject"),
        ("<svg><script>alert(1)</script></svg>", "script"),
        ("<svg><a href=\"javascript:alert(1)\">x</a></svg>", "script"),
        ("<svg onload=\"run()\"></svg>", "event attribute"),
        ("<svg><rect ONCLICK='run()'/></svg>", "event attribute"),
        ("<svg onload = \"run()\"/>", "event attribute"),
        (
            "<svg><rect fill=\"red\"onclick=\"run()\"/></svg>",
            "event attribute",
        ),
        ("<svg><image href=\"https://example.invalid/a.png\"/></svg>", "external reference"),
        ("<svg><use xlink:href = 'other.svg#p'/></svg>", "external reference"),
        ("<svg><rect fill=\"url(other.svg#g)\"/></svg>", "external reference"),
        ("<svg><style>@import url(a.css);</style></svg>", "external reference"),
        (
            "<!DOCTYPE svg PUBLIC \"-//W3C//DTD SVG 1.1//EN\" \"http://www.w3.org/Graphics/SVG/1.1/DTD/svg11.dtd\"><svg/>",
            "not an SVG document",
        ),
        ("<svg><!DOCTYPE x><rect/></svg>", "document type"),
    ];
    for (svg, reason) in refused {
        match build(svg) {
            Err(ReportError::InvalidAssets(message)) => {
                assert!(message.contains(reason), "{svg}: {message}")
            }
            other => panic!("{svg}: {other:?}"),
        }
    }
    // The three checks come first: a project that is not confirmed is
    // answered with the state, whatever the drawing is.
    let mut not_confirmed = case.project.clone();
    not_confirmed.confirmation = None;
    let built = build_report(
        &not_confirmed,
        &case.evaluation,
        &ReportAssets {
            diagram_svg: Some("<html/>".to_string()),
        },
    );
    assert!(
        matches!(built, Err(ReportError::NotConfirmed(_))),
        "{built:?}"
    );
    // The JSON form hands the reason on.
    let error = build_report_json(
        &serde_json::to_string(&case.project).unwrap(),
        &serde_json::to_string(&case.evaluation).unwrap(),
        "{\"diagramSvg\":\"<html/>\"}",
    )
    .unwrap_err();
    assert!(
        error.starts_with("{\"invalidAssets\":\"the one-line diagram"),
        "{error}"
    );
}

// ---------------------------------------------------------------------------
// The document "Recommendations"
// ---------------------------------------------------------------------------

/// Architecture 21.4: the document has its title and its fixed notice at
/// the top, repeats what was evaluated, the confirmation and the headline,
/// and has one entry for every enabled element that is non-compliant, in
/// the order of the report, and for no other element.
///
/// Fails when the notice is not the text of the catalogue or not the
/// first block, when the confirmation or the headline is missing, when a
/// non-compliant element has no entry or an element of another status has
/// one, when the entries stand in another order, and when a document
/// without an entry does not say "No element is non-compliant." below the
/// headline.
#[test]
fn the_recommendations_have_an_entry_for_every_non_compliant_element() {
    for case in cases() {
        let document = recommendations(&case);
        assert_eq!(document.title, "Recommendations");
        let head = &document.sections[0];
        assert_eq!(
            (head.kind, head.title.as_str()),
            (ReportSectionKind::Basis, "What was evaluated")
        );
        assert_eq!(
            head.blocks[0],
            ReportBlock::Notice {
                severity: Severity::Warning,
                text: catalog().recommendations_notice
            }
        );
        assert_eq!(
            head.blocks[1..],
            section(&report(&case), "what-was-evaluated").blocks[..]
        );
        assert_eq!(
            paragraphs(head),
            ["Plant information confirmed by C. Confirmer on 2026-12-21."]
        );
        let summary = &document.sections[1];
        assert_eq!(summary.kind, ReportSectionKind::Summary);
        let non_compliant: Vec<&ElementResult> = (case.evaluation.elements.iter())
            .filter(|element| element.enabled && element.status == Status::NonCompliant)
            .collect();
        assert_eq!(
            paragraphs(summary).len(),
            if non_compliant.is_empty() { 2 } else { 1 },
            "{}",
            case.name
        );
        let entries = &document.sections[2..];
        assert_eq!(entries.len(), non_compliant.len(), "{}", case.name);
        for (entry, element) in entries.iter().zip(non_compliant) {
            assert_eq!(entry.kind, ReportSectionKind::Recommendation);
            assert_eq!(entry.id, format!("recommendation-{}", element.element_id));
            assert_eq!(entry.element_id.as_ref(), Some(&element.element_id));
            assert_eq!(
                entry.title,
                format!("{} {}", element.device_name, element.element_label)
            );
        }
    }
    assert_eq!(
        paragraphs(&recommendations(&hybrid_plant()).sections[1]),
        ["3 compliant", "No element is non-compliant."]
    );
    assert_eq!(recommendations(&asynchronous_plant()).sections.len(), 5);
    assert_eq!(recommendations(&multi_unit_plant()).sections.len(), 4);
}

/// Architecture 21.4, items 4 and 5: an entry gives, for every available
/// option, the bound on the setting that the engine wrote, under "at
/// least" for a pickup and "at most" for a reach or a control voltage,
/// with the configuration that governs the option, and nothing else as a
/// limit.
///
/// Fails when a bound is printed under the wrong label, when a limit of
/// Table 1 in primary or relay quantities is printed in the document,
/// when an option that is not available has a limit, when the mark
/// "allows the most" is missing or on another option, when a requirement
/// that is no single number is given as a number or without its sentence
/// and the plot, when the options that inputs would open are not listed
/// with what is expected, when the present setting is missing, and when
/// the entry proposes a value the evaluation does not hold.
#[test]
fn an_entry_gives_the_limit_of_every_available_option_and_nothing_else() {
    let case = asynchronous_plant();
    let evaluation = &case.evaluation;
    let document = recommendations(&case);
    let element = |id: &str| {
        (evaluation.elements.iter())
            .find(|element| element.element_id == id)
            .unwrap()
    };

    // A pickup: "at least".
    let pickup = element("e51");
    let entry = section(&document, "recommendation-e51");
    assert_eq!(value(entry, "Element"), Some("51F1"));
    assert_eq!(value(entry, "Relay or trip unit"), Some("Relay 11"));
    assert_eq!(value(entry, "Status"), Some("Non-compliant"));
    assert_eq!(value(entry, "Mark"), None);
    let setting = &pickup.settings[0];
    assert_eq!(
        rows(entry, "Present setting"),
        [&vec![
            "Pickup".to_string(),
            setting.entered.clone(),
            setting.relay_secondary.as_ref().unwrap().text.clone(),
            setting.actual_primary.as_ref().unwrap().text.clone(),
        ]]
    );
    let limits = rows(entry, "Limit of every available option");
    let bound = |option: usize| pickup.options[option].limit.as_ref().unwrap();
    assert_eq!(limits.len(), 2);
    assert_eq!(
        limits[0][..],
        [
            "5a",
            "at least",
            bound(0).in_setting_unit.as_str(),
            "Feeder 1 + Feeder 2",
            "allows the most"
        ]
    );
    // Option 5b: no single number. The sentence and the plot.
    assert_eq!(limits[1][..], ["5b", "", "", "Feeder 1 + Feeder 2", ""]);
    assert_eq!(
        rows(entry, "Requirements that are no single number"),
        [&vec!["5b".to_string(), bound(1).statement.clone()]]
    );
    assert!(entry.blocks.contains(&ReportBlock::TccPlot {
        caption: "Time-current diagram".to_string(),
        plot: pickup.tcc_plot.clone().unwrap()
    }));
    // The rows of Table 1 of the available options, and of no other.
    let table_1: Vec<&str> = (rows(entry, "Rows of Table 1 applied").iter())
        .map(|row| row[0].as_str())
        .collect();
    assert_eq!(table_1, ["5a", "5b"]);
    // The option that inputs would open, with what is expected.
    let opening = &pickup.options[2].missing[0];
    assert_eq!(
        rows(entry, "Options that further inputs would open"),
        [&vec![
            "5c".to_string(),
            "GSU 1".to_string(),
            opening.description.clone(),
            opening.expects.clone()
        ]]
    );
    let printed = printed_texts(&document);
    for option in &pickup.options[3..] {
        assert!(!printed.contains(&option.availability_reason));
    }
    assert!(notices(entry).is_empty());

    // A reach: "at most"; the element extends Table 1 and says so, with
    // the statement of the entry in full.
    let entry = section(&document, "recommendation-e21");
    let reach = element("e21");
    assert_eq!(value(entry, "Mark"), Some("extends Table 1"));
    let limits = rows(entry, "Limit of every available option");
    assert_eq!(
        limits[0][..3],
        [
            "4",
            "at most",
            reach.options[0]
                .limit
                .as_ref()
                .unwrap()
                .in_setting_unit
                .as_str()
        ]
    );
    let extends = (evaluation.basis.iter())
        .find(|entry| entry.extends_table1)
        .unwrap();
    assert_eq!(
        value(entry, &extends.title),
        Some(extends.statement.as_str())
    );
    assert!(rows(entry, "Requirements that are no single number").is_empty());
    assert!(!entry
        .blocks
        .iter()
        .any(|block| matches!(block, ReportBlock::RxPlot { .. })));

    // A control voltage: "at most"; with an override, the status text
    // says so and the notice on an override stands in the entry.
    let entry = section(&document, "recommendation-e51c");
    assert_eq!(value(entry, "Status"), Some("Non-compliant (override)"));
    assert_eq!(
        rows(entry, "Limit of every available option")[0][1],
        "at most"
    );
    assert_eq!(
        notices(entry),
        [(Severity::Warning, catalog().override_notice.as_str())]
    );

    // No limit in another form, and no outcome of the comparison: the
    // document proposes nothing and repeats no verdict beyond the status.
    for element in &evaluation.elements {
        for option in &element.options {
            let Some(limit) = &option.limit else { continue };
            for other in [&limit.primary, &limit.secondary, &limit.max_reach_at_mta] {
                let text = &other.as_ref().unwrap().text;
                assert!(!printed.contains(text.as_str()), "{text}");
            }
            let margin = &option.margin_percent.as_ref().unwrap().text;
            assert!(!printed.contains(margin.as_str()), "{margin}");
        }
    }
    // The compliant element has no entry and none of its texts.
    let compliant = element("e67");
    assert!(!printed.contains("67F1"));
    assert!(!printed.contains(&compliant.status_reason));
}

/// Architecture 21.4, item 4, last two points: a limit that was formed
/// without a de-selected state, or with a Real Power entered by the user,
/// says so in its own entry.
///
/// Fails when the statement of the entry `configurations` as selected by
/// the user is not in the entry, when the Real Power values the user
/// entered are not listed with name and reference, when an input that the
/// user did not enter for a configuration is listed among them, and when
/// the statement of an entry the software formed by default is repeated.
#[test]
fn an_entry_says_what_its_limits_rest_on() {
    let case = multi_unit_plant();
    let evaluation = &case.evaluation;
    let document = recommendations(&case);
    let configurations = (evaluation.basis.iter())
        .find(|entry| entry.key == "configurations")
        .unwrap();
    let entered = &evaluation.configurations.groups[0].states[1].real_power[1];
    for id in ["code-does-not-meet-elected-option", "code-meets-no-option"] {
        let entry = section(&document, &format!("recommendation-{id}"));
        assert_eq!(
            value(entry, &configurations.title),
            Some(configurations.statement.as_str()),
            "{id}"
        );
        let real_power = rows(
            entry,
            "Real Power entered by the user that the element used",
        );
        if id == "code-meets-no-option" {
            assert_eq!(
                real_power,
                [&vec![
                    "Real Power of STG in CTG1 + STG".to_string(),
                    entered.mw.as_ref().unwrap().text.clone(),
                    entered.reference.clone()
                ]]
            );
        } else {
            assert!(real_power.is_empty());
        }
        // The elected option is not met: its limit is given like that of
        // every available option.
        assert_eq!(rows(entry, "Limit of every available option").len(), 2);
    }
    let printed = printed_texts(&document);
    let choice = &evaluation.basis[0];
    assert!(!printed.contains(&choice.statement));

    // Where the software formed the configurations, no entry repeats the
    // statement.
    let case = asynchronous_plant();
    let document = recommendations(&case);
    let configurations = (case.evaluation.basis.iter())
        .find(|entry| entry.key == "configurations")
        .unwrap();
    assert!(!printed_texts(&document).contains(&configurations.statement));
}

// ---------------------------------------------------------------------------
// The bindings
// ---------------------------------------------------------------------------

/// The keys of the objects of a TypeScript declaration.
fn declared(declaration: &str, key: &str) -> bool {
    declaration.contains(&format!("{key}:")) || declaration.contains(&format!("\"{key}\":"))
}

/// Architecture 21.1: the model is exported to TypeScript, and the
/// interface reads the JSON of a model by the generated bindings.
///
/// Fails when the JSON of a model of the tests holds a key, a kind of
/// section, a type of block or a severity that the generated declarations
/// do not have, when a block lacks a key its declaration requires, and
/// when a model does not come back from its JSON unchanged.
#[test]
fn a_model_serialises_to_the_generated_bindings() {
    let cfg = ts_rs::Config::default();
    let model_ts = ReportModel::export_to_string(&cfg).unwrap();
    let section_ts = ReportSection::export_to_string(&cfg).unwrap();
    let kind_ts = ReportSectionKind::export_to_string(&cfg).unwrap();
    let block_ts = ReportBlock::export_to_string(&cfg).unwrap();
    let field_ts = ReportField::export_to_string(&cfg).unwrap();
    let severity_ts = Severity::export_to_string(&cfg).unwrap();
    // What each type of block holds, as the declaration has it.
    let keys_of_a_block = |name: &str| -> Vec<&str> {
        let start = block_ts
            .find(&format!("\"type\": \"{name}\""))
            .unwrap_or_else(|| panic!("ReportBlock.ts has no block {name}"));
        let rest = &block_ts[start..];
        let end = rest.find('}').unwrap_or(rest.len());
        rest[..end]
            .split(',')
            .filter_map(|part| part.split(':').next())
            .map(|key| key.trim().trim_matches('"'))
            .filter(|key| !key.is_empty())
            .collect()
    };
    let mut seen_blocks = BTreeSet::new();
    let mut seen_kinds = BTreeSet::new();
    let mut models = Vec::new();
    for case in cases() {
        let with_diagram = build_report(
            &case.project,
            &case.evaluation,
            &ReportAssets {
                diagram_svg: Some("<svg/>".to_string()),
            },
        )
        .unwrap();
        models.extend([with_diagram, recommendations(&case)]);
    }
    for model in &models {
        let json = serde_json::to_value(model).unwrap();
        let back: ReportModel = serde_json::from_value(json.clone()).unwrap();
        assert_eq!(&back, model);
        for key in json.as_object().unwrap().keys() {
            assert!(declared(&model_ts, key), "ReportModel.ts lacks {key}");
        }
        for section in json["sections"].as_array().unwrap() {
            for key in section.as_object().unwrap().keys() {
                assert!(declared(&section_ts, key), "ReportSection.ts lacks {key}");
            }
            let kind = section["kind"].as_str().unwrap();
            assert!(kind_ts.contains(&format!("\"{kind}\"")), "{kind}");
            seen_kinds.insert(kind.to_string());
            for block in section["blocks"].as_array().unwrap() {
                let name = block["type"].as_str().unwrap();
                let declared_keys = keys_of_a_block(name);
                let mut keys: Vec<&str> = (block.as_object().unwrap().keys())
                    .map(String::as_str)
                    .collect();
                keys.sort_unstable();
                let mut expected = declared_keys.clone();
                expected.sort_unstable();
                assert_eq!(keys, expected, "block {name}");
                seen_blocks.insert(name.to_string());
                if let Some(severity) = block.get("severity").and_then(Value::as_str) {
                    assert!(severity_ts.contains(&format!("\"{severity}\"")));
                }
                for row in block
                    .get("rows")
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                {
                    if let Some(row) = row.as_object() {
                        for key in row.keys() {
                            assert!(declared(&field_ts, key), "ReportField.ts lacks {key}");
                        }
                    }
                }
            }
        }
    }
    // The models of the tests hold every type of block and every kind of
    // section, so that each was held against its declaration.
    assert_eq!(
        seen_blocks.iter().map(String::as_str).collect::<Vec<_>>(),
        [
            "diagram",
            "fields",
            "notice",
            "paragraph",
            "rxPlot",
            "steps",
            "table",
            "tccPlot"
        ]
    );
    assert_eq!(
        seen_kinds.iter().map(String::as_str).collect::<Vec<_>>(),
        [
            "assumptions",
            "basis",
            "diagnostics",
            "diagram",
            "element",
            "exclusions",
            "identification",
            "notSupported",
            "recommendation",
            "summary"
        ]
    );
}

/// The plots and the calculation steps of an evaluation reach the model
/// as the evaluation holds them (architecture 17.5 and 21.1, item 5).
///
/// Fails when a plot or a step is changed, dropped or repeated on the way
/// into the model, and when the plot of a device is not in the summary.
#[test]
fn plots_and_steps_are_carried_whole() {
    for case in cases() {
        let model = report(&case);
        for element in &case.evaluation.elements {
            let page = section(&model, &format!("element-{}", element.element_id));
            let rx: Vec<_> = (page.blocks.iter())
                .filter_map(|block| match block {
                    ReportBlock::RxPlot { plot, .. } => Some(plot),
                    _ => None,
                })
                .collect();
            assert_eq!(rx, element.rx_plot.iter().collect::<Vec<_>>());
            let tcc: Vec<_> = (page.blocks.iter())
                .filter_map(|block| match block {
                    ReportBlock::TccPlot { plot, .. } => Some(plot),
                    _ => None,
                })
                .collect();
            assert_eq!(tcc, element.tcc_plot.iter().collect::<Vec<_>>());
            let steps: Vec<_> = (page.blocks.iter())
                .filter_map(|block| match block {
                    ReportBlock::Steps { steps, .. } => Some(steps),
                    _ => None,
                })
                .collect();
            let expected: Vec<_> = (element.settings.iter())
                .map(|setting| &setting.steps)
                .chain(element.options.iter().map(|option| &option.steps))
                .filter(|steps| !steps.is_empty())
                .collect();
            assert_eq!(steps, expected, "{}", element.element_id);
        }
        let of_devices: Vec<_> = (section(&model, "summary").blocks.iter())
            .filter_map(|block| match block {
                ReportBlock::TccPlot { plot, .. } => Some(plot),
                _ => None,
            })
            .collect();
        let expected: Vec<_> = (case.evaluation.devices.iter())
            .filter_map(|device| device.tcc_plot.as_ref())
            .collect();
        assert_eq!(of_devices, expected);
        assert!(!expected.is_empty());
    }
}
