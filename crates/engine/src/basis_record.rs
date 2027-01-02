//! The part of the basis record that needs no calculation (architecture
//! 22): the compliance choices with the option in effect, the entry of the
//! operating configurations, the register of the software's assumptions,
//! the assumptions of the user, and the notes of the user held
//! against the state of their entries.
//!
//! Every function here is total: a project that loads gives a record, and
//! nothing panics. No text of an entry the software made is written here:
//! the texts of the choices and of the register are those of the catalogue.

use std::collections::BTreeSet;

use serde::Serialize;

use crate::catalog::{
    assumptions_register, choices, Assumption, BasisOrigin, ChoiceId, ChoiceInfo, DiagnosticCode,
};
use crate::configurations::{mw_quantity, Generated, RealPower};
use crate::model::{
    BasisNote, Component, Project, ProtectionElement, StudySettings, UserAssumption,
};
use crate::result::{
    BasisEntry, BasisKind, BasisSource, Diagnostic, InputRef, RefTarget, Severity, UserNote,
};

/// Id of the register entry whose state and source follow the drawing
/// (architecture 22.1, rule 4).
const SWITCHING_STATE: &str = "switching-state-as-drawn";

/// What the record holds before any element is evaluated.
pub(crate) struct StudyRecord {
    /// The entries, in the order of the record. Every `applies_to` is empty
    /// except that of an assumption of the user that names elements.
    pub basis: Vec<BasisEntry>,
    /// Notes whose entry is not in the record, and the further notes of an
    /// entry that has more than one, as stored and in file order.
    pub orphan_notes: Vec<BasisNote>,
    /// `duplicate-id`, `user-assumption-incomplete` and `basis-note-stale`,
    /// in the order raised. None of them concerns an element.
    pub diagnostics: Vec<Diagnostic>,
}

/// The record of a project before any element is evaluated, with the
/// operating configurations the engine generated for it.
///
/// Which elements a choice affects and which entries of the register are
/// applied is found by the calculation. Without it the record lists every
/// choice with the option in effect and the whole register, each with an
/// empty `applies_to`, so that nothing the software assumes is left out and
/// a note of the user is held against the state of its entry.
pub(crate) fn study_record(project: &Project, generated: &Generated) -> StudyRecord {
    let mut diagnostics = Vec::new();
    let mut basis: Vec<BasisEntry> = choices()
        .iter()
        .filter_map(|choice| choice_entry(choice, &project.study))
        .collect();
    basis.push(configurations_entry(generated));
    let open = breakers_drawn_open(project);
    basis.extend(
        assumptions_register()
            .iter()
            .map(|assumption| register_entry(assumption, &open)),
    );

    // Assumptions of the user, the first of each id (architecture 22.4,
    // rule 5).
    let mut seen = BTreeSet::new();
    let mut reported = BTreeSet::new();
    for assumption in &project.assumptions {
        if !seen.insert(assumption.id.as_str()) {
            if reported.insert(assumption.id.as_str()) {
                diagnostics.push(at_project(
                    Severity::Error,
                    DiagnosticCode::DuplicateId,
                    format!(
                        "Two assumptions of the user have the id \"{}\". The basis record holds the first of them.",
                        assumption.id
                    ),
                    format!("assumptions[{}]", assumption.id),
                ));
            }
            continue;
        }
        if let Some(diagnostic) = incomplete_assumption(assumption) {
            diagnostics.push(diagnostic);
        }
        basis.push(user_entry(assumption, project));
    }

    // Notes of the user (architecture 22.4, rules 6 to 12).
    let mut orphan_notes = Vec::new();
    let mut reported = BTreeSet::new();
    for note in &project.basis_notes {
        let path = format!("basisNotes[{}]", note.entry);
        let entry = basis
            .iter_mut()
            .find(|entry| entry.key == note.entry && takes_a_note(entry.kind));
        match entry {
            Some(entry) if entry.note.is_none() => {
                let current = note.written_for == entry.state;
                if !current {
                    diagnostics.push(at_project(
                        Severity::Warning,
                        DiagnosticCode::BasisNoteStale,
                        format!(
                            "The note of the user on \"{}\" was written for \"{}\". The entry now reads \"{}\". The note is kept and is not printed as current.",
                            entry.title, note.written_for, entry.state
                        ),
                        path,
                    ));
                }
                entry.note = Some(UserNote {
                    text: note.text.clone(),
                    written_for: note.written_for.clone(),
                    current,
                    by: note.by.clone(),
                    date: note.date.clone(),
                });
            }
            Some(entry) => {
                if reported.insert(note.entry.as_str()) {
                    diagnostics.push(at_project(
                        Severity::Error,
                        DiagnosticCode::DuplicateId,
                        format!(
                            "Two notes of the user are written for \"{}\". The first is the note of the entry; the others are kept and listed apart.",
                            entry.title
                        ),
                        path,
                    ));
                }
                orphan_notes.push(note.clone());
            }
            None => {
                diagnostics.push(at_project(
                    Severity::Warning,
                    DiagnosticCode::BasisNoteStale,
                    format!(
                        "A note of the user is written for \"{}\", which is no entry of the basis record of this evaluation that takes a note. The note is kept and listed apart.",
                        note.entry
                    ),
                    path,
                ));
                orphan_notes.push(note.clone());
            }
        }
    }

    StudyRecord {
        basis,
        orphan_notes,
        diagnostics,
    }
}

