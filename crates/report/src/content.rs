//! The content of the report (architecture 21.1): one function for each
//! part of the content table, in the order of the table, and one for each
//! of the eight groups of the basis of the study (architecture 22.5).
//!
//! Every function is total: an evaluation of any shape gives its part. No
//! function computes or formats a number. A figure is the `text` of a
//! `Quantity` or another text of the evaluation; a whole number is printed
//! as it is (architecture 17.4). Every word this module prints is a text of
//! the evaluation, of the catalogue or of the project, or a fixed text of
//! [`crate::texts`]; this module holds no wording of its own.

use std::collections::{BTreeMap, BTreeSet};

use prc025_engine::catalog::{Catalog, DiagnosticCode, NotSupportedCode};
use prc025_engine::model::Project;
use prc025_engine::result::{
    BasisEntry, BasisKind, BasisSource, CharacteristicOutcome, ConfigurationGroup, Diagnostic,
    ElementResult, Evaluation, ExclusionCheck, ExclusionResult, GenerationBehind, InputUse,
    MissingInput, NodeRef, NotSupportedReason, OptionResult, OverrideField, OverrideResult,
    Quantity, RefTarget, RestraintOutcome, Severity, Status, TransformerOnPath, WithoutOverride,
};

use crate::texts as t;
use crate::{
    ReportAssets, ReportBlock, ReportError, ReportField, ReportModel, ReportSection,
    ReportSectionKind,
};

// ---------------------------------------------------------------------------
// What a document is built from
// ---------------------------------------------------------------------------

/// The project, its evaluation and the catalogue, with the three lookups
/// the parts need: a node by its id, an element by its id and an entry of
/// the basis record by its key. Of two with one id the first is found, as
/// the engine holds it (architecture 22.4, rule 5).
pub(crate) struct Source<'a> {
    pub(crate) project: &'a Project,
    pub(crate) evaluation: &'a Evaluation,
    pub(crate) catalog: Catalog,
    nodes: BTreeMap<&'a str, &'a str>,
    elements: BTreeMap<&'a str, &'a ElementResult>,
    entries: BTreeMap<&'a str, &'a BasisEntry>,
}

impl<'a> Source<'a> {
    pub(crate) fn new(project: &'a Project, evaluation: &'a Evaluation) -> Self {
        let mut nodes = BTreeMap::new();
        for node in &project.nodes {
            nodes.entry(node.id.as_str()).or_insert(node.name.as_str());
        }
        let mut elements = BTreeMap::new();
        for element in &evaluation.elements {
            elements
                .entry(element.element_id.as_str())
                .or_insert(element);
        }
        let mut entries = BTreeMap::new();
        for entry in &evaluation.basis {
            entries.entry(entry.key.as_str()).or_insert(entry);
        }
        Source {
            project,
            evaluation,
            catalog: prc025_engine::catalog(),
            nodes,
            elements,
            entries,
        }
    }

    /// The name of the node with this id, as the project holds it. The id
    /// itself where the project has no node with it or the node has no
    /// name: nothing is left out and nothing is made up.
    pub(crate) fn node_name(&self, id: &str) -> String {
        match self.nodes.get(id) {
            Some(name) if !name.trim().is_empty() => (*name).to_string(),
            _ => id.to_string(),
        }
    }

    fn node_names(&self, ids: &[String]) -> String {
        list(ids.iter().map(|id| self.node_name(id)))
    }

    /// The name a `NodeRef` carries; that of the project where it carries
    /// none.
    fn reference_name(&self, node: &NodeRef) -> String {
        if node.name.trim().is_empty() {
            self.node_name(&node.id)
        } else {
            node.name.clone()
        }
    }

    fn reference_names(&self, nodes: &[NodeRef]) -> String {
        list(nodes.iter().map(|node| self.reference_name(node)))
    }

    pub(crate) fn element(&self, id: &str) -> Option<&'a ElementResult> {
        self.elements.get(id).copied()
    }

    /// Relay and element as one name; the id where no element has it.
    pub(crate) fn element_name(&self, id: &str) -> String {
        match self.element(id) {
            Some(element) => t::element_title(&element.device_name, &element.element_label),
            None => id.to_string(),
        }
    }

    pub(crate) fn entry(&self, key: &str) -> Option<&'a BasisEntry> {
        self.entries.get(key).copied()
    }

    /// The title of the entry with this key; the key where the record has
    /// no such entry or the entry has no title.
    pub(crate) fn entry_title(&self, key: &str) -> String {
        match self.entry(key) {
            Some(entry) if !entry.title.trim().is_empty() => entry.title.clone(),
            _ => key.to_string(),
        }
    }

    /// The title of a "not supported" reason in the catalogue; its code
    /// where the catalogue has none.
    fn not_supported_title(&self, code: NotSupportedCode) -> String {
        (self.catalog.not_supported.iter())
            .find(|info| info.code == code)
            .map(|info| info.title.clone())
            .unwrap_or_else(|| code.as_str().to_string())
    }

    /// Whether the engine reports this assumption of the user as
    /// incomplete (architecture 22.4, rule 4): `user-assumption-incomplete`
    /// is raised at a field of `assumptions[<id>]` (architecture 19.1,
    /// item 5). The rule of what is empty stays with the engine.
    fn incomplete(&self, entry: &BasisEntry) -> bool {
        let Some(id) = entry.key.strip_prefix(t::KEY_OF_A_USER_ASSUMPTION) else {
            return false;
        };
        self.evaluation.diagnostics.iter().any(|diagnostic| {
            diagnostic.code == DiagnosticCode::UserAssumptionIncomplete
                && diagnostic.at.as_ref().is_some_and(|at| {
                    at.target == RefTarget::Project
                        && (at.path.strip_prefix(t::PATH_OF_THE_USER_ASSUMPTIONS))
                            .and_then(|rest| rest.strip_prefix(id))
                            .is_some_and(|rest| rest.starts_with(t::END_OF_AN_ID))
                })
        })
    }
}

// ---------------------------------------------------------------------------
// Blocks
// ---------------------------------------------------------------------------

/// The text of a quantity; nothing where there is none.
pub(crate) fn quantity(quantity: &Option<Quantity>) -> String {
    quantity
        .as_ref()
        .map(|quantity| quantity.text.clone())
        .unwrap_or_default()
}

/// Texts as one list.
pub(crate) fn list(items: impl Iterator<Item = String>) -> String {
    items.collect::<Vec<_>>().join(t::LIST)
}

/// The word of a mark that holds; nothing for one that does not.
pub(crate) fn mark(holds: bool, word: &str) -> String {
    if holds {
        word.to_string()
    } else {
        String::new()
    }
}

/// The words of the marks that hold, as one list.
pub(crate) fn marks(words: &[(bool, &str)]) -> String {
    list(
        (words.iter())
            .filter(|(holds, _)| *holds)
            .map(|(_, word)| (*word).to_string()),
    )
}

/// The outcome of a comparison in the words of the rules (architecture
/// 10.2); nothing where none was made.
fn comparison(pass: Option<bool>) -> String {
    match pass {
        Some(true) => t::MET.to_string(),
        Some(false) => t::NOT_MET.to_string(),
        None => String::new(),
    }
}

/// A row of label and value. A value that is not entered has no row.
pub(crate) fn field(rows: &mut Vec<ReportField>, label: &str, value: impl Into<String>) {
    let value = value.into();
    if !value.trim().is_empty() {
        rows.push(ReportField {
            label: label.to_string(),
            value,
        });
    }
}

pub(crate) fn fields(blocks: &mut Vec<ReportBlock>, rows: Vec<ReportField>) {
    if !rows.is_empty() {
        blocks.push(ReportBlock::Fields { rows });
    }
}

/// A table; none without a row.
pub(crate) fn table(
    blocks: &mut Vec<ReportBlock>,
    caption: impl Into<String>,
    columns: &[&str],
    rows: Vec<Vec<String>>,
) {
    if !rows.is_empty() {
        blocks.push(ReportBlock::Table {
            caption: caption.into(),
            columns: columns.iter().map(|column| (*column).to_string()).collect(),
            rows,
        });
    }
}

pub(crate) fn paragraph(blocks: &mut Vec<ReportBlock>, text: impl Into<String>) {
    let text = text.into();
    if !text.trim().is_empty() {
        blocks.push(ReportBlock::Paragraph { text });
    }
}

pub(crate) fn notice(blocks: &mut Vec<ReportBlock>, severity: Severity, text: impl Into<String>) {
    let text = text.into();
    if !text.trim().is_empty() {
        blocks.push(ReportBlock::Notice { severity, text });
    }
}

/// A section. One without a block says "None." (architecture 21.1, rule 1
/// of the basis of the study): the reader sees that there was nothing, not
/// that something was not printed.
pub(crate) fn section(
    id: impl Into<String>,
    kind: ReportSectionKind,
    title: impl Into<String>,
    element_id: Option<&str>,
    mut blocks: Vec<ReportBlock>,
) -> ReportSection {
    if blocks.is_empty() {
        paragraph(&mut blocks, t::NONE);
    }
    ReportSection {
        id: id.into(),
        kind,
        title: title.into(),
        element_id: element_id.map(str::to_string),
        blocks,
    }
}

