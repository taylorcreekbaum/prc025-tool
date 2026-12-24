//! Tests of the result contract that read no case fixture (architecture 17
//! and 22): the evaluation sample holds the whole contract and agrees with
//! itself, and `evaluate` returns the part of a result that needs no
//! calculation.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::{json, Value};
use ts_rs::TS;

use super::{
    code_names, first_names, rows_under, rules_between, samples, union_values, V1_FIXTURE,
    V2_FIXTURE,
};
use crate::catalog::{self, BasisOrigin, DiagnosticCode, NotSupportedCode, StatusCode};
use crate::model::*;
use crate::result::*;
use crate::{
    evaluate, load_project, new_project, parse_project, study_fingerprint, version, STANDARD,
};

// ---------------------------------------------------------------------------
// The declared types of the contract
// ---------------------------------------------------------------------------

/// What the TypeScript declaration of a type says about its values.
enum Shape {
    /// A record: its fields with the type of each, in the order declared.
    Record(Vec<(String, String)>),
    /// A closed set of names.
    Names(Vec<String>),
    /// A union of records of the model, which no result holds.
    Union,
}

/// Every declared type an `Evaluation` can hold, by name, with the module
/// that declares it (`result`, `model`, `catalog` or `catalog_basis`).
struct Declared(BTreeMap<String, (String, Shape)>);

impl ts_rs::TypeVisitor for Declared {
    fn visit<T: TS + 'static + ?Sized>(&mut self) {
        // Lists, optional values and the built-in types have no file.
        if T::output_path().is_none() {
            return;
        }
        let cfg = ts_rs::Config::default();
        let name = T::name(&cfg);
        if self.0.contains_key(&name) {
            return;
        }
        let module = std::any::type_name::<T>()
            .split("::")
            .nth(1)
            .unwrap_or_default()
            .to_string();
        self.0.insert(name, (module, shape(&T::decl(&cfg))));
        T::visit_dependencies(self);
    }
}

fn declared_types() -> Declared {
    let mut declared = Declared(BTreeMap::new());
    ts_rs::TypeVisitor::visit::<Evaluation>(&mut declared);
    declared
}

/// The fields of a record of the contract, in the order declared.
fn fields_of(declared: &Declared, name: &str) -> Vec<String> {
    match declared.0.get(name) {
        Some((_, Shape::Record(fields))) => fields.iter().map(|(field, _)| field.clone()).collect(),
        _ => panic!("{name} is no record of the contract"),
    }
}

/// The names of a closed set of the contract, in the order declared.
fn names_of(declared: &Declared, name: &str) -> Vec<String> {
    match declared.0.get(name) {
        Some((_, Shape::Names(names))) => names.clone(),
        _ => panic!("{name} is no closed set of the contract"),
    }
}

/// The parts of `text` between the separators that stand outside every
/// bracket.
fn top_level(text: &str, separators: &[char]) -> Vec<String> {
    let mut parts = vec![String::new()];
    let mut depth = 0;
    for character in text.chars() {
        match character {
            '{' | '[' | '<' | '(' => depth += 1,
            '}' | ']' | '>' | ')' => depth -= 1,
            _ => {}
        }
        if depth == 0 && separators.contains(&character) {
            parts.push(String::new());
        } else if let Some(part) = parts.last_mut() {
            part.push(character);
        }
    }
    parts
}

fn shape(declaration: &str) -> Shape {
    // Without the comments of the fields.
    let mut text = String::new();
    let mut rest = declaration;
    while let Some(start) = rest.find("/**") {
        text.push_str(&rest[..start]);
        let end = rest[start..].find("*/").expect("a closed comment");
        rest = &rest[start + end + 2..];
    }
    text.push_str(rest);
    let body = text
        .split_once(" = ")
        .expect("a type alias")
        .1
        .trim()
        .trim_end_matches(';')
        .trim();
    if body.starts_with('"') {
        return Shape::Names(union_values(&text));
    }
    if top_level(body, &['|', '&']).len() > 1 {
        return Shape::Union;
    }
    let fields = body
        .strip_prefix('{')
        .and_then(|inner| inner.strip_suffix('}'))
        .unwrap_or_else(|| panic!("not a record: {body}"));
    Shape::Record(
        top_level(fields, &[','])
            .iter()
            .filter(|field| !field.trim().is_empty())
            .map(|field| {
                let (name, type_of) = field.split_once(':').expect("a field with its type");
                (name.trim().to_string(), type_of.trim().to_string())
            })
            .collect(),
    )
}

/// What a value of the contract shows of its types.
#[derive(Default)]
struct Shown {
    /// Every field met, as (type, field), with whether one of the values
    /// met holds something: a text that is not empty, a list with an entry,
    /// a number, a record, a name, or `true`.
    fields: BTreeMap<(String, String), bool>,
    /// Every name of a closed set met, as (type, name).
    names: BTreeSet<(String, String)>,
}

/// Reads `value` as a value of the declared type `type_of` and notes what
/// it shows. Returns whether the value holds something.
fn read(declared: &Declared, type_of: &str, value: &Value, shown: &mut Shown) -> bool {
    let type_of = type_of.trim();
    if let Some(inner) = type_of.strip_suffix("| null") {
        if value.is_null() {
            return false;
        }
        return read(declared, inner, value, shown) || inner.trim() == "boolean";
    }
    if let Some(item) = type_of
        .strip_prefix("Array<")
        .and_then(|rest| rest.strip_suffix('>'))
    {
        let entries = value
            .as_array()
            .unwrap_or_else(|| panic!("{type_of}: {value} is no list"));
        for entry in entries {
            read(declared, item, entry, shown);
        }
        return !entries.is_empty();
    }
    match type_of {
        "string" => !value
            .as_str()
            .unwrap_or_else(|| panic!("{value} is no text"))
            .is_empty(),
        "number" => {
            assert!(value.is_number(), "{value} is no number");
            true
        }
        // An optional statement holds something as soon as it is made; a
        // plain one when it is true, which an empty result never is.
        "boolean" => value
            .as_bool()
            .unwrap_or_else(|| panic!("{value} is neither true nor false")),
        name => match declared.0.get(name).map(|(_, shape)| shape) {
            Some(Shape::Record(fields)) => {
                for (field, type_of) in fields {
                    let member = value
                        .get(field)
                        .unwrap_or_else(|| panic!("a {name} without {field}: {value}"));
                    let holds = read(declared, type_of, member, shown);
                    *shown
                        .fields
                        .entry((name.to_string(), field.clone()))
                        .or_default() |= holds;
                }
                true
            }
            Some(Shape::Names(_)) => {
                let text = value
                    .as_str()
                    .unwrap_or_else(|| panic!("{name}: {value} is no name"));
                shown.names.insert((name.to_string(), text.to_string()));
                true
            }
            Some(Shape::Union) => panic!("{name} is a union of records: no result holds one"),
            None => panic!("{name} is no declared type of the contract"),
        },
    }
}

// ---------------------------------------------------------------------------
// The evaluation sample
// ---------------------------------------------------------------------------

/// Fields that no value of the sample can hold, each with its reason.
const NOT_SHOWN: &[(&str, &str)] = &[
    // True where a distance element operates at the load point of an
    // option. No distance element of the sample fails an option.
    ("RxLoadPoint", "operates"),
];

/// The sample holds every type of the result contract, every field of each
/// filled at least once, and every name of every closed set of a result.
/// The types of the model that a result echoes (`ProjectInfo`,
/// `StudySettings`, `Application` and the like) are held by the project
/// sample, and the diagnostics have their own table.
///
/// Fails when a type, a field or a name is added to `result.rs`, or a
/// status code, a "not supported" reason, an origin or an effect to the
/// catalogue, and `samples::full_evaluation` is not extended; when
/// `result.rs` declares a type that no part of an `Evaluation` holds; and
/// when a case is taken out of the sample.
#[test]
fn sample_holds_every_type_and_every_variant() {
    let declared = declared_types();
    for line in include_str!("../result.rs").lines() {
        let Some(rest) = line
            .strip_prefix("pub struct ")
            .or_else(|| line.strip_prefix("pub enum "))
        else {
            continue;
        };
        let name: String = rest.chars().take_while(|c| c.is_alphanumeric()).collect();
        assert!(
            declared.0.contains_key(&name),
            "no part of an Evaluation holds a {name}"
        );
    }

    let sample = serde_json::to_value(samples::full_evaluation()).unwrap();
    let mut shown = Shown::default();
    read(&declared, "Evaluation", &sample, &mut shown);
    let mut lacking = Vec::new();
    for (name, (module, shape)) in &declared.0 {
        match shape {
            Shape::Record(fields) if module == "result" => {
                for (field, _) in fields {
                    let holds = shown
                        .fields
                        .get(&(name.clone(), field.clone()))
                        .copied()
                        .unwrap_or(false);
                    let excepted = NOT_SHOWN.contains(&(name.as_str(), field.as_str()));
                    assert!(
                        !(holds && excepted),
                        "{name}.{field} is shown: take it off the list of exceptions"
                    );
                    if !holds && !excepted {
                        lacking.push(format!("{name}.{field}"));
                    }
                }
            }
            Shape::Names(names)
                if module == "result"
                    || (module.starts_with("catalog") && name != "DiagnosticCode") =>
            {
                for value in names {
                    if !shown.names.contains(&(name.clone(), value.clone())) {
                        lacking.push(format!("{name} {value}"));
                    }
                }
            }
            _ => {}
        }
    }
    assert!(lacking.is_empty(), "the sample does not show: {lacking:#?}");
    // The closed sets of the catalogue that a result carries were read.
    for name in [
        "StatusCode",
        "NotSupportedCode",
        "BasisOrigin",
        "AssumptionEffect",
    ] {
        assert!(declared.0[name].0.starts_with("catalog"), "{name}");
    }
}

/// Architecture 16.2, 16.3 and 22: every status code is shown by an element
/// with the status the catalogue gives the code, every "not supported"
/// reason with the texts of the catalogue, lifted and not lifted, and every
/// kind of basis entry.
///
/// Fails when a status code or a reason is added to the catalogue and the
/// sample does not show it, when an element of the sample carries a code
/// under another status than the catalogue states, when a reason is
/// re-worded in the sample, and when a kind of entry is left out.
#[test]
fn sample_shows_every_status_code_reason_and_kind_of_entry() {
    let sample = samples::full_evaluation();
    let known = catalog::status_codes();
    assert_eq!(known.len(), StatusCode::ALL.len());
    for info in &known {
        let with_code: Vec<&ElementResult> = sample
            .elements
            .iter()
            .filter(|element| element.status_code == info.code)
            .collect();
        assert!(!with_code.is_empty(), "no element shows {}", info.code);
        for element in with_code {
            assert_eq!(element.status, info.status, "{}", element.element_id);
            assert!(!element.status_reason.is_empty(), "{}", element.element_id);
        }
    }

    let reasons = catalog::not_supported();
    assert_eq!(reasons.len(), NotSupportedCode::ALL.len());
    for info in &reasons {
        let raised: Vec<&NotSupportedReason> = sample
            .elements
            .iter()
            .flat_map(|element| &element.not_supported)
            .filter(|reason| reason.code == info.code)
            .collect();
        assert!(!raised.is_empty(), "no element shows {}", info.code);
        for reason in raised {
            assert!(fills(&info.text, &reason.text), "{}", reason.text);
            assert!(
                fills(&info.way_forward, &reason.way_forward),
                "{}",
                reason.way_forward
            );
        }
    }
    for element in &sample.elements {
        let open = element.not_supported.iter().any(|reason| !reason.lifted);
        let lifted = element.not_supported.iter().any(|reason| reason.lifted);
        let id = &element.element_id;
        // A reason that is not lifted leaves no verdict.
        assert!(!(open && verdict(element.status)), "{id}");
        if element.status == Status::NotSupported {
            assert!(open, "{id}: not supported without a reason");
        }
        // Only an override of kind calculation lifts a reason.
        if lifted {
            let kind = element
                .override_result
                .as_ref()
                .map(|determined| determined.kind);
            assert_eq!(kind, Some(OverrideKind::Calculation), "{id}");
        }
    }
    let all_reasons = || {
        sample
            .elements
            .iter()
            .flat_map(|element| &element.not_supported)
    };
    assert!(all_reasons().any(|reason| reason.lifted));
    assert!(all_reasons().any(|reason| !reason.lifted));
    // The run without an override names reasons and Errors by their codes.
    let without = || {
        sample
            .elements
            .iter()
            .filter_map(|element| element.override_result.as_ref())
            .map(|determined| &determined.without_override)
    };
    assert!(without().any(|run| !run.not_supported.is_empty()));
    assert!(without().any(|run| !run.errors.is_empty()));

    let kinds: BTreeSet<String> = sample
        .basis
        .iter()
        .map(|entry| {
            serde_json::to_value(entry.kind)
                .unwrap()
                .as_str()
                .unwrap()
                .to_string()
        })
        .collect();
    for kind in names_of(&declared_types(), "BasisKind") {
        assert!(kinds.contains(&kind), "no entry of the kind {kind}");
    }
}

/// Whether `text` is the text of the catalogue with its places for names
/// filled in.
fn fills(template: &str, text: &str) -> bool {
    let fixed: Vec<&str> = template.split("{name}").collect();
    let Some((first, others)) = fixed.split_first() else {
        return false;
    };
    let Some(mut rest) = text.strip_prefix(first) else {
        return false;
    };
    if others.is_empty() {
        return rest.is_empty();
    }
    for (index, part) in others.iter().enumerate() {
        if index + 1 == others.len() {
            return rest.ends_with(part);
        }
        match rest.find(part) {
            Some(at) => rest = &rest[at + part.len()..],
            None => return false,
        }
    }
    true
}

fn verdict(status: Status) -> bool {
    matches!(status, Status::Compliant | Status::NonCompliant)
}

/// Whether the status of an element rests on its override (architecture
/// 17.2): a statement, an own evaluation, a verdict of a run with an
/// override of kind calculation, or an exclusion or a "not applicable" that
/// holds only with that override.
fn rests_on_override(element: &ElementResult) -> bool {
    let Some(determined) = &element.override_result else {
        return false;
    };
    match determined.kind {
        OverrideKind::NotSubject => element.status_code == StatusCode::NotSubjectByStatement,
        OverrideKind::OwnEvaluation => element.status == Status::EntityEvaluated,
        OverrideKind::Calculation => {
            verdict(element.status)
                || (matches!(element.status, Status::Excluded | Status::NotApplicable)
                    && determined.without_override.status != element.status)
        }
    }
}

/// Whether the result of an element holds the parts of the run without its
/// override (architecture 16.4, result rule 3): always for a statement and
/// an own evaluation, which change the status and nothing else, and for a
/// calculation where rule 2 of architecture 16.1 decides: a required text
/// of the override is empty (16.4, rule 5), or `override-invalid` is raised.
fn holds_run_without_override(element: &ElementResult) -> bool {
    let Some(determined) = &element.override_result else {
        return false;
    };
    if determined.kind != OverrideKind::Calculation {
        return true;
    }
    let entered_number = determined.fields.iter().any(|entered| {
        matches!(
            entered.field,
            OverrideField::Load | OverrideField::VoltageKv
        )
    });
    let lacks_a_text = [
        (&determined.reason, true),
        (&determined.reference, entered_number),
        (&determined.by, true),
        (&determined.date, true),
    ]
    .iter()
    .any(|(text, required)| *required && text.trim().is_empty());
    let invalid = element
        .diagnostics
        .iter()
        .any(|diagnostic| diagnostic.code == DiagnosticCode::OverrideInvalid);
    lacks_a_text || invalid
}

