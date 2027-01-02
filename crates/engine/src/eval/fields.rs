//! The values that the layers of the voltage and of the limits read, under
//! their field rules: rules, sections 10.1, 17.3 and 19.3
//! (`docs/architecture.md`).
//!
//! A value that an option needs is either there or it is not: [`entered`]
//! gives the number, or a [`Lack`] that says why the option cannot be
//! calculated. No default stands in for a value that is not entered, and a
//! value outside its hard range is refused at its own field
//! (`value-out-of-range`) and gives no number.

use crate::catalog::{DiagnosticCode, FieldScope, FieldSpec};
use crate::model::Component;
use crate::result::{Diagnostic, InputRef, MissingInput, MissingKind, Severity};

/// What keeps a value of an option from being formed (architecture 10.1):
/// the inputs that are not entered, each with its field path; why inputs
/// that are entered cannot be used; why the option cannot be carried out
/// for the arrangement. Empty when nothing is lacking.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Lack {
    pub missing: Vec<MissingInput>,
    pub invalid: Vec<String>,
    pub not_available: Vec<String>,
}

impl Lack {
    pub(crate) fn missing(input: MissingInput) -> Lack {
        Lack {
            missing: vec![input],
            ..Lack::default()
        }
    }

    pub(crate) fn invalid(reason: String) -> Lack {
        Lack {
            invalid: vec![reason],
            ..Lack::default()
        }
    }

    pub(crate) fn not_available(reason: String) -> Lack {
        Lack {
            not_available: vec![reason],
            ..Lack::default()
        }
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.missing.is_empty() && self.invalid.is_empty() && self.not_available.is_empty()
    }

    /// Both together: every missing input once (by its place), every
    /// reason once.
    pub(crate) fn add(&mut self, other: &Lack) {
        for input in &other.missing {
            if !self.missing.iter().any(|own| own.at == input.at) {
                self.missing.push(input.clone());
            }
        }
        for reason in &other.invalid {
            if !self.invalid.contains(reason) {
                self.invalid.push(reason.clone());
            }
        }
        for reason in &other.not_available {
            if !self.not_available.contains(reason) {
                self.not_available.push(reason.clone());
            }
        }
    }
}

/// The value, with what it lacks added to `lack` where it is not there:
/// an option reads all its values, so that every missing input is named
/// at once and not one at a time.
pub(crate) fn take<T>(value: Result<T, Lack>, lack: &mut Lack) -> Option<T> {
    match value {
        Ok(value) => Some(value),
        Err(other) => {
            lack.add(&other);
            None
        }
    }
}

/// A diagnostic is listed once on an element (architecture 17.3, item 2).
pub(crate) fn raise(raised: &mut Vec<Diagnostic>, diagnostic: Diagnostic) {
    if !raised.contains(&diagnostic) {
        raised.push(diagnostic);
    }
}

/// A missing input at a field (architecture 17.3, item 1). The options
/// that need it and whether it is required for a verdict are filled in
/// where the options of the element are put together.
pub(crate) fn missing_input(
    at: InputRef,
    kind: MissingKind,
    expects: &str,
    owner: &str,
    description: String,
) -> MissingInput {
    MissingInput {
        at,
        kind,
        expects: expects.to_string(),
        node_name: owner.to_string(),
        description,
        needed_by: Vec::new(),
        required: false,
    }
}

/// The component type of a node as the field rules name it
/// (`FieldSpec.kind`, architecture 19.3).
pub(crate) fn kind_of(component: &Component) -> &'static str {
    match component {
        Component::Bus(_) => "bus",
        Component::Grid(_) => "grid",
        Component::SyncGenerator(_) => "syncGenerator",
        Component::AsyncResource(_) => "asyncResource",
        Component::ReactiveDevice(_) => "reactiveDevice",
        Component::Load(_) => "load",
        Component::Transformer2W(_) => "transformer2W",
        Component::Transformer3W(_) => "transformer3W",
        Component::Line(_) => "line",
        Component::Breaker(_) => "breaker",
        Component::Ct(_) => "ct",
        Component::Vt(_) => "vt",
        Component::Relay(_) => "relay",
    }
}

/// A field that holds a number: its place, the object its rule is written
/// for and the name of the node or element for a message.
#[derive(Debug, Clone)]
pub(crate) struct Field<'f> {
    pub at: InputRef,
    pub scope: FieldScope,
    /// `FieldSpec.kind`: the component type of a node; empty for a field
    /// common to all elements.
    pub kind: &'f str,
    pub owner: &'f str,
}