/// The model of a document: what was evaluated, the title, the footer of
/// every page and the sections, each with an id of its own (architecture
/// 21.1, item 2; 21.2).
pub(crate) fn model(source: &Source, title: &str, mut sections: Vec<ReportSection>) -> ReportModel {
    let evaluation = source.evaluation;
    let mut used = BTreeSet::new();
    for section in &mut sections {
        while used.contains(&section.id) {
            section.id.push_str(t::ID_OF_A_FURTHER_SECTION);
        }
        used.insert(section.id.clone());
    }
    ReportModel {
        standard: evaluation.standard.clone(),
        engine_version: evaluation.engine_version.clone(),
        report_version: crate::version().to_string(),
        schema_version: evaluation.schema_version,
        input_fingerprint: evaluation.input_fingerprint.clone(),
        title: title.to_string(),
        footer: t::footer(
            &evaluation.standard,
            &evaluation.engine_version,
            crate::version(),
            &evaluation.input_fingerprint,
        ),
        sections,
    }
}

// ---------------------------------------------------------------------------
// The report
// ---------------------------------------------------------------------------

/// The report of an evaluation (architecture 21.1): every part of the
/// content table, in its order.
pub(crate) fn report(
    project: &Project,
    evaluation: &Evaluation,
    assets: &ReportAssets,
) -> Result<ReportModel, ReportError> {
    let source = Source::new(project, evaluation);
    let diagram = match &assets.diagram_svg {
        Some(svg) => Some(one_line_diagram(svg)?),
        None => None,
    };
    let mut sections = vec![identification(&source)];
    sections.push(section(
        t::ID_WHAT_WAS_EVALUATED,
        ReportSectionKind::Basis,
        t::WHAT_WAS_EVALUATED,
        None,
        what_was_evaluated(&source),
    ));
    sections.extend(diagram);
    sections.push(summary(&source));
    sections.push(compliance_choices(&source));
    sections.push(operating_configurations(&source));
    sections.push(assumptions_of_the_software(&source));
    sections.push(selections_through_inputs(&source));
    sections.push(assumptions_of_the_user(&source));
    sections.push(determinations_per_element(&source));
    sections.push(elements_not_supported(&source));
    sections.push(stale_and_orphan_notes(&source));
    sections.extend((evaluation.elements.iter()).map(|element| element_page(&source, element)));
    sections.push(exclusions(&source));
    sections.push(diagnostics_of_the_study(&source));
    sections.push(diagnostics_of_the_elements(&source));
    sections.push(missing_inputs(&source));
    Ok(model(&source, t::TITLE_OF_THE_REPORT, sections))
}

/// Identification (architecture 21.1, content table): entity, facility,
/// document number, revision, signatories and revision history, as the
/// evaluation echoes them.
fn identification(source: &Source) -> ReportSection {
    let info = &source.evaluation.project_info;
    let mut rows = Vec::new();
    field(&mut rows, t::ENTITY, &info.entity_name);
    field(&mut rows, t::FACILITY, &info.facility_name);
    field(&mut rows, t::NCR_ID, &info.ncr_id);
    field(
        &mut rows,
        t::FUNCTIONS,
        list(info.functions.iter().map(t::name_of)),
    );
    field(&mut rows, t::REGION, &info.region);
    field(
        &mut rows,
        t::TRANSMISSION_PLANNER,
        &info.transmission_planner,
    );
    field(
        &mut rows,
        t::CAPABILITY_REFERENCE,
        &info.capability_reference,
    );
    field(&mut rows, t::DOCUMENT_NUMBER, &info.document_number);
    field(&mut rows, t::REVISION, &info.revision);
    field(&mut rows, t::STUDY_DATE, &info.study_date);
    for (labels, signatory) in [
        (t::PREPARED_BY, &info.prepared_by),
        (t::REVIEWED_BY, &info.reviewed_by),
        (t::APPROVED_BY, &info.approved_by),
    ] {
        let [name, title, date] = labels;
        field(&mut rows, name, &signatory.name);
        field(&mut rows, title, &signatory.title);
        field(&mut rows, date, &signatory.date);
    }
    field(&mut rows, t::NOTES, &info.notes);
    let mut blocks = Vec::new();
    fields(&mut blocks, rows);
    table(
        &mut blocks,
        t::REVISION_HISTORY,
        t::REVISION_HISTORY_COLUMNS,
        (info.revision_history.iter())
            .map(|entry| {
                vec![
                    entry.revision.clone(),
                    entry.date.clone(),
                    entry.description.clone(),
                    entry.by.clone(),
                ]
            })
            .collect(),
    );
    section(
        t::ID_IDENTIFICATION,
        ReportSectionKind::Identification,
        t::IDENTIFICATION,
        None,
        blocks,
    )
}

/// What was evaluated (architecture 21.1, content table; 21.3, item 8):
/// standard, engine version, file format version and fingerprint, and the
/// name and the date of the confirmation record of the project. The
/// document "Recommendations" repeats the same blocks (architecture 21.4,
/// item 6).
pub(crate) fn what_was_evaluated(source: &Source) -> Vec<ReportBlock> {
    let evaluation = source.evaluation;
    let mut rows = Vec::new();
    field(&mut rows, t::STANDARD, &evaluation.standard);
    field(&mut rows, t::ENGINE_VERSION, &evaluation.engine_version);
    field(
        &mut rows,
        t::FILE_FORMAT_VERSION,
        t::whole(evaluation.schema_version),
    );
    field(&mut rows, t::FINGERPRINT, &evaluation.input_fingerprint);
    let mut blocks = Vec::new();
    fields(&mut blocks, rows);
    if let Some(confirmation) = &source.project.confirmation {
        paragraph(
            &mut blocks,
            t::confirmed(&confirmation.by, &confirmation.date),
        );
    }
    blocks
}

/// One-line diagram (architecture 21.1, content table and item 4): the
/// drawing of the user interface, refused where it does not meet the
/// requirements on an asset.
fn one_line_diagram(svg: &str) -> Result<ReportSection, ReportError> {
    crate::assets::check_diagram(svg).map_err(ReportError::InvalidAssets)?;
    Ok(section(
        t::ID_DIAGRAM,
        ReportSectionKind::Diagram,
        t::ONE_LINE_DIAGRAM,
        None,
        vec![ReportBlock::Diagram {
            caption: t::ONE_LINE_DIAGRAM.to_string(),
            svg: svg.to_string(),
        }],
    ))
}

/// Summary (architecture 21.1, content table and status texts, rules 1, 2,
/// 4 and 5): the headline with the counts as the evaluation gives them,
/// then by device its identification for Measure M1 and its roll-up, and
/// by element the status text, the mark, the governing option and the
/// margin. Every element stands in it once.
fn summary(source: &Source) -> ReportSection {
    let evaluation = source.evaluation;
    let mut blocks = Vec::new();
    paragraph(&mut blocks, t::headline(&evaluation.summary));
    let mut devices = BTreeSet::new();
    for device in &evaluation.devices {
        let mut rows = Vec::new();
        field(&mut rows, t::DEVICE, &device.device_name);
        field(&mut rows, t::DEVICE_KIND, t::name_of(&device.kind));
        field(&mut rows, t::MANUFACTURER, &device.manufacturer);
        field(&mut rows, t::MODEL, &device.model);
        field(&mut rows, t::RESPONSIBLE_ENTITY, &device.responsible_entity);
        field(&mut rows, t::SETTINGS_REFERENCE, &device.settings_reference);
        field(&mut rows, t::SETTINGS_FILE, &device.settings_file);
        field(&mut rows, t::SETTINGS_REVISION, &device.settings_revision);
        field(&mut rows, t::SETTINGS_DATE, &device.settings_date);
        field(
            &mut rows,
            t::ROLL_UP,
            t::roll_up(device.status, device.by_override),
        );
        fields(&mut blocks, rows);
        table(
            &mut blocks,
            t::INPUTS_OF_THE_DEVICE,
            t::INPUT_COLUMNS,
            (device.inputs.iter())
                .map(|input| input_row(source, input))
                .collect(),
        );
        if let Some(plot) = &device.tcc_plot {
            blocks.push(ReportBlock::TccPlot {
                caption: t::TCC_OF_THE_DEVICE.to_string(),
                plot: plot.clone(),
            });
        }
        // The elements of a device are found by the device they name, so
        // that each stands under one device and once.
        if devices.insert(device.device_id.as_str()) {
            table(
                &mut blocks,
                t::ELEMENTS_OF_THE_DEVICE,
                t::SUMMARY_COLUMNS,
                (evaluation.elements.iter())
                    .filter(|element| element.device_id == device.device_id)
                    .map(summary_row)
                    .collect(),
            );
        }
    }
    table(
        &mut blocks,
        t::ELEMENTS_WITHOUT_A_DEVICE,
        t::SUMMARY_COLUMNS,
        (evaluation.elements.iter())
            .filter(|element| !devices.contains(element.device_id.as_str()))
            .map(summary_row)
            .collect(),
    );
    section(
        t::ID_SUMMARY,
        ReportSectionKind::Summary,
        t::SUMMARY,
        None,
        blocks,
    )
}

