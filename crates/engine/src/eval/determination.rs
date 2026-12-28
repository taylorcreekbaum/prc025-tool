//! The user's determination as far as the location needs it: rules,
//! section 16.4 (`docs/architecture.md`).
//!
//! [`determine`] reads `ProtectionElement.elementOverride` once: whether an
//! override of kind `calculation` is valid and finished (rules 1 to 5), and
//! with it the application in effect, the units in effect, the election
//! and the self-contained override. The admissibility of an own evaluation
//! needs the status of the run without the override and is decided by the
//! layer that forms the status (section 16.1); the hard ranges of `load`
//! and `voltageKv` (rule 9) by the layer that reads the values.

use crate::basis_record::name_or_id;
use crate::catalog::{self, DiagnosticCode};
use crate::model::{
    Application, Component, ElementOverride, OverrideKind, ProtectionElement, StatementType,
};
use crate::result::{Diagnostic, FunctionCode, MissingInput, MissingKind, Severity, SplitOutcome};

use super::location::{element_ref, Device};
use super::network::Net;

/// What an override of an element determines for its location.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Determined {
    /// An override of kind `calculation` that is valid and finished: it is
    /// applied. An invalid or unfinished one is not, and every other part
    /// of the result is that of the run without it (16.4, "Result", item
    /// 3).
    pub applied: bool,
    /// The override is an election (16.4, "Words"): it needs no reason.
    pub election: bool,
    /// Every quantity of the limit of its option is entered.
    pub self_contained: bool,
    /// `application` of an applied override.
    pub application: Option<Application>,
    /// `option` of an applied override.
    pub option: Option<String>,
    /// `unitsBehind` of an applied override, as positions in file order.
    pub units: Option<Vec<usize>>,
    /// `load` and `voltageKv` of an applied override are entered.
    pub load: bool,
    pub voltage: bool,
    /// `override-invalid`, one for each cause, at its field.
    pub diagnostics: Vec<Diagnostic>,
    /// The required fields that are empty (rule 5).
    pub missing: Vec<MissingInput>,
}

/// *The options of an application* (architecture 9.2, note 3): all the
/// options of its row, whatever the column; a hybrid pair by its
/// synchronous option (note 2).
pub(crate) fn options_of(application: Application) -> Vec<String> {
    let mut options: Vec<String> = Vec::new();
    for cell in catalog::derived_cells() {
        if cell.application != application {
            continue;
        }
        for option in cell.options {
            let named = option.split('+').next().unwrap_or_default().to_string();
            if !options.contains(&named) {
                options.push(named);
            }
        }
    }
    options
}

/// *The derived cell* (architecture 9.2): the options of the cell of an
/// application and a relay type, in the form of the catalogue. Empty for
/// the cell "none".
pub(crate) fn cell(application: Application, function: FunctionCode) -> Vec<String> {
    (catalog::derived_cells().into_iter())
        .find(|cell| cell.application == application && cell.element_types.contains(&function))
        .map_or_else(Vec::new, |cell| cell.options)
}

/// The option an override names for an option of a cell: a hybrid pair is
/// named by its synchronous option (architecture 9.2, note 2).
pub(crate) fn named(option: &str) -> &str {
    option.split('+').next().unwrap_or_default()
}

/// True when the option lies in the family of the element type
/// (architecture 9.2, first table; 16.4, rule 1).
fn in_family(option: &str, function: FunctionCode) -> bool {
    catalog::families().iter().any(|family| {
        family.element_types.contains(&function)
            && (family.options.iter().any(|own| own == option)
                || family.restricted_options.iter().any(|restricted| {
                    restricted.option == option && restricted.element_types.contains(&function)
                }))
    })
}

/// True for an option whose voltage is calculated (architecture 8.5): the
/// "b" options of the synchronous rows on the generator side.
pub(crate) fn is_calculated(option: &str) -> bool {
    matches!(named(option), "1b" | "2b" | "7b" | "8b" | "9b")
}

/// Whether an applied override is self-contained (architecture 16.4,
/// table "Option named / Entered").
fn self_contained(entered: &ElementOverride) -> bool {
    let Some(option) = entered.option.as_deref() else {
        return false;
    };
    if entered.application.is_none() || entered.voltage_kv.is_none() {
        return false;
    }
    match option {
        "5b" | "13b" => false,
        "3" | "6" => true,
        _ => entered.load.is_some(),
    }
}