/// The counts of architecture 17.2, taken from the elements.
fn counted(elements: &[ElementResult]) -> Summary {
    let mut summary = Summary::default();
    for element in elements {
        if !element.enabled {
            summary.disabled += 1;
            continue;
        }
        summary.total += 1;
        let by_calculation = element
            .override_result
            .as_ref()
            .is_some_and(|determined| determined.kind == OverrideKind::Calculation);
        let count = match (element.status, by_calculation) {
            (Status::Compliant, false) => &mut summary.compliant,
            (Status::Compliant, true) => &mut summary.compliant_by_override,
            (Status::NonCompliant, false) => &mut summary.non_compliant,
            (Status::NonCompliant, true) => &mut summary.non_compliant_by_override,
            (Status::Incomplete, _) => &mut summary.incomplete,
            (Status::NotSupported, _) => &mut summary.not_supported,
            (Status::EntityEvaluated, _) => &mut summary.entity_evaluated,
            (Status::Excluded, _) => &mut summary.excluded,
            (Status::NotApplicable, _) => &mut summary.not_applicable,
        };
        *count += 1;
        if element.status_code == StatusCode::NotSubjectByStatement {
            summary.not_applicable_by_statement += 1;
        }
        if element.extends_table1 {
            summary.extended_beyond_table1 += 1;
        }
    }
    summary
}

/// Architecture 17.2 on the sample: the counts of `Summary` are those of
/// the elements, every enabled element is in exactly one of the nine, a
/// result by override is counted apart, and each relay reports the worst
/// status of its enabled elements and how many of them rest on an override.
///
/// Fails when a status, an override or a count of the sample is changed
/// without the other, when the roll-up of a relay is not the worst status
/// in the order of section 16.1, when an element whose exclusion holds only
/// with its override is not counted in `byOverride`, and when a diagnostic
/// is listed both for the study and for an element.
#[test]
fn sample_counts_and_roll_ups_follow_the_rules() {
    let sample = samples::full_evaluation();
    let summary = &sample.summary;
    assert_eq!(*summary, counted(&sample.elements));
    assert_eq!(
        summary.total,
        summary.compliant
            + summary.compliant_by_override
            + summary.non_compliant
            + summary.non_compliant_by_override
            + summary.incomplete
            + summary.not_supported
            + summary.entity_evaluated
            + summary.excluded
            + summary.not_applicable
    );
    assert_eq!(
        summary.total + summary.disabled,
        sample.elements.len() as u32
    );
    // Every count is shown with a number of its own.
    let counts = serde_json::to_value(summary).unwrap();
    for (name, count) in counts.as_object().unwrap() {
        assert_ne!(count, &json!(0), "the sample shows no element under {name}");
    }
    assert!(summary.not_applicable_by_statement < summary.not_applicable);

    // Worst first (architecture 16.1, note 4).
    let rank = |status: Status| match status {
        Status::NonCompliant => 0,
        Status::Incomplete => 1,
        Status::NotSupported => 2,
        Status::EntityEvaluated => 3,
        Status::Compliant => 4,
        Status::Excluded => 5,
        Status::NotApplicable => 6,
    };
    let mut of_devices = Vec::new();
    for device in &sample.devices {
        let own: Vec<&ElementResult> = sample
            .elements
            .iter()
            .filter(|element| element.device_id == device.device_id)
            .collect();
        let ids: Vec<&String> = own.iter().map(|element| &element.element_id).collect();
        assert_eq!(device.element_ids.iter().collect::<Vec<_>>(), ids);
        let enabled = || own.iter().filter(|element| element.enabled);
        assert_eq!(
            device.status,
            enabled()
                .map(|element| element.status)
                .min_by_key(|status| rank(*status)),
            "{}",
            device.device_id
        );
        assert_eq!(
            device.by_override,
            enabled()
                .filter(|element| rests_on_override(element))
                .count() as u32,
            "{}",
            device.device_id
        );
        of_devices.extend(ids);
        let node = sample
            .nodes
            .iter()
            .find(|node| node.node_id == device.device_id)
            .unwrap_or_else(|| panic!("no roll-up for the node of {}", device.device_id));
        assert_eq!(node.status, device.status);
    }
    // Devices in the order of their elements; every element has its device.
    let all: Vec<&String> = sample
        .elements
        .iter()
        .map(|element| &element.element_id)
        .collect();
    assert_eq!(of_devices, all);
    // An exclusion that holds only with the override of the element counts
    // as by override and stays in `excluded`.
    assert!(sample
        .elements
        .iter()
        .any(|element| { element.status == Status::Excluded && rests_on_override(element) }));
    let by_override: u32 = sample.devices.iter().map(|device| device.by_override).sum();
    assert_eq!(
        by_override,
        summary.compliant_by_override
            + summary.non_compliant_by_override
            + summary.not_applicable_by_statement
            + summary.entity_evaluated
            + sample
                .elements
                .iter()
                .filter(|element| !verdict(element.status)
                    && element
                        .override_result
                        .as_ref()
                        .is_some_and(|determined| determined.kind == OverrideKind::Calculation)
                    && rests_on_override(element))
                .count() as u32
    );

    // Roll-up per node: the counts and the worst severity agree.
    let mut node_ids = BTreeSet::new();
    for node in &sample.nodes {
        assert!(node_ids.insert(&node.node_id), "{} twice", node.node_id);
        let worst = if node.errors > 0 {
            Some(Severity::Error)
        } else if node.warnings > 0 {
            Some(Severity::Warning)
        } else if node.infos > 0 {
            Some(Severity::Info)
        } else {
            None
        };
        assert_eq!(node.worst_severity, worst, "{}", node.node_id);
    }

    // A diagnostic is listed for the study or for elements, never for both,
    // and once in each element (architecture 17.3, item 2).
    for element in &sample.elements {
        for (index, diagnostic) in element.diagnostics.iter().enumerate() {
            assert!(!sample.diagnostics.contains(diagnostic), "{diagnostic:?}");
            assert!(
                !element.diagnostics[..index].contains(diagnostic),
                "{}: {diagnostic:?} twice",
                element.element_id
            );
        }
        // A disabled element is listed and nothing else (architecture 16.1).
        if !element.enabled {
            assert_eq!(element.status_code, StatusCode::ElementDisabled);
            assert!(element.derivation.is_none() && element.options.is_empty());
            assert!(element.basis.is_empty() && element.diagnostics.is_empty());
        }
    }
}

/// Architecture 16.4 on the sample: an override that needs a reason is
/// reported beside the run without it, and an election is not.
///
/// Fails when an element of the sample is given a status by statement or
/// by own evaluation without the override that makes it, when the entered
/// fields of an override are listed in another order than the rules give,
/// when the run without the override ends in a verdict without its
/// governing option and margin, when Exclusion 3 is shown without the
/// supervised element, when an override with an empty required field is
/// applied (a verdict, a governing option, a count by override) or is
/// shown without the missing input at that field, when a missing input
/// asks for a text of an override that is entered or not required, and
/// when the sample no longer shows an unfinished override.
#[test]
fn sample_override_results_follow_the_rules() {
    let sample = samples::full_evaluation();
    let order = names_of(&declared_types(), "OverrideField");
    let mut kinds = BTreeSet::new();
    let mut unfinished = Vec::new();
    for element in &sample.elements {
        let id = &element.element_id;
        let Some(determined) = &element.override_result else {
            assert_ne!(
                element.status_code,
                StatusCode::NotSubjectByStatement,
                "{id}"
            );
            assert_ne!(element.status, Status::EntityEvaluated, "{id}");
            continue;
        };
        kinds.insert(format!("{:?}", determined.kind));
        // Architecture 16.4, rule 5: the reason, the author and the date
        // are required, and the reference for a statement, an own
        // evaluation and an entered criterion or voltage. An empty one is
        // a required missing input at its field, and no other missing
        // input names these fields.
        let entered_number = determined.fields.iter().any(|entered| {
            matches!(
                entered.field,
                OverrideField::Load | OverrideField::VoltageKv
            )
        });
        let texts = [
            ("reason", &determined.reason, true),
            (
                "reference",
                &determined.reference,
                determined.kind != OverrideKind::Calculation || entered_number,
            ),
            ("by", &determined.by, true),
            ("date", &determined.date, true),
        ];
        let mut lacks_a_text = false;
        for (name, text, required) in texts {
            let path = format!("elementOverride.{name}");
            let asked: Vec<&MissingInput> = element
                .missing
                .iter()
                .filter(|missing| missing.at.path == path)
                .collect();
            let empty = required && text.trim().is_empty();
            lacks_a_text |= empty;
            assert_eq!(asked.len(), usize::from(empty), "{id}: {path}");
            for missing in asked {
                assert!(
                    missing.required && missing.kind == MissingKind::Value,
                    "{id}: {path}"
                );
                assert_eq!(missing.at.target, RefTarget::Element, "{id}: {path}");
                assert_eq!(missing.at.element_id.as_ref(), Some(id), "{id}: {path}");
            }
        }
        if lacks_a_text {
            // Architecture 16.1, rule 2 and note 2, and 16.4, result rule 3:
            // the override decides and is not applied, in no part. The
            // other parts are those of the run without it, and no option
            // governs.
            unfinished.push(id.clone());
            let invalid = element
                .diagnostics
                .iter()
                .any(|diagnostic| diagnostic.code == DiagnosticCode::OverrideInvalid);
            assert_eq!(element.status, Status::Incomplete, "{id}");
            assert_eq!(
                element.status_code,
                if invalid {
                    StatusCode::ModelError
                } else {
                    StatusCode::InputsMissing
                },
                "{id}"
            );
            assert!(
                element.governing_option.is_none() && element.governing_basis.is_none(),
                "{id}: an unfinished override with a governing option"
            );
            assert!(
                !rests_on_override(element),
                "{id}: counted by an override that is not applied"
            );
            let run = &determined.without_override;
            assert_eq!(element.application, run.application, "{id}");
            if let (Some(option), Some(margin)) = (&run.governing_option, &run.margin_percent) {
                let governing = element
                    .options
                    .iter()
                    .find(|listed| listed.option == *option)
                    .unwrap_or_else(|| panic!("{id}: Option {option} is not listed"));
                assert_eq!(governing.margin_percent.as_ref(), Some(margin), "{id}");
            }
        }
        let positions: Vec<usize> = determined
            .fields
            .iter()
            .map(|entered| {
                let name = serde_json::to_value(entered.field).unwrap();
                order.iter().position(|field| name == json!(field)).unwrap()
            })
            .collect();
        assert!(
            positions.windows(2).all(|pair| pair[0] < pair[1]),
            "{id}: {positions:?}"
        );
        for entered in &determined.fields {
            assert!(!entered.entered.is_empty(), "{id}");
            if entered.ratio.is_some() {
                assert!(
                    matches!(
                        entered.field,
                        OverrideField::Load | OverrideField::VoltageKv
                    ),
                    "{id}"
                );
                assert!(
                    entered.determined.is_some(),
                    "{id}: a ratio without the determined value"
                );
            }
        }
        match determined.kind {
            OverrideKind::Calculation => {
                assert!(!determined.fields.is_empty(), "{id}");
                assert!(determined.statement_type.is_none(), "{id}");
            }
            OverrideKind::NotSubject => {
                assert_eq!(
                    element.status_code,
                    StatusCode::NotSubjectByStatement,
                    "{id}"
                );
                assert!(determined.statement_type.is_some(), "{id}");
            }
            OverrideKind::OwnEvaluation => {
                assert_eq!(element.status_code, StatusCode::OwnEvaluation, "{id}");
                assert!(determined.statement_type.is_none(), "{id}");
            }
        }
        if determined.kind != OverrideKind::Calculation {
            // The override changes the status and nothing else.
            assert!(
                determined.fields.is_empty() && !determined.self_contained,
                "{id}"
            );
            assert!(
                element.governing_option.is_none() && element.governing_basis.is_none(),
                "{id}"
            );
        }
        let run = &determined.without_override;
        assert_eq!(verdict(run.status), run.governing_option.is_some(), "{id}");
        assert_eq!(verdict(run.status), run.margin_percent.is_some(), "{id}");
        assert_eq!(
            run.status_code == StatusCode::ModelError,
            !run.errors.is_empty(),
            "{id}"
        );
        let status_of_code = catalog::status_codes()
            .into_iter()
            .find(|info| info.code == run.status_code)
            .map(|info| info.status);
        assert_eq!(status_of_code, Some(run.status), "{id}");
    }
    assert_eq!(kinds.len(), 3, "{kinds:?}");
    assert!(
        !unfinished.is_empty(),
        "the sample shows no override with an empty required field"
    );
    assert!(sample.elements.iter().any(|element| {
        element
            .override_result
            .as_ref()
            .is_some_and(|determined| determined.self_contained)
    }));
    // An election is the tool's own verdict: no override result.
    assert!(sample.elements.iter().any(|element| {
        element.override_result.is_none()
            && element.elected_option.is_some()
            && verdict(element.status)
    }));
    for element in &sample.elements {
        if let Some(claim) = &element.exclusion {
            assert_eq!(
                claim.number == 3,
                claim.supervised_element.is_some(),
                "{}",
                element.element_id
            );
            assert_eq!(
                serde_json::to_value(claim.exclusion).unwrap(),
                json!(format!("e{}", claim.number))
            );
        }
    }
}