/// The kinds of entry a note can be written for (architecture 22.4, rule 6).
fn takes_a_note(kind: BasisKind) -> bool {
    matches!(
        kind,
        BasisKind::Choice
            | BasisKind::SoftwareAssumption
            | BasisKind::InputSelection
            | BasisKind::OperatingConfigurations
    )
}

/// The JSON name of a value of a closed set, which is also the id of the
/// option of the choice that stores it.
fn json_name<T: Serialize>(value: &T) -> Option<String> {
    match serde_json::to_value(value) {
        Ok(serde_json::Value::String(name)) => Some(name),
        _ => None,
    }
}

/// The option the user entered for a choice, `None` while the field is
/// not entered.
fn entered_option(study: &StudySettings, choice: ChoiceId) -> Option<String> {
    match choice {
        ChoiceId::RestrainedOvercurrentVoltage => {
            study.restraint_evaluation.as_ref().and_then(json_name)
        }
        ChoiceId::CapabilitySum => study.capability_sum.as_ref().and_then(json_name),
        ChoiceId::ReactiveDevicesWithSynchronous => {
            study.reactive_with_synchronous.as_ref().and_then(json_name)
        }
        ChoiceId::ParallelExportPaths => study.parallel_export_paths.as_ref().and_then(json_name),
    }
}

/// The entry of a compliance choice (architecture 22.2): the option the
/// user entered, marked as selected also where it equals the default,
/// or the default of the catalogue, marked as the default of the software.
/// No other value gains a default. `None` only where the catalogue holds no
/// option of that id, which its tests exclude.
fn choice_entry(choice: &ChoiceInfo, study: &StudySettings) -> Option<BasisEntry> {
    let entered = entered_option(study, choice.id);
    let source = if entered.is_some() {
        BasisSource::UserSelected
    } else {
        BasisSource::SoftwareDefault
    };
    let in_effect = entered.unwrap_or_else(|| choice.default_option.clone());
    let option = choice
        .options
        .iter()
        .find(|option| option.id == in_effect)?;
    Some(BasisEntry {
        key: format!("choice:{}", choice.id),
        kind: BasisKind::Choice,
        source,
        origin: option.origin.into(),
        extends_table1: option.extends_table1,
        title: choice.question.clone(),
        statement: option.statement.clone(),
        state: option.id.clone(),
        reference: choice.passage.clone(),
        effect: Some(option.effect),
        how_to_change: choice.field.clone(),
        by: String::new(),
        date: String::new(),
        applies_to: Vec::new(),
        note: None,
    })
}

