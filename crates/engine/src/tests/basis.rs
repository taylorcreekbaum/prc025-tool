//! The catalogue content of the basis record against the rules: the register
//! of the software's assumptions (architecture 22.1) with the points of
//! section 23, the compliance choices (22.2), the inputs that the record
//! lists (22.3), the families and the derived cells (9.2), the
//! feature-request sentence (16.3), and the wording of every text of the
//! catalogue that the user reads.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::{json, Value};
use ts_rs::TS;

use super::{cells, code_names, flat, is_kebab, rules_between, ARCHITECTURE};
use crate::catalog::{
    feature_request_sentence, Assumption, AssumptionEffect, AssumptionOrigin, AssumptionTopic,
    BasisOrigin, Catalog, ChoiceId, DiagnosticCode, OptionFamily, FEATURE_REQUEST_CONTACT,
    CONFIRMATION_LAPSED_NOTICE, MAX_COMBINATIONS, MAX_GROUP_UNITS, NOT_CONFIRMED_NOTICE,
    OVERRIDE_NOTICE, RECOMMENDATIONS_NOTICE,
};
use crate::model::{Application, StudySettings};
use crate::result::FunctionCode;
use crate::{catalog, default_components, default_elements};

/// A name that a table of the rules writes in code form (an id, a value of a
/// closed list), without the marks. A text for the reader is compared as it
/// is written instead, so that a mark of code font or of emphasis in such a
/// cell of the rules is a difference.
fn code(cell: &str) -> String {
    assert!(
        cell.len() > 2 && cell.starts_with('`') && cell.ends_with('`'),
        "\"{cell}\" is not written in code form"
    );
    let name = &cell[1..cell.len() - 1];
    assert!(!name.contains('`'), "\"{cell}\" is not one name");
    name.to_string()
}

/// The JSON form of a code or of a value of a closed list.
pub(super) fn json_name<T: serde::Serialize>(value: &T) -> String {
    match serde_json::to_value(value).unwrap() {
        Value::String(name) => name,
        other => panic!("{other} is not a name"),
    }
}

/// The keys of the JSON form of a catalogue type.
fn json_keys<T: serde::Serialize>(value: &T) -> BTreeSet<String> {
    let value = serde_json::to_value(value).unwrap();
    value.as_object().unwrap().keys().cloned().collect()
}