/// Architecture 10.1 to 10.3, 15 (rule 6), 16.1 (note 5), 17.3, 18 and 19.2
/// on the sample, with the order of lists that `result.rs` defines: what an
/// element says of its options, its missing inputs and its diagnostics
/// agrees, and every reference has the form of its target.
///
/// Fails when `optionsMet` leaves out an option that is met or lists one
/// that is not; when an option is `missingInputs` without saying what is
/// missing, or lists a missing input in another state; when a margin does
/// not have the sign of its outcome; when an element without a verdict has
/// a governing option; when a missing connection or component is addressed
/// otherwise than the table of section 19.2 gives (a port outside a power
/// connection, an edge, a field path for a component); when `neededBy`
/// names an option that does not list the input; when an input is required
/// on an element that is not `Incomplete`; when a Warning follows an Info
/// or an Error is not listed first; when the contradiction of kind and
/// curve is reported elsewhere than at the kind; and when the sample no
/// longer shows a missing input of every kind, a port, a reference to an
/// edge and both orders of severity.
#[test]
fn sample_options_missing_inputs_and_diagnostics_follow_the_rules() {
    let sample = samples::full_evaluation();
    let rank = |severity: Severity| match severity {
        Severity::Error => 0,
        Severity::Warning => 1,
        Severity::Info => 2,
    };
    let ranks = |list: &[Diagnostic]| -> Vec<u8> {
        list.iter()
            .map(|diagnostic| rank(diagnostic.severity))
            .collect()
    };
    let in_order = |list: &[Diagnostic]| ranks(list).windows(2).all(|pair| pair[0] <= pair[1]);
    // The ids set for each target (architecture 19.2).
    let ids_of_target = |at: &InputRef| {
        let set = (
            at.node_id.is_some(),
            at.element_id.is_some(),
            at.edge_id.is_some(),
        );
        set == match at.target {
            RefTarget::Project => (false, false, false),
            RefTarget::Node => (true, false, false),
            RefTarget::Element => (true, true, false),
            RefTarget::Edge => (false, false, true),
        }
    };
    let relay_input = |path: &str| {
        path.strip_prefix("component.inputs[")
            .and_then(|rest| rest.strip_suffix(']'))
            .is_some_and(|index| !index.is_empty() && index.chars().all(|c| c.is_ascii_digit()))
    };

    let mut forms = BTreeSet::new();
    for element in &sample.elements {
        let id = &element.element_id;

        // 10.3: `optionsMet` lists every met option, in the order of the
        // options, with or without a verdict.
        let met: Vec<&String> = element
            .options
            .iter()
            .filter(|option| {
                option.availability == Availability::Available && option.pass == Some(true)
            })
            .map(|option| &option.option)
            .collect();
        assert_eq!(
            element.options_met.iter().collect::<Vec<_>>(),
            met,
            "{id}: optionsMet"
        );
        for option in &element.options {
            let of = format!("{id}, Option {}", option.option);
            // 10.1: `missingInputs` says what is missing, and no other
            // state lists a missing input.
            assert_eq!(
                option.availability == Availability::MissingInputs,
                !option.missing.is_empty(),
                "{of}: the state and the list of missing inputs"
            );
            // 10.2: an outcome and a margin for a calculated option and for
            // no other; the margin is positive exactly when it is met.
            match (option.availability, option.pass, &option.margin_percent) {
                (Availability::Available, Some(pass), Some(margin)) => {
                    assert_eq!(pass, margin.value > 0.0, "{of}: the sign of the margin")
                }
                (Availability::Available, _, _) => panic!("{of}: calculated without an outcome"),
                (_, None, None) => {}
                _ => panic!("{of}: an outcome without a calculation"),
            }
            for missing in &option.missing {
                assert!(element.missing.contains(missing), "{of}: {missing:?}");
                assert!(
                    missing.needed_by.contains(&option.option),
                    "{of}: {missing:?}"
                );
            }
        }

        // 10.3, 15 (rule 6) and 16.4: an option governs where the element
        // has a verdict, and nowhere else.
        let governing: Vec<&String> = element
            .options
            .iter()
            .filter(|option| option.governing)
            .map(|option| &option.option)
            .collect();
        assert_eq!(
            element.governing_option.is_some(),
            verdict(element.status),
            "{id}"
        );
        assert_eq!(
            governing,
            element.governing_option.iter().collect::<Vec<_>>(),
            "{id}"
        );
        assert_eq!(
            element.governing_basis.is_some(),
            element.governing_option.is_some(),
            "{id}"
        );

        // 17.3, item 1, and 19.2: the form of every missing input.
        let incomplete_without_statement =
            element.override_result.as_ref().is_some_and(|determined| {
                determined.kind != OverrideKind::Calculation
                    && determined.without_override.status == Status::Incomplete
            });
        for missing in &element.missing {
            let at = &missing.at;
            assert!(ids_of_target(at), "{id}: {at:?}");
            let in_form = match missing.kind {
                // A CT or VT that is not wired: at the relay, at the input.
                // A power connection that is not drawn is no missing
                // input, and a missing input names no port (17.3, item 1).
                MissingKind::Connection => at.target == RefTarget::Node && relay_input(&at.path),
                MissingKind::Component => {
                    (at.target == RefTarget::Node && at.path.is_empty())
                        || (at.target == RefTarget::Project && at.path == "nodes")
                }
                MissingKind::Value | MissingKind::Choice => {
                    at.target != RefTarget::Edge && !at.path.is_empty()
                }
            };
            assert!(
                in_form,
                "{id}: a missing {:?} is not addressed like this: {missing:?}",
                missing.kind
            );
            forms.insert(match missing.kind {
                MissingKind::Value => "a value",
                MissingKind::Choice => "a choice",
                MissingKind::Connection => "a relay input",
                MissingKind::Component => "a component",
            });
            for needed in &missing.needed_by {
                let option = element
                    .options
                    .iter()
                    .find(|option| option.option == *needed)
                    .unwrap_or_else(|| panic!("{id}: neededBy names Option {needed}"));
                assert!(option.missing.contains(missing), "{id}: {missing:?}");
            }
            // 10.3: required is what leaves the element `Incomplete`. An
            // excluded element needs none of them (15, rule 6).
            if missing.required {
                assert!(
                    element.status == Status::Incomplete || incomplete_without_statement,
                    "{id}: a required input on an element that is not incomplete: {missing:?}"
                );
            }
        }
        if element.status_code == StatusCode::InputsMissing {
            assert!(
                element.missing.iter().any(|missing| missing.required),
                "{id}: inputs-missing without a required missing input"
            );
        }

        // Diagnostics by severity; the Error that decides is listed first
        // (16.1, note 5, and 18, scope rule 1).
        assert!(
            in_order(&element.diagnostics),
            "{id}: {:?}",
            ranks(&element.diagnostics)
        );
        if element.status_code == StatusCode::ModelError {
            assert_eq!(
                element.diagnostics.first().map(|first| first.severity),
                Some(Severity::Error),
                "{id}"
            );
        }
        // 9.1: a kind that contradicts the curve is reported at the kind.
        for diagnostic in &element.diagnostics {
            if diagnostic.code == DiagnosticCode::OvercurrentKindContradictsCurve {
                assert_eq!(
                    diagnostic.at.as_ref().map(|at| at.path.as_str()),
                    Some("function.kind"),
                    "{id}"
                );
            }
        }
        let referred = element
            .diagnostics
            .iter()
            .flat_map(|diagnostic| diagnostic.at.iter().chain(&diagnostic.related))
            .chain(element.inputs.iter().filter_map(|input| input.at.as_ref()))
            .chain(element.settings.iter().map(|setting| &setting.at));
        for at in referred {
            assert!(ids_of_target(at), "{id}: {at:?}");
        }
    }
    assert!(
        in_order(&sample.diagnostics),
        "{:?}",
        ranks(&sample.diagnostics)
    );
    for diagnostic in &sample.diagnostics {
        for at in diagnostic.at.iter().chain(&diagnostic.related) {
            assert!(ids_of_target(at), "{at:?}");
        }
    }

    // The sample shows what these rules are about.
    for form in ["a value", "a choice", "a relay input", "a component"] {
        assert!(
            forms.contains(form),
            "the sample shows no missing input: {form}"
        );
    }
    let holds = |list: &[Diagnostic], severity: Severity| {
        list.iter()
            .any(|diagnostic| diagnostic.severity == severity)
    };
    assert!(sample.elements.iter().any(|element| {
        holds(&element.diagnostics, Severity::Warning)
            && holds(&element.diagnostics, Severity::Info)
    }));
    assert!(
        holds(&sample.diagnostics, Severity::Error)
            && holds(&sample.diagnostics, Severity::Warning)
    );
    assert!(sample.diagnostics.iter().any(|diagnostic| diagnostic
        .at
        .as_ref()
        .is_some_and(|at| at.target == RefTarget::Edge && at.path == "to")));
    // An excluded element with met options, and one whose options lack
    // inputs.
    let excluded = |element: &&ElementResult| element.status == Status::Excluded;
    assert!(sample
        .elements
        .iter()
        .filter(excluded)
        .any(|element| !element.options_met.is_empty()));
    assert!(sample
        .elements
        .iter()
        .filter(excluded)
        .any(|element| !element.missing.is_empty()));
}

/// The position of a kind in the order of the record (architecture 22).
fn part_of_record(kind: BasisKind) -> u8 {
    match kind {
        BasisKind::Choice => 1,
        BasisKind::OperatingConfigurations => 2,
        BasisKind::SoftwareAssumption => 3,
        BasisKind::InputSelection => 4,
        BasisKind::ElectedOption | BasisKind::ElementOverride | BasisKind::Exclusion => 5,
        BasisKind::UserAssumption => 6,
    }
}

/// Architecture 22 on the sample: the record is complete and in its order,
/// every entry has the key, the source and the origin of its kind and the
/// texts of the catalogue, every element names the entries that apply to it
/// (rules 7 and 8), and the basis of an option is that of its steps
/// (architecture 17.1).
///
/// Fails when an element of the sample names a key that is no entry, when
/// an entry lists an element that does not name it, when a text of the
/// register or of a choice is re-worded in the sample, when a default of
/// the software is shown as a selection, when a register entry or an input
/// that applies to no element is listed, when `extendsTable1` is set
/// otherwise than by the entries of the element, when a determination of
/// the user is missing from the record or listed without one, and when
/// the register entry `verdict-by-any-met-option` is listed without a
/// verdict or left out where one was formed: by the element, or, where the
/// result holds the parts of the run without the override (rule 9), by that
/// run; and when the register entry `manufacturer-curve-constants` is
/// not listed on an element of a relay whose preset is entered, or on an
/// element whose test of Option 5b or check of Exclusion 6 or 7 read a
/// curve of an SEL or GE family, or is listed on any other element; and
/// when the sample no longer shows each of the two halves of that rule
/// without the other.
#[test]
fn sample_basis_record_follows_the_rules() {
    let sample = samples::full_evaluation();
    let record = &sample.basis;
    let entered = serde_json::to_value(&sample.study).unwrap();
    let enabled: Vec<&String> = sample
        .elements
        .iter()
        .filter(|element| element.enabled)
        .map(|element| &element.element_id)
        .collect();
    let element_of = |id: &str| {
        sample
            .elements
            .iter()
            .find(|element| element.element_id == id)
            .unwrap_or_else(|| panic!("the record names {id}, which is no element"))
    };

    let mut keys = BTreeSet::new();
    let mut parts = Vec::new();
    for entry in record {
        let key = entry.key.as_str();
        assert!(keys.insert(key), "{key} twice");
        parts.push(part_of_record(entry.kind));
        // The elements, enabled and in file order.
        let positions: Vec<usize> = entry
            .applies_to
            .iter()
            .map(|id| {
                enabled
                    .iter()
                    .position(|element| *element == id)
                    .unwrap_or_else(|| panic!("{key} applies to {id}, which is not evaluated"))
            })
            .collect();
        assert!(positions.windows(2).all(|pair| pair[0] < pair[1]), "{key}");
        let by_user = !matches!(
            entry.kind,
            BasisKind::Choice | BasisKind::SoftwareAssumption
        ) && key != "configurations";
        if by_user {
            assert_eq!(entry.source, BasisSource::UserSelected, "{key}");
            assert_eq!(entry.origin, BasisOrigin::UserChoice, "{key}");
            assert!(!entry.extends_table1, "{key}");
        }
        assert_eq!(
            entry.effect.is_some(),
            matches!(
                entry.kind,
                BasisKind::Choice | BasisKind::SoftwareAssumption
            ),
            "{key}"
        );
        let signed = matches!(
            entry.kind,
            BasisKind::ElectedOption | BasisKind::ElementOverride | BasisKind::UserAssumption
        );
        assert_eq!(
            signed,
            !entry.by.is_empty() && !entry.date.is_empty(),
            "{key}"
        );
        if entry.note.is_some() {
            assert!(
                part_of_record(entry.kind) <= 4,
                "{key}: a note on an entry of the user"
            );
        }
        match entry.kind {
            BasisKind::Choice => {
                let choice = catalog::choices()
                    .into_iter()
                    .find(|choice| key == format!("choice:{}", choice.id))
                    .unwrap_or_else(|| panic!("{key} is no choice of the catalogue"));
                let option = choice
                    .options
                    .iter()
                    .find(|option| option.id == entry.state)
                    .unwrap_or_else(|| panic!("{key}: no option {}", entry.state));
                assert_eq!(entry.title, choice.question);
                assert_eq!(entry.statement, option.statement);
                assert_eq!(entry.reference, choice.passage);
                assert_eq!(entry.origin, option.origin.into());
                assert_eq!(entry.extends_table1, option.extends_table1);
                assert_eq!(entry.effect, Some(option.effect));
                assert_eq!(entry.how_to_change, choice.field);
                // Selected when entered, also when it equals the default.
                let field = choice
                    .field
                    .strip_prefix("study.")
                    .expect("a field of the study");
                if entered[field].is_null() {
                    assert_eq!(entry.source, BasisSource::SoftwareDefault, "{key}");
                    assert_eq!(entry.state, choice.default_option, "{key}");
                    // Listed because it affected an element.
                    assert!(!entry.applies_to.is_empty(), "{key}");
                } else {
                    assert_eq!(entry.source, BasisSource::UserSelected, "{key}");
                    assert_eq!(entered[field], json!(entry.state), "{key}");
                }
            }
            BasisKind::OperatingConfigurations => {
                assert_eq!(key, "configurations");
                assert!(entry.applies_to.is_empty());
                assert_eq!(entry.source, BasisSource::UserSelected);
                assert_eq!(entry.origin, BasisOrigin::UserChoice);
                check_sample_configurations(&sample, entry);
            }
            BasisKind::SoftwareAssumption => {
                let assumption = catalog::assumptions_register()
                    .into_iter()
                    .find(|assumption| key == format!("assumption:{}", assumption.id))
                    .unwrap_or_else(|| panic!("{key} is no entry of the register"));
                assert_eq!(entry.title, assumption.title);
                assert_eq!(entry.statement, assumption.statement);
                assert_eq!(entry.reference, assumption.reference);
                assert_eq!(entry.how_to_change, assumption.how_to_change);
                assert_eq!(entry.origin, assumption.origin.into());
                assert_eq!(entry.extends_table1, assumption.extends_table1);
                assert_eq!(entry.effect, Some(assumption.effect));
                assert_eq!(
                    entry.source == BasisSource::UserSelected,
                    !entry.state.is_empty(),
                    "{key}"
                );
                assert!(
                    !entry.applies_to.is_empty(),
                    "{key} is applied to no element"
                );
            }
            BasisKind::InputSelection => {
                let input = catalog::basis_inputs()
                    .into_iter()
                    .find(|input| key == format!("input:{}", input.id))
                    .unwrap_or_else(|| panic!("{key} is no input of the closed list"));
                assert_eq!(entry.title, input.title);
                assert_eq!(entry.statement, input.statement);
                assert!(!entry.state.is_empty(), "{key}");
                assert!(!entry.applies_to.is_empty(), "{key} is used by no element");
            }
            BasisKind::ElectedOption | BasisKind::ElementOverride | BasisKind::Exclusion => {
                let (form, id) = key
                    .split_once(':')
                    .expect("a key with the id of its element");
                assert_eq!(entry.applies_to, [id], "{key}");
                let element = element_of(id);
                match entry.kind {
                    BasisKind::ElectedOption => {
                        assert_eq!(form, "elected");
                        assert_eq!(entry.title, "Elected option");
                        assert!(element.override_result.is_none(), "{key}");
                        assert_eq!(element.elected_option.as_ref(), Some(&entry.state), "{key}");
                    }
                    BasisKind::ElementOverride => {
                        assert_eq!(form, "override");
                        assert_eq!(entry.title, "User's determination");
                        let determined = element
                            .override_result
                            .as_ref()
                            .expect("an override result");
                        assert_eq!(entry.statement, determined.reason);
                        assert_eq!(entry.reference, determined.reference);
                        assert_eq!((&entry.by, &entry.date), (&determined.by, &determined.date));
                        let kind = serde_json::to_value(determined.kind).unwrap();
                        assert!(
                            entry.state.starts_with(kind.as_str().unwrap()),
                            "{key}: {}",
                            entry.state
                        );
                    }
                    _ => {
                        assert_eq!(form, "exclusion");
                        let claim = element.exclusion.as_ref().expect("an exclusion claim");
                        assert_eq!(
                            json!(entry.state),
                            serde_json::to_value(claim.exclusion).unwrap()
                        );
                        assert_eq!(entry.statement, claim.justification);
                        assert_eq!(entry.reference, claim.evidence_reference);
                    }
                }
            }
            BasisKind::UserAssumption => {
                let own = samples::sample_study()
                    .assumptions
                    .into_iter()
                    .find(|assumption| key == format!("user:{}", assumption.id))
                    .unwrap_or_else(|| panic!("{key} is no assumption of the study"));
                assert_eq!(entry.statement, own.statement);
                assert_eq!(entry.how_to_change, format!("assumptions[{}]", own.id));
            }
        }
    }
    assert!(
        parts.windows(2).all(|pair| pair[0] <= pair[1]),
        "the record is out of order: {parts:?}"
    );
    // Each part in its own order: the catalogue, the register, the list.
    let in_order = |kind: BasisKind, order: Vec<String>| {
        let positions: Vec<usize> = record
            .iter()
            .filter(|entry| entry.kind == kind)
            .map(|entry| order.iter().position(|key| *key == entry.key).unwrap())
            .collect();
        assert!(
            positions.windows(2).all(|pair| pair[0] < pair[1]),
            "{kind:?}: {positions:?}"
        );
    };
    in_order(
        BasisKind::Choice,
        catalog::choices()
            .iter()
            .map(|choice| format!("choice:{}", choice.id))
            .collect(),
    );
    in_order(
        BasisKind::SoftwareAssumption,
        catalog::assumptions_register()
            .iter()
            .map(|assumption| format!("assumption:{}", assumption.id))
            .collect(),
    );
    in_order(
        BasisKind::InputSelection,
        catalog::basis_inputs()
            .iter()
            .map(|input| format!("input:{}", input.id))
            .collect(),
    );

    let mut extended = Vec::new();
    let mut verdict_of_run_without = Vec::new();
    let study = samples::sample_study();
    let mut with_preset = 0;
    let mut with_curve_alone = Vec::new();
    for element in &sample.elements {
        let id = &element.element_id;
        // Rule 8: the entries that hold the element, the entry of the
        // configurations when one was evaluated for it, and the
        // assumptions of the user for the whole study.
        let applying: Vec<&String> = record
            .iter()
            .filter(|entry| {
                element.enabled
                    && (entry.applies_to.contains(id)
                        || (entry.key == "configurations" && !element.configurations.is_empty())
                        || (entry.kind == BasisKind::UserAssumption && entry.applies_to.is_empty()))
            })
            .map(|entry| &entry.key)
            .collect();
        assert_eq!(element.basis.iter().collect::<Vec<_>>(), applying, "{id}");
        let names = |key: String| element.basis.contains(&key);
        assert_eq!(
            names(format!("override:{id}")),
            element.enabled && element.override_result.is_some(),
            "{id}"
        );
        assert_eq!(
            names(format!("elected:{id}")),
            element.override_result.is_none() && element.elected_option.is_some(),
            "{id}"
        );
        assert_eq!(
            names(format!("exclusion:{id}")),
            element.exclusion.is_some(),
            "{id}"
        );
        // The register entry of the verdict (architecture 22.1) is listed
        // exactly where a verdict was formed by section 10.3 in the run
        // whose basis the element lists (rule 9): the status of the
        // element, or, where the result holds the parts of the run without
        // the override, the status of that run.
        let without = element
            .override_result
            .as_ref()
            .map(|determined| determined.without_override.status);
        let formed = verdict(element.status)
            || (holds_run_without_override(element) && without.is_some_and(verdict));
        assert_eq!(
            names("assumption:verdict-by-any-met-option".to_string()),
            element.enabled && formed,
            "{id}: verdict-by-any-met-option is listed where a verdict was formed, by the element or by the run without its override, and only there"
        );
        if element.enabled && formed && !verdict(element.status) {
            verdict_of_run_without.push((
                element
                    .override_result
                    .as_ref()
                    .map(|determined| determined.kind),
                element.status,
            ));
        }
        let extends = verdict(element.status)
            && record
                .iter()
                .any(|entry| entry.extends_table1 && element.basis.contains(&entry.key));
        assert_eq!(element.extends_table1, extends, "{id}");
        if extends {
            extended.push(id.as_str());
        }
        // Architecture 22.1, column "Listed on every element", and 21.3,
        // item 6: the entry of the manufacturer data is listed on every
        // enabled element of a relay whose preset is entered, and on every
        // element whose test of Option 5b or check of Exclusion 6 or 7
        // read a curve of an SEL or GE family; on no other element. Both
        // halves are read from the project: the preset of the relay and
        // the family of the curve the study enters for the element.
        let preset = study.nodes.iter().any(|node| {
            node.id == element.device_id
                && matches!(&node.component, Component::Relay(relay) if !relay.preset.trim().is_empty())
        });
        let curve = samples::curve_of_a_manufacturer(&study, id)
            && samples::reads_the_operating_time(element);
        assert_eq!(
            names("assumption:manufacturer-curve-constants".to_string()),
            element.enabled && (preset || curve),
            "{id}: manufacturer-curve-constants is listed on every element of a relay whose preset is entered and on every element whose test of Option 5b or check of Exclusion 6 or 7 read a curve of a manufacturer's family, and on no other"
        );
        with_preset += usize::from(element.enabled && preset);
        if element.enabled && curve && !preset {
            with_curve_alone.push(id.as_str());
        }
        for option in &element.options {
            let of_steps: Vec<&String> = record
                .iter()
                .map(|entry| &entry.key)
                .filter(|key| option.steps.iter().any(|step| step.basis.contains(*key)))
                .collect();
            assert_eq!(
                option.basis.iter().collect::<Vec<_>>(),
                of_steps,
                "{id}, option {}",
                option.option
            );
            for key in option.steps.iter().flat_map(|step| &step.basis) {
                assert!(
                    key.starts_with("assumption:") || key.starts_with("choice:"),
                    "{id}: a step names {key}"
                );
                assert!(
                    element.basis.contains(key),
                    "{id}: {key} is not in the basis of the element"
                );
            }
        }
    }
    assert_eq!(extended, ["l1-21", "g3-51", "pv-51"]);
    assert!(sample
        .elements
        .iter()
        .any(|element| verdict(element.status) && !element.extends_table1));
    // The sample shows a relay with a preset, and the entry is in the
    // record with its elements: the confirmation lays a preset out through
    // it (architecture 21.3, item 6).
    let of_presets: Vec<usize> = (record.iter())
        .filter(|entry| entry.key == "assumption:manufacturer-curve-constants")
        .map(|entry| entry.applies_to.len())
        .collect();
    assert!(with_preset > 0, "no relay of the sample has a preset");
    // The other half of the rule: an element of a relay without a preset
    // whose test of Option 5b read a curve of an SEL family. Its curve is
    // in the study, and the study gives every element of the sample that
    // has one the same id.
    assert_eq!(with_curve_alone, ["pv-51"]);
    assert_eq!(of_presets, [with_preset + with_curve_alone.len()]);
    assert!(
        (sample.elements.iter()).any(|element| element.enabled
            && samples::reads_the_operating_time(element)
            && !element
                .basis
                .contains(&"assumption:manufacturer-curve-constants".to_string())),
        "the sample shows no test of Option 5b or check of Exclusion 6 or 7 without the entry"
    );
    // The sample shows the verdict of the run without the override in the
    // basis of a statement and of an override that is not applied.
    for shown in [
        (Some(OverrideKind::NotSubject), Status::NotApplicable),
        (Some(OverrideKind::Calculation), Status::Incomplete),
    ] {
        assert!(
            verdict_of_run_without.contains(&shown),
            "the sample shows no basis of a run without the override that ended in a verdict for {shown:?}"
        );
    }
    // A choice that is not entered and one that is; a default of the
    // software and a selection in the register.
    for kind in [BasisKind::Choice, BasisKind::SoftwareAssumption] {
        for source in [BasisSource::SoftwareDefault, BasisSource::UserSelected] {
            assert!(
                record
                    .iter()
                    .any(|entry| entry.kind == kind && entry.source == source),
                "no entry {kind:?} with the source {source:?}"
            );
        }
    }
}

