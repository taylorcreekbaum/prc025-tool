//! The document "Recommendations" (architecture 21.4): for every element
//! whose setting does not meet the standard, the limit of every available
//! option, as the evaluation holds it.
//!
//! The document is no second calculation. It reads the bound on the
//! setting that the engine wrote (`Limit.inSettingUnit`) and prints it
//! under the label the rules give for the kind of the limit. It picks no
//! setting, proposes no value of its own and gives the limit in no other
//! form.

use prc025_engine::model::Project;
use prc025_engine::result::{
    Availability, ElementResult, Evaluation, InputValue, LimitKind, OptionResult, RefTarget,
    Severity, Status,
};

use crate::content::{
    field, fields, governing_configuration, mark, model, notice, paragraph, plots, printed_in_full,
    quantity, section, table, table_1_rows, what_was_evaluated, Source,
};
use crate::texts as t;
use crate::{ReportBlock, ReportModel, ReportSection, ReportSectionKind};

/// The document "Recommendations" of an evaluation: the notice and what
/// was evaluated, the headline of the summary, and one entry for every
/// enabled element that is non-compliant, in the order of the report
/// (architecture 21.4, items 2, 3 and 6).
pub(crate) fn recommendations(project: &Project, evaluation: &Evaluation) -> ReportModel {
    let source = Source::new(project, evaluation);
    let entries: Vec<ReportSection> = (evaluation.elements.iter())
        .filter(|element| element.enabled && element.status == Status::NonCompliant)
        .map(|element| entry(&source, element))
        .collect();
    let mut sections = vec![head(&source), headline(&source, entries.is_empty())];
    sections.extend(entries);
    model(&source, t::RECOMMENDATIONS, sections)
}

/// The head of the document (architecture 21.4, items 2 and 6): the fixed
/// notice of the catalogue at the top, then what was evaluated and the
/// confirmation.
fn head(source: &Source) -> ReportSection {
    let mut blocks = Vec::new();
    notice(
        &mut blocks,
        Severity::Warning,
        &source.catalog.recommendations_notice,
    );
    blocks.extend(what_was_evaluated(source));
    section(
        t::ID_WHAT_WAS_EVALUATED,
        ReportSectionKind::Basis,
        t::WHAT_WAS_EVALUATED,
        None,
        blocks,
    )
}

/// The headline of the summary (architecture 21.4, item 6), so that a
/// reader of this document alone sees how many elements have no entry,
/// and below it the sentence of a document without an entry (item 3).
fn headline(source: &Source, without_an_entry: bool) -> ReportSection {
    let mut blocks = Vec::new();
    paragraph(&mut blocks, t::headline(&source.evaluation.summary));
    if without_an_entry {
        paragraph(&mut blocks, t::NO_ELEMENT_IS_NON_COMPLIANT);
    }
    section(
        t::ID_SUMMARY,
        ReportSectionKind::Summary,
        t::SUMMARY,
        None,
        blocks,
    )
}

/// The entry of one non-compliant element (architecture 21.4, item 4),
/// all of it read from its result.
fn entry(source: &Source, element: &ElementResult) -> ReportSection {
    let mut blocks = Vec::new();
    let mut rows = Vec::new();
    field(&mut rows, t::ELEMENT, &element.element_label);
    field(&mut rows, t::DEVICE, &element.device_name);
    field(
        &mut rows,
        t::STATUS,
        t::status_text(element.status, element.override_result.as_ref()),
    );
    field(
        &mut rows,
        t::MARK,
        mark(element.extends_table1, t::EXTENDS_TABLE_1),
    );
    fields(&mut blocks, rows);
    present_setting(element, &mut blocks);
    limits(element, &mut blocks);
    requirements_that_are_no_number(element, &mut blocks);
    options_that_inputs_would_open(element, &mut blocks);
    what_the_limits_rest_on(source, element, &mut blocks);
    if element.override_result.is_some() {
        notice(
            &mut blocks,
            Severity::Warning,
            &source.catalog.override_notice,
        );
    }
    section(
        t::id_of_a_recommendation(&element.element_id),
        ReportSectionKind::Recommendation,
        t::element_title(&element.device_name, &element.element_label),
        Some(&element.element_id),
        blocks,
    )
}

/// The options of the element that are calculated.
fn available(element: &ElementResult) -> impl Iterator<Item = &OptionResult> {
    (element.options.iter()).filter(|option| option.availability == Availability::Available)
}

/// The present setting as entered, with its value at the relay and in
/// primary quantities: every setting that an available option compares
/// with its limit, once.
fn present_setting(element: &ElementResult, blocks: &mut Vec<ReportBlock>) {
    let mut compared: Vec<&String> = Vec::new();
    for id in available(element).filter_map(|option| option.compared_setting.as_ref()) {
        if !compared.contains(&id) {
            compared.push(id);
        }
    }
    table(
        blocks,
        t::PRESENT_SETTING,
        t::PRESENT_SETTING_COLUMNS,
        (compared.iter())
            .filter_map(|id| element.settings.iter().find(|setting| &&setting.id == id))
            .map(|setting| {
                vec![
                    setting.quantity.clone(),
                    setting.entered.clone(),
                    quantity(&setting.relay_secondary),
                    quantity(&setting.actual_primary),
                ]
            })
            .collect(),
    );
}

