//! The state of the confirmation of the plant information (architecture
//! 21.3), asserted through `confirmation_state`.

use serde_json::json;
use ts_rs::TS;

use super::samples;
use crate::model::*;
use crate::ConfirmationState::{Confirmed, Lapsed, NotConfirmed};
use crate::{
    confirmation_state, confirmation_state_json, evaluate, new_project, study_fingerprint, version,
    ConfirmationState,
};

/// The record the interface writes when the user confirms the list laid
/// out from the evaluation of `project` (architecture 21.3, item 1).
fn record_of(project: &Project) -> Confirmation {
    let evaluation = evaluate(project);
    Confirmation {
        by: "A. Engineer".to_string(),
        date: "2026-12-21".to_string(),
        fingerprint: evaluation.input_fingerprint,
        engine_version: evaluation.engine_version,
        states: (evaluation.configurations.groups.iter())
            .flat_map(|group| group.states.iter().map(|state| state.id.clone()))
            .collect(),
    }
}

/// The sample project without a record.
fn unconfirmed() -> Project {
    let mut project = samples::full_project();
    project.confirmation = None;
    project
}

fn with_record(mut project: Project, record: Confirmation) -> Project {
    project.confirmation = Some(record);
    project
}

/// The three states of the table of item 3.
///
/// Fails when a project without a record, or with a record whose name or
/// date holds white space alone, counts as confirmed or as lapsed; when a
/// record made for the inputs as they stand and with this version of the
/// engine is not `confirmed`; when a change of an input (a value of a unit,
/// a dependence, a de-selection, a name of an approver, a note) leaves the
/// record `confirmed`; when a record made with another version of the
/// engine, or holding no fingerprint, is `confirmed`; when a change of the
/// layout lapses the record; and when `states` decides anything.
#[test]
fn confirmation_has_three_states() {
    // No record.
    let project = unconfirmed();
    assert_eq!(confirmation_state(&project), NotConfirmed);
    assert_eq!(confirmation_state(&new_project()), NotConfirmed);

    // The record written from the evaluation of the project as it stands.
    let written = record_of(&project);
    assert_eq!(written.fingerprint, study_fingerprint(&project));
    assert_eq!(written.engine_version, version());
    assert!(!written.states.is_empty());
    let confirmed = with_record(project.clone(), written.clone());
    assert_eq!(confirmation_state(&confirmed), Confirmed);
    // A name with white space around it is not empty.
    let mut padded = written.clone();
    padded.by = " A. Engineer ".to_string();
    assert_eq!(
        confirmation_state(&with_record(project.clone(), padded)),
        Confirmed
    );

    // The name or the date is empty: no character other than white space.
    for empty in ["", " ", "\t", " \r\n "] {
        let mut no_name = written.clone();
        no_name.by = empty.to_string();
        let mut no_date = written.clone();
        no_date.date = empty.to_string();
        for mut record in [no_name, no_date] {
            assert_eq!(
                confirmation_state(&with_record(project.clone(), record.clone())),
                NotConfirmed,
                "{empty:?}"
            );
            // Also where the record is for other inputs or another
            // version: a record nobody signed has not lapsed.
            record.fingerprint = "0".repeat(64);
            record.engine_version = "0.0.0".to_string();
            assert_eq!(
                confirmation_state(&with_record(project.clone(), record)),
                NotConfirmed,
                "{empty:?}"
            );
        }
    }

    // A change of an input after the confirmation.
    type Change = fn(&mut Project);
    let changes: [(&str, Change); 6] = [
        ("a value of a unit", |project| {
            let unit = (project.nodes.iter_mut())
                .find_map(|node| match &mut node.component {
                    Component::SyncGenerator(unit) => Some(unit),
                    _ => None,
                })
                .expect("the sample has a synchronous unit");
            unit.gross_mw_reported = unit.gross_mw_reported.map(|mw| mw + 1.0);
        }),
        ("a dependence", |project| {
            project.operating_configurations.dependences.clear();
        }),
        ("a de-selection", |project| {
            (project.operating_configurations.changes).push(ConfigurationChange {
                in_service: vec!["g1".to_string()],
                evaluated: false,
                ..ConfigurationChange::default()
            });
        }),
        ("the name of an approver", |project| {
            project.info.approved_by.name.push_str(" Jr.");
        }),
        ("a note on a symbol", |project| {
            project.nodes[0].notes.push_str(" Checked.");
        }),
        ("the name of a symbol", |project| {
            project.nodes[0].name.push('x');
        }),
    ];
    for (what, change) in changes {
        let mut changed = confirmed.clone();
        change(&mut changed);
        assert_ne!(study_fingerprint(&changed), written.fingerprint, "{what}");
        assert_eq!(confirmation_state(&changed), Lapsed, "{what}");
    }
    // What is no input does not lapse it: moving a symbol, an annotation,
    // the application that saved the file.
    let mut moved = confirmed.clone();
    moved.nodes[0].x += 40.0;
    moved.nodes[0].y -= 20.0;
    moved.nodes[0].rotation = 90;
    moved.annotations.clear();
    moved.saved_by = None;
    assert_ne!(moved, confirmed);
    assert_eq!(confirmation_state(&moved), Confirmed);

    // Another version of the engine: no finer comparison is made.
    let padded = format!("{} ", version());
    let prefixed = format!("v{}", version());
    for other in ["0.0.0", "", "99.0.0", padded.as_str(), prefixed.as_str()] {
        let mut record = written.clone();
        record.engine_version = other.to_string();
        assert_eq!(
            confirmation_state(&with_record(project.clone(), record)),
            Lapsed,
            "{other:?}"
        );
    }
    // A record without the fingerprint of the inputs, or with another.
    for other in [
        String::new(),
        "0".repeat(64),
        written.fingerprint.to_uppercase(),
    ] {
        let mut record = written.clone();
        record.fingerprint = other.clone();
        assert_eq!(
            confirmation_state(&with_record(project.clone(), record)),
            Lapsed,
            "{other:?}"
        );
    }

    // `states` plays no part: it only marks the states that are new.
    let reversed: Vec<String> = written.states.iter().rev().cloned().collect();
    for states in [Vec::new(), vec!["no such state".to_string()], reversed] {
        let mut record = written.clone();
        record.states = states;
        assert_eq!(
            confirmation_state(&with_record(project.clone(), record.clone())),
            Confirmed
        );
        record.engine_version = "0.0.0".to_string();
        assert_eq!(
            confirmation_state(&with_record(project.clone(), record)),
            Lapsed
        );
    }
}