/// Architecture 22.4, rules 8 to 12, on the sample: a note that is current,
/// a note written for another state and a note whose entry is not in the
/// record are each shown as the rules say, with the Warning of the two that
/// are not current.
///
/// Fails when the sample prints a stale note as current, drops the orphan
/// note, or shows a note without its Warning.
#[test]
fn sample_shows_notes_current_stale_and_orphan() {
    let sample = samples::full_evaluation();
    let noted: Vec<(&BasisEntry, &UserNote)> = sample
        .basis
        .iter()
        .filter_map(|entry| entry.note.as_ref().map(|note| (entry, note)))
        .collect();
    let mut stale = Vec::new();
    for (entry, note) in &noted {
        assert_eq!(
            note.current,
            note.written_for == entry.state,
            "{}",
            entry.key
        );
        if !note.current {
            stale.push(format!("basisNotes[{}]", entry.key));
        }
    }
    assert!(noted.iter().any(|(_, note)| note.current));
    assert!(!stale.is_empty());
    assert!(!sample.orphan_notes.is_empty());
    for orphan in &sample.orphan_notes {
        assert!(
            !sample.basis.iter().any(|entry| entry.key == orphan.entry),
            "{} is an entry of the record",
            orphan.entry
        );
        stale.push(format!("basisNotes[{}]", orphan.entry));
    }
    assert_eq!(
        noted.len() + sample.orphan_notes.len(),
        samples::sample_study().basis_notes.len()
    );
    let mut warned = paths_of(&sample, DiagnosticCode::BasisNoteStale);
    warned.sort();
    stale.sort();
    assert_eq!(warned, stale);
    // The study-level part of the sample is what `evaluate` returns for its
    // study, apart from the statement that nothing was calculated.
    let study = evaluate(&samples::sample_study());
    // The list of the configurations of the sample was worked out by hand
    // from the rules; the engine generates the same list from the units,
    // the dependence and the changes of the study, and writes the
    // reference of the entry with the names of its states and units.
    assert_eq!(sample.configurations, study.configurations);
    assert_eq!(
        entry_of(&sample, "configurations").reference,
        samples::configurations_reference()
    );
    assert_eq!(sample.orphan_notes, study.orphan_notes);
    assert_eq!(sample.input_fingerprint, study.input_fingerprint);
    assert_eq!(sample.study, study.study);
    assert_eq!(sample.project_info, study.project_info);
}

// ---------------------------------------------------------------------------
// What `evaluate` returns without a calculation
// ---------------------------------------------------------------------------

fn entry_of<'a>(evaluation: &'a Evaluation, key: &str) -> &'a BasisEntry {
    evaluation
        .basis
        .iter()
        .find(|entry| entry.key == key)
        .unwrap_or_else(|| panic!("the record has no entry {key}"))
}

/// The field paths of the diagnostics of the study with one code, in the
/// order listed.
fn paths_of(evaluation: &Evaluation, code: DiagnosticCode) -> Vec<String> {
    evaluation
        .diagnostics
        .iter()
        .filter(|diagnostic| diagnostic.code == code)
        .map(|diagnostic| {
            let at = diagnostic.at.as_ref().expect("a diagnostic at a field");
            assert_eq!(at.target, RefTarget::Project);
            at.path.clone()
        })
        .collect()
}

fn note_for(entry: &str, written_for: &str) -> BasisNote {
    BasisNote {
        entry: entry.to_string(),
        text: format!("Wording of the user for {entry}."),
        written_for: written_for.to_string(),
        by: "B. Reviewer".to_string(),
        date: "2026-02-05".to_string(),
    }
}

fn assumed(id: &str, applies_to: &[&str]) -> UserAssumption {
    UserAssumption {
        id: id.to_string(),
        title: format!("Title of {id}"),
        statement: format!("Statement of {id}."),
        applies_to: applies_to.iter().map(|id| id.to_string()).collect(),
        reference: format!("Reference of {id}"),
        by: "A. Engineer".to_string(),
        date: "2026-02-03".to_string(),
    }
}

/// What every result of this build has in common: nothing calculated, the
/// statement that says so, and the record of the study in its order.
fn check_study_level(project: &Project, evaluation: &Evaluation) {
    assert!(evaluation.elements.is_empty() && evaluation.devices.is_empty());
    assert!(evaluation.nodes.is_empty());
    assert_eq!(evaluation.summary, Summary::default());
    assert_eq!(evaluation.engine_version, version());
    assert_eq!(evaluation.standard, STANDARD);
    assert_eq!(evaluation.schema_version, project.schema_version);
    assert_eq!(evaluation.input_fingerprint, study_fingerprint(project));
    assert_eq!(evaluation.project_info, project.info);
    assert_eq!(evaluation.study, project.study);
    // The operating configurations are formed from the project alone
    // (architecture 7, items 2, 3 and 16): every generating unit stands in
    // exactly one group, each group has a state, and the dependences in
    // effect are those stored that name a unit. While a dependence is
    // invalid nothing is generated.
    let list = &evaluation.configurations;
    let invalid = (evaluation.diagnostics.iter())
        .any(|diagnostic| diagnostic.code == DiagnosticCode::UnitDependenceInvalid);
    if invalid {
        assert_eq!(*list, ConfigurationBasis::default());
        assert_eq!(entry_of(evaluation, "configurations").state, "invalid");
    } else {
        let mut units: Vec<&str> = Vec::new();
        for node in &project.nodes {
            let generating = matches!(
                node.component,
                Component::SyncGenerator(_) | Component::AsyncResource(_)
            );
            if generating && !units.contains(&node.id.as_str()) {
                units.push(&node.id);
            }
        }
        let mut grouped: Vec<&str> = (list.groups.iter())
            .flat_map(|group| &group.units)
            .map(|unit| unit.id.as_str())
            .collect();
        grouped.sort_by_key(|id| units.iter().position(|unit| unit == id));
        assert_eq!(grouped, units, "every generating unit, in one group each");
        for group in &list.groups {
            assert!(!group.states.is_empty(), "{:?}", group.units);
        }
        let in_effect = (project.operating_configurations.dependences.iter())
            .filter(|dependence| !dependence.runs_only_with.is_empty())
            .count();
        assert_eq!(list.dependences.len(), in_effect);
    }

    // Errors, then Warnings, then the one Info.
    let rank = |severity: Severity| match severity {
        Severity::Error => 0,
        Severity::Warning => 1,
        Severity::Info => 2,
    };
    let ranks: Vec<u8> = evaluation
        .diagnostics
        .iter()
        .map(|d| rank(d.severity))
        .collect();
    assert!(ranks.windows(2).all(|pair| pair[0] <= pair[1]), "{ranks:?}");
    let not_implemented: Vec<&Diagnostic> = evaluation
        .diagnostics
        .iter()
        .filter(|diagnostic| diagnostic.code == DiagnosticCode::EngineNotImplemented)
        .collect();
    assert_eq!(not_implemented.len(), 1);
    assert_eq!(not_implemented[0].severity, Severity::Info);
    assert!(not_implemented[0].at.is_none());
    let text = catalog::diagnostics()
        .into_iter()
        .find(|info| info.code == DiagnosticCode::EngineNotImplemented)
        .map(|info| info.when);
    assert_eq!(Some(&not_implemented[0].message), text.as_ref());
    for diagnostic in &evaluation.diagnostics {
        let severity = catalog::diagnostics()
            .into_iter()
            .find(|info| info.code == diagnostic.code)
            .map(|info| info.severity);
        assert_eq!(Some(diagnostic.severity), severity, "{}", diagnostic.code);
        assert!(!diagnostic.message.is_empty());
    }

    // The record: every choice, the configurations, the whole register,
    // then the assumptions of the user.
    let mut keys: Vec<String> = catalog::choices()
        .iter()
        .map(|choice| format!("choice:{}", choice.id))
        .collect();
    keys.push("configurations".to_string());
    keys.extend(
        catalog::assumptions_register()
            .iter()
            .map(|assumption| format!("assumption:{}", assumption.id)),
    );
    let of_software = keys.len();
    let listed: Vec<&String> = evaluation.basis.iter().map(|entry| &entry.key).collect();
    assert_eq!(listed[..of_software], keys.iter().collect::<Vec<_>>()[..]);
    let unique: BTreeSet<&String> = listed.iter().copied().collect();
    assert_eq!(unique.len(), listed.len(), "a key twice");
    for entry in &evaluation.basis[of_software..] {
        assert_eq!(entry.kind, BasisKind::UserAssumption, "{}", entry.key);
    }
    for entry in &evaluation.basis {
        if let Some(note) = &entry.note {
            assert_eq!(
                note.current,
                note.written_for == entry.state,
                "{}",
                entry.key
            );
            assert!(part_of_record(entry.kind) <= 4, "{}", entry.key);
        }
    }
    let attached = evaluation
        .basis
        .iter()
        .filter(|entry| entry.note.is_some())
        .count();
    assert_eq!(
        attached + evaluation.orphan_notes.len(),
        project.basis_notes.len(),
        "a note was dropped"
    );
    // The result is plain data: it is written and read back unchanged.
    let json = serde_json::to_string(evaluation).unwrap();
    assert_eq!(
        serde_json::from_str::<Evaluation>(&json).unwrap(),
        *evaluation
    );
}