/// The rule of a field (architecture 19.3): `[n]` in the path of a value
/// stands under `[]` of the rule.
fn rule_of<'s>(specs: &'s [FieldSpec], field: &Field) -> Option<&'s FieldSpec> {
    let mut general = String::new();
    let mut in_index = false;
    for character in field.at.path.chars() {
        match character {
            '[' => {
                in_index = true;
                general.push('[');
            }
            ']' => {
                in_index = false;
                general.push(']');
            }
            _ if in_index => {}
            other => general.push(other),
        }
    }
    specs
        .iter()
        .find(|spec| spec.scope == field.scope && spec.kind == field.kind && spec.path == general)
}

/// The hard range of a rule in words.
fn range_text(spec: &FieldSpec) -> String {
    let unit = |value: f64| {
        if spec.unit.is_empty() {
            format!("{value}")
        } else {
            format!("{value} {}", spec.unit)
        }
    };
    if !spec.allowed.is_empty() {
        let values: Vec<String> = spec.allowed.iter().map(|value| unit(*value)).collect();
        return format!("one of {}", values.join(", "));
    }
    let low = spec.min.map(|min| {
        if spec.min_inclusive {
            format!("at least {}", unit(min))
        } else {
            format!("above {}", unit(min))
        }
    });
    let high = spec.max.map(|max| {
        if spec.max_inclusive {
            format!("at most {}", unit(max))
        } else {
            format!("below {}", unit(max))
        }
    });
    match (low, high) {
        (Some(low), Some(high)) => format!("{low} and {high}"),
        (Some(bound), None) | (None, Some(bound)) => bound,
        (None, None) => "a finite number".to_string(),
    }
}

/// True when the value lies in the hard range of the rule.
fn in_hard_range(spec: &FieldSpec, value: f64) -> bool {
    if !value.is_finite() {
        return false;
    }
    if !spec.allowed.is_empty() {
        return spec.allowed.contains(&value);
    }
    let above = spec.min.is_none_or(|min| {
        if spec.min_inclusive {
            value >= min
        } else {
            value > min
        }
    });
    let below = spec.max.is_none_or(|max| {
        if spec.max_inclusive {
            value <= max
        } else {
            value < max
        }
    });
    above && below
}

/// `value-out-of-range` at a field (architecture 19.3, item 1, and 17.4:
/// the value and the bound are printed in their shortest decimal form, so
/// that two different numbers never print alike).
pub(crate) fn out_of_range(at: &InputRef, what: &str, value: f64, range: &str) -> Diagnostic {
    Diagnostic {
        severity: Severity::Error,
        code: DiagnosticCode::ValueOutOfRange,
        message: format!(
            "{what}, {value}, is outside its range: {range}. It is not used, and no other value is put in its place."
        ),
        at: Some(at.clone()),
        related: Vec::new(),
    }
}

/// A numeric entry under its field rule (architecture 19.3, items 1 and
/// 11, and 17.3, item 1). Not entered: a missing input at the field, never
/// a default. Outside its hard range, or not a finite number:
/// `value-out-of-range` at the field, and no number. A field without a
/// rule accepts every finite number.
pub(crate) fn entered(
    specs: &[FieldSpec],
    field: &Field,
    value: Option<f64>,
    raised: &mut Vec<Diagnostic>,
) -> Result<f64, Lack> {
    let rule = rule_of(specs, field);
    let label = rule.map_or("Value", |rule| rule.label.as_str());
    let what = format!("{label} of {}", field.owner);
    let Some(value) = value else {
        let expects = match rule {
            Some(rule) if !rule.unit.is_empty() => format!("{label}, {}", rule.unit),
            _ => label.to_string(),
        };
        return Err(Lack::missing(missing_input(
            field.at.clone(),
            MissingKind::Value,
            &expects,
            field.owner,
            format!("{what} is not entered."),
        )));
    };
    let usable = match rule {
        Some(rule) => in_hard_range(rule, value),
        None => value.is_finite(),
    };
    if usable {
        return Ok(value);
    }
    let range = rule.map_or_else(|| "a finite number".to_string(), range_text);
    raise(raised, out_of_range(&field.at, &what, value, &range));
    Err(Lack::invalid(format!(
        "{what} is outside its range ({range})."
    )))
}