/// The line of an element in the summary.
fn summary_row(element: &ElementResult) -> Vec<String> {
    let over = element.override_result.as_ref();
    vec![
        element.element_label.clone(),
        element.function_text.clone(),
        t::status_text(element.status, over).to_string(),
        marks_of_the_element(element),
        match over {
            Some(over) if t::names_the_status_of_the_tool(element.status, over) => {
                determined_by_the_tool(&over.without_override)
            }
            _ => String::new(),
        },
        element.governing_option.clone().unwrap_or_default(),
        governing_margin(element),
    ]
}

/// The marks beside the status text of an element (architecture 21.1,
/// status texts, rule 1): "extends Table 1", and that the element is not
/// enabled.
fn marks_of_the_element(element: &ElementResult) -> String {
    marks(&[
        (element.extends_table1, t::EXTENDS_TABLE_1),
        (!element.enabled, t::DISABLED),
    ])
}

/// The margin of the option that decides the verdict.
fn governing_margin(element: &ElementResult) -> String {
    (element.options.iter())
        .find(|option| option.governing)
        .map(|option| quantity(&option.margin_percent))
        .unwrap_or_default()
}

/// What the tool determines without the override (architecture 21.1,
/// status texts, rule 2): the status, the governing option and the margin
/// of that run.
pub(crate) fn determined_by_the_tool(without: &WithoutOverride) -> String {
    t::status_of_the_tool(
        t::status_text(without.status, None),
        without.governing_option.as_deref(),
        without
            .margin_percent
            .as_ref()
            .map(|margin| margin.text.as_str()),
    )
}

/// A relay input with what is wired to it, and its two ratios.
fn input_row(source: &Source, input: &InputUse) -> Vec<String> {
    vec![
        input.input_label.clone(),
        source.reference_names(&input.sources),
        input.installed_ratio.clone(),
        input.programmed_ratio.clone(),
        marks(&[
            (input.mismatch, t::RATIOS_DIFFER),
            (input.reference, t::REFERENCE_INPUT),
        ]),
    ]
}

// ---------------------------------------------------------------------------
// Basis of the study (architecture 21.1 and 22.5): eight groups
// ---------------------------------------------------------------------------

/// The entries of the record of these kinds, in the order of the record.
fn entries_of<'a>(source: &Source<'a>, kinds: &[BasisKind]) -> Vec<&'a BasisEntry> {
    (source.evaluation.basis.iter())
        .filter(|entry| kinds.contains(&entry.kind))
        .collect()
}

/// An entry of the basis record, every text as it is (architecture 22.5):
/// the statement of the software always, the note of the user with it
/// under "User's wording" and never in its place, a note that is not
/// current under what it was written for (architecture 21.1, rule 2 of the
/// basis of the study).
fn entry_rows(source: &Source, entry: &BasisEntry) -> Vec<ReportField> {
    let mut rows = Vec::new();
    field(&mut rows, t::ENTRY, &entry.title);
    field(
        &mut rows,
        t::MARK,
        marks(&[
            (entry.extends_table1, t::EXTENDS_TABLE_1),
            (source.incomplete(entry), t::INCOMPLETE),
        ]),
    );
    field(&mut rows, t::STATEMENT, &entry.statement);
    field(&mut rows, t::IN_EFFECT, &entry.state);
    field(&mut rows, t::SET_BY, t::source_label(entry.source));
    field(&mut rows, t::ORIGIN, t::origin_label(entry.origin));
    field(&mut rows, t::REFERENCE, &entry.reference);
    field(
        &mut rows,
        t::EFFECT,
        entry.effect.as_ref().map(t::name_of).unwrap_or_default(),
    );
    field(&mut rows, t::HOW_TO_CHANGE, &entry.how_to_change);
    field(&mut rows, t::AUTHOR, &entry.by);
    field(&mut rows, t::DATE, &entry.date);
    field(
        &mut rows,
        t::APPLIES_TO,
        list(entry.applies_to.iter().map(|id| source.element_name(id))),
    );
    if let Some(note) = &entry.note {
        if note.current {
            field(&mut rows, t::USERS_WORDING, &note.text);
        } else {
            field(
                &mut rows,
                &t::users_wording_written_for(&note.written_for),
                &note.text,
            );
        }
        field(&mut rows, t::AUTHOR_OF_THE_WORDING, &note.by);
        field(&mut rows, t::DATE_OF_THE_WORDING, &note.date);
    }
    rows
}

/// Group 1, compliance choices: every choice in the record with its
/// question, the option in effect, who set it, the origin and the user's
/// wording.
fn compliance_choices(source: &Source) -> ReportSection {
    let mut blocks = Vec::new();
    for entry in entries_of(source, &[BasisKind::Choice]) {
        fields(&mut blocks, entry_rows(source, entry));
    }
    section(
        t::ID_COMPLIANCE_CHOICES,
        ReportSectionKind::Basis,
        t::COMPLIANCE_CHOICES,
        None,
        blocks,
    )
}

/// Group 2, operating configurations: the entry `configurations` and the
/// whole list of the evaluation: the dependences, and by group every state
/// with its units in service, a de-selected state marked "not evaluated"
/// with its reason, and the Real Power of every unit, an entered one
/// marked as the user's with its reference.
fn operating_configurations(source: &Source) -> ReportSection {
    let configurations = &source.evaluation.configurations;
    let mut blocks = Vec::new();
    for entry in entries_of(source, &[BasisKind::OperatingConfigurations]) {
        fields(&mut blocks, entry_rows(source, entry));
    }
    table(
        &mut blocks,
        t::UNIT_DEPENDENCES,
        t::DEPENDENCE_COLUMNS,
        (configurations.dependences.iter())
            .map(|dependence| {
                vec![
                    source.reference_name(&dependence.unit),
                    source.reference_names(&dependence.runs_only_with),
                ]
            })
            .collect(),
    );
    for group in &configurations.groups {
        states_of_a_group(source, group, &mut blocks);
    }
    section(
        t::ID_OPERATING_CONFIGURATIONS,
        ReportSectionKind::Basis,
        t::OPERATING_CONFIGURATIONS,
        None,
        blocks,
    )
}

/// The states of one group of units and the Real Power of its units in
/// each (architecture 7, item 16).
fn states_of_a_group(source: &Source, group: &ConfigurationGroup, blocks: &mut Vec<ReportBlock>) {
    let units = source.reference_names(&group.units);
    table(
        blocks,
        t::states_of_the_group(&units),
        t::STATE_COLUMNS,
        (group.states.iter())
            .map(|state| {
                vec![
                    state.name.clone(),
                    source.reference_names(&state.in_service),
                    mark(!state.evaluated, t::NOT_EVALUATED),
                    state.reason.clone(),
                ]
            })
            .collect(),
    );
    table(
        blocks,
        t::real_power_in_the_group(&units),
        t::STATE_REAL_POWER_COLUMNS,
        (group.states.iter())
            .flat_map(|state| {
                state.real_power.iter().map(|real_power| {
                    vec![
                        state.name.clone(),
                        source.reference_name(&real_power.unit),
                        quantity(&real_power.mw),
                        mark(real_power.entered, t::ENTERED_BY_THE_USER),
                        real_power.reference.clone(),
                    ]
                })
            })
            .collect(),
    );
}

/// Group 3, assumptions of the software that were applied: the entries
/// that extend Table 1 first, each with the mark, then the others.
fn assumptions_of_the_software(source: &Source) -> ReportSection {
    let entries = entries_of(source, &[BasisKind::SoftwareAssumption]);
    let mut blocks = Vec::new();
    for extends in [true, false] {
        for entry in (entries.iter()).filter(|entry| entry.extends_table1 == extends) {
            fields(&mut blocks, entry_rows(source, entry));
        }
    }
    section(
        t::ID_ASSUMPTIONS_OF_THE_SOFTWARE,
        ReportSectionKind::Assumptions,
        t::ASSUMPTIONS_OF_THE_SOFTWARE,
        None,
        blocks,
    )
}

/// Group 4, selections made through inputs: each with its statement, the
/// nodes or elements with the entered values (`state`), the references
/// and the user's wording.
fn selections_through_inputs(source: &Source) -> ReportSection {
    let mut blocks = Vec::new();
    for entry in entries_of(source, &[BasisKind::InputSelection]) {
        fields(&mut blocks, entry_rows(source, entry));
    }
    section(
        t::ID_SELECTIONS_THROUGH_INPUTS,
        ReportSectionKind::Basis,
        t::SELECTIONS_THROUGH_INPUTS,
        None,
        blocks,
    )
}