/// Ruling R2 and architecture 17.1 and 22: for a new project `evaluate`
/// returns what was evaluated, no element result, the one statement that
/// the calculation is not implemented, and the record of the study with
/// every choice at the default of the catalogue, marked as the default of
/// the software.
///
/// Fails when `evaluate` returns an element result or a count, leaves a
/// choice that is not entered out of the record, marks a default as a
/// selection, writes the default into the echo of the study settings, lists
/// the register incompletely or with other texts, or adds a diagnostic.
#[test]
fn new_project_gives_the_record_of_the_defaults() {
    let project = new_project();
    let evaluation = evaluate(&project);
    check_study_level(&project, &evaluation);
    assert_eq!(evaluation.diagnostics.len(), 1);
    assert!(evaluation.orphan_notes.is_empty());

    let echo = serde_json::to_value(&evaluation.study).unwrap();
    for choice in catalog::choices() {
        let entry = entry_of(&evaluation, &format!("choice:{}", choice.id));
        let default = choice
            .options
            .iter()
            .find(|option| option.id == choice.default_option)
            .expect("the default is an option of the choice");
        assert_eq!(entry.kind, BasisKind::Choice);
        assert_eq!(entry.source, BasisSource::SoftwareDefault, "{}", entry.key);
        assert_eq!(entry.state, default.id);
        assert_eq!(entry.title, choice.question);
        assert_eq!(entry.statement, default.statement);
        assert_eq!(entry.reference, choice.passage);
        assert_eq!(entry.origin, default.origin.into());
        assert_eq!(entry.extends_table1, default.extends_table1);
        assert_eq!(entry.effect, Some(default.effect));
        assert_eq!(entry.how_to_change, choice.field);
        // The echo holds what was entered: nothing.
        let field = choice
            .field
            .strip_prefix("study.")
            .expect("a field of the study");
        assert!(echo[field].is_null(), "{field} gained a value");
    }

    let configurations = entry_of(&evaluation, "configurations");
    assert_eq!(configurations.kind, BasisKind::OperatingConfigurations);
    assert_eq!(configurations.source, BasisSource::SoftwareDefault);
    assert_eq!(configurations.origin, BasisOrigin::EngineeringJudgement);
    // Nothing is in effect: the rule of the generation, word for word
    // (architecture 7, item 15, and the table of the kinds of 22).
    assert_eq!(configurations.state, "generated");
    assert_eq!(
        configurations.statement,
        "Every operating configuration that the units and their dependences allow was evaluated."
    );
    assert_eq!(
        configurations.reference,
        "Design rules, section 7, items 3, 4 and 8 (design decision D2)"
    );
    assert_eq!(configurations.title, "Operating configurations");
    assert_eq!(configurations.how_to_change, "operatingConfigurations");
    assert!(configurations.effect.is_none());

    for assumption in catalog::assumptions_register() {
        let entry = entry_of(&evaluation, &format!("assumption:{}", assumption.id));
        assert_eq!(entry.kind, BasisKind::SoftwareAssumption);
        assert_eq!(entry.source, BasisSource::SoftwareDefault, "{}", entry.key);
        assert_eq!(entry.state, "", "{}", entry.key);
        assert_eq!(entry.title, assumption.title);
        assert_eq!(entry.statement, assumption.statement);
        assert_eq!(entry.reference, assumption.reference);
        assert_eq!(entry.how_to_change, assumption.how_to_change);
        assert_eq!(entry.origin, assumption.origin.into());
        assert_eq!(entry.extends_table1, assumption.extends_table1);
        assert_eq!(entry.effect, Some(assumption.effect));
    }
    assert_eq!(
        evaluation.basis.len(),
        catalog::choices().len() + 1 + catalog::assumptions_register().len()
    );
    for entry in &evaluation.basis {
        // Which elements an entry applies to is found by the calculation.
        assert!(entry.applies_to.is_empty(), "{}", entry.key);
        assert!(entry.note.is_none() && entry.by.is_empty() && entry.date.is_empty());
    }
}

/// Ruling R3 and architecture 22.2: an entered choice is recorded as
/// selected by the user with the option entered, also when that option
/// is the default; a choice that is not entered takes the default of the
/// catalogue as the default of the software; entering one choice changes no
/// other.
///
/// Fails when `evaluate` compares the entered option with the default to
/// find the source, takes the texts of another option than the one in
/// effect, reads a choice from the wrong field of the study, or fills the
/// echo of the study settings.
#[test]
fn an_entered_choice_is_a_selection_also_when_it_is_the_default() {
    let choices = catalog::choices();
    for choice in &choices {
        let field = choice
            .field
            .strip_prefix("study.")
            .expect("a field of the study");
        let key = format!("choice:{}", choice.id);
        assert_eq!(choice.options.len(), 2, "{key}");
        for option in &choice.options {
            let mut file = serde_json::to_value(new_project()).unwrap();
            file["study"][field] = json!(option.id);
            let project: Project = serde_json::from_value(file).unwrap();
            let evaluation = evaluate(&project);
            check_study_level(&project, &evaluation);
            let entry = entry_of(&evaluation, &key);
            assert_eq!(
                entry.source,
                BasisSource::UserSelected,
                "{key} = {}",
                option.id
            );
            assert_eq!(entry.state, option.id);
            assert_eq!(entry.statement, option.statement);
            assert_eq!(entry.origin, option.origin.into());
            assert_eq!(entry.extends_table1, option.extends_table1);
            assert_eq!(entry.effect, Some(option.effect));
            assert_eq!(
                serde_json::to_value(&evaluation.study).unwrap()[field],
                json!(option.id)
            );
            for other in choices.iter().filter(|other| other.id != choice.id) {
                let entry = entry_of(&evaluation, &format!("choice:{}", other.id));
                assert_eq!(entry.source, BasisSource::SoftwareDefault, "{}", entry.key);
                assert_eq!(entry.state, other.default_option, "{}", entry.key);
            }
        }
    }

    // The project sample enters three choices, one of them with the option
    // that is also the default, and leaves the fourth open.
    let project = samples::full_project();
    let evaluation = evaluate(&project);
    check_study_level(&project, &evaluation);
    let shown: Vec<(&str, BasisSource)> = evaluation.basis[..4]
        .iter()
        .map(|entry| (entry.state.as_str(), entry.source))
        .collect();
    assert_eq!(
        shown,
        [
            ("atCalculatedVoltage", BasisSource::UserSelected),
            ("vectorAtRatedPowerFactor", BasisSource::UserSelected),
            ("addAt130Percent", BasisSource::UserSelected),
            ("allConnectedGeneration", BasisSource::SoftwareDefault),
        ]
    );
    assert_eq!(choices[1].default_option, "vectorAtRatedPowerFactor");
    assert!(evaluation.study.parallel_export_paths.is_none());
}

/// Architecture 7, items 4, 8, 10, 15 and 16, on the sample: the list of the
/// states, the entry `configurations` of the record, the configurations of
/// every element and the outcomes of its options agree with each other as
/// the rules form them.
///
/// Fails when a state carries another id than its units give, when a group
/// lacks a state that its dependences allow or holds one they forbid, when
/// the states are not in the order of item 4, when the entry of the record
/// does not list exactly the dependences, the de-selected states and the
/// entered Real Power of the list, in the form and the order of the rules,
/// or says that everything was evaluated; when a configuration of an
/// element is not a combination of evaluated states with its id and name
/// joined as item 8 says, is formed with a de-selected state, or stands
/// for itself; when an option has another list of outcomes than its
/// element has configurations; and when the configuration marked as
/// governing is not the first with the smallest margin; and when a Real
/// Power that the user entered for a unit in a state is not among the
/// inputs of an element that is evaluated with that unit in that state,
/// under the name, at the path and with the reference of item 6, or is
/// among the inputs of an element that does not use it.
fn check_sample_configurations(sample: &Evaluation, entry: &BasisEntry) {
    let list = &sample.configurations;
    // The resources of the station: one group, in or out of service
    // together (item 3).
    let resources = ["pv1", "bess1"];
    let needs = |unit: &str| -> Option<Vec<&str>> {
        (list.dependences.iter())
            .find(|dependence| dependence.unit.id == unit)
            .map(|dependence| {
                (dependence.runs_only_with.iter())
                    .map(|unit| unit.id.as_str())
                    .collect()
            })
    };
    assert!(list.groups.len() >= 2 && !list.dependences.is_empty());
    for group in &list.groups {
        let units: Vec<&str> = group.units.iter().map(|unit| unit.id.as_str()).collect();
        // The sets the rules allow, each with the key of its place.
        let mut allowed: Vec<(bool, usize, Vec<usize>)> = Vec::new();
        for set in 1u32..(1 << units.len()) {
            let within: Vec<usize> = (0..units.len()).filter(|i| set & (1 << i) != 0).collect();
            let in_service = |unit: &str| within.iter().any(|i| units[*i] == unit);
            let ok = if units.iter().all(|unit| resources.contains(unit)) {
                within.len() == units.len()
            } else {
                within.iter().all(|i| {
                    needs(units[*i]).is_none_or(|named| named.iter().any(|unit| in_service(unit)))
                })
            };
            if ok {
                let dependent = within.iter().any(|i| needs(units[*i]).is_some());
                allowed.push((dependent, within.len(), within));
            }
        }
        allowed.sort();
        let mut ids: Vec<String> = allowed
            .iter()
            .map(|(_, _, within)| {
                let ids: Vec<&str> = within.iter().map(|i| units[*i]).collect();
                ids.join("+")
            })
            .collect();
        ids.push(format!("out:{}", units.join("+")));
        let stated: Vec<&str> = group.states.iter().map(|state| state.id.as_str()).collect();
        assert_eq!(stated, ids, "the states of {units:?}");
        for state in &group.states {
            let in_service: Vec<&str> = (state.in_service.iter())
                .map(|unit| unit.id.as_str())
                .collect();
            if state.id.starts_with("out:") {
                assert!(in_service.is_empty(), "{}", state.id);
            } else {
                assert_eq!(in_service.join("+"), state.id);
            }
            // The reason is that of a de-selection; a state that is
            // evaluated has none here.
            assert!(!state.evaluated || state.reason.is_empty(), "{}", state.id);
            for power in &state.real_power {
                assert!(in_service.contains(&power.unit.id.as_str()), "{}", state.id);
                assert!(!resources.contains(&power.unit.id.as_str()), "{}", state.id);
                assert!(power.mw.is_some(), "{}", state.id);
                assert_eq!(power.entered, !power.reference.is_empty(), "{}", state.id);
            }
            let synchronous = (in_service.iter())
                .filter(|unit| !resources.contains(unit))
                .count();
            assert_eq!(state.real_power.len(), synchronous, "{}", state.id);
        }
    }

    // The entry of the record (item 15 and the table of the kinds of 22).
    let states = || list.groups.iter().flat_map(|group| &group.states);
    let mut items = Vec::new();
    let mut referred = Vec::new();
    for dependence in &list.dependences {
        let named: Vec<&str> = (dependence.runs_only_with.iter())
            .map(|unit| unit.id.as_str())
            .collect();
        items.push(format!("dep:{}={}", dependence.unit.id, named.join("+")));
    }
    for state in states().filter(|state| !state.evaluated) {
        items.push(format!("off:{}", state.id));
        referred.push(vec![state.name.as_str(), state.reason.as_str()]);
    }
    let mut used = false;
    for state in states() {
        for power in state.real_power.iter().filter(|power| power.entered) {
            let mw = power.mw.as_ref().expect("an entered value");
            items.push(format!("mw:{}:{}={}", state.id, power.unit.id, mw.text));
            referred.push(vec![&state.name, &power.unit.name, &power.reference]);
            used |= state.evaluated;
        }
    }
    assert_eq!(entry.state, items.join("; "));
    let deselected = states().any(|state| !state.evaluated);
    assert!(
        deselected && used,
        "the sample shows a de-selection and an entered Real Power"
    );
    assert_eq!(
        entry.statement,
        "Only the operating configurations left selected by the user were evaluated. A Real Power entered by the user was used in place of the Real Power basis of a unit."
    );
    // The reference names them in the order of the items of the state.
    let mut from = 0;
    for texts in &referred {
        for text in texts {
            let at = entry.reference[from..]
                .find(text)
                .unwrap_or_else(|| panic!("the reference lacks \"{text}\" after {from}"));
            from += at + text.len();
        }
    }

    // The configurations of the elements (items 8 and 16) and the outcomes
    // of their options (item 10).
    let combination = |id: &str, name: &str| -> Vec<&ConfigurationState> {
        // One evaluated state with units in service of some of the groups,
        // in the order of the groups, whose ids and names join to these.
        let mut found = None;
        for chosen in 1u32..(1 << list.groups.len()) {
            let groups: Vec<&crate::result::ConfigurationGroup> = (list.groups.iter().enumerate())
                .filter(|(index, _)| chosen & (1 << index) != 0)
                .map(|(_, group)| group)
                .collect();
            let mut picks: Vec<Vec<&crate::result::ConfigurationState>> = vec![Vec::new()];
            for group in groups {
                let mut next = Vec::new();
                for pick in &picks {
                    for state in &group.states {
                        if state.evaluated && !state.in_service.is_empty() {
                            let mut longer = pick.clone();
                            longer.push(state);
                            next.push(longer);
                        }
                    }
                }
                picks = next;
            }
            for pick in picks {
                let ids: Vec<&str> = pick.iter().map(|state| state.id.as_str()).collect();
                let names: Vec<&str> = pick.iter().map(|state| state.name.as_str()).collect();
                if ids.join("+") == id && names.join("; ") == name {
                    found = Some(pick);
                }
            }
        }
        found.unwrap_or_else(|| panic!("\"{name}\" ({id}) is no combination of evaluated states"))
    };
    // Item 6: the items of `realPower` of the project that are applied, each
    // with the state it is entered for and what an element that uses it
    // shows among its inputs: the path of the item, the name, the value as
    // entered and its reference. Read from the project, not from the sample.
    let study = samples::sample_study();
    let mut entered_items: Vec<(&ConfigurationState, &str, [String; 5])> = Vec::new();
    for (n, change) in study.operating_configurations.changes.iter().enumerate() {
        let in_service: BTreeSet<&str> = change.in_service.iter().map(String::as_str).collect();
        let Some(state) = states().find(|state| {
            !state.in_service.is_empty()
                && (state.in_service.iter().map(|unit| unit.id.as_str())).collect::<BTreeSet<_>>()
                    == in_service
        }) else {
            continue;
        };
        for (m, item) in change.real_power.iter().enumerate() {
            let Some(power) =
                (state.real_power.iter()).find(|power| power.entered && power.unit.id == item.unit)
            else {
                continue;
            };
            assert_eq!(power.mw.as_ref().map(|mw| mw.value), Some(item.mw));
            assert_eq!(power.reference, item.reference);
            entered_items.push((
                state,
                item.unit.as_str(),
                [
                    format!("operatingConfigurations.changes[{n}].realPower[{m}].mw"),
                    format!("Real Power of {} in {}", power.unit.name, state.name),
                    format!("{:.2} MW", item.mw),
                    json!({ "value": item.mw, "unit": "mw" }).to_string(),
                    item.reference.clone(),
                ],
            ));
        }
    }
    assert!(
        !entered_items.is_empty(),
        "the study of the sample enters no Real Power that is applied"
    );

    let mut merged = 0;
    // The elements that show an entered Real Power among their inputs, and
    // those evaluated in its state without its unit among their relevant
    // units, which do not.
    let (mut with_input, mut in_state_without_input) = (0, 0);
    for element in &sample.elements {
        let id = &element.element_id;
        let mut seen = BTreeSet::new();
        let mut units = usize::MAX;
        let mut uses: BTreeSet<&[String; 5]> = BTreeSet::new();
        let mut in_state = false;
        for configuration in &element.configurations {
            let of_states = combination(&configuration.id, &configuration.name);
            assert!(!configuration.in_service.is_empty(), "{id}");
            for unit in &configuration.in_service {
                assert!(
                    of_states
                        .iter()
                        .any(|state| state.in_service.contains(unit)),
                    "{id}: {unit:?}"
                );
            }
            // More units of the relevant units in service first.
            assert!(configuration.in_service.len() <= units, "{id}");
            units = configuration.in_service.len();
            assert!(seen.insert(&configuration.id), "{id}: {}", configuration.id);
            let mut combinations = vec![of_states];
            for other in &configuration.also_stands_for {
                combinations.push(combination(&other.id, &other.name));
                assert!(seen.insert(&other.id), "{id}: {}", other.id);
                merged += 1;
            }
            // The element uses an entered Real Power when it is evaluated in
            // the state of the item with the unit of the item among its
            // relevant units.
            for (state, unit, shown) in &entered_items {
                if !(combinations.iter().flatten()).any(|of| std::ptr::eq(*of, *state)) {
                    continue;
                }
                in_state = true;
                if configuration
                    .in_service
                    .iter()
                    .any(|in_service| in_service.id == *unit)
                {
                    uses.insert(shown);
                }
            }
        }
        let shown: Vec<[String; 5]> = (element.inputs.iter())
            .filter_map(|input| {
                let at = input.at.as_ref()?;
                (at.target == RefTarget::Project && at.path.starts_with("operatingConfigurations"))
                    .then(|| {
                        [
                            at.path.clone(),
                            input.name.clone(),
                            input.value.text.clone(),
                            json!({ "value": input.value.value, "unit": input.value.unit })
                                .to_string(),
                            input.reference.clone(),
                        ]
                    })
            })
            .collect();
        let expected: Vec<[String; 5]> = uses.into_iter().cloned().collect();
        assert_eq!(
            shown, expected,
            "{id}: the Real Power entered for a unit in a state is an input of every result that uses it, and of no other"
        );
        with_input += usize::from(!expected.is_empty());
        in_state_without_input += usize::from(in_state && expected.is_empty());
        for option in &element.options {
            let of = format!("{id}, Option {}", option.option);
            if option.configurations.is_empty() {
                assert_eq!(option.governing_configuration_id, None, "{of}");
                continue;
            }
            let outcomes: Vec<(&String, &String)> = (option.configurations.iter())
                .map(|outcome| (&outcome.configuration_id, &outcome.configuration_name))
                .collect();
            let configurations: Vec<(&String, &String)> = (element.configurations.iter())
                .map(|configuration| (&configuration.id, &configuration.name))
                .collect();
            assert_eq!(outcomes, configurations, "{of}");
            let margins: Vec<f64> = (option.configurations.iter())
                .map(|outcome| outcome.margin_percent.as_ref().expect("a margin").value)
                .collect();
            let smallest = margins.iter().copied().fold(f64::INFINITY, f64::min);
            let first = margins.iter().position(|margin| *margin == smallest);
            let governing: Vec<usize> = (option.configurations.iter().enumerate())
                .filter(|(_, outcome)| outcome.governing)
                .map(|(index, _)| index)
                .collect();
            assert_eq!(governing, first.into_iter().collect::<Vec<_>>(), "{of}");
            assert_eq!(
                option.governing_configuration_id.as_ref(),
                Some(&option.configurations[governing[0]].configuration_id),
                "{of}"
            );
            assert_eq!(
                option.margin_percent.as_ref().map(|margin| margin.value),
                Some(smallest),
                "{of}"
            );
        }
        // 10.3: one available option allows the most, and no other.
        let available: Vec<&OptionResult> = (element.options.iter())
            .filter(|option| option.availability == Availability::Available)
            .collect();
        let marked: Vec<&OptionResult> = (element.options.iter())
            .filter(|option| option.least_restrictive)
            .collect();
        assert_eq!(marked.len(), usize::from(!available.is_empty()), "{id}");
        for option in &marked {
            let margin = |option: &OptionResult| option.margin_percent.as_ref().map(|m| m.value);
            assert!(
                available
                    .iter()
                    .all(|other| margin(other) <= margin(option)),
                "{id}"
            );
            assert_eq!(option.availability, Availability::Available, "{id}");
        }
    }
    assert!(
        merged > 0,
        "the sample shows no configuration that stands for another"
    );
    assert!(
        with_input > 0 && in_state_without_input > 0,
        "the sample shows an element that uses the entered Real Power and one that is evaluated in its state without its unit"
    );
}