/// Reads the override of an element (architecture 16.4, rules 1 to 6).
///
/// `derived` is the application the tool derives, `units_behind` the units
/// of `B`, and `shared_uat_feeder` whether the element carries that reason.
pub(crate) fn determine(
    net: &Net,
    device: &Device,
    element: &ProtectionElement,
    function: FunctionCode,
    derived: Option<Application>,
    units_behind: &[usize],
    shared_uat_feeder: bool,
) -> Determined {
    let mut read = Determined::default();
    let Some(entered) = &element.element_override else {
        return read;
    };
    let name = name_or_id(&element.label, &element.id);
    let mut invalid = |field: &str, message: String| {
        read.diagnostics.push(Diagnostic {
            severity: Severity::Error,
            code: DiagnosticCode::OverrideInvalid,
            message: format!("The override of element {name} cannot be applied: {message}"),
            at: Some(element_ref(
                device,
                element,
                &format!("elementOverride.{field}"),
            )),
            related: Vec::new(),
        });
    };

    // A field that does not belong to the kind.
    let calculation = entered.kind == OverrideKind::Calculation;
    let fields = [
        ("application", entered.application.is_some()),
        ("option", entered.option.is_some()),
        ("unitsBehind", entered.units_behind.is_some()),
        ("load", entered.load.is_some()),
        ("voltageKv", entered.voltage_kv.is_some()),
    ];
    if !calculation {
        for (field, is_entered) in fields {
            if is_entered {
                invalid(
                    field,
                    format!("the field {field} belongs to an override of kind calculation and is entered here. No entered value is left unread: remove it, or change the kind."),
                );
            }
        }
    }
    if entered.kind != OverrideKind::NotSubject && entered.statement_type.is_some() {
        invalid(
            "statementType",
            "a statement type belongs to the statement that the element is not subject to PRC-025 and is entered here. Remove it, or change the kind.".to_string(),
        );
    }

    if calculation {
        let in_effect = entered.application.or(derived);
        let option = entered.option.as_deref();
        // Rule 3: an override in which nothing is entered.
        if fields.iter().all(|(_, is_entered)| !is_entered) {
            invalid(
                "kind",
                "none of its fields is entered, so it determines nothing. Enter the application, the option, the generating units, the criterion or the voltage, or remove the override.".to_string(),
            );
        }
        // Rule 1: the boundary of the option.
        if let Some(option) = option {
            match in_effect {
                None => invalid(
                    "option",
                    format!("Option {option} is named and no application is in effect for the element. Select the application the option belongs to."),
                ),
                Some(_) if !in_family(option, function) => invalid(
                    "option",
                    format!("Option {option} is not an option for this type of element. An impedance criterion is for a distance element and a current criterion for an overcurrent element; Options 3 and 6 are for a 51V-C."),
                ),
                Some(application) if !options_of(application).iter().any(|own| own == option) => {
                    invalid(
                        "option",
                        format!("Option {option} is not an option of the application in effect. Under a hybrid application the synchronous option of a pair is named."),
                    );
                }
                Some(_) => {}
            }
        }
        // Rule 2: units without an application.
        if entered.units_behind.is_some() && in_effect.is_none() {
            invalid(
                "unitsBehind",
                "generating units are named and no application is in effect for the element. Select the application.".to_string(),
            );
        }
        // Rule 3: combinations.
        if entered.load.is_some() && option.is_none() {
            invalid(
                "load",
                "a criterion is entered without the option it is the criterion of. Name the option.".to_string(),
            );
        }
        if entered.voltage_kv.is_some() && option.is_none() {
            invalid(
                "voltageKv",
                "a voltage is entered without the option it is the voltage of. Name the option."
                    .to_string(),
            );
        }
        if entered.load.is_some() && entered.units_behind.is_some() {
            invalid(
                "load",
                "generating units and a criterion are both entered. The criterion is formed from the units, or it is entered: remove one of the two.".to_string(),
            );
        }
        if let Some(option) = option {
            if entered.load.is_some() && matches!(option, "3" | "5b" | "6" | "13b") {
                invalid(
                    "load",
                    format!("the limit of Option {option} uses no criterion, and one is entered."),
                );
            }
            if entered.voltage_kv.is_some() && matches!(option, "5b" | "13b") {
                invalid(
                    "voltageKv",
                    format!(
                        "the limit of Option {option} uses no entered voltage, and one is entered."
                    ),
                );
            }
        }
        // Rule 4: the units.
        let mut units: Option<Vec<usize>> = None;
        if let Some(ids) = &entered.units_behind {
            let mut positions: Vec<usize> = Vec::new();
            if ids.is_empty() {
                invalid(
                    "unitsBehind",
                    "the list of generating units is empty. Name at least one unit.".to_string(),
                );
            }
            for (place, id) in ids.iter().enumerate() {
                let unit = net.position(id).filter(|position| {
                    net.node(*position)
                        .is_some_and(|node| super::equipment::is_unit(&node.component))
                });
                match unit {
                    Some(unit) if positions.contains(&unit) => invalid(
                        &format!("unitsBehind[{place}]"),
                        format!("\"{id}\" is named twice."),
                    ),
                    Some(unit) => positions.push(unit),
                    None => invalid(
                        &format!("unitsBehind[{place}]"),
                        format!("\"{id}\" is not a generating unit of the project."),
                    ),
                }
            }
            positions.sort_unstable();
            units = Some(positions);
        }
        if entered.load.is_none() {
            let in_effect_units = units.as_deref().unwrap_or(units_behind);
            let wrong = |synchronous_wanted: bool| {
                (in_effect_units.iter().copied()).find(|unit| {
                    let synchronous = matches!(
                        net.node(*unit).map(|node| &node.component),
                        Some(Component::SyncGenerator(_))
                    );
                    synchronous != synchronous_wanted
                })
            };
            let other = match in_effect {
                Some(
                    Application::SyncGenerator
                    | Application::GsuSync
                    | Application::InterconnectionSync,
                ) => wrong(true)
                    .map(|unit| (unit, "synchronous generation", "an asynchronous resource")),
                Some(
                    Application::AsyncGenerator
                    | Application::GsuAsync
                    | Application::InterconnectionAsync,
                ) => {
                    wrong(false).map(|unit| (unit, "asynchronous generation", "a synchronous unit"))
                }
                _ => None,
            };
            // The check concerns the override: where it enters neither the
            // application nor the units, both are the tool's own.
            if let Some((unit, wanted, is)) =
                other.filter(|_| entered.application.is_some() || entered.units_behind.is_some())
            {
                let field = if entered.units_behind.is_some() {
                    "unitsBehind"
                } else {
                    "application"
                };
                invalid(
                    field,
                    format!(
                        "the application in effect is for {wanted}, and {} among the units of the criterion is {is}. Select a hybrid application, or name the units of one type.",
                        net.label(unit)
                    ),
                );
            }
        }

        // Election (16.4, "Words"): the option alone, an option of the
        // derived cell, on an element without the reason
        // `shared-uat-feeder`.
        let option_alone = option.is_some()
            && entered.application.is_none()
            && entered.units_behind.is_none()
            && entered.load.is_none()
            && entered.voltage_kv.is_none();
        let in_derived_cell = match (option, derived) {
            (Some(option), Some(derived)) => cell(derived, function)
                .iter()
                .any(|own| named(own) == option),
            _ => false,
        };
        read.election = option_alone && in_derived_cell && !shared_uat_feeder;
        let valid = read.diagnostics.is_empty();
        // Rule 5: the required fields.
        if !read.election {
            required_fields(
                device,
                element,
                entered,
                entered.load.is_some() || entered.voltage_kv.is_some(),
                &mut read.missing,
            );
        }
        if valid && read.missing.is_empty() {
            read.applied = true;
            read.application = entered.application;
            read.option = entered.option.clone();
            read.units = units;
            read.load = entered.load.is_some();
            read.voltage = entered.voltage_kv.is_some();
            read.self_contained = self_contained(entered);
        }
    } else {
        // Rule 5: a statement and an own evaluation need all four.
        required_fields(device, element, entered, true, &mut read.missing);
    }
    read
}