/// Group 5, assumptions of the user: each with title, statement, what it
/// applies to, reference, author and date; an incomplete one with the
/// mark.
fn assumptions_of_the_user(source: &Source) -> ReportSection {
    let mut blocks = Vec::new();
    for entry in entries_of(source, &[BasisKind::UserAssumption]) {
        fields(&mut blocks, entry_rows(source, entry));
    }
    section(
        t::ID_ASSUMPTIONS_OF_THE_USER,
        ReportSectionKind::Assumptions,
        t::ASSUMPTIONS_OF_THE_USER,
        None,
        blocks,
    )
}

/// Group 6, determinations per element: the elected option; the override
/// with its kind, reason, reference, author and date, what the tool
/// determined without it and the notice on an override; the exclusion
/// claim.
fn determinations_per_element(source: &Source) -> ReportSection {
    let kinds = [
        BasisKind::ElectedOption,
        BasisKind::ElementOverride,
        BasisKind::Exclusion,
    ];
    let mut blocks = Vec::new();
    for entry in entries_of(source, &kinds) {
        let mut rows = entry_rows(source, entry);
        if entry.kind != BasisKind::ElementOverride {
            fields(&mut blocks, rows);
            continue;
        }
        // The override of an entry is that of the element that names the
        // entry (architecture 22, rule 9).
        let overrides: Vec<&OverrideResult> = (source.evaluation.elements.iter())
            .filter(|element| element.basis.contains(&entry.key))
            .filter_map(|element| element.override_result.as_ref())
            .collect();
        for over in &overrides {
            without_the_override(source, &over.without_override, &mut rows);
        }
        fields(&mut blocks, rows);
        if !overrides.is_empty() {
            notice(
                &mut blocks,
                Severity::Warning,
                &source.catalog.override_notice,
            );
        }
    }
    section(
        t::ID_DETERMINATIONS,
        ReportSectionKind::Basis,
        t::DETERMINATIONS_PER_ELEMENT,
        None,
        blocks,
    )
}

/// The outcome of the run without the override (architecture 16.1, note
/// 1): status with option and margin, the code, the application, the "not
/// supported" reasons and the Errors of that run.
fn without_the_override(source: &Source, without: &WithoutOverride, rows: &mut Vec<ReportField>) {
    field(
        rows,
        t::DETERMINED_BY_THE_TOOL,
        determined_by_the_tool(without),
    );
    field(
        rows,
        t::STATUS_CODE_OF_THE_TOOL,
        without.status_code.as_str(),
    );
    field(
        rows,
        t::APPLICATION_OF_THE_TOOL,
        without
            .application
            .as_ref()
            .map(t::name_of)
            .unwrap_or_default(),
    );
    field(
        rows,
        t::NOT_SUPPORTED_FOR_THE_TOOL,
        list((without.not_supported.iter()).map(|code| source.not_supported_title(*code))),
    );
    field(
        rows,
        t::ERRORS_OF_THE_TOOL,
        list(without.errors.iter().map(|code| code.as_str().to_string())),
    );
}

/// Group 7, elements not supported: each reason with its message and the
/// equipment concerned, and how it was resolved (architecture 16.3). The
/// feature-request sentence is no part of the report.
fn elements_not_supported(source: &Source) -> ReportSection {
    let mut blocks = Vec::new();
    for element in &source.evaluation.elements {
        for reason in &element.not_supported {
            let mut rows = Vec::new();
            field(
                &mut rows,
                t::ELEMENT,
                t::element_title(&element.device_name, &element.element_label),
            );
            field(
                &mut rows,
                t::REASON,
                source.not_supported_title(reason.code),
            );
            field(&mut rows, t::MESSAGE, &reason.text);
            field(
                &mut rows,
                t::EQUIPMENT_CONCERNED,
                source.node_names(&reason.related),
            );
            field(&mut rows, t::RESOLVED, resolved(element, reason));
            fields(&mut blocks, rows);
        }
    }
    section(
        t::ID_NOT_SUPPORTED,
        ReportSectionKind::NotSupported,
        t::ELEMENTS_NOT_SUPPORTED,
        None,
        blocks,
    )
}

/// How a "not supported" reason was resolved (architecture 21.1, group 7):
/// lifted by an override, answered by an own evaluation, or open.
fn resolved(element: &ElementResult, reason: &NotSupportedReason) -> &'static str {
    if reason.lifted {
        t::LIFTED_BY_AN_OVERRIDE
    } else if element.status == Status::EntityEvaluated {
        t::ANSWERED_BY_AN_OWN_EVALUATION
    } else {
        t::OPEN
    }
}

/// Group 8, stale and orphan notes: the notes written for another state
/// of their entry, each with what it was written for and the present
/// state of the entry, and the notes whose entry is not in the record, as
/// stored (architecture 22.4, rules 9 and 10).
fn stale_and_orphan_notes(source: &Source) -> ReportSection {
    let mut blocks = Vec::new();
    for entry in &source.evaluation.basis {
        let Some(note) = entry.note.as_ref().filter(|note| !note.current) else {
            continue;
        };
        let mut rows = Vec::new();
        field(&mut rows, t::ENTRY, &entry.title);
        field(&mut rows, t::USERS_WORDING, &note.text);
        field(&mut rows, t::WRITTEN_FOR, &note.written_for);
        field(&mut rows, t::PRESENT_STATE, &entry.state);
        field(&mut rows, t::AUTHOR_OF_THE_WORDING, &note.by);
        field(&mut rows, t::DATE_OF_THE_WORDING, &note.date);
        fields(&mut blocks, rows);
    }
    for note in &source.evaluation.orphan_notes {
        let mut rows = Vec::new();
        field(&mut rows, t::ENTRY_NO_LONGER_IN_EFFECT, &note.entry);
        field(&mut rows, t::USERS_WORDING, &note.text);
        field(&mut rows, t::WRITTEN_FOR, &note.written_for);
        field(&mut rows, t::AUTHOR_OF_THE_WORDING, &note.by);
        field(&mut rows, t::DATE_OF_THE_WORDING, &note.date);
        fields(&mut blocks, rows);
    }
    section(
        t::ID_STALE_AND_ORPHAN_NOTES,
        ReportSectionKind::Basis,
        t::STALE_AND_ORPHAN_NOTES,
        None,
        blocks,
    )
}

// ---------------------------------------------------------------------------
// Per element
// ---------------------------------------------------------------------------

/// One protective element in full (architecture 21.1, content table, "Per
/// element"), in the order of that row.
fn element_page(source: &Source, element: &ElementResult) -> ReportSection {
    let mut blocks = Vec::new();
    status_of_the_element(element, &mut blocks);
    location_and_application(source, element, &mut blocks);
    generation_behind(source, element, &mut blocks);
    inputs_with_provenance(element, &mut blocks);
    settings(element, &mut blocks);
    configurations_evaluated(source, element, &mut blocks);
    options(source, element, &mut blocks);
    plots(element, &mut blocks);
    determination_of_the_user(source, element, &mut blocks);
    basis_that_applies(source, element, &mut blocks);
    section(
        t::id_of_an_element(&element.element_id),
        ReportSectionKind::Element,
        t::element_title(&element.device_name, &element.element_label),
        Some(&element.element_id),
        blocks,
    )
}

/// The element and its status (architecture 21.1, status texts, rules 1
/// and 2): the status text, the mark "extends Table 1", what the tool
/// determines without an override, the code and the reason of the status,
/// and the option that governs.
fn status_of_the_element(element: &ElementResult, blocks: &mut Vec<ReportBlock>) {
    let over = element.override_result.as_ref();
    let mut rows = Vec::new();
    field(&mut rows, t::DEVICE, &element.device_name);
    field(&mut rows, t::DEVICE_KIND, t::name_of(&element.device_kind));
    field(&mut rows, t::ELEMENT, &element.element_label);
    field(&mut rows, t::ELEMENT_TYPE, &element.function_text);
    field(&mut rows, t::DIRECTION, t::name_of(&element.direction));
    field(&mut rows, t::SETTING_GROUP, &element.setting_group);
    field(&mut rows, t::STATUS, t::status_text(element.status, over));
    field(&mut rows, t::MARK, marks_of_the_element(element));
    if let Some(over) = over {
        field(
            &mut rows,
            t::DETERMINED_BY_THE_TOOL,
            determined_by_the_tool(&over.without_override),
        );
    }
    field(&mut rows, t::STATUS_CODE, element.status_code.as_str());
    field(&mut rows, t::REASON, &element.status_reason);
    field(
        &mut rows,
        t::GOVERNING_OPTION,
        element.governing_option.clone().unwrap_or_default(),
    );
    field(
        &mut rows,
        t::GOVERNING_BASIS,
        element
            .governing_basis
            .as_ref()
            .map(t::name_of)
            .unwrap_or_default(),
    );
    field(
        &mut rows,
        t::OPTIONS_MET,
        list(element.options_met.iter().cloned()),
    );
    field(
        &mut rows,
        t::ELECTED_OPTION,
        element.elected_option.clone().unwrap_or_default(),
    );
    fields(blocks, rows);
}