/// Architecture 7, item 15, and 22: the entry `configurations` is the
/// default of the software while nothing is in effect and a selection of
/// the user otherwise, with the statements of the rules word for word and
/// one item of its state for every dependence in effect, every de-selected
/// state and every entered Real Power; the register entry of the switching
/// state names the breakers drawn open and is then a selection of the user
/// (architecture 22.1, rule 4).
///
/// Fails when a dependence, a de-selection or an entered Real Power leaves
/// the entry a default of the software or out of its state, when the
/// statement says that every configuration was evaluated although a state
/// is de-selected, when the sentence on the entered Real Power is missing
/// for a state that is evaluated or is written for one that is not, when
/// an entry that changes nothing is recorded as a selection, and when a
/// breaker drawn open leaves the switching state a default of the
/// software.
#[test]
fn configurations_and_switching_state_are_recorded_as_entered() {
    const ALL: &str =
        "Every operating configuration that the units and their dependences allow was evaluated.";
    const SELECTED: &str =
        "Only the operating configurations left selected by the user were evaluated.";
    const REAL_POWER: &str =
        "A Real Power entered by the user was used in place of the Real Power basis of a unit.";
    let project = samples::full_project();
    let evaluation = evaluate(&project);
    let entry = entry_of(&evaluation, "configurations");
    assert_eq!(entry.source, BasisSource::UserSelected);
    assert_eq!(entry.origin, BasisOrigin::UserChoice);
    assert_eq!(entry.state, "dep:g2=g1; off:out:g1+g2; mw:g1:g1=650.00 MW");
    assert_eq!(entry.statement, format!("{SELECTED} {REAL_POWER}"));
    let stored = &project.operating_configurations;
    assert!(entry.reference.contains(&stored.changes[1].reason));
    assert!(entry
        .reference
        .contains(&stored.changes[0].real_power[0].reference));
    assert!(!entry.extends_table1 && entry.effect.is_none());

    // The dependence alone, then each of the two changes with it, and what
    // changes nothing. The changes of the sample name states of the group
    // of G1 and G2, which the dependence forms.
    let recorded = |edit: &dyn Fn(&mut OperatingConfigurations)| {
        let mut project = samples::full_project();
        project.operating_configurations.changes = Vec::new();
        edit(&mut project.operating_configurations);
        let evaluation = evaluate(&project);
        let entry = entry_of(&evaluation, "configurations");
        (entry.source, entry.state.clone(), entry.statement.clone())
    };
    let selected = BasisSource::UserSelected;
    assert_eq!(
        recorded(&|_| ()),
        (selected, "dep:g2=g1".to_string(), ALL.to_string())
    );
    let off = stored.changes[1].clone();
    assert_eq!(
        recorded(&|stored| stored.changes = vec![off.clone()]),
        (
            selected,
            "dep:g2=g1; off:out:g1+g2".to_string(),
            SELECTED.to_string()
        )
    );
    let entered = stored.changes[0].clone();
    assert_eq!(
        recorded(&|stored| stored.changes = vec![entered.clone()]),
        (
            selected,
            "dep:g2=g1; mw:g1:g1=650.00 MW".to_string(),
            format!("{ALL} {REAL_POWER}")
        )
    );
    // A Real Power on a state that is not evaluated is listed and was used
    // by no option.
    assert_eq!(
        recorded(&|stored| {
            stored.changes = vec![ConfigurationChange {
                evaluated: false,
                ..entered.clone()
            }]
        }),
        (
            selected,
            "dep:g2=g1; off:g1; mw:g1:g1=650.00 MW".to_string(),
            SELECTED.to_string()
        )
    );
    // Without the dependence G1 and G2 are groups of their own: the two
    // changes of the sample name no state, are not applied and leave the
    // entry the default of the software (item 5).
    assert_eq!(
        recorded(&|stored| {
            stored.dependences = Vec::new();
            stored.changes = vec![entered.clone(), off.clone()];
        }),
        (
            BasisSource::SoftwareDefault,
            "generated".to_string(),
            ALL.to_string()
        )
    );
    // A dependence that names no unit and a change that neither de-selects
    // its state nor holds a Real Power leave the entry as it is.
    assert_eq!(
        recorded(&|stored| {
            stored.dependences = vec![UnitDependence {
                unit: "g2".to_string(),
                runs_only_with: Vec::new(),
            }];
            stored.changes = vec![ConfigurationChange {
                in_service: vec!["g1".to_string()],
                reason: "No longer de-selected".to_string(),
                ..ConfigurationChange::default()
            }];
        }),
        (
            BasisSource::SoftwareDefault,
            "generated".to_string(),
            ALL.to_string()
        )
    );

    let open: Vec<&str> = project
        .nodes
        .iter()
        .filter(
            |node| matches!(&node.component, Component::Breaker(breaker) if breaker.normally_open),
        )
        .map(|node| node.id.as_str())
        .collect();
    assert!(!open.is_empty(), "the project sample draws a breaker open");
    let switching = entry_of(&evaluation, "assumption:switching-state-as-drawn");
    assert_eq!(switching.source, BasisSource::UserSelected);
    assert_eq!(switching.state, open.join(", "));
    // Every other entry of the register stays a default without a state.
    for entry in evaluation
        .basis
        .iter()
        .filter(|entry| entry.kind == BasisKind::SoftwareAssumption)
    {
        if entry.key != switching.key {
            assert_eq!(
                (entry.source, entry.state.as_str()),
                (BasisSource::SoftwareDefault, "")
            );
        }
    }

    // The study of the evaluation sample: its dependence, its five
    // de-selected states and its entered Real Power.
    let study = samples::sample_study();
    let evaluation = evaluate(&study);
    check_study_level(&study, &evaluation);
    assert_eq!(
        entry_of(&evaluation, "configurations").state,
        "dep:g3=g1+g2; off:g1; off:g2; off:g1+g2; off:g2+g3; off:out:g1+g2+g3; mw:g1+g3:g3=20.00 MW"
    );
}

/// Architecture 22.4, rules 6 to 12: a note of the user is returned
/// with its entry and is current exactly while `writtenFor` equals the
/// state of the entry; a note written for another state is kept, marked and
/// reported; a note whose entry is not in the record, or that names an
/// entry of the user, is returned apart as stored; of two notes for one
/// entry the first is the note of the entry. No note is lost.
///
/// Fails when a note is compared with anything but the state of its entry,
/// when a stale note is returned as current or without `basis-note-stale`
/// at `basisNotes[<entry>]`, when an orphan note is dropped, re-ordered or
/// attached to an entry of the user, and when a second note replaces
/// the first or is reported more than once.
#[test]
fn notes_are_held_against_the_state_of_their_entry() {
    let stale = DiagnosticCode::BasisNoteStale;
    let mut project = new_project();
    project.basis_notes = vec![
        note_for("choice:capability-sum", "vectorAtRatedPowerFactor"),
        note_for("assumption:strict-comparison", ""),
        note_for("configurations", "generated"),
        note_for("assumption:switching-state-as-drawn", ""),
    ];
    let evaluation = evaluate(&project);
    check_study_level(&project, &evaluation);
    assert_eq!(
        evaluation.diagnostics.len(),
        1,
        "{:?}",
        evaluation.diagnostics
    );
    assert!(evaluation.orphan_notes.is_empty());
    for stored in &project.basis_notes {
        let note = entry_of(&evaluation, &stored.entry)
            .note
            .as_ref()
            .expect("the note of the entry");
        assert!(note.current, "{}", stored.entry);
        assert_eq!(
            (&note.text, &note.written_for, &note.by, &note.date),
            (&stored.text, &stored.written_for, &stored.by, &stored.date)
        );
    }

    // Entering the option that is the default changes the source of the
    // entry and not its state: the note stays current.
    project.study.capability_sum = Some(CapabilitySum::VectorAtRatedPowerFactor);
    let evaluation = evaluate(&project);
    assert!(entry_of(&evaluation, "choice:capability-sum")
        .note
        .as_ref()
        .is_some_and(|note| note.current));
    assert!(paths_of(&evaluation, stale).is_empty());

    // Another option, a de-selected configuration of a unit of the
    // project: two notes are stale.
    project.study.capability_sum = Some(CapabilitySum::Arithmetic);
    project.nodes.push(Node {
        id: "g1".to_string(),
        name: "G1".to_string(),
        x: 0.0,
        y: 0.0,
        rotation: 0,
        size: None,
        notes: String::new(),
        component: Component::SyncGenerator(SyncGenerator::default()),
    });
    project.operating_configurations.changes = vec![ConfigurationChange {
        in_service: vec!["g1".to_string()],
        evaluated: false,
        reason: "Outage".to_string(),
        ..ConfigurationChange::default()
    }];
    let evaluation = evaluate(&project);
    check_study_level(&project, &evaluation);
    assert_eq!(
        paths_of(&evaluation, stale),
        [
            "basisNotes[choice:capability-sum]",
            "basisNotes[configurations]"
        ]
    );
    let changed = entry_of(&evaluation, "choice:capability-sum");
    let note = changed.note.as_ref().expect("a stale note is kept");
    assert_eq!(changed.state, "arithmetic");
    assert_eq!(
        (note.current, note.written_for.as_str()),
        (false, "vectorAtRatedPowerFactor")
    );
    assert!(entry_of(&evaluation, "configurations")
        .note
        .as_ref()
        .is_some_and(|note| !note.current));
    assert!(entry_of(&evaluation, "assumption:strict-comparison")
        .note
        .as_ref()
        .is_some_and(|note| note.current));
    assert!(evaluation.orphan_notes.is_empty());
    for diagnostic in &evaluation.diagnostics {
        if diagnostic.code == stale {
            assert_eq!(diagnostic.severity, Severity::Warning);
        }
    }

    // Notes without an entry that takes a note: a key that is no entry, an
    // entry of the user, and kinds that this build does not form.
    let mut project = new_project();
    project.assumptions = vec![assumed("ua-1", &[])];
    project.basis_notes = vec![
        note_for("choice:no-such-choice", "a"),
        note_for("choice:capability-sum", "vectorAtRatedPowerFactor"),
        note_for("user:ua-1", "the whole study"),
        note_for("input:reported-mva", "pv1=52.00"),
        note_for("assumption:no-such-entry", ""),
        note_for("", ""),
    ];
    let evaluation = evaluate(&project);
    check_study_level(&project, &evaluation);
    let orphans: Vec<BasisNote> = project
        .basis_notes
        .iter()
        .filter(|note| note.entry != "choice:capability-sum")
        .cloned()
        .collect();
    assert_eq!(evaluation.orphan_notes, orphans);
    let expected: Vec<String> = orphans
        .iter()
        .map(|note| format!("basisNotes[{}]", note.entry))
        .collect();
    assert_eq!(paths_of(&evaluation, stale), expected);
    assert!(entry_of(&evaluation, "user:ua-1").note.is_none());
    assert_eq!(
        evaluation
            .basis
            .iter()
            .filter(|entry| entry.note.is_some())
            .count(),
        1
    );

    // Three notes for one entry: the first is its note, the others are
    // returned apart, and the fault is reported once.
    let mut project = new_project();
    project.basis_notes = vec![
        note_for("configurations", "generated"),
        BasisNote {
            text: "Second wording.".to_string(),
            ..note_for("configurations", "generated")
        },
        BasisNote {
            text: "Third wording.".to_string(),
            ..note_for("configurations", "other")
        },
    ];
    let evaluation = evaluate(&project);
    check_study_level(&project, &evaluation);
    let note = entry_of(&evaluation, "configurations")
        .note
        .as_ref()
        .expect("the first note");
    assert_eq!(note.text, project.basis_notes[0].text);
    assert_eq!(evaluation.orphan_notes, project.basis_notes[1..]);
    assert_eq!(
        paths_of(&evaluation, DiagnosticCode::DuplicateId),
        ["basisNotes[configurations]"]
    );
    assert_eq!(evaluation.diagnostics[0].severity, Severity::Error);
    assert!(paths_of(&evaluation, stale).is_empty());

    // The project sample: its note was written for the option in effect,
    // and a breaker drawn open makes a note on the switching state stale.
    let mut project = samples::full_project();
    project
        .basis_notes
        .push(note_for("assumption:switching-state-as-drawn", ""));
    let evaluation = evaluate(&project);
    check_study_level(&project, &evaluation);
    assert!(entry_of(&evaluation, "choice:capability-sum")
        .note
        .as_ref()
        .is_some_and(|note| note.current));
    assert_eq!(
        paths_of(&evaluation, stale),
        ["basisNotes[assumption:switching-state-as-drawn]"]
    );
}

