//! The state of the confirmation of the plant information (architecture
//! 21.3).
//!
//! The record `Project.confirmation` is written by the interface when the
//! user confirms what the tool built by inference or by default. Whether it
//! still holds is decided here and nowhere else: the interface shows a
//! standing notice by it and the report crate issues no report and no
//! recommendations without it. `evaluate` does not read the record, and an
//! `Evaluation` holds nothing of it.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::model::Project;

/// Whether the plant information of a project is confirmed (architecture
/// 21.3, item 3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum ConfirmationState {
    /// The project holds no record, or the name or the date of its record
    /// is empty.
    NotConfirmed,
    /// The record was made for the inputs of the project as they stand and
    /// with this version of the engine.
    Confirmed,
    /// The inputs were changed after the confirmation, or the plant
    /// information was confirmed with another version of the engine. The
    /// record is kept: it says by whom and when the plant information was
    /// last confirmed.
    Lapsed,
}

/// The state of the confirmation of `project` (architecture 21.3, item 3).
///
/// A text is empty when it holds no character other than white space
/// (architecture 16.4). `Confirmation.states` plays no part: it only marks
/// the states that are new since the confirmation.
pub fn confirmation_state(project: &Project) -> ConfirmationState {
    let Some(record) = &project.confirmation else {
        return ConfirmationState::NotConfirmed;
    };
    if record.by.trim().is_empty() || record.date.trim().is_empty() {
        return ConfirmationState::NotConfirmed;
    }
    if record.fingerprint == crate::study_fingerprint(project)
        && record.engine_version == crate::version()
    {
        ConfirmationState::Confirmed
    } else {
        ConfirmationState::Lapsed
    }
}