/// Location and application, with the row of the table of applications
/// that decided or the application set by the user (architecture 5 and
/// 6): the derivation as the engine describes it, the cut and its two
/// sides, the inputs with what is wired to them, and the transformers on
/// the path to the grid.
fn location_and_application(
    source: &Source,
    element: &ElementResult,
    blocks: &mut Vec<ReportBlock>,
) {
    if let Some(derivation) = &element.derivation {
        paragraph(blocks, &derivation.description);
    }
    let mut rows = Vec::new();
    field(
        &mut rows,
        t::APPLICATION,
        element
            .application
            .as_ref()
            .map(t::name_of)
            .unwrap_or_default(),
    );
    field(
        &mut rows,
        t::APPLICATION_SET_BY_THE_USER,
        (element.override_result.iter())
            .flat_map(|over| over.fields.iter())
            .find(|entered| entered.field == OverrideField::Application)
            .map(|entered| entered.entered.clone())
            .unwrap_or_default(),
    );
    // An element the engine did not locate has its application at most.
    let Some(derivation) = &element.derivation else {
        fields(blocks, rows);
        return;
    };
    field(
        &mut rows,
        t::APPLICATION_RULE,
        derivation
            .application_rule
            .map(|rule| t::whole(u32::from(rule)))
            .unwrap_or_default(),
    );
    field(
        &mut rows,
        t::LOCATION_CLASS,
        derivation
            .location_class
            .as_ref()
            .map(t::name_of)
            .unwrap_or_default(),
    );
    field(
        &mut rows,
        t::GENERATION_TYPE,
        derivation
            .generation_type
            .as_ref()
            .map(t::name_of)
            .unwrap_or_default(),
    );
    field(
        &mut rows,
        t::OUTCOME_OF_THE_CUT,
        derivation
            .split
            .as_ref()
            .map(t::name_of)
            .unwrap_or_default(),
    );
    field(
        &mut rows,
        t::DEVICES_OF_THE_CUT,
        source.node_names(&derivation.cut_device_ids),
    );
    field(
        &mut rows,
        t::RELAY_LOCATION,
        source.node_names(&derivation.relay_location_node_ids),
    );
    field(
        &mut rows,
        t::BEHIND_THE_ELEMENT,
        source.node_names(&derivation.behind_node_ids),
    );
    field(
        &mut rows,
        t::GRID_REACHED,
        source.node_names(&derivation.grid_node_ids),
    );
    field(
        &mut rows,
        t::UNITS_OF_THE_ZONE,
        source.node_names(&derivation.zone_unit_ids),
    );
    field(
        &mut rows,
        t::PATH_TO_THE_GRID,
        source.reference_names(&derivation.path_to_grid),
    );
    field(
        &mut rows,
        t::NOMINAL_VOLTAGE,
        quantity(&derivation.nominal_kv),
    );
    field(
        &mut rows,
        t::NOMINAL_VOLTAGE_READ_AT,
        (derivation.nominal_source.as_ref())
            .map(|node| source.reference_name(node))
            .unwrap_or_default(),
    );
    field(
        &mut rows,
        t::SIMULATION_LOCATION,
        derivation
            .simulation_location
            .as_ref()
            .map(t::name_of)
            .unwrap_or_default(),
    );
    fields(blocks, rows);
    table(
        blocks,
        t::CURRENT_INPUTS,
        t::INPUT_COLUMNS,
        (derivation.current_inputs.iter())
            .map(|input| input_row(source, input))
            .collect(),
    );
    table(
        blocks,
        t::VOLTAGE_INPUT,
        t::INPUT_COLUMNS,
        (derivation.voltage_input.iter())
            .map(|input| input_row(source, input))
            .collect(),
    );
    table(
        blocks,
        t::TRANSFORMERS_ON_THE_PATH,
        t::TRANSFORMER_COLUMNS,
        (derivation.transformers.iter())
            .map(|transformer| {
                vec![
                    transformer_name(source, transformer),
                    transformer
                        .role
                        .as_ref()
                        .map(t::name_of)
                        .unwrap_or_default(),
                    transformer.relay_side_port.clone(),
                    transformer.grid_side_port.clone(),
                    quantity(&transformer.relay_side_kv),
                    quantity(&transformer.grid_side_kv),
                    quantity(&transformer.ratio),
                    transformer.tap_basis.clone(),
                    mark(transformer.in_ratio_chain, t::IN_THE_RATIO_CHAIN),
                ]
            })
            .collect(),
    );
    for transformer in &derivation.transformers {
        let Some(impedance) = &transformer.impedance else {
            continue;
        };
        let mut rows = Vec::new();
        field(
            &mut rows,
            t::IMPEDANCE_OF,
            transformer_name(source, transformer),
        );
        field(&mut rows, t::IMPEDANCE_USED, &impedance.text);
        field(&mut rows, t::WINDING_PAIR, &impedance.pair);
        field(&mut rows, t::IMPEDANCE_BASE, &impedance.base_mva.text);
        field(&mut rows, t::RESISTANCE, &impedance.r_pu.text);
        field(&mut rows, t::REACTANCE, &impedance.x_pu.text);
        field(&mut rows, t::X_OVER_R, quantity(&impedance.x_over_r));
        field(
            &mut rows,
            t::IMPEDANCE_SOURCE,
            t::name_of(&impedance.source),
        );
        field(
            &mut rows,
            t::TYPICAL_CURVE_READ_AT,
            quantity(&impedance.lookup_mva),
        );
        field(
            &mut rows,
            t::MARK,
            mark(impedance.out_of_range, t::END_VALUE_OF_THE_CURVE_HELD),
        );
        fields(blocks, rows);
    }
    table(
        blocks,
        t::UNIT_AUXILIARY_TRANSFORMERS,
        t::UAT_COLUMNS,
        (element.uats.iter())
            .map(|uat| {
                vec![
                    source.reference_name(&uat.transformer),
                    quantity(&uat.max_mva),
                    quantity(&uat.rated_current),
                    source.reference_names(&uat.associated_units),
                    quantity(&uat.associated_mw),
                    quantity(&uat.measured_current),
                    quantity(&uat.measurement_mw),
                    t::name_of(&uat.measurement),
                ]
            })
            .collect(),
    );
}

/// The name a transformer on the path carries; that of the project where
/// it carries none.
fn transformer_name(source: &Source, transformer: &TransformerOnPath) -> String {
    if transformer.name.trim().is_empty() {
        source.node_name(&transformer.id)
    } else {
        transformer.name.clone()
    }
}

/// Generation behind the element, all units in service (architecture
/// 5.6): the sums and every unit and reactive device with its basis and
/// the reference of its capability.
fn generation_behind(source: &Source, element: &ElementResult, blocks: &mut Vec<ReportBlock>) {
    let Some(generation) = &element.generation else {
        return;
    };
    let mut rows = Vec::new();
    field(
        &mut rows,
        t::GENERATION_BEHIND,
        t::name_of(&generation.generation_type),
    );
    field(
        &mut rows,
        t::SYNCHRONOUS_REAL_POWER,
        quantity(&generation.sync_mw),
    );
    field(
        &mut rows,
        t::SYNCHRONOUS_NAMEPLATE_REAL_POWER,
        quantity(&generation.sync_nameplate_mw),
    );
    field(
        &mut rows,
        t::ASYNCHRONOUS_APPARENT_POWER,
        quantity(&generation.async_mva),
    );
    field(
        &mut rows,
        t::REACTIVE_DEVICES_RATING,
        quantity(&generation.reactive_device_mvar),
    );
    field(&mut rows, t::REACTIVE_DEVICES, reactive_devices(generation));
    fields(blocks, rows);
    table(
        blocks,
        t::SYNCHRONOUS_UNITS,
        t::SYNCHRONOUS_RATING_COLUMNS,
        (generation.synchronous.iter())
            .map(|unit| {
                vec![
                    unit_name(source, &unit.name, &unit.node_id),
                    quantity(&unit.nameplate_mva),
                    quantity(&unit.rated_pf),
                    quantity(&unit.rated_kv),
                    quantity(&unit.nameplate_mw),
                ]
            })
            .collect(),
    );
    table(
        blocks,
        t::SYNCHRONOUS_UNITS_BASIS,
        t::SYNCHRONOUS_BASIS_COLUMNS,
        (generation.synchronous.iter())
            .map(|unit| {
                vec![
                    unit_name(source, &unit.name, &unit.node_id),
                    quantity(&unit.reported_mw),
                    quantity(&unit.elected_mw),
                    quantity(&unit.mw_basis),
                    unit.capability_reference.clone(),
                    unit.capability_date.clone(),
                    mark(unit.has_simulation, t::FIELD_FORCING_RESULT_ENTERED),
                ]
            })
            .collect(),
    );
    table(
        blocks,
        t::ASYNCHRONOUS_RESOURCES,
        t::ASYNCHRONOUS_RATING_COLUMNS,
        (generation.asynchronous.iter())
            .map(|unit| {
                vec![
                    unit_name(source, &unit.name, &unit.node_id),
                    quantity(&unit.unit_mva),
                    unit.unit_count.map(t::whole).unwrap_or_default(),
                    quantity(&unit.rated_pf),
                    quantity(&unit.rated_kv),
                    quantity(&unit.nameplate_mva),
                ]
            })
            .collect(),
    );
    table(
        blocks,
        t::ASYNCHRONOUS_RESOURCES_BASIS,
        t::ASYNCHRONOUS_BASIS_COLUMNS,
        (generation.asynchronous.iter())
            .map(|unit| {
                vec![
                    unit_name(source, &unit.name, &unit.node_id),
                    quantity(&unit.reported_mva),
                    quantity(&unit.mva_basis),
                    unit.capability_reference.clone(),
                    unit.capability_date.clone(),
                    mark(unit.has_capability_curve, t::CAPABILITY_CURVE_ENTERED),
                ]
            })
            .collect(),
    );
    table(
        blocks,
        t::REACTIVE_DEVICES,
        t::REACTIVE_DEVICE_COLUMNS,
        (generation.reactive_devices.iter())
            .map(|device| {
                vec![
                    unit_name(source, &device.name, &device.node_id),
                    t::name_of(&device.kind),
                    quantity(&device.rated_mvar),
                ]
            })
            .collect(),
    );
}