/// The one entry `configurations` (architecture 7, item 15, and the row of
/// the table of the kinds of architecture 22), from the list the engine
/// generated.
///
/// Nothing in effect (no dependence in effect, no state de-selected and no
/// entered Real Power applied): the default of the software. A stored entry
/// that is not applied, and an applied entry that changes nothing, leave it
/// so. Otherwise, and while `unit-dependence-invalid` stands, it is a
/// selection of the user. While that Error stands no sentence says that
/// configurations were evaluated.
fn configurations_entry(generated: &Generated) -> BasisEntry {
    let states = || generated.groups.iter().flat_map(|group| &group.states);
    // The items of the state, with what the reference gives for each.
    let mut items = Vec::new();
    let mut references = Vec::new();
    for dependence in &generated.dependences {
        let named: Vec<&str> = (dependence.runs_only_with.iter())
            .map(|unit| unit.id.as_str())
            .collect();
        items.push(format!("dep:{}={}", dependence.unit.id, named.join("+")));
    }
    // A text that is entered after ": ", or nothing where it is empty.
    let with = |head: String, entered: &str| {
        if entered.trim().is_empty() {
            head
        } else {
            format!("{head}: {entered}")
        }
    };
    let mut deselected = false;
    for state in states().map(|state| &state.summary) {
        if !state.evaluated {
            deselected = true;
            items.push(format!("off:{}", state.id));
            references.push(with(state.name.clone(), &state.reason));
        }
    }
    // An applied Real Power, also on a de-selected state. It was used
    // where the state is evaluated and the value can be used (item 6): a
    // value out of range, one without its reference and one for a unit
    // whose Real Power basis is not entered are listed and were not used.
    let mut used = false;
    for state in states() {
        for power in &state.real_power {
            let Some(entered) = &power.entered else {
                continue;
            };
            used |= state.summary.evaluated && matches!(power.real_power(), RealPower::Mw(_));
            items.push(format!(
                "mw:{}:{}={}",
                state.summary.id,
                power.unit.id,
                mw_quantity(entered.mw).text
            ));
            references.push(with(
                format!("{}, {}", state.summary.name, power.unit.name),
                &entered.reference,
            ));
        }
    }

    let in_effect = generated.invalid || !items.is_empty();
    let (statement, state, reference) = if generated.invalid {
        (
            "No operating configuration was formed: a unit dependence is invalid.".to_string(),
            "invalid".to_string(),
            String::new(),
        )
    } else {
        let mut statement = if deselected {
            "Only the operating configurations left selected by the user were evaluated."
        } else {
            "Every operating configuration that the units and their dependences allow was evaluated."
        }
        .to_string();
        if used {
            statement.push_str(
                " A Real Power entered by the user was used in place of the Real Power basis of a unit.",
            );
        }
        if in_effect {
            (statement, items.join("; "), references.join("; "))
        } else {
            (
                statement,
                "generated".to_string(),
                "Design rules, section 7, items 3, 4 and 8 (design decision D2)".to_string(),
            )
        }
    };
    BasisEntry {
        key: "configurations".to_string(),
        kind: BasisKind::OperatingConfigurations,
        source: if in_effect {
            BasisSource::UserSelected
        } else {
            BasisSource::SoftwareDefault
        },
        origin: if in_effect {
            BasisOrigin::UserChoice
        } else {
            BasisOrigin::EngineeringJudgement
        },
        extends_table1: false,
        title: "Operating configurations".to_string(),
        statement,
        state,
        reference,
        effect: None,
        how_to_change: "operatingConfigurations".to_string(),
        by: String::new(),
        date: String::new(),
        applies_to: Vec::new(),
        note: None,
    }
}

/// Ids of the breakers drawn open, in file order.
fn breakers_drawn_open(project: &Project) -> Vec<&str> {
    project
        .nodes
        .iter()
        .filter(|node| matches!(&node.component, Component::Breaker(b) if b.normally_open))
        .map(|node| node.id.as_str())
        .collect()
}

/// The entry of a register entry (architecture 22.1), with the texts of the
/// register. The state as drawn is the selection of the user when at
/// least one breaker is drawn open (rule 4).
fn register_entry(assumption: &Assumption, open: &[&str]) -> BasisEntry {
    let drawn_open = assumption.id == SWITCHING_STATE && !open.is_empty();
    BasisEntry {
        key: format!("assumption:{}", assumption.id),
        kind: BasisKind::SoftwareAssumption,
        source: if drawn_open {
            BasisSource::UserSelected
        } else {
            BasisSource::SoftwareDefault
        },
        origin: assumption.origin.into(),
        extends_table1: assumption.extends_table1,
        title: assumption.title.clone(),
        statement: assumption.statement.clone(),
        state: if drawn_open {
            open.join(", ")
        } else {
            String::new()
        },
        reference: assumption.reference.clone(),
        effect: Some(assumption.effect),
        how_to_change: assumption.how_to_change.clone(),
        by: String::new(),
        date: String::new(),
        applies_to: Vec::new(),
        note: None,
    }
}

/// The protective elements of a node: those of a relay, or of the trip unit
/// of a breaker. Empty for every other node.
fn elements_of(component: &Component) -> &[ProtectionElement] {
    match component {
        Component::Relay(relay) => relay.elements.as_slice(),
        Component::Breaker(breaker) => breaker
            .trip_unit
            .as_ref()
            .map_or(&[][..], |trip_unit| trip_unit.elements.as_slice()),
        _ => &[],
    }
}