/// The rows of the tables of a section that have the given number of cells,
/// without the header rows.
fn table_rows(section: &'static str, width: usize) -> Vec<Vec<&'static str>> {
    let lines: Vec<&'static str> = section.lines().collect();
    let mut rows = Vec::new();
    for (index, line) in lines.iter().copied().enumerate() {
        let header = lines
            .get(index + 1)
            .is_some_and(|next| next.starts_with("| ---"));
        if !line.starts_with("| ") || line.starts_with("| ---") || header {
            continue;
        }
        let row = cells(line);
        if row.len() == width {
            rows.push(row);
        }
    }
    rows
}

/// The numbered points of section 23: the number, whether the point left as a
/// rule of its own (the table at the end of the section), and its cell
/// "Basis record".
fn points_of_section_23() -> Vec<(u32, bool, &'static str)> {
    let start = ARCHITECTURE
        .find("## 23. Points where the standard is silent")
        .expect("the rules have no section 23");
    ARCHITECTURE[start..]
        .lines()
        .filter(|line| {
            line.starts_with("| ") && line[2..].starts_with(|c: char| c.is_ascii_digit())
        })
        .map(|line| {
            let row = cells(line);
            let left = match row.len() {
                3 => false,
                5 => true,
                other => panic!("a point of section 23 has {other} cells: {line}"),
            };
            (
                row[0].parse().unwrap_or_else(|_| panic!("{line}")),
                left,
                row[row.len() - 1],
            )
        })
        .collect()
}

// ---------------------------------------------------------------------------
// The register (architecture 22.1)
// ---------------------------------------------------------------------------

/// Section 22.1 of the architecture and `catalog().assumptions` are the same
/// table: the same ids in the same order, and for every entry the same
/// topic, title, statement, origin, reference, effect, mark "extends Table 1"
/// and "how to change". The texts are compared word for word as the rules
/// write them; the ids and the values of the closed lists are written in
/// code form there. The table of the topics and the list of the fields are
/// held in the same way.
#[test]
fn register_table_matches_the_architecture() {
    let section = rules_between(
        "### 22.1 The register of the software's assumptions",
        "### 22.2 Compliance choices",
    );
    let catalog = catalog();
    assert_eq!(catalog.assumptions.len(), 51);

    // The fields of an entry, as the type holds them.
    let fields: BTreeSet<String> = table_rows(section, 2)
        .iter()
        .map(|row| row[0].trim_matches('`').to_string())
        .collect();
    assert_eq!(fields, json_keys(&catalog.assumptions[0]));

    // The topics: the same ids and titles in the same order, with the number
    // of entries the table states for each.
    let topics: Vec<(String, String, String)> = table_rows(section, 3)
        .iter()
        .map(|row| {
            (
                row[0].trim_matches('`').to_string(),
                row[1].to_string(),
                row[2].to_string(),
            )
        })
        .collect();
    let listed: Vec<(String, String, String)> = catalog
        .assumption_topics
        .iter()
        .map(|topic| {
            let entries = catalog.assumptions.iter().filter(|a| a.topic == topic.id);
            (
                json_name(&topic.id),
                topic.title.clone(),
                entries.count().to_string(),
            )
        })
        .collect();
    assert_eq!(topics, listed);
    let ids: Vec<AssumptionTopic> = catalog.assumption_topics.iter().map(|t| t.id).collect();
    assert_eq!(ids, AssumptionTopic::ALL);

    // The entries.
    let rows = table_rows(section, 11);
    assert_eq!(rows.len(), catalog.assumptions.len());
    for (row, entry) in rows.iter().zip(&catalog.assumptions) {
        let written = [
            code(row[0]),
            code(row[1]),
            row[2].to_string(),
            row[3].to_string(),
            code(row[4]),
            row[5].to_string(),
            code(row[6]),
            row[7].to_string(),
            row[8].to_string(),
        ];
        let listed = [
            entry.id.clone(),
            json_name(&entry.topic),
            entry.title.clone(),
            entry.statement.clone(),
            json_name(&entry.origin),
            entry.reference.clone(),
            json_name(&entry.effect),
            entry.extends_table1.to_string(),
            entry.how_to_change.clone(),
        ];
        assert_eq!(written, listed, "register entry {}", entry.id);
    }

    // The register is ordered by topic: the entries of a topic stand
    // together, and the topics follow the order of their list.
    let mut order: Vec<AssumptionTopic> = catalog.assumptions.iter().map(|a| a.topic).collect();
    order.dedup();
    assert_eq!(order, AssumptionTopic::ALL);

    // The three entries that extend Table 1 are those rule 5 names.
    let extending: Vec<&str> = catalog
        .assumptions
        .iter()
        .filter(|a| a.extends_table1)
        .map(|a| a.id.as_str())
        .collect();
    assert_eq!(
        extending,
        [
            "three-winding-star-equivalent",
            "row-of-nearest-relay-type",
            "hybrid-sum-away-from-gsu"
        ]
    );
    assert!(flat(section).contains(
        "Three entries of the register extend Table 1: `three-winding-star-equivalent`, \
         `row-of-nearest-relay-type` and `hybrid-sum-away-from-gsu`."
    ));
}

/// An entry of the catalogue has one of three origins. The fourth value, the
/// choice of the user, is an origin of an entry of the basis record only
/// (`BasisOrigin`, architecture 22).
#[test]
fn catalogue_origins_are_three_and_the_record_adds_the_choice_of_the_user() {
    for name in [
        "standardText",
        "standardWorkedExample",
        "engineeringJudgement",
    ] {
        let origin: AssumptionOrigin = serde_json::from_value(json!(name)).unwrap();
        assert_eq!(json_name(&BasisOrigin::from(origin)), name);
    }
    assert!(serde_json::from_value::<AssumptionOrigin>(json!("userChoice")).is_err());
    assert_eq!(
        serde_json::from_value::<BasisOrigin>(json!("userChoice")).unwrap(),
        BasisOrigin::UserChoice
    );
    let cfg = ts_rs::Config::default();
    assert!(!AssumptionOrigin::decl(&cfg).contains("userChoice"));
    assert!(BasisOrigin::decl(&cfg).contains("\"userChoice\""));
    // The rules name the two types where they describe the origin.
    let section = rules_between("## 22. The basis record", "### 22.1 ");
    assert!(section.contains("(`BasisOrigin`)") && section.contains("(`AssumptionOrigin`)"));
}

/// Section 23 and the register are in step: every point names an entry of
/// the basis record that exists, or gives "none" with its reason; every
/// entry of the register is named by at least one point; and the column
/// "Points" of the table of section 22.1 names the same points.
#[test]
fn points_of_section_23_and_the_register_are_in_step() {
    let catalog = catalog();
    let register: BTreeSet<&str> = catalog.assumptions.iter().map(|a| a.id.as_str()).collect();
    let choice_ids: BTreeSet<&str> = ChoiceId::ALL.iter().map(|c| c.as_str()).collect();
    let input_ids: BTreeSet<&str> = catalog.basis_inputs.iter().map(|i| i.id.as_str()).collect();
    // The keys of the entries of the other kinds (table of section 22).
    let kinds = rules_between("## 22. The basis record", "### 22.1 ");
    let entry_keys: BTreeSet<&str> = table_rows(kinds, 7)
        .iter()
        .map(|row| code_names(row[1])[0])
        .collect();
    assert!(entry_keys.contains("configurations") && entry_keys.contains("override:<elementId>"));

    let points = points_of_section_23();
    let mut numbers = BTreeSet::new();
    let mut named: BTreeMap<&str, BTreeSet<(u32, bool)>> = BTreeMap::new();
    for &(number, left, basis) in &points {
        assert!(numbers.insert(number), "point {number} is listed twice");
        for item in basis.split(';').map(str::trim) {
            let names = code_names(item);
            if let Some(reason) = item.strip_prefix("none") {
                assert!(names.is_empty(), "point {number}: {item}");
                if left {
                    assert_eq!(reason, "", "point {number}: {item}");
                } else {
                    assert!(
                        reason.starts_with(": check") || reason.starts_with(": contract"),
                        "point {number} gives \"none\" without one of the two reasons: {item}"
                    );
                }
                continue;
            }
            assert!(!names.is_empty(), "point {number} names no entry: {item}");
            let (what, known): (&str, &BTreeSet<&str>) = if item.starts_with("choice ") {
                ("choice", &choice_ids)
            } else if item.starts_with("input ") {
                ("input", &input_ids)
            } else if item.starts_with("entry ") {
                ("entry key", &entry_keys)
            } else {
                // Ids alone are entries of the register.
                let alone: Vec<String> = names.iter().map(|name| format!("`{name}`")).collect();
                assert_eq!(item, alone.join(", "), "point {number}");
                for name in &names {
                    named.entry(*name).or_default().insert((number, left));
                }
                ("register entry", &register)
            };
            for name in names {
                assert!(
                    known.contains(name),
                    "point {number} names the {what} {name}, which the catalogue does not hold"
                );
            }
        }
    }

    // Every entry of the register is named by a point.
    for entry in &catalog.assumptions {
        assert!(
            named.contains_key(entry.id.as_str()),
            "no point of section 23 names the register entry {}",
            entry.id
        );
    }

    // The numbers the section states.
    let left = points.iter().filter(|(_, left, _)| *left).count();
    let stay = points.len() - left;
    let start = ARCHITECTURE.find("## 23. Points").unwrap();
    let section = flat(&ARCHITECTURE[start..]);
    assert!(
        section.contains(&format!(
            "Of the {} points {stay} stay. The {left} that left",
            points.len()
        )),
        "section 23 does not state {stay} points that stay and {left} that left"
    );

    // The column "Points" of section 22.1: a point in brackets left as a rule
    // of its own.
    let table = rules_between(
        "### 22.1 The register of the software's assumptions",
        "### 22.2 Compliance choices",
    );
    for row in table_rows(table, 11) {
        let id = row[0].trim_matches('`');
        let written: BTreeSet<(u32, bool)> = row[10]
            .split(", ")
            .map(|item| {
                let left = item.starts_with('(') && item.ends_with(')');
                let number = item.trim_matches(|c| c == '(' || c == ')');
                (
                    number
                        .parse()
                        .unwrap_or_else(|_| panic!("{id}: {item} is no point")),
                    left,
                )
            })
            .collect();
        assert_eq!(
            Some(&written),
            named.get(id),
            "the points of {id} in section 22.1 are not those that name it in section 23"
        );
    }
}

// ---------------------------------------------------------------------------
// Compliance choices (architecture 22.2)
// ---------------------------------------------------------------------------

/// The ids of a cell `affects`: a list of option ids in which "7a to 9c"
/// stands for every option from 7a to 9c. A remark in brackets is no part of
/// the data.
fn affected_options(cell: &str, order: &[&str]) -> Vec<String> {
    let list = cell.split(" (").next().unwrap();
    let position = |id: &str| {
        order
            .iter()
            .position(|option| *option == id)
            .unwrap_or_else(|| panic!("{id} is no option of Table 1"))
    };
    list.split(", ")
        .flat_map(|item| match item.split_once(" to ") {
            Some((first, last)) => order[position(first)..=position(last)].to_vec(),
            None => vec![order[position(item)]],
        })
        .map(str::to_string)
        .collect()
}

/// Section 22.2 of the architecture and `catalog().choices` hold the same
/// four choices in the same order: ids, stored fields, questions, defaults
/// with their reasons, the notes on the more conservative option, passages,
/// affected options, and the options of each with label, statement, origin,
/// effect and mark, word for word.
#[test]
fn choices_match_the_architecture() {
    let section = rules_between("### 22.2 Compliance choices", "### 22.3 Selections");
    let catalog = catalog();
    let choices = &catalog.choices;
    let ids: Vec<ChoiceId> = choices.iter().map(|c| c.id).collect();
    assert_eq!(ids, ChoiceId::ALL);
    assert_eq!(ChoiceId::ALL.len(), 4);
    assert!(flat(section).contains("There are four choices"));
    assert!(section.contains("the ids are the closed set `ChoiceId`"));

    // The fields of a choice and of an option, as the types hold them. The
    // other table with two cells names the elements of each choice.
    let is_choice = |cell: &str| ChoiceId::ALL.iter().any(|c| c.as_str() == cell);
    let two = table_rows(section, 2);
    let fields: BTreeSet<String> = two
        .iter()
        .map(|row| row[0].trim_matches('`'))
        .filter(|name| !is_choice(name))
        .map(str::to_string)
        .collect();
    assert_eq!(fields, json_keys(&choices[0]));
    let options_row = two.iter().find(|row| row[0] == "`options`").unwrap();
    for key in json_keys(&choices[0].options[0]) {
        assert!(
            code_names(options_row[1]).contains(&key.as_str()),
            "section 22.2 does not name the field {key} of an option"
        );
    }
    let elements: Vec<&str> = two
        .iter()
        .map(|row| row[0].trim_matches('`'))
        .filter(|name| is_choice(name))
        .collect();
    let listed: Vec<&str> = ChoiceId::ALL.iter().map(|c| c.as_str()).collect();
    assert_eq!(elements, listed);

    // The four choices.
    let order: Vec<&str> = catalog.options.iter().map(|o| o.id.as_str()).collect();
    let points = points_of_section_23();
    let rows = table_rows(section, 6);
    assert_eq!(rows.len(), choices.len());
    for (row, choice) in rows.iter().zip(choices) {
        let id = choice.id.as_str();
        assert_eq!(code_names(row[0]), [id, choice.field.as_str()]);
        // The point of section 23 that the row gives names the choice.
        let number: u32 = row[0]
            .rsplit("point ")
            .next()
            .and_then(|number| number.parse().ok())
            .unwrap_or_else(|| panic!("{id}: no point of section 23 in \"{}\"", row[0]));
        let point = points.iter().find(|(n, _, _)| *n == number);
        let point = point.unwrap_or_else(|| panic!("{id}: point {number} is not in section 23"));
        assert!(
            !point.1 && point.2.contains(&format!("choice `{id}`")),
            "point {number} of section 23 does not name the choice {id}"
        );
        assert_eq!(row[1], format!("\"{}\"", choice.question), "{id}");
        assert_eq!(
            row[2],
            format!("`{}`. {}", choice.default_option, choice.default_reason),
            "{id}"
        );
        assert_eq!(row[4], choice.passage, "{id}");
        assert_eq!(affected_options(row[5], &order), choice.affects, "{id}");

        // Two options, exactly one of them the default and exactly one the
        // more conservative, which the row names.
        assert_eq!(choice.options.len(), 2, "{id}");
        let defaults = choice
            .options
            .iter()
            .filter(|o| o.id == choice.default_option);
        assert_eq!(defaults.count(), 1, "{id}");
        let conservative: Vec<&str> = choice
            .options
            .iter()
            .filter(|o| o.effect == AssumptionEffect::Conservative)
            .map(|o| o.id.as_str())
            .collect();
        assert_eq!(conservative.len(), 1, "{id}");
        assert_eq!(
            row[3],
            format!("`{}`. {}", conservative[0], choice.conservative_note),
            "{id}"
        );

        // The affected options are options of Table 1, each once, in the
        // order of Table 1.
        let positions: Vec<usize> = choice
            .affects
            .iter()
            .map(|a| order.iter().position(|o| o == a).unwrap())
            .collect();
        assert!(positions.windows(2).all(|pair| pair[0] < pair[1]), "{id}");
    }

    // Their options.
    let written: Vec<Vec<String>> = table_rows(section, 7)
        .iter()
        .map(|row| {
            vec![
                code(row[0]),
                code(row[1]),
                row[2].to_string(),
                row[3].to_string(),
                code(row[4]),
                code(row[5]),
                row[6].to_string(),
            ]
        })
        .collect();
    let listed: Vec<Vec<String>> = choices
        .iter()
        .flat_map(|choice| {
            choice.options.iter().map(move |option| {
                vec![
                    choice.id.to_string(),
                    option.id.clone(),
                    option.label.clone(),
                    option.statement.clone(),
                    json_name(&option.origin),
                    json_name(&option.effect),
                    option.extends_table1.to_string(),
                ]
            })
        })
        .collect();
    assert_eq!(written, listed);

    // One option extends Table 1: the default of the fourth choice.
    let extending: Vec<(&str, &str)> = choices
        .iter()
        .flat_map(|c| c.options.iter().map(move |o| (c, o)))
        .filter(|(_, o)| o.extends_table1)
        .map(|(c, o)| (c.id.as_str(), o.id.as_str()))
        .collect();
    assert_eq!(
        extending,
        [("parallel-export-paths", "allConnectedGeneration")]
    );

    // The stored selection: exactly one typed field of the study settings
    // for each choice. It is not entered (`null`) until the user
    // selects an option, it accepts the ids of the options and nothing
    // else, and an entered option is kept as entered, the default included.
    let study = serde_json::to_value(StudySettings::default()).unwrap();
    let mut keys = BTreeSet::new();
    let mut not_in_model = Vec::new();
    let mut own_default = Vec::new();
    for choice in choices {
        let key = choice.field.strip_prefix("study.");
        let key = key.unwrap_or_else(|| panic!("{} is no field of the study", choice.field));
        assert!(keys.insert(key), "{key} holds two choices");
        if study.get(key).is_none() {
            not_in_model.push(choice.field.as_str());
            continue;
        }
        if !study[key].is_null() {
            own_default.push(choice.field.as_str());
        }
        for option in &choice.options {
            let mut entered = study.clone();
            entered[key] = json!(option.id);
            let read = serde_json::from_value::<StudySettings>(entered.clone());
            let read = read.unwrap_or_else(|error| {
                panic!(
                    "{} does not accept the option {}: {error}",
                    choice.field, option.id
                )
            });
            assert_eq!(serde_json::to_value(read).unwrap(), entered);
        }
        let mut wrong = study.clone();
        wrong[key] = json!("notAnOption");
        assert!(serde_json::from_value::<StudySettings>(wrong).is_err());
    }
    // Every choice has its field in the model.
    assert_eq!(not_in_model, Vec::<&str>::new());
    // No field holds a default of the model beside the default of the
    // catalogue: while nothing is entered the option in effect is
    // `defaultOption`, and the record says "default of the software".
    assert_eq!(own_default, Vec::<&str>::new());
    // The study settings hold the four choices and nothing else.
    let fields: BTreeSet<&str> = study
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();
    assert_eq!(fields, keys);
}

// ---------------------------------------------------------------------------
// Selections made through inputs (architecture 22.3)
// ---------------------------------------------------------------------------

/// Section 22.3 of the architecture and `catalog().basisInputs` hold the same
/// closed list in the same order: ids, titles, statements, field paths and
/// references, word for word.
#[test]
fn basis_inputs_match_the_architecture() {
    let section = rules_between("### 22.3 Selections made through inputs", "### 22.4 ");
    let inputs = catalog().basis_inputs;
    assert_eq!(inputs.len(), 10);
    for key in json_keys(&inputs[0]) {
        assert!(
            section.contains(&format!("`{key}`")),
            "section 22.3 does not name the field {key}"
        );
    }
    let rows = table_rows(section, 5);
    assert_eq!(rows.len(), inputs.len());
    for (row, input) in rows.iter().zip(&inputs) {
        let id = input.id.as_str();
        assert_eq!(row[0].trim_matches('`'), id);
        assert_eq!(row[1], input.title, "{id}");
        assert_eq!(row[2], input.statement, "{id}");
        assert_eq!(code_names(row[3]), input.fields, "{id}");
        assert!(!input.fields.is_empty(), "{id}");
        assert_eq!(row[4], input.reference, "{id}");
    }
    // The second table of the section, on the state of each entry, lists the
    // same inputs in the same order.
    let ids: Vec<&str> = inputs.iter().map(|i| i.id.as_str()).collect();
    let second: Vec<&str> = table_rows(section, 4)
        .iter()
        .map(|row| row[0].trim_matches('`'))
        .collect();
    assert_eq!(second, ids);

    // Every field path names a field of the model, segment by segment:
    // `component.x` from a component, any other path from a protective
    // element. The paths are walked on the default components and elements
    // and on those of the full project of the samples, in which the optional
    // parts of a path are entered (an impedance entry, a capability curve, a
    // basis, a simulation, a delta CT conversion).
    let project = serde_json::to_value(super::samples::full_project()).unwrap();
    let mut components: Vec<Value> = default_components()
        .iter()
        .map(|c| serde_json::to_value(c).unwrap())
        .collect();
    components.extend(
        reached(&project, &["nodes[]", "component"])
            .into_iter()
            .cloned(),
    );
    let defaults: Vec<Value> = default_elements()
        .iter()
        .map(|t| serde_json::to_value(&t.element).unwrap())
        .collect();
    let mut elements = defaults.clone();
    for path in [
        ["nodes[]", "component", "elements[]"].as_slice(),
        ["nodes[]", "component", "tripUnit", "elements[]"].as_slice(),
    ] {
        let found = reached(&project, path);
        assert!(
            !found.is_empty(),
            "the full project has no element at {path:?}"
        );
        elements.extend(found.into_iter().cloned());
    }
    for path in inputs.iter().flat_map(|i| &i.fields) {
        let segments: Vec<&str> = path.split('.').collect();
        let (roots, rest) = match segments.split_first() {
            Some((&"component", rest)) => (&components, rest),
            _ => {
                let first = segments[0].trim_end_matches("[]");
                assert!(
                    defaults.iter().all(|e| e.get(first).is_some()),
                    "the elements have no field {first} of {path}"
                );
                (&elements, segments.as_slice())
            }
        };
        assert!(!rest.is_empty(), "{path} names no field");
        assert!(
            roots.iter().any(|root| !reached(root, rest).is_empty()),
            "no component or element of the model has the field path {path}"
        );
    }
    // The walk itself: a wrong segment anywhere in a path is found.
    let sample = json!({ "a": { "b": [{ "c": 1 }, { "c": null }] } });
    assert_eq!(reached(&sample, &["a", "b[]", "c"]).len(), 2);
    assert!(reached(&sample, &["a", "b[]", "d"]).is_empty());
    assert!(reached(&sample, &["a", "b", "c"]).is_empty());
    assert!(reached(&sample, &["a[]", "b"]).is_empty());
}

/// The values that a field path reaches from a value of the model. A segment
/// names a key of an object; a segment that ends in `[]` names an array and
/// stands for each of its items. A key that holds `null` is reached, and
/// nothing is reached through it.
fn reached<'a>(root: &'a Value, path: &[&str]) -> Vec<&'a Value> {
    let mut values = vec![root];
    for segment in path {
        let (key, each) = match segment.strip_suffix("[]") {
            Some(key) => (key, true),
            None => (*segment, false),
        };
        values = values
            .into_iter()
            .filter_map(|value| value.get(key))
            .flat_map(|value| match value {
                Value::Array(items) if each => items.iter().collect(),
                _ if each => Vec::new(),
                other => vec![other],
            })
            .collect();
    }
    values
}