/// Whether the reactive devices behind the element are part of the
/// criterion; nothing where there is none.
fn reactive_devices(generation: &GenerationBehind) -> &'static str {
    if generation.reactive_devices_included {
        t::PART_OF_THE_CRITERION
    } else if generation.reactive_devices.is_empty() {
        t::NOTHING
    } else {
        t::NOT_PART_OF_THE_CRITERION
    }
}

/// The name a unit carries; that of the project where it carries none.
fn unit_name(source: &Source, name: &str, id: &str) -> String {
    if name.trim().is_empty() {
        source.node_name(id)
    } else {
        name.to_string()
    }
}

/// Inputs with provenance: every value used, with the node it belongs to
/// and the reference entered with it. The Real Power values the user
/// entered are among them (architecture 21.1, rule 3 of the basis of the
/// study).
fn inputs_with_provenance(element: &ElementResult, blocks: &mut Vec<ReportBlock>) {
    table(
        blocks,
        t::INPUTS,
        t::INPUT_VALUE_COLUMNS,
        (element.inputs.iter())
            .map(|input| {
                vec![
                    input.name.clone(),
                    input.symbol.clone(),
                    input.value.text.clone(),
                    input.source_name.clone(),
                    input.reference.clone(),
                ]
            })
            .collect(),
    );
}

/// Settings as entered, at the relay and in primary quantities through
/// the installed and through the programmed ratios (architecture 11),
/// each with its conversion.
fn settings(element: &ElementResult, blocks: &mut Vec<ReportBlock>) {
    table(
        blocks,
        t::SETTINGS,
        t::SETTING_COLUMNS,
        (element.settings.iter())
            .map(|setting| {
                vec![
                    setting.quantity.clone(),
                    t::name_of(&setting.role),
                    setting.entered.clone(),
                    quantity(&setting.relay_secondary),
                    quantity(&setting.angle_deg),
                    quantity(&setting.actual_primary),
                    quantity(&setting.programmed_primary),
                    marks(&[
                        (setting.ct_mismatch, t::CT_RATIOS_DIFFER),
                        (setting.vt_mismatch, t::VT_RATIOS_DIFFER),
                    ]),
                ]
            })
            .collect(),
    );
    for setting in &element.settings {
        if !setting.steps.is_empty() {
            blocks.push(ReportBlock::Steps {
                caption: t::conversion_of(&setting.quantity),
                steps: setting.steps.clone(),
            });
        }
    }
}

/// The configurations evaluated for the element, each with the
/// combinations it also stands for (architecture 7, item 8).
fn configurations_evaluated(
    source: &Source,
    element: &ElementResult,
    blocks: &mut Vec<ReportBlock>,
) {
    table(
        blocks,
        t::CONFIGURATIONS_EVALUATED,
        t::CONFIGURATION_COLUMNS,
        (element.configurations.iter())
            .map(|configuration| {
                vec![
                    configuration.name.clone(),
                    source.reference_names(&configuration.in_service),
                ]
            })
            .collect(),
    );
    table(
        blocks,
        t::COMBINATIONS_ALSO_STOOD_FOR,
        t::ALSO_STANDS_FOR_COLUMNS,
        (element.configurations.iter())
            .flat_map(|configuration| {
                (configuration.also_stands_for.iter())
                    .map(|other| vec![configuration.name.clone(), other.name.clone()])
            })
            .collect(),
    );
}

/// Every option with every configuration, the governing one marked; the
/// rows of Table 1 that were applied; calculation steps; limit, setting
/// and margin.
fn options(source: &Source, element: &ElementResult, blocks: &mut Vec<ReportBlock>) {
    table(
        blocks,
        t::OPTIONS,
        t::OPTION_COLUMNS,
        (element.options.iter())
            .map(|option| {
                vec![
                    option.option.clone(),
                    t::whole(u32::from(option.precision_rank)),
                    t::name_of(&option.availability),
                    option.availability_reason.clone(),
                    marks(&[
                        (option.elected, t::ELECTED),
                        (option.governing, t::GOVERNING),
                        (option.entered_criterion, t::CRITERION_ENTERED_BY_THE_USER),
                    ]),
                    governing_configuration(option),
                    comparison(option.pass),
                    quantity(&option.margin_percent),
                ]
            })
            .collect(),
    );
    table(
        blocks,
        t::ROWS_OF_TABLE_1,
        t::TABLE_1_COLUMNS,
        table_1_rows(element.options.iter()),
    );
    for option in &element.options {
        option_in_full(source, element, option, blocks);
    }
}

/// The rows of Table 1 of these options, all four columns as the
/// evaluation holds them.
pub(crate) fn table_1_rows<'a>(
    options: impl Iterator<Item = &'a OptionResult>,
) -> Vec<Vec<String>> {
    options
        .flat_map(|option| {
            option.rows.iter().map(|row| {
                vec![
                    option.option.clone(),
                    row.option.clone(),
                    row.application_text.clone(),
                    row.relay_type_text.clone(),
                    row.bus_voltage_text.clone(),
                    row.setting_criteria_text.clone(),
                ]
            })
        })
        .collect()
}

/// The name of the configuration that governs an option: that of the
/// outcome marked `governing` (architecture 21.4, item 4).
pub(crate) fn governing_configuration(option: &OptionResult) -> String {
    (option.configurations.iter())
        .find(|outcome| outcome.governing)
        .map(|outcome| outcome.configuration_name.clone())
        .unwrap_or_default()
}

/// One option: voltage, load, limit, setting and margin of its governing
/// configuration, every configuration, and the calculation.
fn option_in_full(
    source: &Source,
    element: &ElementResult,
    option: &OptionResult,
    blocks: &mut Vec<ReportBlock>,
) {
    let mut rows = Vec::new();
    if let Some(voltage) = &option.voltage {
        field(&mut rows, t::VOLTAGE_BASIS, &voltage.text);
        field(&mut rows, t::VOLTAGE_KIND, t::name_of(&voltage.kind));
        field(&mut rows, t::VOLTAGE, quantity(&voltage.voltage_kv));
        field(&mut rows, t::VOLTAGE_PER_UNIT, quantity(&voltage.per_unit));
        field(&mut rows, t::NOMINAL_VOLTAGE, quantity(&voltage.nominal_kv));
        field(
            &mut rows,
            t::NOMINAL_VOLTAGE_SOURCE,
            voltage
                .nominal_source
                .as_ref()
                .map(t::name_of)
                .unwrap_or_default(),
        );
        field(
            &mut rows,
            t::NOMINAL_VOLTAGE_READ_AT,
            (voltage.nominal_source_node.as_ref())
                .map(|node| source.reference_name(node))
                .unwrap_or_default(),
        );
        field(
            &mut rows,
            t::RATIO_PRODUCT,
            quantity(&voltage.ratio_product),
        );
        field(
            &mut rows,
            t::TRANSFORMERS_OF_THE_RATIO,
            source.node_names(&voltage.ratio_transformer_ids),
        );
        field(
            &mut rows,
            t::VOLTAGE_METHOD,
            voltage.method.as_ref().map(t::name_of).unwrap_or_default(),
        );
        field(
            &mut rows,
            t::ITERATIONS,
            voltage.iterations.map(t::whole).unwrap_or_default(),
        );
        field(
            &mut rows,
            t::SIMULATION_REFERENCE,
            &voltage.simulation_reference,
        );
    }
    if let Some(load) = &option.load {
        field(&mut rows, t::REAL_POWER, &load.p_mw.text);
        field(&mut rows, t::REACTIVE_POWER, &load.q_mvar.text);
        field(&mut rows, t::APPARENT_POWER, &load.s_mva.text);
        field(&mut rows, t::LOAD_ANGLE, &load.angle_deg.text);
    }
    if let Some(limit) = &option.limit {
        field(&mut rows, t::REQUIREMENT, &limit.statement);
        field(&mut rows, t::LIMIT_KIND, t::name_of(&limit.kind));
        field(&mut rows, t::LIMIT_PRIMARY, quantity(&limit.primary));
        field(&mut rows, t::LIMIT_AT_THE_RELAY, quantity(&limit.secondary));
        field(&mut rows, t::BOUND_ON_THE_SETTING, &limit.in_setting_unit);
        field(
            &mut rows,
            t::LIMIT_LOAD_ANGLE,
            quantity(&limit.load_angle_deg),
        );
        field(
            &mut rows,
            t::LARGEST_REACH_AT_THE_TORQUE_ANGLE,
            quantity(&limit.max_reach_at_mta),
        );
    }
    field(
        &mut rows,
        t::SETTING_COMPARED,
        (option.compared_setting.as_ref())
            .map(|id| {
                (element.settings.iter())
                    .find(|setting| &setting.id == id)
                    .map(|setting| setting.quantity.clone())
                    .unwrap_or_else(|| id.clone())
            })
            .unwrap_or_default(),
    );
    if let Some(restraint) = &option.restraint {
        restraint_rows(restraint, &mut rows);
    }
    if let Some(characteristic) = &option.characteristic {
        characteristic_rows(characteristic, &mut rows);
    }
    field(
        &mut rows,
        t::BASIS_ENTRIES_APPLIED,
        (option.basis.iter())
            .map(|key| source.entry_title(key))
            .collect::<Vec<_>>()
            .join(t::LIST_OF_TITLES),
    );
    for note in &option.notes {
        field(&mut rows, t::NOTE, note);
    }
    if !rows.is_empty() {
        rows.insert(
            0,
            ReportField {
                label: t::OPTION.to_string(),
                value: option.option.clone(),
            },
        );
    }
    fields(blocks, rows);
    if let Some(characteristic) = &option.characteristic {
        table(
            blocks,
            t::of_the_option(&option.option, t::OPERATING_INTERVALS),
            t::INTERVAL_COLUMNS,
            (characteristic.operating_intervals.iter())
                .map(|interval| vec![interval.from.text.clone(), interval.to.text.clone()])
                .collect(),
        );
    }
    configurations_of_an_option(source, option, blocks);
    if !option.steps.is_empty() {
        blocks.push(ReportBlock::Steps {
            caption: t::of_the_option(&option.option, t::CALCULATION),
            steps: option.steps.clone(),
        });
    }
}