/// Architecture 22.4, rules 2 to 5: every assumption of the user is an
/// entry `user:<id>` with the user's own texts; it applies to the
/// enabled elements it names, a relay standing for its elements, and to the
/// whole study as soon as one id names other equipment or nothing; an
/// assumption that names only disabled elements applies to no element and
/// is not turned into one for the whole study; an empty required field and
/// a repeated id are reported and the entry stays.
///
/// Fails when the texts of the user are changed, when a disabled
/// element is listed in `appliesTo`, when an assumption that names other
/// equipment is tied to elements, when `state` does not print what was
/// entered, when an assumption written for a disabled element is printed
/// as one for the whole study, when the second assumption of an id
/// replaces the first, and when `user-assumption-incomplete` is raised at
/// another field than the first empty one or is missing.
#[test]
fn assumptions_of_the_user_are_entries_of_the_record() {
    let mut project = samples::full_project();
    let other = project
        .nodes
        .iter()
        .find(|node| matches!(node.component, Component::Grid(_)))
        .map(|node| (node.id.clone(), node.name.clone()))
        .expect("a grid node");
    let node = project
        .nodes
        .iter_mut()
        .find(
            |node| matches!(&node.component, Component::Relay(relay) if relay.elements.len() >= 2),
        )
        .expect("a relay with two elements");
    let (relay_id, relay_name) = (node.id.clone(), node.name.clone());
    let Component::Relay(relay) = &mut node.component else {
        panic!("a relay");
    };
    relay.elements[0].enabled = true;
    relay.elements[1].enabled = false;
    let first = (
        relay.elements[0].id.clone(),
        relay.elements[0].label.clone(),
    );
    let disabled = (
        relay.elements[1].id.clone(),
        relay.elements[1].label.clone(),
    );
    let enabled: Vec<String> = relay
        .elements
        .iter()
        .filter(|element| element.enabled)
        .map(|element| element.id.clone())
        .collect();
    assert!(!first.1.is_empty() && !relay_name.is_empty() && !other.1.is_empty());
    assert!(!disabled.1.is_empty());

    project.basis_notes.clear();
    project.assumptions = vec![
        assumed("element", &[&first.0]),
        assumed("relay", &[&relay_id]),
        assumed("study", &[]),
        assumed("mixed", &[&first.0, &other.0]),
        assumed("gone", &[&first.0, "removed-unit"]),
        assumed("off", &[&disabled.0]),
        assumed("on-and-off", &[&disabled.0, &first.0]),
        UserAssumption {
            statement: "A second assumption under the id of the first.".to_string(),
            ..assumed("element", &[])
        },
        UserAssumption {
            statement: "  ".to_string(),
            by: String::new(),
            ..assumed("no-statement", &[])
        },
        UserAssumption {
            date: "\t".to_string(),
            ..assumed("no-date", &[])
        },
        assumed("element", &[]),
    ];
    let evaluation = evaluate(&project);
    check_study_level(&project, &evaluation);

    let entries: Vec<&BasisEntry> = evaluation
        .basis
        .iter()
        .filter(|entry| entry.kind == BasisKind::UserAssumption)
        .collect();
    let keys: Vec<&str> = entries.iter().map(|entry| entry.key.as_str()).collect();
    assert_eq!(
        keys,
        [
            "user:element",
            "user:relay",
            "user:study",
            "user:mixed",
            "user:gone",
            "user:off",
            "user:on-and-off",
            "user:no-statement",
            "user:no-date"
        ]
    );
    for entry in &entries {
        let id = entry.key.strip_prefix("user:").unwrap();
        let own = project
            .assumptions
            .iter()
            .find(|assumption| assumption.id == id)
            .unwrap();
        assert_eq!(
            (
                &entry.title,
                &entry.statement,
                &entry.reference,
                &entry.by,
                &entry.date
            ),
            (
                &own.title,
                &own.statement,
                &own.reference,
                &own.by,
                &own.date
            )
        );
        assert_eq!(entry.source, BasisSource::UserSelected);
        assert_eq!(entry.origin, BasisOrigin::UserChoice);
        assert_eq!(entry.how_to_change, format!("assumptions[{id}]"));
        assert!(entry.effect.is_none() && !entry.extends_table1 && entry.note.is_none());
    }
    let shown = |key: &str| {
        let entry = entry_of(&evaluation, key);
        (entry.applies_to.clone(), entry.state.clone())
    };
    assert_eq!(
        shown("user:element"),
        (vec![first.0.clone()], first.1.clone())
    );
    assert_eq!(shown("user:relay"), (enabled.clone(), relay_name.clone()));
    assert!(!enabled.contains(&disabled.0));
    assert_eq!(
        shown("user:study"),
        (Vec::new(), "the whole study".to_string())
    );
    assert_eq!(
        shown("user:mixed"),
        (Vec::new(), format!("{}, {}", first.1, other.1))
    );
    assert_eq!(
        shown("user:gone"),
        (Vec::new(), format!("{}, removed-unit", first.1))
    );
    // A disabled element is evaluated for nothing and is in no list
    // (architecture 22, rule 7). An assumption that names nothing else
    // applies to no element: the entry prints what was entered and does not
    // read "the whole study" (architecture 22.4, rule 3).
    assert_eq!(shown("user:off"), (Vec::new(), disabled.1.clone()));
    assert_eq!(
        shown("user:on-and-off"),
        (
            vec![first.0.clone()],
            format!("{}, {}", disabled.1, first.1)
        )
    );

    assert_eq!(
        paths_of(&evaluation, DiagnosticCode::DuplicateId),
        ["assumptions[element]"]
    );
    assert_eq!(
        paths_of(&evaluation, DiagnosticCode::UserAssumptionIncomplete),
        [
            "assumptions[no-statement].statement",
            "assumptions[no-date].date"
        ]
    );
    let codes: Vec<DiagnosticCode> = evaluation
        .diagnostics
        .iter()
        .map(|diagnostic| diagnostic.code)
        .collect();
    assert_eq!(
        codes,
        [
            DiagnosticCode::DuplicateId,
            DiagnosticCode::UserAssumptionIncomplete,
            DiagnosticCode::UserAssumptionIncomplete,
            DiagnosticCode::EngineNotImplemented
        ]
    );

    // The assumptions of the project sample, as entered there.
    let project = samples::full_project();
    let evaluation = evaluate(&project);
    assert_eq!(
        shown_of(&evaluation, "user:ua-2"),
        (Vec::new(), "the whole study".to_string())
    );
    let named = shown_of(&evaluation, "user:ua-1");
    assert!(
        named.0.is_empty(),
        "ua-1 names a transformer: it holds for the whole study"
    );
    assert_eq!(
        named.1.split(", ").count(),
        project.assumptions[0].applies_to.len()
    );
}

/// The order of `Evaluation.diagnostics`, as `result.rs` defines the order
/// of its lists and `evaluate` documents it: Errors, then Warnings, then
/// Infos, and within one severity the order in which they were raised.
///
/// The project raises them in another order: a Warning for an assumption
/// without a statement, the Error for a repeated id, a Warning for an
/// assumption without a date, a Warning for a stale note, the Error for a
/// second note on one entry, a Warning for a note without an entry, and
/// the Info of this build last.
///
/// Fails when `evaluate` returns the diagnostics as raised, without
/// ordering them, and when the ordering changes the order raised within a
/// severity.
#[test]
fn diagnostics_of_the_study_are_listed_by_severity_then_as_raised() {
    let mut project = new_project();
    project.assumptions = vec![
        UserAssumption {
            statement: String::new(),
            ..assumed("open", &[])
        },
        assumed("twice", &[]),
        assumed("twice", &[]),
        UserAssumption {
            date: String::new(),
            ..assumed("undated", &[])
        },
    ];
    project.basis_notes = vec![
        note_for("configurations", "another state"),
        note_for("configurations", "generated"),
        note_for("choice:no-such-choice", ""),
    ];
    let evaluation = evaluate(&project);
    check_study_level(&project, &evaluation);
    let listed: Vec<(DiagnosticCode, Severity, String)> = evaluation
        .diagnostics
        .iter()
        .map(|diagnostic| {
            (
                diagnostic.code,
                diagnostic.severity,
                diagnostic
                    .at
                    .as_ref()
                    .map(|at| at.path.clone())
                    .unwrap_or_default(),
            )
        })
        .collect();
    let expected = [
        (
            DiagnosticCode::DuplicateId,
            Severity::Error,
            "assumptions[twice]",
        ),
        (
            DiagnosticCode::DuplicateId,
            Severity::Error,
            "basisNotes[configurations]",
        ),
        (
            DiagnosticCode::UserAssumptionIncomplete,
            Severity::Warning,
            "assumptions[open].statement",
        ),
        (
            DiagnosticCode::UserAssumptionIncomplete,
            Severity::Warning,
            "assumptions[undated].date",
        ),
        (
            DiagnosticCode::BasisNoteStale,
            Severity::Warning,
            "basisNotes[configurations]",
        ),
        (
            DiagnosticCode::BasisNoteStale,
            Severity::Warning,
            "basisNotes[choice:no-such-choice]",
        ),
        (DiagnosticCode::EngineNotImplemented, Severity::Info, ""),
    ]
    .map(|(code, severity, path)| (code, severity, path.to_string()));
    assert_eq!(listed, expected);
}

fn shown_of(evaluation: &Evaluation, key: &str) -> (Vec<String>, String) {
    let entry = entry_of(evaluation, key);
    (entry.applies_to.clone(), entry.state.clone())
}

/// `evaluate` is total (ruling R2): it returns the study-level result for
/// every project that loads, also one whose lists name things that do not
/// exist, and never an element result.
///
/// Fails when `evaluate` panics on, or returns an error for, a project with
/// empty or repeated ids, notes without an entry or configurations of units
/// that are not drawn, when it returns an element, a device, a node or a
/// count, and when its result does not survive being written and read.
#[test]
fn evaluate_is_total_and_calculates_nothing() {
    let mut hostile = samples::full_project();
    hostile.nodes.clear();
    hostile.edges.clear();
    hostile.assumptions.extend([
        assumed("", &[""]),
        assumed("", &["", ""]),
        UserAssumption::default(),
        UserAssumption::default(),
    ]);
    hostile.basis_notes.extend([
        BasisNote::default(),
        BasisNote::default(),
        note_for("configurations", ""),
        note_for("user:", ""),
        note_for("choice:", ""),
    ]);
    hostile.operating_configurations.dependences.extend([
        UnitDependence::default(),
        UnitDependence {
            unit: "nothing".to_string(),
            runs_only_with: vec![String::new(), "nothing".to_string(), "nothing".to_string()],
        },
    ]);
    hostile.operating_configurations.changes.extend([
        ConfigurationChange::default(),
        ConfigurationChange {
            in_service: vec![String::new(), "nothing".to_string()],
            out_of_service: vec!["nothing".to_string()],
            evaluated: false,
            reason: String::new(),
            real_power: vec![
                UnitRealPower {
                    unit: String::new(),
                    mw: f64::MAX,
                    reference: String::new(),
                },
                UnitRealPower {
                    unit: "nothing".to_string(),
                    mw: -1.0,
                    reference: String::new(),
                },
            ],
        },
    ]);
    hostile.confirmation = Some(Confirmation::default());
    hostile.migration_notes.push(MigrationNote::default());
    let migrated = load_project(V1_FIXTURE)
        .expect("the version 1 fixture loads")
        .project;
    let stored = parse_project(V2_FIXTURE).expect("the version 2 fixture loads");
    for project in [
        new_project(),
        samples::full_project(),
        samples::sample_study(),
        migrated,
        stored,
        hostile,
    ] {
        let evaluation = evaluate(&project);
        check_study_level(&project, &evaluation);
        // The JSON form gives the same result.
        let text = serde_json::to_string(&project).unwrap();
        let through_json: Evaluation =
            serde_json::from_str(&crate::evaluate_json(&text).expect("a project that loads"))
                .unwrap();
        assert_eq!(through_json.basis, evaluation.basis);
        assert_eq!(through_json.diagnostics, evaluation.diagnostics);
        assert_eq!(through_json.orphan_notes, evaluation.orphan_notes);
    }
}

// ---------------------------------------------------------------------------
// The types and the rules
// ---------------------------------------------------------------------------