// ---------------------------------------------------------------------------
// Families and derived cells (architecture 9.2)
// ---------------------------------------------------------------------------

/// The relay type of the rules for an element type. The 67 has two element
/// types, the instantaneous and the time element.
fn relay_type(code: FunctionCode) -> &'static str {
    use FunctionCode as F;
    match code {
        F::Distance => "21",
        F::Instantaneous => "50",
        F::TimeOvercurrent => "51",
        F::DirectionalInstantaneous | F::DirectionalTimeOvercurrent => "67",
        F::VoltageRestrained => "51V-R",
        F::VoltageControlled => "51V-C",
        F::TripUnitLongTime => "L",
        F::TripUnitShortTime => "S",
        F::TripUnitInstantaneous => "I",
    }
}

/// The relay types of a list of element types, as the rules write them.
pub(super) fn relay_types(codes: &[FunctionCode]) -> String {
    let mut names: Vec<&str> = codes.iter().map(|code| relay_type(*code)).collect();
    names.dedup();
    names.join(", ")
}

/// Section 9.2 of the architecture, `catalog().families` and
/// `catalog().derivedCells` hold the same two tables. Every option of Table 1
/// is in exactly one family, and every derived cell lies inside the family of
/// its relay types.
#[test]
fn families_and_derived_cells_match_the_architecture() {
    let section = rules_between("### 9.2 Options for every application", "### 9.3 ");
    let catalog = catalog();
    for name in [
        "`catalog().families`",
        "`catalog().derivedCells`",
        "`FamilyInfo`",
        "`DerivedCell`",
        "`OptionFamily`",
        "`FunctionCode`",
    ] {
        assert!(section.contains(name), "section 9.2 does not name {name}");
    }
    for key in json_keys(&catalog.families[0])
        .iter()
        .chain(&json_keys(&catalog.families[1].restricted_options[0]))
        .chain(&json_keys(&catalog.derived_cells[0]))
    {
        assert!(
            section.contains(&format!("`{key}`")),
            "section 9.2 does not name the field {key}"
        );
    }

    // The families.
    let rows: Vec<Vec<&str>> = table_rows(section, 3)
        .into_iter()
        .filter(|row| row[0].starts_with('`'))
        .collect();
    assert_eq!(rows.len(), catalog.families.len());
    assert_eq!(
        catalog.families.iter().map(|f| f.id).collect::<Vec<_>>(),
        [OptionFamily::Impedance, OptionFamily::Current]
    );
    for (row, family) in rows.iter().zip(&catalog.families) {
        let id = json_name(&family.id);
        assert_eq!(row[0].trim_matches('`'), id);
        assert_eq!(row[1], relay_types(&family.element_types), "{id}");
        let (open, restricted) = match row[2].split_once("; ") {
            Some((open, restricted)) => (open, Some(restricted)),
            None => (row[2], None),
        };
        let open: Vec<&str> = open.split(", ").collect();
        assert_eq!(open, family.options, "{id}");
        match restricted {
            None => assert!(family.restricted_options.is_empty(), "{id}"),
            Some(text) => {
                let options: Vec<&str> = family
                    .restricted_options
                    .iter()
                    .map(|r| r.option.as_str())
                    .collect();
                let types = &family.restricted_options[0].element_types;
                assert!(family
                    .restricted_options
                    .iter()
                    .all(|r| &r.element_types == types));
                let expected = format!(
                    "Options {} for a {} only",
                    options.join(" and "),
                    relay_types(types)
                );
                assert!(text.starts_with(&expected), "{id}: {text}");
            }
        }
    }

    // Every element type is in exactly one family, and every option of
    // Table 1 is in exactly one family.
    let family_of = |code: FunctionCode| {
        let holding: Vec<_> = catalog
            .families
            .iter()
            .filter(|f| f.element_types.contains(&code))
            .collect();
        assert_eq!(
            holding.len(),
            1,
            "{code:?} is in {} families",
            holding.len()
        );
        holding[0]
    };
    use FunctionCode as F;
    for code in [
        F::Distance,
        F::Instantaneous,
        F::TimeOvercurrent,
        F::DirectionalInstantaneous,
        F::DirectionalTimeOvercurrent,
        F::VoltageRestrained,
        F::VoltageControlled,
        F::TripUnitLongTime,
        F::TripUnitShortTime,
        F::TripUnitInstantaneous,
    ] {
        family_of(code);
    }
    let mut in_a_family: Vec<&str> = catalog
        .families
        .iter()
        .flat_map(|f| {
            (f.options.iter().map(String::as_str))
                .chain(f.restricted_options.iter().map(|r| r.option.as_str()))
        })
        .collect();
    in_a_family.sort();
    let mut options: Vec<&str> = catalog.options.iter().map(|o| o.id.as_str()).collect();
    options.sort();
    assert_eq!(in_a_family, options);
    for family in &catalog.families {
        for restricted in &family.restricted_options {
            assert!(restricted
                .element_types
                .iter()
                .all(|code| family.element_types.contains(code)));
        }
    }

    // The derived cells: the header gives the relay types of the four
    // columns, and each row the cells of an application.
    let header = section
        .lines()
        .find(|line| line.starts_with("| Application | 21 |"))
        .expect("section 9.2 has no table of the derived cells");
    let header = cells(header);
    let columns = &header[1..];
    assert_eq!(columns.len(), 4);
    let rows = table_rows(section, 5);
    assert_eq!(rows.len(), 9);
    assert_eq!(catalog.derived_cells.len(), rows.len() * columns.len());
    assert!(flat(section).contains(&format!(
        "The catalogue holds the {} cells row by row.",
        catalog.derived_cells.len()
    )));
    let mut applications = Vec::new();
    for (row, chunk) in rows.iter().zip(catalog.derived_cells.chunks(columns.len())) {
        let application = row[0].trim_matches('`');
        for ((column, cell), held) in columns.iter().zip(&row[1..]).zip(chunk) {
            assert_eq!(json_name(&held.application), application);
            assert_eq!(relay_types(&held.element_types), *column, "{application}");
            let written: Vec<&str> = match *cell {
                "none" => Vec::new(),
                cell => cell.split(' ').collect(),
            };
            assert_eq!(written, held.options, "{application}, {column}");
        }
        applications.push(chunk[0].application);
    }
    use Application as A;
    assert_eq!(
        applications,
        [
            A::SyncGenerator,
            A::AsyncGenerator,
            A::GsuSync,
            A::GsuAsync,
            A::GsuHybrid,
            A::Uat,
            A::InterconnectionSync,
            A::InterconnectionAsync,
            A::InterconnectionHybrid,
        ]
    );

    // Every derived cell lies inside the family of its relay types. A hybrid
    // option is a pair of two options of that family.
    let mut derived = BTreeSet::new();
    for cell in &catalog.derived_cells {
        for code in &cell.element_types {
            let family = family_of(*code);
            for option in cell.options.iter().flat_map(|o| o.split('+')) {
                let open = family.options.iter().any(|o| o == option)
                    || family
                        .restricted_options
                        .iter()
                        .any(|r| r.option == option && r.element_types.contains(code));
                assert!(
                    open,
                    "Option {option} of the cell of {:?} is outside the family of {code:?}",
                    cell.application
                );
                derived.insert(option);
            }
        }
        let hybrid = matches!(cell.application, A::GsuHybrid | A::InterconnectionHybrid);
        for option in &cell.options {
            // Note 5 of section 9.2: a 51V-C under the hybrid application of
            // the GSU is given Option 3 alone.
            let pair = option.contains('+');
            assert!(
                pair == hybrid || cell.element_types == [F::VoltageControlled],
                "{:?}: {option}",
                cell.application
            );
        }
    }
    // Every option of Table 1 is derived in at least one cell, and Option 5b
    // in the cells of one application only (note 7 of section 9.2).
    let derived: Vec<&str> = options
        .iter()
        .copied()
        .filter(|o| derived.contains(o))
        .collect();
    assert_eq!(derived, options);
    assert!(catalog
        .derived_cells
        .iter()
        .filter(|cell| cell.options.iter().any(|o| o == "5b"))
        .all(|cell| cell.application == A::AsyncGenerator));
}