/// The two comparisons of a voltage-restrained element and which one
/// decides (architecture 13.1).
fn restraint_rows(restraint: &RestraintOutcome, rows: &mut Vec<ReportField>) {
    field(
        rows,
        t::DECIDING_COMPARISON,
        t::name_of(&restraint.deciding),
    );
    field(
        rows,
        t::FULL_RESTRAINT_VOLTAGE,
        quantity(&restraint.full_restraint_kv),
    );
    field(
        rows,
        t::RESTRAINT_VOLTAGE,
        quantity(&restraint.restraint_voltage_pu),
    );
    field(
        rows,
        t::RESTRAINT_MULTIPLIER,
        quantity(&restraint.restraint_multiplier),
    );
    field(
        rows,
        t::EFFECTIVE_PICKUP,
        quantity(&restraint.effective_pickup),
    );
    field(
        rows,
        t::AT_FULL_VOLTAGE,
        comparison(restraint.pass_at_full_voltage),
    );
    field(
        rows,
        t::MARGIN_AT_FULL_VOLTAGE,
        quantity(&restraint.margin_at_full_voltage),
    );
    field(
        rows,
        t::AT_THE_VOLTAGE_OF_THE_OPTION,
        comparison(restraint.pass_at_calculated_voltage),
    );
    field(
        rows,
        t::MARGIN_AT_THE_VOLTAGE_OF_THE_OPTION,
        quantity(&restraint.margin_at_calculated_voltage),
    );
}

/// The characteristic test of a distance element and the clearance test
/// of Option 5b (architecture 12.2 and 14.4).
fn characteristic_rows(characteristic: &CharacteristicOutcome, rows: &mut Vec<ReportField>) {
    field(rows, t::CHARACTERISTIC_TEST, &characteristic.text);
    field(
        rows,
        t::REACH_AT_THE_LOAD_ANGLE,
        quantity(&characteristic.reach_at_load_angle),
    );
    field(
        rows,
        t::ORIENTATION,
        characteristic
            .orientation
            .as_ref()
            .map(t::name_of)
            .unwrap_or_default(),
    );
    field(
        rows,
        t::CLEARANCE,
        quantity(&characteristic.clearance_percent),
    );
    field(
        rows,
        t::LIMITING_TIME,
        quantity(&characteristic.limiting_time_s),
    );
    field(
        rows,
        t::LIMITING_CURRENT,
        quantity(&characteristic.limiting_current),
    );
    field(
        rows,
        t::CAPABILITY_ARITHMETIC_SUM,
        quantity(&characteristic.capability_arithmetic),
    );
    field(
        rows,
        t::CAPABILITY_VECTOR_SUM,
        quantity(&characteristic.capability_vector),
    );
}

/// An option under every configuration evaluated (owner decision D2): the
/// outcome with the governing one marked, the units in service, load and
/// voltage, the flows of a calculated voltage and the restraint outcome.
fn configurations_of_an_option(
    source: &Source,
    option: &OptionResult,
    blocks: &mut Vec<ReportBlock>,
) {
    let outcomes = &option.configurations;
    table(
        blocks,
        t::of_the_option(&option.option, t::OUTCOME_BY_CONFIGURATION),
        t::OUTCOME_COLUMNS,
        (outcomes.iter())
            .map(|outcome| {
                vec![
                    outcome.configuration_name.clone(),
                    quantity(&outcome.limit),
                    comparison(outcome.pass),
                    quantity(&outcome.margin_percent),
                    marks(&[
                        (outcome.governing, t::GOVERNING),
                        (!outcome.calculated, t::NOT_CALCULATED),
                    ]),
                    outcome.note.clone(),
                ]
            })
            .collect(),
    );
    table(
        blocks,
        t::of_the_option(&option.option, t::UNITS_BY_CONFIGURATION),
        t::UNITS_IN_SERVICE_COLUMNS,
        (outcomes.iter())
            .map(|outcome| {
                vec![
                    outcome.configuration_name.clone(),
                    source.node_names(&outcome.in_service_behind),
                    source.node_names(&outcome.in_service_through_transformer),
                ]
            })
            .collect(),
    );
    table(
        blocks,
        t::of_the_option(&option.option, t::LOAD_BY_CONFIGURATION),
        t::LOAD_COLUMNS,
        (outcomes.iter())
            .filter(|outcome| {
                outcome.load.is_some()
                    || outcome.voltage_kv.is_some()
                    || outcome.voltage_pu.is_some()
            })
            .map(|outcome| {
                let load = outcome.load.as_ref();
                vec![
                    outcome.configuration_name.clone(),
                    load.map(|load| load.p_mw.text.clone()).unwrap_or_default(),
                    load.map(|load| load.q_mvar.text.clone())
                        .unwrap_or_default(),
                    load.map(|load| load.s_mva.text.clone()).unwrap_or_default(),
                    load.map(|load| load.angle_deg.text.clone())
                        .unwrap_or_default(),
                    quantity(&outcome.voltage_kv),
                    quantity(&outcome.voltage_pu),
                ]
            })
            .collect(),
    );
    table(
        blocks,
        t::of_the_option(&option.option, t::FLOWS_BY_CONFIGURATION),
        t::FLOW_COLUMNS,
        (outcomes.iter())
            .flat_map(|outcome| {
                outcome.transformer_flows.iter().map(|flow| {
                    vec![
                        outcome.configuration_name.clone(),
                        source.reference_name(&flow.transformer),
                        flow.mw.text.clone(),
                        flow.mvar.text.clone(),
                    ]
                })
            })
            .collect(),
    );
    let restraints = || {
        (outcomes.iter()).filter_map(|outcome| {
            (outcome.restraint.as_ref()).map(|restraint| (&outcome.configuration_name, restraint))
        })
    };
    table(
        blocks,
        t::of_the_option(&option.option, t::RESTRAINT_BY_CONFIGURATION),
        t::RESTRAINT_COLUMNS,
        restraints()
            .map(|(name, restraint)| {
                vec![
                    name.clone(),
                    t::name_of(&restraint.deciding),
                    quantity(&restraint.full_restraint_kv),
                    quantity(&restraint.restraint_voltage_pu),
                    quantity(&restraint.restraint_multiplier),
                    quantity(&restraint.effective_pickup),
                ]
            })
            .collect(),
    );
    table(
        blocks,
        t::of_the_option(&option.option, t::RESTRAINT_COMPARISONS),
        t::RESTRAINT_COMPARISON_COLUMNS,
        restraints()
            .map(|(name, restraint)| {
                vec![
                    name.clone(),
                    comparison(restraint.pass_at_full_voltage),
                    quantity(&restraint.margin_at_full_voltage),
                    comparison(restraint.pass_at_calculated_voltage),
                    quantity(&restraint.margin_at_calculated_voltage),
                ]
            })
            .collect(),
    );
}