/// For every available option: the option with its row of Table 1, its
/// limit as the bound in the unit of the entered setting under "at least"
/// or "at most", the configuration that governs it, and the mark "allows
/// the most" on the option the evaluation marks. `Limit.primary` and
/// `Limit.secondary` are no bound on a setting and stay in the report.
fn limits(element: &ElementResult, blocks: &mut Vec<ReportBlock>) {
    table(
        blocks,
        t::LIMITS,
        t::LIMIT_COLUMNS,
        available(element)
            .map(|option| {
                let limit = option.limit.as_ref();
                let bound = limit
                    .map(|limit| limit.in_setting_unit.clone())
                    .unwrap_or_default();
                vec![
                    option.option.clone(),
                    match limit.map(|limit| limit.kind) {
                        _ if bound.trim().is_empty() => String::new(),
                        Some(LimitKind::MinPickup) => t::AT_LEAST.to_string(),
                        Some(LimitKind::MaxImpedance | LimitKind::MaxVoltage) => {
                            t::AT_MOST.to_string()
                        }
                        Some(LimitKind::CharacteristicClearance) | None => String::new(),
                    },
                    bound,
                    governing_configuration(option),
                    mark(option.least_restrictive, t::ALLOWS_THE_MOST),
                ]
            })
            .collect(),
    );
    table(
        blocks,
        t::ROWS_OF_TABLE_1,
        t::TABLE_1_COLUMNS,
        table_1_rows(available(element)),
    );
}

/// Where the requirement is no single number (`Limit.inSettingUnit` is
/// empty): the requirement as the sentence of the evaluation, and the
/// plot of the element.
fn requirements_that_are_no_number(element: &ElementResult, blocks: &mut Vec<ReportBlock>) {
    let rows: Vec<Vec<String>> = available(element)
        .filter_map(|option| option.limit.as_ref().map(|limit| (option, limit)))
        .filter(|(_, limit)| limit.in_setting_unit.trim().is_empty())
        .map(|(option, limit)| vec![option.option.clone(), limit.statement.clone()])
        .collect();
    if rows.is_empty() {
        return;
    }
    table(blocks, t::REQUIREMENTS, t::REQUIREMENT_COLUMNS, rows);
    plots(element, blocks);
}

/// For every option in the state `missingInputs`: the option and the
/// inputs that would open it, each with what is expected there.
fn options_that_inputs_would_open(element: &ElementResult, blocks: &mut Vec<ReportBlock>) {
    table(
        blocks,
        t::OPTIONS_THAT_INPUTS_WOULD_OPEN,
        t::OPENING_INPUT_COLUMNS,
        (element.options.iter())
            .filter(|option| option.availability == Availability::MissingInputs)
            .flat_map(|option| {
                option.missing.iter().map(|missing| {
                    vec![
                        option.option.clone(),
                        missing.node_name.clone(),
                        missing.description.clone(),
                        missing.expects.clone(),
                    ]
                })
            })
            .collect(),
    );
}

/// What the limits rest on, as the element page of the report prints it
/// (architecture 21.1, rule 3 of the basis of the study): the statement
/// of the entry `configurations` where the user selected what is in
/// effect, with the Real Power values the user entered that the element
/// used, and the statement in full of every entry that extends Table 1.
fn what_the_limits_rest_on(
    source: &Source,
    element: &ElementResult,
    blocks: &mut Vec<ReportBlock>,
) {
    let mut rows = Vec::new();
    for key in &element.basis {
        if let Some(entry) = source.entry(key).filter(|entry| printed_in_full(entry)) {
            field(&mut rows, &source.entry_title(key), &entry.statement);
        }
    }
    fields(blocks, rows);
    table(
        blocks,
        t::REAL_POWER_ENTERED_BY_THE_USER,
        t::ENTERED_REAL_POWER_COLUMNS,
        (element.inputs.iter())
            .filter(|input| entered_real_power(input))
            .map(|input| {
                vec![
                    input.name.clone(),
                    input.value.text.clone(),
                    input.reference.clone(),
                ]
            })
            .collect(),
    );
}

/// Whether an input of an element is a Real Power the user entered for a
/// unit in a configuration: it is entered at
/// `operatingConfigurations.changes[n].realPower[m].mw` of the project
/// (architecture 7, item 6; 19.2).
fn entered_real_power(input: &InputValue) -> bool {
    input.at.as_ref().is_some_and(|at| {
        at.target == RefTarget::Project
            && at.path.starts_with(t::PATH_OF_THE_CONFIGURATION_CHANGES)
            && at.path.ends_with(t::PATH_END_OF_A_REAL_POWER)
    })
}