// ---------------------------------------------------------------------------
// The feature-request sentence (architecture 16.3)
// ---------------------------------------------------------------------------

/// The feature-request sentence is built in one place from the contact, with
/// the wording of section 16.3 word for word. An empty contact gives an empty
/// sentence. This test holds with an empty contact as well: that a contact is
/// set is the release check below.
#[test]
fn feature_request_sentence_is_built_from_the_contact() {
    let section = flat(rules_between("### 16.3 Not supported", "### 16.4 "));
    let wording = "To ask for this arrangement to be supported, open an issue at {contact}. \
                   Issues are public: leave out plant names and plant data.";
    assert!(
        section.contains(&format!("\"{wording}\"")),
        "section 16.3 does not give the wording of the sentence"
    );
    assert_eq!(
        feature_request_sentence("the contact"),
        wording.replace("{contact}", "the contact")
    );
    assert_eq!(feature_request_sentence(""), "");
    assert_eq!(feature_request_sentence("  "), "");
    let catalog = catalog();
    assert_eq!(
        catalog.feature_request_sentence,
        feature_request_sentence(FEATURE_REQUEST_CONTACT)
    );
    assert!(section.contains("`FEATURE_REQUEST_CONTACT` of `crates/engine/src/catalog.rs`"));

    let contact = FEATURE_REQUEST_CONTACT.trim();
    if !contact.is_empty() {
        // The contact is the Issues page that the rules give, not an e-mail
        // address, and the sentence reads as the rules write it out.
        assert!(
            section.contains(&format!("`{contact}`")),
            "section 16.3 does not give the contact {contact}"
        );
        assert!(contact.starts_with("https://") && contact.ends_with("/issues"));
        assert!(!contact.contains('@'));
        assert!(section.contains(&format!("\"{}\"", catalog.feature_request_sentence)));
    }
    // The sentence is shown by the interface below a reason. No other text
    // of the catalogue holds it or the contact.
    let mut rest = serde_json::to_value(&catalog).unwrap();
    rest["featureRequestSentence"] = json!("");
    if !contact.is_empty() {
        assert!(!rest.to_string().contains(contact));
    }
    assert!(!rest.to_string().contains("open an issue"));
}

