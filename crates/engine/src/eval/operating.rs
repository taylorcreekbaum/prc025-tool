//! The operating configurations of an element: rules, section 7, items 7
//! to 9, 13, 14 and 17 (`docs/architecture.md`). The list of the project
//! (items 2 to 6) is formed by `crate::configurations`.

use crate::basis_record::name_or_id;
use crate::catalog::{DiagnosticCode, MAX_COMBINATIONS};
use crate::configurations::{
    element_configurations, unit_never_in_service, Aggregate, ElementConfiguration,
    ElementConfigurations, Generated,
};
use crate::model::ProtectionElement;
use crate::result::{
    Diagnostic, InputRef, MissingInput, MissingKind, RefTarget, Severity,
};

use super::location::{element_ref, Device};
use super::network::Net;

/// The configurations of one element with what was raised while they were
/// formed.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Operating {
    /// The configurations the element is evaluated in, in the order of
    /// item 8. Empty where none is formed.
    pub configurations: Vec<ElementConfiguration>,
    /// More than `MAX_COMBINATIONS` combinations (item 9): nothing is
    /// formed.
    pub above_bound: bool,
    /// `unit-dependence-invalid`, `no-configuration-with-unit-behind`,
    /// `unit-never-in-service` and `aggregate-configuration-not-evaluated`,
    /// in the order raised.
    pub diagnostics: Vec<Diagnostic>,
    pub missing: Vec<MissingInput>,
}

/// The configurations of an element (architecture 7, items 2, 8, 9, 13 and
/// 14).
///
/// `units` holds the units in effect: `B`, or the units an override names
/// (item 17). `relevant` holds the relevant units `R` (item 7). `formed` is
/// false where the element is evaluated once and not per configuration
/// (item 12: the application `uat`); the Warning of item 13 is raised
/// either way, because it is formed from the states alone.
pub(crate) fn operating(
    net: &Net,
    generated: &Generated,
    device: &Device,
    element: &ProtectionElement,
    units: &[usize],
    relevant: &[usize],
    formed: bool,
) -> Operating {
    let mut found = Operating::default();
    if units.is_empty() {
        return found;
    }
    if generated.invalid {
        // Item 2: nothing is generated, and the Error concerns every
        // enabled element whose units in effect are not empty.
        found.diagnostics.extend(
            (generated.diagnostics.iter())
                .filter(|diagnostic| diagnostic.code == DiagnosticCode::UnitDependenceInvalid)
                .cloned(),
        );
        return found;
    }
    let ids = |positions: &[usize]| -> Vec<String> {
        positions.iter().map(|unit| net.id(*unit)).collect()
    };
    let (unit_ids, relevant_ids) = (ids(units), ids(relevant));
    // Item 13: formed from the states alone.
    for unit in generated.never_in_service() {
        if unit_ids.contains(&unit.id) {
            found.diagnostics.push(unit_never_in_service(unit));
        }
    }
    if !formed {
        return found;
    }
    let behind: Vec<&str> = unit_ids.iter().map(String::as_str).collect();
    let relevant: Vec<&str> = relevant_ids.iter().map(String::as_str).collect();
    let name = name_or_id(&element.label, &element.id);
    match element_configurations(generated, &behind, &relevant) {
        ElementConfigurations::Formed {
            configurations,
            aggregate,
        } => {
            found.configurations = configurations;
            // Item 14.
            let cause = match aggregate {
                Aggregate::Evaluated => None,
                Aggregate::NotAllInService { largest } => Some(format!(
                    "no operating configuration that is evaluated has all {} generating units behind it in service; the largest number in service together is {largest}, because configurations are de-selected",
                    units.len()
                )),
                Aggregate::EnteredRealPower { units } => {
                    let names: Vec<&str> = (units.iter())
                        .map(|unit| name_or_id(&unit.name, &unit.id))
                        .collect();
                    Some(format!(
                        "in every operating configuration with all generating units behind it in service a Real Power entered by the user is used in place of the Real Power basis, for {}",
                        names.join(", ")
                    ))
                }
            };
            if let Some(cause) = cause {
                found.diagnostics.push(Diagnostic {
                    severity: Severity::Warning,
                    code: DiagnosticCode::AggregateConfigurationNotEvaluated,
                    message: format!(
                        "Element {name} was not tested against the whole of the generation behind it at the capability that Attachment 1 names: {cause}."
                    ),
                    at: Some(InputRef {
                        target: RefTarget::Project,
                        path: "operatingConfigurations".to_string(),
                        ..InputRef::default()
                    }),
                    related: units.iter().map(|unit| net.input_ref(*unit)).collect(),
                });
            }
        }
        ElementConfigurations::NoneLeft => found.diagnostics.push(Diagnostic {
            severity: Severity::Error,
            code: DiagnosticCode::NoConfigurationWithUnitBehind,
            message: format!(
                "No operating configuration that is evaluated has a generating unit behind element {name} in service: every state with one of them in service is de-selected. On the page Operating configurations, select a state in which {} is in service.",
                net.labels(units)
            ),
            at: Some(element_ref(device, element, "")),
            related: units.iter().map(|unit| net.input_ref(*unit)).collect(),
        }),
        ElementConfigurations::AboveBound => {
            found.above_bound = true;
            // Item 9: the text of the rule, with the bound of the
            // catalogue.
            found.missing.push(MissingInput {
                at: InputRef {
                    target: RefTarget::Project,
                    path: "operatingConfigurations".to_string(),
                    ..InputRef::default()
                },
                kind: MissingKind::Choice,
                expects: format!(
                    "More than {MAX_COMBINATIONS} combinations of operating configurations for this element; the tool evaluates up to {MAX_COMBINATIONS}. On the page Operating configurations, de-select the states that do not occur."
                ),
                node_name: String::new(),
                description: format!("Operating configurations of element {name}"),
                needed_by: Vec::new(),
                required: true,
            });
        }
    }
    found
}
