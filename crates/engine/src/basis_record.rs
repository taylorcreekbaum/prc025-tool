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
use crate::model::{
    BasisNote, Component, ConfigurationChange, Project, ProtectionElement, StudySettings,
    UserAssumption,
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

/// The record of a project before any element is evaluated.
///
/// Which elements a choice affects and which entries of the register are
/// applied is found by the calculation. Without it the record lists every
/// choice with the option in effect and the whole register, each with an
/// empty `applies_to`, so that nothing the software assumes is left out and
/// a note of the user is held against the state of its entry.
pub(crate) fn study_record(project: &Project) -> StudyRecord {
    let mut diagnostics = Vec::new();
    let mut basis: Vec<BasisEntry> = choices()
        .iter()
        .filter_map(|choice| choice_entry(choice, &project.study))
        .collect();
    basis.push(configurations_entry(project));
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

/// The one entry `configurations` (architecture 7, item 15, and the table
/// of the kinds of architecture 22).
///
/// With nothing stored that can be in effect (no dependence that names a
/// unit, no change that de-selects a state and no entered Real Power) the
/// entry is that of the rules: the default of the software.
///
/// Otherwise this is a stand-in until the states are generated
/// (architecture 7, items 3 to 5). It reads the stored entries as they
/// stand and checks none of them against a generated state: every
/// dependence that names a unit is taken as in effect and every change as
/// applied to the state with exactly its units in service. The entry is
/// then marked as selected by the user, so that what is stored never reads
/// as the default of the software. It does not form the state `invalid`,
/// it does not leave out an entry that is not applied, it lists the changes
/// in the order of the file and not in the order of the states, and its
/// reference names a state by its id and not by its name.
fn configurations_entry(project: &Project) -> BasisEntry {
    let stored = &project.operating_configurations;
    let position = |id: &str| project.nodes.iter().position(|node| node.id == id);
    let name = |id: &str| -> String {
        (project.nodes.iter())
            .find(|node| node.id == id)
            .map(|node| name_or_id(&node.name, id))
            .unwrap_or(id)
            .to_string()
    };
    // Each id once, in file order; an id that names no node after these,
    // in the order entered.
    let in_file_order = |ids: &[String]| -> Vec<String> {
        let mut once: Vec<&String> = Vec::new();
        for id in ids {
            if !once.contains(&id) {
                once.push(id);
            }
        }
        once.sort_by_key(|id| position(id).unwrap_or(usize::MAX));
        once.into_iter().cloned().collect()
    };
    // The id of the state an entry names (architecture 7, item 4).
    let state_id = |change: &ConfigurationChange| -> String {
        if change.in_service.is_empty() {
            format!("out:{}", in_file_order(&change.out_of_service).join("+"))
        } else {
            in_file_order(&change.in_service).join("+")
        }
    };

    let mut items = Vec::new();
    let mut references = Vec::new();
    for dependence in &stored.dependences {
        if dependence.runs_only_with.is_empty() {
            continue;
        }
        let mut named: Vec<&str> = Vec::new();
        for id in &dependence.runs_only_with {
            if !named.contains(&id.as_str()) {
                named.push(id);
            }
        }
        items.push(format!("dep:{}={}", dependence.unit, named.join("+")));
    }
    let deselected = stored.changes.iter().any(|change| !change.evaluated);
    for change in stored.changes.iter().filter(|change| !change.evaluated) {
        let id = state_id(change);
        references.push(format!("{id}: {}", change.reason));
        items.push(format!("off:{id}"));
    }
    let mut used = false;
    for change in &stored.changes {
        let id = state_id(change);
        for item in &change.real_power {
            used |= change.evaluated;
            references.push(format!("{id}, {}: {}", name(&item.unit), item.reference));
            items.push(format!("mw:{id}:{}={:.2} MW", item.unit, item.mw));
        }
    }

    let in_effect = !items.is_empty();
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
    let (state, reference) = if !in_effect {
        (
            "generated".to_string(),
            "Design rules, section 7, items 3, 4 and 8 (design decision D2)".to_string(),
        )
    } else {
        (items.join("; "), references.join("; "))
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
fn name_or_id<'a>(name: &'a str, id: &'a str) -> &'a str {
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