/// The notice on an override, the notice of the document "Recommendations",
/// the two standing notices of the confirmation and the two bounds of the
/// operating configurations are held once, in the catalogue, with the words
/// and the values of the rules (architecture 16.4, 21.3, 21.4 and 7, items
/// 2 and 9).
///
/// Fails when a notice of the catalogue differs from the rules by a word,
/// when a bound differs from the rules or from the text of the diagnostic
/// that names it, and when a result repeats the notice on an override.
#[test]
fn notices_and_bounds_are_those_of_the_rules() {
    let catalog = catalog();
    let determination = flat(rules_between("### 16.4 ", "## 17. "));
    assert!(
        determination.contains(&format!("\"{}\"", catalog.override_notice)),
        "section 16.4 does not give the notice on an override"
    );
    assert!(determination.contains("`catalog().overrideNotice`"));
    let recommendations = flat(rules_between("### 21.4 ", "## 22. "));
    assert!(
        recommendations.contains(&format!("\"{}\"", catalog.recommendations_notice)),
        "section 21.4 does not give the notice of the recommendations"
    );
    assert!(recommendations.contains("`catalog().recommendationsNotice`"));
    assert_eq!(catalog.override_notice, OVERRIDE_NOTICE);
    assert_eq!(catalog.recommendations_notice, RECOMMENDATIONS_NOTICE);
    let shown = serde_json::to_value(&catalog).unwrap();
    assert_eq!(shown["overrideNotice"], json!(OVERRIDE_NOTICE));
    assert_eq!(shown["recommendationsNotice"], json!(RECOMMENDATIONS_NOTICE));
    // The standing notices of the confirmation (section 21.3, item 4): the
    // state is read from the project, and the texts are these.
    let confirmation = flat(rules_between("### 21.3 ", "### 21.4 "));
    for (name, constant, held) in [
        (
            "notConfirmedNotice",
            NOT_CONFIRMED_NOTICE,
            &catalog.not_confirmed_notice,
        ),
        (
            "confirmationLapsedNotice",
            CONFIRMATION_LAPSED_NOTICE,
            &catalog.confirmation_lapsed_notice,
        ),
    ] {
        assert_eq!(held, constant);
        assert_eq!(shown[name], json!(constant));
        assert!(
            confirmation.contains(&format!("`catalog().{name}`: \"{constant}\"")),
            "section 21.3 does not give the notice {name}"
        );
    }
    // No diagnostic states the confirmation, and no result holds it.
    assert!(catalog
        .diagnostics
        .iter()
        .all(|diagnostic| !diagnostic.when.contains("confirm")));
    let evaluation = serde_json::to_value(super::samples::full_evaluation()).unwrap();
    assert!(evaluation.get("confirmation").is_none());

    let configurations = flat(rules_between("## 7. ", "## 8. "));
    assert!(configurations.contains(&format!("`MAX_GROUP_UNITS = {MAX_GROUP_UNITS}`")));
    assert!(configurations.contains(&format!("`MAX_COMBINATIONS = {MAX_COMBINATIONS}`")));
    assert_eq!(catalog.max_group_units as usize, MAX_GROUP_UNITS);
    assert_eq!(catalog.max_combinations as usize, MAX_COMBINATIONS);
    assert_eq!(shown["maxGroupUnits"], json!(MAX_GROUP_UNITS));
    assert_eq!(shown["maxCombinations"], json!(MAX_COMBINATIONS));
    let dependence = (catalog.diagnostics.iter())
        .find(|diagnostic| diagnostic.code == DiagnosticCode::UnitDependenceInvalid)
        .unwrap();
    assert!(dependence
        .when
        .contains(&format!("more than {MAX_GROUP_UNITS} units into one group")));

    // The notice on an override is read from the catalogue and is not
    // repeated in a result (section 16.4).
    let overridden: Vec<Value> = (evaluation["elements"].as_array().unwrap().iter())
        .filter(|element| !element["overrideResult"].is_null())
        .map(|element| element["overrideResult"].clone())
        .collect();
    assert!(!overridden.is_empty());
    assert!(overridden
        .iter()
        .all(|result| !result.to_string().contains(OVERRIDE_NOTICE)));
}

