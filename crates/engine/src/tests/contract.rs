//! Tests of the result contract that read no case fixture (architecture 17
//! and 22): the evaluation sample holds the whole contract and agrees with
//! itself, and `evaluate` returns the part of a result that needs no
//! calculation.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::Value;
use ts_rs::TS;

use super::{code_names, first_names, rows_under, rules_between, samples, union_values, CASES};
use crate::catalog::{self, BasisOrigin, DiagnosticCode, NotSupportedCode, StatusCode};
use crate::model::*;
use crate::result::*;
use crate::{evaluate, new_project, study_fingerprint};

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
/// that declares it (`result`, `model` or `catalog`).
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
        return !value.is_null() && read(declared, inner, value, shown);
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

#[test]
fn experiment() {
    let declared = declared_types();
    let sample = serde_json::to_value(samples::full_evaluation()).unwrap();
    let mut shown = Shown::default();
    read(&declared, "Evaluation", &sample, &mut shown);
    for (name, (module, shape)) in &declared.0 {
        match shape {
            Shape::Record(fields) => {
                let lacking: Vec<&str> = fields
                    .iter()
                    .filter(|(field, _)| !shown.fields.get(&(name.clone(), field.clone())).copied().unwrap_or(false))
                    .map(|(field, type_of)| { let _ = type_of; field.as_str() })
                    .collect();
                if !lacking.is_empty() {
                    println!("LACK {module} {name}: {lacking:?}");
                }
            }
            Shape::Names(names) => {
                let lacking: Vec<&String> = names.iter().filter(|value| !shown.names.contains(&(name.clone(), (*value).clone()))).collect();
                if !lacking.is_empty() {
                    println!("LACK {module} {name}: {lacking:?}");
                }
            }
            Shape::Union => println!("UNION {module} {name}"),
        }
    }
    let source = include_str!("../result.rs");
    for line in source.lines() {
        if let Some(rest) = line.strip_prefix("pub struct ").or_else(|| line.strip_prefix("pub enum ")) {
            let name = rest.split(|c: char| !c.is_alphanumeric()).next().unwrap();
            if !declared.0.contains_key(name) {
                println!("UNREACHED {name}");
            }
        }
    }
    println!("TYPES {}", declared.0.len());
}
