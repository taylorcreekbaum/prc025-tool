//! What the diagram alone shows as not supported: rules, section 16.3
//! (`docs/architecture.md`).
//!
//! The reasons that need no calculation are raised here: `parallel-paths`,
//! `no-table1-criterion`, `shared-uat-feeder`,
//! `summed-inputs-different-ratio` and `generation-behind-uat`. The reason
//! `parallel-gsu` compares the in-service ratios of section 8.3 and is
//! raised by the layer that forms them; it is put into the list at its
//! place in the order of the table by [`place`]. The texts are those of
//! the catalogue; the feature-request sentence is data of the catalogue
//! and is in no message.

use crate::catalog::{self, NotSupportedCode};
use crate::model::Application;
use crate::result::NotSupportedReason;

use super::application::Classified;
use super::determination::Determined;
use super::equipment::Equipment;
use super::location::Location;
use super::network::Net;

/// A reason with the texts of the catalogue. `names` take the place of the
/// placeholders `{name}` of the text, in their order.
fn reason(
    code: NotSupportedCode,
    names: &[String],
    related: Vec<String>,
    lifted: bool,
) -> NotSupportedReason {
    let info = catalog::not_supported()
        .into_iter()
        .find(|info| info.code == code);
    // The text is split at its placeholders once and joined with the
    // names, so that a name is never searched for a placeholder.
    let mut names = names.iter();
    let mut text = String::new();
    let template = info.as_ref().map_or("", |info| info.text.as_str());
    for (position, part) in template.split("{name}").enumerate() {
        if position > 0 {
            text.push_str(names.next().map_or("{name}", String::as_str));
        }
        text.push_str(part);
    }
    NotSupportedReason {
        code,
        text,
        way_forward: info.map_or_else(String::new, |info| info.way_forward),
        related,
        lifted,
    }
}

/// True for the five generator-side applications (architecture 16.4, rule
/// 8).
fn generator_side(application: Application) -> bool {
    matches!(
        application,
        Application::SyncGenerator
            | Application::AsyncGenerator
            | Application::GsuSync
            | Application::GsuAsync
            | Application::GsuHybrid
    )
}

/// Whether an applied override lifts the reason `parallel-paths`
/// (architecture 16.3, table): `application` and `unitsBehind`, a
/// generator-side application also `option` and `voltageKv`; or a
/// self-contained override.
pub(crate) fn lifts_parallel_paths(read: &Determined) -> bool {
    if !read.applied {
        return false;
    }
    if read.self_contained {
        return true;
    }
    match read.application {
        Some(application) if read.units.is_some() => {
            !generator_side(application) || (read.option.is_some() && read.voltage)
        }
        _ => false,
    }
}

/// The reasons of one element that need no calculation, in the order of
/// the table of architecture 16.3 (rules 1, 2 and 4).
///
/// `no_criterion` says that the cell of section 9.2 is "none" for the
/// relay type and the application the tool derives, or for the application
/// an override selects.
pub(crate) fn reasons(
    net: &Net,
    equipment: &Equipment,
    found: &Location,
    decided: &Classified,
    read: &Determined,
    no_criterion: bool,
) -> Vec<NotSupportedReason> {
    let ids = |positions: &[usize]| -> Vec<String> {
        positions.iter().map(|position| net.id(*position)).collect()
    };
    let self_contained = read.applied && read.self_contained;
    let mut list = Vec::new();
    if decided.parallel_paths {
        list.push(reason(
            NotSupportedCode::ParallelPaths,
            &[],
            ids(&found.cut),
            lifts_parallel_paths(read),
        ));
    }
    if no_criterion {
        // Lifted by `application` and `option`, both entered and valid by
        // rule 1 of section 16.4: an applied override is valid.
        let lifted = read.applied && read.application.is_some() && read.option.is_some();
        // `related`: the UATs of the element where the cell "none" is that
        // of the application `uat`; none at the interconnection.
        let at_uat = decided.application == Some(Application::Uat)
            || read.application == Some(Application::Uat);
        list.push(reason(
            NotSupportedCode::NoTable1Criterion,
            &[],
            if at_uat { ids(&found.uats) } else { Vec::new() },
            lifted || self_contained,
        ));
    }
    if decided.shared_uat_feeder {
        // The UATs of the element, then the other equipment, each once: a
        // UAT with another winding in the part behind is in both lists.
        let mut related = found.uats.clone();
        related.extend((found.beside_uat.iter()).filter(|node| !found.uats.contains(node)));
        // Lifted by Option 13a with the criterion. Option 13b lifts it
        // where every UAT of the element has a usable measurement (section
        // 9.4), which the layer of the limits decides.
        let lifted = read.applied && read.option.as_deref() == Some("13a") && read.load;
        list.push(reason(
            NotSupportedCode::SharedUatFeeder,
            &[],
            ids(&related),
            lifted || self_contained,
        ));
    }
    if let Some(cts) = &found.ratios_differ {
        // No override lifts this reason.
        list.push(reason(
            NotSupportedCode::SummedInputsDifferentRatio,
            &[],
            ids(cts),
            false,
        ));
    }
    for unplaced in &equipment.behind_uat {
        let mut related = vec![unplaced.unit];
        related.extend(&unplaced.related);
        let transformer = (unplaced.related.first())
            .map_or_else(String::new, |transformer| net.label(*transformer));
        list.push(reason(
            NotSupportedCode::GenerationBehindUat,
            &[net.label(unplaced.unit), transformer],
            ids(&related),
            self_contained,
        ));
    }
    list
}

/// Puts a reason that a later layer raises into the list of an element at
/// its place in the order of the table of architecture 16.3 (rule 2).
pub(crate) fn place(list: &mut Vec<NotSupportedReason>, reason: NotSupportedReason) {
    let order = |code: NotSupportedCode| {
        (NotSupportedCode::ALL.iter())
            .position(|other| *other == code)
            .unwrap_or(usize::MAX)
    };
    let at = (list.iter())
        .position(|other| order(other.code) > order(reason.code))
        .unwrap_or(list.len());
    list.insert(at, reason);
}

/// A reason of the catalogue for a later layer: `parallel-gsu` with the
/// transformers of `G`.
pub(crate) fn raised_later(
    code: NotSupportedCode,
    related: Vec<String>,
    lifted: bool,
) -> NotSupportedReason {
    reason(code, &[], related, lifted)
}