/// Release check (architecture 16.3): the feature-request contact is set, so
/// that the sentence is shown below a "not supported" reason. Run when a
/// release is tagged, with `cargo test -- --ignored`; it is no part of the
/// normal test run or of the continuous-integration build.
#[test]
#[ignore = "release check"]
fn feature_request_contact_is_set() {
    assert!(
        !catalog().feature_request_sentence.is_empty(),
        "FEATURE_REQUEST_CONTACT is empty: no feature-request sentence is shown"
    );
}

// ---------------------------------------------------------------------------
// Wording and ids
// ---------------------------------------------------------------------------

/// The domain of the first e-mail address in a text: an at sign followed by
/// a domain. `None` when the text holds no address.
pub(super) fn address_domain(text: &str) -> Option<String> {
    text.match_indices('@').find_map(|(index, _)| {
        let domain: String = text[index + 1..]
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric() || *c == '.' || *c == '-')
            .collect();
        let domain = domain.trim_end_matches('.');
        let found = domain.contains('.') && domain.starts_with(|c: char| c.is_ascii_alphanumeric());
        found.then(|| domain.to_string())
    })
}

/// What a text for the user must not hold (architecture 22.1,
/// "Wording"): code font, a field path, a name of the code, an e-mail
/// address, the tool speaking as "we", or a section of the design rules or
/// a decision of the owner cited in another form than "design rules, section
/// 8.5" and "design decision D2". `None` when the text is free of all of
/// them.
pub(super) fn wording_fault(text: &str) -> Option<String> {
    if text.contains('`') {
        return Some("code font".to_string());
    }
    let cites_section = text.match_indices("ection").any(|(index, found)| {
        let rest = text[index + found.len()..].trim_start_matches('s');
        rest.strip_prefix(' ')
            .is_some_and(|number| number.starts_with(|c: char| c.is_ascii_digit()))
    });
    if cites_section && !text.to_ascii_lowercase().contains("design rules, section") {
        return Some("a section that is not cited as \"design rules, section ...\"".to_string());
    }
    if text.contains("[]") || text.contains("::") {
        return Some("a field path or a name of the code".to_string());
    }
    if text != text.trim() || text.contains("  ") {
        return Some("stray white space".to_string());
    }
    if let Some(domain) = address_domain(text) {
        return Some(format!("an e-mail address (@{domain})"));
    }
    // Units written with a small letter before a capital.
    const UNITS: [&str; 4] = ["kV", "kVA", "kA", "kW"];
    let is_name = |part: &str| {
        part.len() >= 2
            && part.starts_with(|c: char| c.is_ascii_alphabetic())
            && part.chars().all(|c| c.is_ascii_alphanumeric())
    };
    for word in text.split(|c: char| !(c.is_ascii_alphanumeric() || c == '.' || c == '_')) {
        let word = word.trim_matches('.');
        if word.contains('_') {
            return Some(format!("a name of the code ({word})"));
        }
        // A word with a capital after a small letter is a name of the code
        // (`voltageKv`, `NotSupported`).
        let letters: Vec<char> = word.chars().collect();
        let inner_capital = letters
            .windows(2)
            .any(|pair| pair[0].is_ascii_lowercase() && pair[1].is_ascii_uppercase());
        if inner_capital && !UNITS.contains(&word) {
            return Some(format!("a name of the code ({word})"));
        }
        // Two names joined by a dot are a field path (`study.capabilitySum`).
        // Numbers ("0.85"), "e.g." and a designation such as "C37.010" are
        // not.
        let parts: Vec<&str> = word.split('.').collect();
        if parts
            .windows(2)
            .any(|pair| is_name(pair[0]) && is_name(pair[1]))
        {
            return Some(format!("a field path ({word})"));
        }
        if ["we", "us", "our", "ours"].contains(&word.to_ascii_lowercase().as_str()) {
            return Some(format!("the tool speaking as \"{word}\""));
        }
        // A decision of the owner (D1 to D9) is cited as "design decision
        // D2". A longer number is a relay designation.
        let decision = word
            .strip_prefix('D')
            .is_some_and(|number| number.len() == 1 && number.chars().all(|c| c.is_ascii_digit()));
        if decision && !text.contains(&format!("design decision {word}")) {
            return Some(format!("{word} not cited as \"design decision {word}\""));
        }
    }
    None
}