/// The records of the result contract for which the rules give no table of
/// fields (architecture 17.1 describes them in words): each with its
/// fields as the interface and the report read them, in the order
/// declared. The nine records with a table in the rules are held against
/// that table by `result_types_carry_the_names_of_the_rules` and are not
/// repeated here.
const RECORDS: &[(&str, &str)] = &[
    (
        "AsyncUnitSummary",
        "nodeId name unitMva unitCount ratedPf ratedKv nameplateMva reportedMva mvaBasis capabilityReference capabilityDate hasCapabilityCurve",
    ),
    (
        "CalcStep",
        "symbol description formula substitution result value angleDeg unit reference basis",
    ),
    (
        "CharacteristicOutcome",
        "operatingIntervals reachAtLoadAngle orientation clearancePercent limitingTimeS limitingCurrent capabilityArithmetic capabilityVector text",
    ),
    ("ConfigurationBasis", "dependences groups"),
    ("ConfigurationGroup", "units states"),
    (
        "ConfigurationOutcome",
        "configurationId configurationName inServiceBehind inServiceThroughTransformer transformerFlows load voltageKv voltagePu limit pass marginPercent restraint governing calculated note",
    ),
    ("ConfigurationRef", "id name"),
    ("ConfigurationState", "id name inService evaluated reason realPower"),
    ("ConfigurationSummary", "id name inService alsoStandsFor"),
    ("DependenceSummary", "unit runsOnlyWith"),
    (
        "Derivation",
        "currentInputs voltageInput cutDeviceIds split behindNodeIds gridNodeIds relayLocationNodeIds locationClass generationType zoneUnitIds applicationRule simulationLocation nominalKv nominalSource pathToGrid transformers description",
    ),
    (
        "DeviceResult",
        "deviceId deviceName kind manufacturer model responsibleEntity settingsReference settingsFile settingsRevision settingsDate status byOverride elementIds inputs tccPlot",
    ),
    ("Diagnostic", "severity code message at related"),
    (
        "ExclusionResult",
        "exclusion number text justification evidenceReference check checkDetail supervisedElement supervisedByOverride effective",
    ),
    (
        "GenerationBehind",
        "generationType synchronous asynchronous reactiveDevices reactiveDevicesIncluded syncMw syncNameplateMw asyncMva reactiveDeviceMvar",
    ),
    ("ImpedanceUsed", "pair baseMva rPu xPu xOverR source lookupMva outOfRange text"),
    ("InputRef", "target nodeId elementId edgeId path"),
    ("InputUse", "inputId inputLabel sources installedRatio programmedRatio mismatch reference"),
    ("InputValue", "name symbol value at sourceName reference"),
    ("Limit", "kind primary secondary inSettingUnit loadAngleDeg maxReachAtMta statement"),
    ("LoadPoint", "pMw qMvar sMva angleDeg"),
    ("MissingInput", "at kind expects nodeName description neededBy required"),
    ("NodeRef", "id name"),
    (
        "NodeResult",
        "nodeId worstSeverity errors warnings infos missingRequired missingOptional status",
    ),
    (
        "OptionResult",
        "option rows precisionRank availability availabilityReason missing elected governing enteredCriterion leastRestrictive configurations governingConfigurationId voltage load steps limit comparedSetting pass marginPercent restraint characteristic basis notes",
    ),
    ("Quantity", "value unit text"),
    ("ReachInterval", "from to"),
    ("ReactiveSummary", "nodeId name kind ratedMvar"),
    (
        "RestraintOutcome",
        "deciding fullRestraintKv restraintVoltagePu restraintMultiplier effectivePickup passAtFullVoltage passAtCalculatedVoltage marginAtFullVoltage marginAtCalculatedVoltage",
    ),
    ("RxLoadPoint", "option configurationId r x operates governing"),
    ("RxPlot", "secondaryPerPrimary shapes loadPoints"),
    ("RxPoint", "r x"),
    ("RxShape", "id role option closed openEnded points"),
    (
        "SettingInterpretation",
        "id at role quantity entered relaySecondary angleDeg actualPrimary programmedPrimary ctMismatch vtMismatch steps",
    ),
    ("StateRealPower", "unit mw entered reference"),
    ("SupervisedElement", "elementId at elementLabel deviceId deviceName valid status statusCode"),
    (
        "SyncUnitSummary",
        "nodeId name nameplateMva ratedPf ratedKv reportedMw electedMw mwBasis nameplateMw capabilityReference capabilityDate hasSimulation",
    ),
    ("Table1Row", "option applicationText relayTypeText busVoltageText settingCriteriaText"),
    ("TccMarker", "label role option currentA timeS"),
    ("TccPlot", "series markers"),
    ("TccPoint", "currentA timeS"),
    ("TccSeries", "id label role elementId option points"),
    ("TransformerFlow", "transformer mw mvar"),
    (
        "TransformerOnPath",
        "id name role relaySidePort gridSidePort relaySideKv gridSideKv ratio tapBasis inRatioChain impedance",
    ),
    (
        "UatUse",
        "transformer maxMva ratedCurrent associatedUnits associatedMw measuredCurrent measurementMw measurement",
    ),
    (
        "VoltageBasis",
        "kind voltageKv perUnit nominalKv nominalSource nominalSourceNode ratioProduct ratioTransformerIds method iterations simulationReference text",
    ),
];

/// The closed sets of the result contract that are not held against a list
/// of the rules by the same test: each with its values as written in a
/// result, in the order declared.
const SETS: &[(&str, &str)] = &[
    ("Availability", "available missingInputs invalidInputs notAvailable"),
    ("CharacteristicOrientation", "asEntered reversed"),
    ("DeviceKind", "relay tripUnit"),
    ("ExclusionCheck", "verified notCheckable failed"),
    (
        "FunctionCode",
        "distance instantaneous timeOvercurrent directionalInstantaneous directionalTimeOvercurrent voltageRestrained voltageControlled tripUnitLongTime tripUnitShortTime tripUnitInstantaneous",
    ),
    ("GenerationType", "synchronous asynchronous hybrid"),
    ("GoverningBasis", "elected largestMargin smallestShortfall"),
    ("ImpedanceSource", "enteredRAndX enteredZAndXOverR typicalXOverR pureReactance"),
    ("LimitKind", "maxImpedance minPickup maxVoltage characteristicClearance"),
    ("LocationClass", "uat uatLowSide generatorSide interconnection noGeneration"),
    ("MeasurementUse", "notEntered incomplete usable notUsable"),
    ("NominalSource", "bus line grid uatWinding simulation"),
    ("RefTarget", "project node element edge"),
    ("RxRole", "characteristic operatingRegion blinder loadEncroachment limit mtaLine loadRay"),
    ("SettingRole", "tested supporting informational"),
    ("Severity", "error warning info"),
    ("SplitOutcome", "split bothSidesReachGrid neitherSideReachesGrid"),
    (
        "Status",
        "compliant nonCompliant incomplete excluded notApplicable notSupported entityEvaluated",
    ),
    ("TccMarkerRole", "pickup limit ratedCurrent checkPoint"),
    ("TccRole", "nominal lowerTolerance upperTolerance capability atOptionVoltage"),
    (
        "Unit",
        "kv vSecondaryLineToLine vSecondaryLineToNeutral aPrimary aSecondary ohmPrimary ohmSecondary mva mw mvar perUnit percent degree second dimensionless",
    ),
];

/// Architecture 16.4, 17.1, 17.2, 17.3 and 22: the parts of a result carry
/// the names the rules give them, in the order of the rules, and the closed
/// sets hold the values the rules list. Every other record and closed set
/// of the contract has the fields and values written down in [`RECORDS`]
/// and [`SETS`].
///
/// Fails when a field of `Evaluation`, `Summary`, `OverrideResult`,
/// `OverriddenField`, `WithoutOverride`, `BasisEntry`, `UserNote` or
/// `NotSupportedReason` is added, removed, renamed or moved without the
/// rules, when a part of an `ElementResult` that the rules name is missing
/// or one is added that they do not name, and when a value of
/// `OverrideField`, `BasisKind`, `BasisSource`, `BasisOrigin`,
/// `AssumptionEffect`, `VoltageKind`, `VoltageMethod` or `MissingKind`
/// differs from the rules. Fails as well when a field of any other record
/// of `result.rs`, or a value of any other closed set, is added, removed,
/// renamed or moved and the list here is not changed with it, and when a
/// record or a set is declared that neither the rules nor the lists hold.
#[test]
fn result_types_carry_the_names_of_the_rules() {
    let declared = declared_types();
    let fields = |name: &str| fields_of(&declared, name);
    let names = |name: &str| names_of(&declared, name);
    let owned =
        |list: &[&str]| -> Vec<String> { list.iter().map(|name| name.to_string()).collect() };

    let rules = rules_between("## 17. Result contract", "### 17.4 Displayed numbers");
    assert_eq!(
        fields("Evaluation"),
        first_names(&rows_under(rules, "| Part of `Evaluation` | Content |"))
    );

    // An element result: the parts of the table, the identification and
    // the plot data.
    let parts = first_names(&rows_under(rules, "| Part | Content |"));
    let identification = owned(&[
        "deviceId",
        "deviceName",
        "deviceKind",
        "elementId",
        "elementLabel",
        "enabled",
        "function",
        "functionText",
        "direction",
        "settingGroup",
    ]);
    let plots = owned(&["rxPlot", "tccPlot"]);
    let of_element = fields("ElementResult");
    for part in &parts {
        assert!(of_element.contains(part), "ElementResult has no {part}");
    }
    for field in &of_element {
        assert!(
            parts.contains(field) || identification.contains(field) || plots.contains(field),
            "the rules name no part {field} of an ElementResult"
        );
    }
    assert_eq!(of_element[..identification.len()], identification[..]);

    // Summary: the total, the nine counts and the three further counts.
    let (nine, further) = rules
        .split_once("Three further counts:")
        .expect("the rules give three further counts");
    let mut counts = owned(&["total"]);
    counts.extend(first_names(&rows_under(nine, "| Count | Elements |")));
    counts.extend(first_names(&rows_under(further, "| Count | Elements |")));
    assert_eq!(counts.len(), 13);
    assert_eq!(fields("Summary"), counts);

    assert_eq!(
        names("MissingKind"),
        ["value", "choice", "connection", "component"]
    );
    for value in names("MissingKind") {
        assert!(
            rules.contains(&format!("`{value}`")),
            "section 17.3 does not name {value}"
        );
    }
    assert_eq!(
        fields("NotSupportedReason"),
        ["code", "text", "wayForward", "related", "lifted"]
    );
    let kinds = names("VoltageKind");
    assert_eq!(
        kinds,
        [
            "turnsRatio",
            "calculatedTwoWinding",
            "calculatedThreeWinding",
            "simulated",
            "uatWindingNominal",
            "lineNominal",
            "notUsed",
            "enteredByUser"
        ]
    );
    assert_eq!(
        names("VoltageMethod"),
        ["exactClosedForm", "threeWindingStar"]
    );
    for value in kinds.iter().chain(&names("VoltageMethod")) {
        assert!(
            rules.contains(&format!("`{value}`")),
            "section 17.1 does not name {value}"
        );
    }

    // The override result (architecture 16.4).
    let rules = rules_between(
        "### 16.4 The user's determination",
        "## 17. Result contract",
    );
    let rows = rows_under(rules, "| Part of `OverrideResult` | Content |");
    assert_eq!(fields("OverrideResult"), first_names(&rows));
    let content = |part: &str| {
        let row = rows
            .iter()
            .find(|row| code_names(row[0]).contains(&part))
            .unwrap_or_else(|| panic!("the rules have no part {part}"));
        owned(&code_names(row[1]))
    };
    let entered = content("fields");
    assert_eq!(entered[0], "OverriddenField");
    assert_eq!(names("OverrideField"), entered[1..6]);
    assert_eq!(
        fields("OverriddenField"),
        [&entered[6], &entered[8], &entered[9], &entered[10]].map(String::clone)
    );
    let without = content("withoutOverride");
    assert_eq!(without[0], "WithoutOverride");
    assert_eq!(fields("WithoutOverride"), without[1..]);

    // The basis record (architecture 22).
    let rules = rules_between("## 22. The basis record", "### 22.1 The register");
    let rows = rows_under(rules, "| Field of `BasisEntry` | Content |");
    assert_eq!(fields("BasisEntry"), first_names(&rows));
    let content = |field: &str| {
        let row = rows
            .iter()
            .find(|row| code_names(row[0]).contains(&field))
            .unwrap_or_else(|| panic!("the rules have no field {field}"));
        owned(&code_names(row[1]))
    };
    let kinds = names("BasisKind");
    assert_eq!(content("kind")[..kinds.len()], kinds[..]);
    assert_eq!(content("source")[..2], names("BasisSource")[..]);
    assert_eq!(content("origin")[..4], names("BasisOrigin")[..]);
    assert_eq!(content("effect")[..3], names("AssumptionEffect")[..]);
    let note = content("note");
    assert_eq!(fields("UserNote"), note[note.len() - 5..]);
    // One row of the table of the kinds for every kind, with its key.
    let of_kinds = rows_under(rules, "| `kind` | `key` | One entry for |");
    let mut listed = first_names(&of_kinds);
    listed.sort();
    let mut sorted = kinds.clone();
    sorted.sort();
    assert_eq!(listed, sorted);
    let sample = samples::full_evaluation();
    for row in &of_kinds {
        let kind = code_names(row[0])[0];
        let form = code_names(row[1])[0];
        let prefix = form.split('<').next().unwrap();
        for entry in &sample.basis {
            if serde_json::to_value(entry.kind).unwrap() == json!(kind) {
                assert!(
                    entry.key.starts_with(prefix),
                    "{}: the key of a {kind} is {form}",
                    entry.key
                );
                assert_eq!(entry.key == prefix, !form.contains('<'), "{}", entry.key);
            }
        }
    }

    // Every other record and closed set of `result.rs`: as written down in
    // the two lists. A change of a name or of the order is a change of the
    // contract that the interface and the report read.
    let by_rules = [
        "Evaluation",
        "ElementResult",
        "Summary",
        "NotSupportedReason",
        "OverrideResult",
        "OverriddenField",
        "WithoutOverride",
        "BasisEntry",
        "UserNote",
        "MissingKind",
        "VoltageKind",
        "VoltageMethod",
        "OverrideField",
        "BasisKind",
        "BasisSource",
    ];
    let written = |list: &[(&str, &str)], name: &str| -> Option<Vec<String>> {
        list.iter()
            .find(|(listed, _)| *listed == name)
            .map(|(_, parts)| parts.split_whitespace().map(str::to_string).collect())
    };
    for (name, (module, shape)) in &declared.0 {
        if module != "result" {
            continue;
        }
        let (list, found) = match shape {
            Shape::Record(_) => (RECORDS, fields(name)),
            Shape::Names(values) => (SETS, values.clone()),
            Shape::Union => panic!("{name}: a result holds no union of records"),
        };
        match written(list, name) {
            Some(parts) => {
                assert!(
                    !by_rules.contains(&name.as_str()),
                    "{name} is held against the rules: take it off the list"
                );
                assert_eq!(found, parts, "{name}");
            }
            None => assert!(
                by_rules.contains(&name.as_str()),
                "{name} is in no list of the contract: {found:?}"
            ),
        }
    }
    for (name, _) in RECORDS.iter().chain(SETS) {
        assert!(
            declared
                .0
                .get(*name)
                .is_some_and(|(module, _)| module == "result"),
            "{name} is listed and is no type of result.rs"
        );
    }
    assert!(by_rules.iter().all(|name| declared.0.contains_key(*name)));
}