/// Rule 5 of architecture 16.4: a required field that is empty is a
/// required missing input of kind `value` at the field.
fn required_fields(
    device: &Device,
    element: &ProtectionElement,
    entered: &ElementOverride,
    reference_required: bool,
    missing: &mut Vec<MissingInput>,
) {
    let fields = [
        (
            "reason",
            &entered.reason,
            true,
            "why the user determines this",
        ),
        (
            "reference",
            &entered.reference,
            reference_required,
            "the evidence: a document, a study or a record",
        ),
        (
            "by",
            &entered.by,
            true,
            "the name of the person who determines this",
        ),
        ("date", &entered.date, true, "the date of the determination"),
    ];
    for (field, value, required, expects) in fields {
        if required && value.trim().is_empty() {
            missing.push(MissingInput {
                at: element_ref(device, element, &format!("elementOverride.{field}")),
                kind: MissingKind::Value,
                expects: expects.to_string(),
                node_name: device.node.name.clone(),
                description: format!(
                    "Override of element {}: {field}",
                    name_or_id(&element.label, &element.id)
                ),
                needed_by: Vec::new(),
                required: true,
            });
        }
    }
}

/// `statement-on-only-path` (architecture 16.4, kind `notSubject`, item 3,
/// and 4.3, item 3): the user states that the relay is on a Transmission
/// line not used exclusively to export energy, and without the statement
/// the cut of the element splits with `B` not empty.
pub(crate) fn statement_on_only_path(
    net: &Net,
    device: &Device,
    element: &ProtectionElement,
    split: Option<SplitOutcome>,
    units_behind: &[usize],
) -> Option<Diagnostic> {
    let entered = element.element_override.as_ref()?;
    let stated = entered.kind == OverrideKind::NotSubject
        && entered.statement_type == Some(StatementType::TransmissionLine);
    if !stated || split != Some(SplitOutcome::Split) || units_behind.is_empty() {
        return None;
    }
    Some(Diagnostic {
        severity: Severity::Warning,
        code: DiagnosticCode::StatementOnOnlyPath,
        message: format!(
            "Element {} is stated to be on a Transmission line that is not used exclusively to export energy, and this element is the only connection of {} to the Transmission system.",
            name_or_id(&element.label, &element.id),
            net.labels(units_behind)
        ),
        at: Some(element_ref(device, element, "elementOverride.statementType")),
        related: units_behind.iter().map(|unit| net.input_ref(*unit)).collect(),
    })
}