/// The record is no input (architecture 21.3, items 2 and 4).
///
/// Fails when the record, or a change of one of its fields, changes
/// `study_fingerprint`, so that confirming would make the confirmed
/// evaluation stale; when `evaluate` reads the record; and when an
/// `Evaluation` holds a name, a date or a state of it.
#[test]
fn the_record_is_outside_the_fingerprint_and_the_evaluation() {
    let project = unconfirmed();
    let fingerprint = study_fingerprint(&project);
    let evaluation = evaluate(&project);
    let written = Confirmation {
        by: "Zebedee Quist".to_string(),
        date: "1999-01-31".to_string(),
        ..record_of(&project)
    };
    let mut other_inputs = written.clone();
    other_inputs.fingerprint = "f".repeat(64);
    let mut other_version = written.clone();
    other_version.engine_version = "0.0.0".to_string();
    let mut other_states = written.clone();
    other_states.states = vec!["no such state".to_string()];
    let mut unsigned = written.clone();
    unsigned.by.clear();
    for record in [
        written,
        other_inputs,
        other_version,
        other_states,
        unsigned,
        Confirmation::default(),
    ] {
        let confirmed = with_record(project.clone(), record);
        assert_eq!(study_fingerprint(&confirmed), fingerprint);
        let result = evaluate(&confirmed);
        assert_eq!(result, evaluation);
        let text = serde_json::to_string(&result).unwrap();
        for part in ["Zebedee Quist", "1999-01-31", "notConfirmed", "lapsed"] {
            assert!(!text.contains(part), "the evaluation holds {part}");
        }
    }
}