/// True when a reference names a section of the design rules before a
/// passage of the standard. The passage of the standard comes first
/// (architecture 22.1, field `reference`).
fn rules_before_the_standard(reference: &str) -> bool {
    let rules = reference.to_ascii_lowercase().find("design rules");
    let standard = [
        "Requirement R1",
        "Attachment 1",
        "Table 1",
        "Application Guidelines",
    ]
    .iter()
    .filter_map(|passage| reference.find(passage))
    .min();
    matches!((standard, rules), (Some(standard), Some(rules)) if rules < standard)
}

/// The sections of the design rules that a text for the reader cites: the
/// number after every "section", and every number of the list after
/// "sections" ("sections 4.3, 8.2 and 8.5").
pub(super) fn cited_sections(text: &str) -> Vec<String> {
    let lower = text.to_ascii_lowercase();
    let mut found = Vec::new();
    for (at, word) in lower.match_indices("section") {
        let rest = &text[at + word.len()..];
        let (plural, rest) = match rest.strip_prefix('s') {
            Some(rest) => (true, rest),
            None => (false, rest),
        };
        let Some(mut rest) = rest.strip_prefix(' ') else {
            continue;
        };
        loop {
            let end = rest
                .find(|c: char| !(c.is_ascii_digit() || c == '.'))
                .unwrap_or(rest.len());
            let number = rest[..end].trim_end_matches('.');
            if number.is_empty() {
                break;
            }
            found.push(number.to_string());
            rest = &rest[number.len()..];
            let next = rest
                .strip_prefix(", ")
                .or_else(|| rest.strip_prefix(" and "));
            match next {
                Some(next) if plural => rest = next,
                _ => break,
            }
        }
    }
    found
}

/// The numbers of the headings of the design rules: "22" for section 22,
/// "22.6" for section 22.6.
pub(super) fn sections_of_the_rules() -> BTreeSet<&'static str> {
    ARCHITECTURE
        .lines()
        .filter_map(|line| {
            line.strip_prefix("### ")
                .or_else(|| line.strip_prefix("## "))
        })
        .filter_map(|heading| heading.split(' ').next())
        .map(|number| number.trim_end_matches('.'))
        .filter(|number| number.starts_with(|c: char| c.is_ascii_digit()))
        .collect()
}

/// The texts of the catalogue that the user and the auditor read, each
/// with the place it is from.
pub(super) fn reader_texts(catalog: &Catalog) -> Vec<(String, String)> {
    let mut texts: Vec<(String, String)> = Vec::new();
    let mut add = |place: String, text: &str| texts.push((place, text.to_string()));
    for topic in &catalog.assumption_topics {
        add(format!("topic {:?}, title", topic.id), &topic.title);
    }
    for entry in &catalog.assumptions {
        add(format!("register {}, title", entry.id), &entry.title);
        add(
            format!("register {}, statement", entry.id),
            &entry.statement,
        );
        add(
            format!("register {}, reference", entry.id),
            &entry.reference,
        );
        add(
            format!("register {}, how to change", entry.id),
            &entry.how_to_change,
        );
    }
    for choice in &catalog.choices {
        add(format!("choice {}, question", choice.id), &choice.question);
        add(
            format!("choice {}, default reason", choice.id),
            &choice.default_reason,
        );
        add(
            format!("choice {}, conservative note", choice.id),
            &choice.conservative_note,
        );
        add(format!("choice {}, passage", choice.id), &choice.passage);
        for option in &choice.options {
            let place = format!("choice {}, option {}", choice.id, option.id);
            add(format!("{place}, label"), &option.label);
            add(format!("{place}, statement"), &option.statement);
        }
    }
    for input in &catalog.basis_inputs {
        add(format!("input {}, title", input.id), &input.title);
        add(format!("input {}, statement", input.id), &input.statement);
        add(format!("input {}, reference", input.id), &input.reference);
    }
    for reason in &catalog.not_supported {
        add(
            format!("not supported {}, title", reason.code),
            &reason.title,
        );
        add(
            format!("not supported {}, message", reason.code),
            &reason.text,
        );
        add(
            format!("not supported {}, way forward", reason.code),
            &reason.way_forward,
        );
        add(
            format!("not supported {}, lifted by", reason.code),
            &reason.lifted_by,
        );
    }
    // The sentence without its contact, which is an address. With an empty
    // contact there is no sentence to read: that a contact is set is the
    // release check, and no test of the normal run fails without one.
    let contact = FEATURE_REQUEST_CONTACT.trim();
    if !contact.is_empty() {
        let sentence = (catalog.feature_request_sentence).replace(contact, "the Issues page");
        add("feature-request sentence".to_string(), &sentence);
    }
    add("notice on an override".to_string(), &catalog.override_notice);
    add(
        "notice of the recommendations".to_string(),
        &catalog.recommendations_notice,
    );
    add(
        "notice of a study that is not confirmed".to_string(),
        &catalog.not_confirmed_notice,
    );
    add(
        "notice of a lapsed confirmation".to_string(),
        &catalog.confirmation_lapsed_notice,
    );
    for diagnostic in &catalog.diagnostics {
        add(format!("diagnostic {}", diagnostic.code), &diagnostic.when);
    }
    for status in &catalog.status_codes {
        add(format!("status code {}", status.code), &status.when);
    }
    for field in &catalog.fields {
        add(
            format!("label of {} {}", field.kind, field.path),
            &field.label,
        );
    }
    for preset in &catalog.presets {
        add(format!("preset {}, label", preset.id), &preset.label);
        add(format!("preset {}, note", preset.id), &preset.note);
    }
    for template in &catalog.element_templates {
        add(format!("element template {}", template.id), &template.label);
    }
    texts
}