/// Plots: the data of the evaluation, as the interface draws them
/// (architecture 17.5).
pub(crate) fn plots(element: &ElementResult, blocks: &mut Vec<ReportBlock>) {
    if let Some(plot) = &element.rx_plot {
        blocks.push(ReportBlock::RxPlot {
            caption: t::RX_DIAGRAM.to_string(),
            plot: plot.clone(),
        });
    }
    if let Some(plot) = &element.tcc_plot {
        blocks.push(ReportBlock::TccPlot {
            caption: t::TIME_CURRENT_DIAGRAM.to_string(),
            plot: plot.clone(),
        });
    }
}

/// The override beside what the tool determined without it (architecture
/// 21.1, status texts, rule 3): the two columns with one row for each
/// entered field, then kind, reason, reference, author and date, and the
/// notice on an override. An election has none.
fn determination_of_the_user(
    source: &Source,
    element: &ElementResult,
    blocks: &mut Vec<ReportBlock>,
) {
    let Some(over) = &element.override_result else {
        return;
    };
    table(
        blocks,
        t::DETERMINATION_OF_THE_USER,
        t::OVERRIDE_COLUMNS,
        (over.fields.iter())
            .map(|entered| {
                vec![
                    t::name_of(&entered.field),
                    entered.determined.clone().unwrap_or_default(),
                    entered.entered.clone(),
                    quantity(&entered.ratio),
                ]
            })
            .collect(),
    );
    let mut rows = Vec::new();
    field(&mut rows, t::KIND_OF_THE_OVERRIDE, t::name_of(&over.kind));
    field(
        &mut rows,
        t::STATEMENT_OF_THE_USER,
        over.statement_type
            .as_ref()
            .map(t::name_of)
            .unwrap_or_default(),
    );
    field(
        &mut rows,
        t::MARK,
        mark(over.self_contained, t::ENTERS_EVERY_QUANTITY),
    );
    field(&mut rows, t::REASON_OF_THE_OVERRIDE, &over.reason);
    field(&mut rows, t::REFERENCE, &over.reference);
    field(&mut rows, t::AUTHOR, &over.by);
    field(&mut rows, t::DATE, &over.date);
    fields(blocks, rows);
    notice(blocks, Severity::Warning, &source.catalog.override_notice);
}

/// The basis entries that apply (architecture 21.1, rule 3 of the basis
/// of the study): the title of each, the statement in full of every entry
/// that extends Table 1, and the statement of the entry `configurations`
/// where the user selected what is in effect.
fn basis_that_applies(source: &Source, element: &ElementResult, blocks: &mut Vec<ReportBlock>) {
    table(
        blocks,
        t::BASIS_ENTRIES_THAT_APPLY,
        t::BASIS_COLUMNS,
        (element.basis.iter())
            .map(|key| match source.entry(key) {
                Some(entry) => vec![
                    source.entry_title(key),
                    mark(entry.extends_table1, t::EXTENDS_TABLE_1),
                    if printed_in_full(entry) {
                        entry.statement.clone()
                    } else {
                        String::new()
                    },
                ],
                None => vec![key.clone(), String::new(), String::new()],
            })
            .collect(),
    );
}

/// Whether the statement of an entry is printed in full with an element
/// it applies to: an entry that extends Table 1, and the entry
/// `configurations` where it is marked as selected by the user
/// (architecture 21.1, rule 3 of the basis of the study; 21.4, item 4).
pub(crate) fn printed_in_full(entry: &BasisEntry) -> bool {
    entry.extends_table1
        || (entry.kind == BasisKind::OperatingConfigurations
            && entry.source == BasisSource::UserSelected)
}

// ---------------------------------------------------------------------------
// Exclusions, diagnostics and missing inputs
// ---------------------------------------------------------------------------

/// Exclusions (architecture 21.1, content table; 15): for every claim the
/// text of the exclusion, the justification, the evidence and what the
/// engine checked, and "claimed, not verified by the tool" where the
/// engine could not check it.
fn exclusions(source: &Source) -> ReportSection {
    let mut blocks = Vec::new();
    for element in &source.evaluation.elements {
        let Some(exclusion) = &element.exclusion else {
            continue;
        };
        exclusion_claim(source, element, exclusion, &mut blocks);
    }
    section(
        t::ID_EXCLUSIONS,
        ReportSectionKind::Exclusions,
        t::EXCLUSIONS,
        None,
        blocks,
    )
}

fn exclusion_claim(
    source: &Source,
    element: &ElementResult,
    exclusion: &ExclusionResult,
    blocks: &mut Vec<ReportBlock>,
) {
    let mut rows = Vec::new();
    field(
        &mut rows,
        t::ELEMENT,
        t::element_title(&element.device_name, &element.element_label),
    );
    field(
        &mut rows,
        t::STATUS,
        t::status_text(element.status, element.override_result.as_ref()),
    );
    field(
        &mut rows,
        t::EXCLUSION,
        t::whole(u32::from(exclusion.number)),
    );
    field(&mut rows, t::TEXT_OF_THE_EXCLUSION, &exclusion.text);
    field(&mut rows, t::JUSTIFICATION, &exclusion.justification);
    field(&mut rows, t::EVIDENCE, &exclusion.evidence_reference);
    if exclusion.check != ExclusionCheck::NotCheckable {
        field(&mut rows, t::CHECK, t::name_of(&exclusion.check));
    }
    field(&mut rows, t::WHAT_WAS_CHECKED, &exclusion.check_detail);
    if let Some(supervised) = &exclusion.supervised_element {
        field(
            &mut rows,
            t::SUPERVISED_ELEMENT,
            if supervised.at.is_some() {
                t::element_title(&supervised.device_name, &supervised.element_label)
            } else {
                supervised.element_id.clone()
            },
        );
        field(
            &mut rows,
            t::STATUS_OF_THE_SUPERVISED_ELEMENT,
            match (source.element(&supervised.element_id), supervised.status) {
                (Some(named), Some(_)) => {
                    t::status_text(named.status, named.override_result.as_ref())
                }
                (None, Some(status)) => t::status_text(status, None),
                (_, None) => t::NOTHING,
            },
        );
    }
    fields(blocks, rows);
    if exclusion.check == ExclusionCheck::NotCheckable {
        notice(blocks, Severity::Warning, t::CLAIMED_NOT_VERIFIED);
    }
}

/// A diagnostic: its code and its message, with its severity.
fn diagnostic(blocks: &mut Vec<ReportBlock>, diagnostic: &Diagnostic) {
    notice(
        blocks,
        diagnostic.severity,
        t::coded(diagnostic.code.as_str(), &diagnostic.message),
    );
}

/// Diagnostics that concern no element (architecture 17.3, item 2), in
/// the order of the evaluation.
fn diagnostics_of_the_study(source: &Source) -> ReportSection {
    let mut blocks = Vec::new();
    for entry in &source.evaluation.diagnostics {
        diagnostic(&mut blocks, entry);
    }
    section(
        t::ID_DIAGNOSTICS_OF_THE_STUDY,
        ReportSectionKind::Diagnostics,
        t::DIAGNOSTICS_OF_THE_STUDY,
        None,
        blocks,
    )
}

/// The diagnostics of every element, under the name of the element.
fn diagnostics_of_the_elements(source: &Source) -> ReportSection {
    let mut blocks = Vec::new();
    for element in &source.evaluation.elements {
        if element.diagnostics.is_empty() {
            continue;
        }
        paragraph(
            &mut blocks,
            t::element_title(&element.device_name, &element.element_label),
        );
        for entry in &element.diagnostics {
            diagnostic(&mut blocks, entry);
        }
    }
    section(
        t::ID_DIAGNOSTICS_OF_THE_ELEMENTS,
        ReportSectionKind::Diagnostics,
        t::DIAGNOSTICS_OF_THE_ELEMENTS,
        None,
        blocks,
    )
}

/// Missing inputs (architecture 17.3, item 1): those without which an
/// element has no verdict, then those that only keep further options
/// unavailable.
fn missing_inputs(source: &Source) -> ReportSection {
    let mut blocks = Vec::new();
    for (required, caption) in [
        (true, t::MISSING_FOR_A_VERDICT),
        (false, t::MISSING_FOR_FURTHER_OPTIONS),
    ] {
        table(
            &mut blocks,
            caption,
            t::MISSING_COLUMNS,
            (source.evaluation.elements.iter())
                .flat_map(|element| {
                    (element.missing.iter())
                        .filter(move |missing| missing.required == required)
                        .map(move |missing| missing_row(element, missing))
                })
                .collect(),
        );
    }
    section(
        t::ID_MISSING_INPUTS,
        ReportSectionKind::Diagnostics,
        t::MISSING_INPUTS,
        None,
        blocks,
    )
}

fn missing_row(element: &ElementResult, missing: &MissingInput) -> Vec<String> {
    vec![
        t::element_title(&element.device_name, &element.element_label),
        missing.node_name.clone(),
        missing.description.clone(),
        missing.expects.clone(),
        t::name_of(&missing.kind),
        list(missing.needed_by.iter().cloned()),
    ]
}