/// A name for the reader, or the id where no name is entered.
pub(crate) fn name_or_id<'a>(name: &'a str, id: &'a str) -> &'a str {
    if name.trim().is_empty() {
        id
    } else {
        name
    }
}

/// The entry of an assumption of the user (architecture 22.4, rules 2
/// and 3), with the user's own texts.
fn user_entry(assumption: &UserAssumption, project: &Project) -> BasisEntry {
    let all_elements = || {
        project
            .nodes
            .iter()
            .flat_map(|node| elements_of(&node.component))
    };
    // What each id names: a protective element, a node, or nothing.
    let mut names = Vec::new();
    let mut named_elements: BTreeSet<&str> = BTreeSet::new();
    let mut every_id_names_elements = !assumption.applies_to.is_empty();
    for id in &assumption.applies_to {
        if let Some(element) = all_elements().find(|element| element.id == *id) {
            names.push(name_or_id(&element.label, id).to_string());
            named_elements.insert(element.id.as_str());
        } else if let Some(node) = project.nodes.iter().find(|node| node.id == *id) {
            names.push(name_or_id(&node.name, id).to_string());
            let elements = elements_of(&node.component);
            // A relay or a breaker with a trip unit stands for its elements.
            let carries_elements = match &node.component {
                Component::Relay(_) => true,
                Component::Breaker(breaker) => breaker.trip_unit.is_some(),
                _ => false,
            };
            every_id_names_elements &= carries_elements;
            named_elements.extend(elements.iter().map(|element| element.id.as_str()));
        } else {
            names.push(id.clone());
            every_id_names_elements = false;
        }
    }
    // In file order, without the disabled elements, which are evaluated for
    // nothing and are in no `applies_to` (architecture 22, rule 7). An
    // assumption that names only disabled elements so applies to no
    // element; `state` prints what was entered, and it is not an assumption
    // for the whole study (architecture 22.4, rule 3).
    let applies_to = if every_id_names_elements {
        all_elements()
            .filter(|element| element.enabled && named_elements.contains(element.id.as_str()))
            .map(|element| element.id.clone())
            .collect()
    } else {
        Vec::new()
    };
    BasisEntry {
        key: format!("user:{}", assumption.id),
        kind: BasisKind::UserAssumption,
        source: BasisSource::UserSelected,
        origin: BasisOrigin::UserChoice,
        extends_table1: false,
        title: assumption.title.clone(),
        statement: assumption.statement.clone(),
        state: if names.is_empty() {
            "the whole study".to_string()
        } else {
            names.join(", ")
        },
        reference: assumption.reference.clone(),
        effect: None,
        how_to_change: format!("assumptions[{}]", assumption.id),
        by: assumption.by.clone(),
        date: assumption.date.clone(),
        applies_to,
        note: None,
    }
}

/// `user-assumption-incomplete` at the first required field that is empty,
/// in the order statement, author, date (architecture 22.4, rule 4).
fn incomplete_assumption(assumption: &UserAssumption) -> Option<Diagnostic> {
    let required = [
        ("statement", "no statement", &assumption.statement),
        ("by", "no author", &assumption.by),
        ("date", "no date", &assumption.date),
    ];
    let empty: Vec<_> = required
        .iter()
        .filter(|(_, _, text)| text.trim().is_empty())
        .collect();
    let (field, _, _) = empty.first()?;
    let lacks: Vec<&str> = empty.iter().map(|(_, lacks, _)| *lacks).collect();
    Some(at_project(
        Severity::Warning,
        DiagnosticCode::UserAssumptionIncomplete,
        format!(
            "The assumption of the user \"{}\" has {}. It is printed as incomplete.",
            name_or_id(&assumption.title, &assumption.id),
            lacks.join(", ")
        ),
        format!("assumptions[{}].{field}", assumption.id),
    ))
}

/// A diagnostic at a field of the project.
fn at_project(
    severity: Severity,
    code: DiagnosticCode,
    message: String,
    path: String,
) -> Diagnostic {
    Diagnostic {
        severity,
        code,
        message,
        at: Some(InputRef {
            target: RefTarget::Project,
            node_id: None,
            element_id: None,
            edge_id: None,
            path,
        }),
        related: Vec::new(),
    }
}