/// Every text of the catalogue that the user reads is free of code font,
/// field paths, names of the code and e-mail addresses (architecture 22.1,
/// "Wording"). The texts of the standard that the catalogue quotes word for
/// word, the rows of Table 1 and the exclusions, are not written by the tool
/// and are held against `spec/table1.json` instead.
#[test]
fn reader_texts_hold_no_code_names_paths_or_addresses() {
    // The check itself. The address it is tried on is put together here, so
    // that no address is written in the source.
    let address = ["someone", "example.org"].join("@");
    let with_address = format!("Write to {address} to ask.");
    for text in [
        "A hand value is entered as `elementOverride.voltageKv`.",
        "The role of the transformer is component.role.",
        "The status is NotSupported.",
        "The field voltageKv of the override.",
        "Operating configurations (operating_configurations).",
        "Every index of simulations[] is read.",
        with_address.as_str(),
        "Here we use the installed ratio.",
        "Send it to us.",
        "It is our reading of Table 1.",
        "A sentence.Another one without a space.",
        "Section 8.5 (per-unit system); the Option 1b example",
        "An override with the application (section 16.4).",
        "Table 1, Option 13b; sections 9.4 and 14.2",
        "Design rules, section 8.4; D3",
    ] {
        assert!(wording_fault(text).is_some(), "not found in: {text}");
    }
    assert!(rules_before_the_standard(
        "Design rules, section 8.3, item 3; Attachment 1, Transformers"
    ));
    assert!(!rules_before_the_standard(
        "Attachment 1, Transformers; design rules, section 8.3, item 3"
    ));
    assert!(!rules_before_the_standard("Design rules, section 5.2"));
    for text in [
        "Table 1 says \"shall be set less than\" (e.g., at 0.85 per unit, 345 kV and 100 MVA).",
        "IEEE C37.010-2016, Figure 30; design rules, section 8.4 (design decision D3)",
        "Generating unit {name} is connected on the low-voltage side of a UAT; see the 51V-R.",
        "Option 5b: 102.0 MW + j83.2 Mvar = 131.6 MVA, 3470 A. The X/R ratio @ 60 Hz.",
    ] {
        assert_eq!(wording_fault(text), None, "{text}");
    }

    let catalog = catalog();
    let texts = reader_texts(&catalog);
    let faults: Vec<String> = texts
        .iter()
        .filter_map(|(place, text)| {
            assert!(!text.is_empty(), "{place} is empty");
            wording_fault(text).map(|fault| format!("{place}: {fault}"))
        })
        .collect();
    assert!(
        faults.is_empty(),
        "texts for the reader hold what they must not:\n{}",
        faults.join("\n")
    );

    // A reference names the passage of the standard first, where there is
    // one, and then the section of the design rules.
    let references = (catalog.assumptions.iter())
        .map(|entry| (entry.id.as_str(), entry.reference.as_str()))
        .chain(
            (catalog.basis_inputs.iter())
                .map(|input| (input.id.as_str(), input.reference.as_str())),
        );
    for (id, reference) in references {
        assert!(
            !rules_before_the_standard(reference),
            "the reference of {id} names the design rules before the standard: {reference}"
        );
        assert!(
            reference
                .to_ascii_lowercase()
                .contains("design rules, section"),
            "the reference of {id} names no section of the design rules: {reference}"
        );
    }

    // Every section that a text cites is a section of the design rules.
    assert_eq!(
        cited_sections("Design rules, section 6, rows 1 and 5, and sections 4.3, 8.2 and 8.5."),
        ["6", "4.3", "8.2", "8.5"]
    );
    assert_eq!(
        cited_sections("design rules, sections 14.2 and 15, rules 8 and 9 (section 88.5)"),
        ["14.2", "15", "88.5"]
    );
    assert!(cited_sections("The section \"User's determination\" of the dialog.").is_empty());
    let sections = sections_of_the_rules();
    assert!(sections.contains("22") && sections.contains("22.6") && !sections.contains("88.5"));
    for (place, text) in &texts {
        for number in cited_sections(text) {
            assert!(
                sections.contains(number.as_str()),
                "{place} cites section {number}, which the design rules do not have: {text}"
            );
        }
    }

    // No text of the catalogue at all holds an e-mail address: the whole
    // catalogue as JSON, the texts of the standard included.
    let whole = serde_json::to_string(&catalog).unwrap();
    assert_eq!(address_domain(&whole), None);
    assert_eq!(
        address_domain(&with_address),
        Some("example.org".to_string())
    );
    // Nor do the rules (architecture 16.3: no e-mail address is written
    // anywhere).
    assert_eq!(address_domain(ARCHITECTURE), None);
}

/// The ids of the basis record are kebab-case and unique: the entries of the
/// register, the choices, the inputs of the closed list and the "not
/// supported" reasons. An id of the register is no id of a choice or of an
/// input, because section 23 names all three.
#[test]
fn basis_ids_are_unique_and_kebab_case() {
    let catalog = catalog();
    let lists: [(&str, Vec<String>); 4] = [
        (
            "register entry",
            catalog.assumptions.iter().map(|a| a.id.clone()).collect(),
        ),
        (
            "choice",
            catalog.choices.iter().map(|c| c.id.to_string()).collect(),
        ),
        (
            "input",
            catalog.basis_inputs.iter().map(|i| i.id.clone()).collect(),
        ),
        (
            "not supported reason",
            (catalog.not_supported.iter())
                .map(|n| n.code.to_string())
                .collect(),
        ),
    ];
    let mut all = BTreeSet::new();
    for (kind, ids) in &lists {
        assert!(!ids.is_empty());
        for id in ids {
            assert!(is_kebab(id), "{kind} {id} is not kebab-case");
            assert!(all.insert(id.as_str()), "the id {id} is used twice");
        }
    }
    // The ids of the options of a choice are the values of its stored field:
    // unique within the choice, written like every value of the file.
    for choice in &catalog.choices {
        let mut seen = BTreeSet::new();
        for option in &choice.options {
            assert!(seen.insert(option.id.as_str()), "{}", option.id);
            assert!(
                option.id.starts_with(|c: char| c.is_ascii_lowercase())
                    && option.id.chars().all(|c| c.is_ascii_alphanumeric()),
                "{}",
                option.id
            );
        }
    }
    // Wherever the rules name a register entry, the register holds it.
    let register: BTreeSet<&str> = catalog.assumptions.iter().map(|a| a.id.as_str()).collect();
    let rules = flat(ARCHITECTURE);
    let mut named = 0;
    for (index, marker) in rules.match_indices("register entry `") {
        let name = &rules[index + marker.len()..];
        let name = &name[..name.find('`').unwrap()];
        assert!(
            register.contains(name),
            "the rules name the register entry {name}, which the register does not hold"
        );
        named += 1;
    }
    assert!(named > 0);
}

/// The catalogue types of the basis record reach the TypeScript side.
#[test]
fn basis_catalogue_types_export_to_typescript() {
    let cfg = ts_rs::Config::default();
    let catalog = Catalog::export_to_string(&cfg).unwrap();
    for name in [
        "ChoiceInfo",
        "FamilyInfo",
        "DerivedCell",
        "BasisInputInfo",
        "AssumptionTopicInfo",
        "NotSupportedInfo",
        "featureRequestSentence",
        "overrideNotice",
        "recommendationsNotice",
        "notConfirmedNotice",
        "confirmationLapsedNotice",
        "maxGroupUnits",
        "maxCombinations",
        "derivedCells",
        "basisInputs",
        "assumptionTopics",
    ] {
        assert!(catalog.contains(name), "Catalog.ts lacks {name}");
    }
    let assumption = Assumption::export_to_string(&cfg).unwrap();
    for name in ["topic", "AssumptionTopic", "extendsTable1", "howToChange"] {
        assert!(assumption.contains(name), "Assumption.ts lacks {name}");
    }
    assert!(ChoiceId::decl(&cfg).contains("\"parallel-export-paths\""));
    assert!(AssumptionTopic::decl(&cfg).contains("\"scopeAndTopology\""));
    assert!(OptionFamily::decl(&cfg).contains("\"impedance\""));
}