/// The record of the sample project is the one the interface would write
/// from the evaluation of the sample.
///
/// Fails when the fingerprint of the record is not that of the inputs of
/// the sample, when its list of states is not the ids of all generated
/// states of the sample, evaluated or not, in their order, when the record
/// is dated before a date that the confirmed project holds (an input
/// entered after the confirmation lapses it, architecture 21.3, item 2, so
/// the stored example would tell a story the tool does not allow), and
/// when the sample is not `confirmed` once its record names this version
/// of the engine.
#[test]
fn sample_record_is_the_one_the_interface_writes() {
    let project = samples::full_project();
    let stored = project
        .confirmation
        .clone()
        .expect("the sample is confirmed");
    let written = record_of(&project);
    assert_eq!(stored.fingerprint, written.fingerprint);
    assert_eq!(stored.states, written.states);
    assert!(!stored.by.trim().is_empty() && !stored.date.trim().is_empty());
    // Every date of the project, read from the file as it is written.
    fn dates(value: &serde_json::Value, found: &mut Vec<String>) {
        match value {
            serde_json::Value::String(text) => {
                let date = text.len() == 10
                    && text.bytes().enumerate().all(|(at, byte)| match at {
                        4 | 7 => byte == b'-',
                        _ => byte.is_ascii_digit(),
                    });
                found.extend(date.then(|| text.clone()));
            }
            serde_json::Value::Array(items) => items.iter().for_each(|item| dates(item, found)),
            serde_json::Value::Object(keys) => keys.values().for_each(|item| dates(item, found)),
            _ => {}
        }
    }
    let mut found = Vec::new();
    dates(&serde_json::to_value(&project).unwrap(), &mut found);
    assert!(
        found.len() > 10 && found.contains(&stored.date),
        "{found:?}"
    );
    let latest = found.iter().max().unwrap();
    assert_eq!(&stored.date, latest, "the confirmation is the last entry");
    // The file holds the version it was confirmed with as a text; another
    // version of the engine reads the same file as `lapsed`.
    let expected = if stored.engine_version == version() {
        Confirmed
    } else {
        Lapsed
    };
    assert_eq!(confirmation_state(&project), expected);
    let current = Confirmation {
        engine_version: version().to_string(),
        ..stored
    };
    assert_eq!(
        confirmation_state(&with_record(project, current)),
        Confirmed
    );
}

/// The names of the three states in the contract, and the form of the
/// function that takes the project as JSON.
///
/// Fails when a state is written under another name than `notConfirmed`,
/// `confirmed` or `lapsed`, when the JSON form returns anything but that
/// name as plain text, when it decides the state otherwise than
/// `confirmation_state`, and when a text that is no project is answered
/// with a state.
#[test]
fn states_are_named_as_the_contract_names_them() {
    let project = unconfirmed();
    let written = record_of(&project);
    let mut other_version = written.clone();
    other_version.engine_version = "0.0.0".to_string();
    let cases = [
        (project.clone(), NotConfirmed, "notConfirmed"),
        (
            with_record(project.clone(), written),
            Confirmed,
            "confirmed",
        ),
        (with_record(project, other_version), Lapsed, "lapsed"),
    ];
    for (project, state, name) in cases {
        assert_eq!(confirmation_state(&project), state);
        assert_eq!(serde_json::to_value(state).unwrap(), json!(name));
        assert_eq!(
            serde_json::from_value::<ConfirmationState>(json!(name)).unwrap(),
            state
        );
        let text = serde_json::to_string(&project).unwrap();
        assert_eq!(confirmation_state_json(&text).unwrap(), name);
    }
    assert!(confirmation_state_json("{").is_err());
    assert!(confirmation_state_json("[]").is_err());
    assert_eq!(
        ConfirmationState::decl(&ts_rs::Config::default()),
        "type ConfirmationState = \"notConfirmed\" | \"confirmed\" | \"lapsed\";"
    );
}
