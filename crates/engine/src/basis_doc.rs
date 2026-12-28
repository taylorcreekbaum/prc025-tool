//! Renders `docs/engineering-basis.md`: the register of the engineering
//! assumptions and compliance choices of the tool, as Markdown, from the
//! catalogue (architecture 22.6).
//!
//! Every text of an entry is the text of the catalogue, word for word: the
//! register of the software's assumptions, the compliance choices, the inputs
//! the record lists, the "not supported" reasons, the families of options,
//! the derived cells and the conditions of the diagnostics that are quoted.
//! This module holds the framing only: the introduction, the leads of the
//! parts and the labels. A framing sentence says in plain words what the
//! architecture says (sections 1.1 to 1.3, 7, 9.2, 16.3, 16.4, 17.2, 21 and
//! 22); the texts of the interface and of the report that it quotes are held
//! against the architecture by a test.
//!
//! The document is written for a reader who has not seen the source: no
//! code font, no field path, no name of the code.
//!
//! A test compares the file with the rendering. To write the file anew:
//! `PRC025_UPDATE_DOCS=1 cargo test -p prc025-engine engineering_basis`.

use crate::calc::xfmr::TYPICAL_XR_CURVE;
use crate::catalog::{
    catalog, Assumption, AssumptionEffect, AssumptionOrigin, AssumptionTopic, BasisOrigin, Catalog,
    ChoiceId, ChoiceInfo, ChoiceOption, DiagnosticCode, NotSupportedCode, OptionFamily,
};
use crate::model::Application;
use crate::result::FunctionCode;

/// The title of the document.
pub(crate) const TITLE: &str =
    "PRC-025 Loadability Studio: engineering assumptions and compliance choices";

/// The first line after the title: that the file is generated, and where
/// the reader finds how. The command itself is in architecture 22.6 and in
/// the comment at the head of this module: it is a name of the code, and the
/// document holds none.
pub(crate) const GENERATED: &str = "This file is generated from the catalogue of the engine. Do not edit it by hand. The design rules, section 22.6, say how it is written anew. They are the file docs/architecture.md in the repository of the tool.";

/// The eight parts: the title of each and what the introduction says of it.
pub(crate) const PARTS: [(&str, &str); 8] = [
    (
        "What this document is and how to read it",
        "the words, the kinds of basis and the marks that the other parts use",
    ),
    (
        "Compliance choices",
        "the points that the standard leaves open and that the user decides for the whole study",
    ),
    (
        "Assumptions of the software",
        "every assumption and method of the tool, by topic",
    ),
    (
        "What is recorded from the inputs",
        "the inputs that the report lists as selections of the user",
    ),
    (
        "What the tool does not evaluate",
        "the arrangements outside the scope of the tool, and what the user can do then",
    ),
    (
        "The override of the user",
        "how the user replaces what the tool determines for an element",
    ),
    (
        "Assumptions and notes of the user",
        "what the user adds in their own words, and where it is printed",
    ),
    (
        "Confirmation and recommendations",
        "what the user confirms before a report is issued, and the separate document with the limits for settings that are not compliant",
    ),
];

/// The arrangements that the tool evaluates without an override, by the
/// names of the table of architecture 1.3.
pub(crate) const ARRANGEMENTS: [&str; 8] = [
    "One synchronous unit, GSU, generator tie line",
    "1x1 combined cycle, shared generator bus",
    "1x1 combined cycle, separate GSUs",
    "Several units, common high-voltage bus",
    "Several units, separate interconnections",
    "2x1 combined cycle",
    "Asynchronous plant",
    "Hybrid plant",
];

/// The four statements that the standard knows for an element that is not
/// subject to it, by the words of the table of architecture 16.4.
pub(crate) const STATEMENTS: [&str; 4] = [
    "The element is not load-responsive.",
    "The relay is on a Transmission line that is not used exclusively to export energy from the plant.",
    "A UAT relay whose operation does not trip the generator.",
    "The supervisory element of a communication-assisted scheme that cannot trip for loss of communications.",
];

/// The eight groups of the part "Basis of the study" of the report, in the
/// order of architecture 21.1.
pub(crate) const REPORT_GROUPS: [&str; 8] = [
    "Compliance choices",
    "Operating configurations",
    "Assumptions of the software that were applied",
    "Selections made through inputs",
    "Assumptions of the user",
    "Determinations per element",
    "Elements not supported",
    "Stale and orphan notes",
];

/// The document `docs/engineering-basis.md`, as Markdown.
pub fn engineering_basis_markdown() -> String {
    render(&catalog())
}

/// The document for a catalogue. The file is the rendering of the catalogue
/// of the build; a test renders a catalogue with an empty sentence of the
/// request for support as well (architecture 16.3: an empty contact gives an
/// empty sentence, and nothing is shown).
pub(crate) fn render(catalog: &Catalog) -> String {
    let mut doc = Doc::default();
    doc.heading(1, TITLE);
    doc.para(GENERATED);
    introduction(&mut doc, catalog);
    choices_part(&mut doc, catalog);
    register_part(&mut doc, catalog);
    inputs_part(&mut doc, catalog);
    not_evaluated_part(&mut doc, catalog);
    override_part(&mut doc, catalog);
    user_part(&mut doc, catalog);
    confirmation_part(&mut doc, catalog);
    doc.finish()
}

// ---------------------------------------------------------------------------
// Labels
// ---------------------------------------------------------------------------

/// The origin as the interface and the report show it (architecture 22):
/// the three origins of what the software states, and the choice of the
/// user.
pub(crate) fn origin_label(origin: BasisOrigin) -> &'static str {
    match origin {
        BasisOrigin::StandardText => "text of the standard",
        BasisOrigin::StandardWorkedExample => "worked example",
        BasisOrigin::EngineeringJudgement => "engineering judgement",
        BasisOrigin::UserChoice => "choice of the user",
    }
}

/// The four kinds of basis, in the order of part 1, each with what it marks.
pub(crate) const KINDS_OF_BASIS: [(BasisOrigin, &str); 4] = [
    (
        BasisOrigin::StandardText,
        "marks a rule that the requirement, Attachment 1 or Table 1 of PRC-025-2 states.",
    ),
    (
        BasisOrigin::StandardWorkedExample,
        "marks a convention taken from the worked examples of the standard, the example calculations of its Application Guidelines.",
    ),
    (
        BasisOrigin::EngineeringJudgement,
        "marks a rule chosen for the tool where the requirement, Attachment 1 and Table 1 are silent or do not decide the point. A passage of the Application Guidelines that is no example calculation does not change this kind: the reference cites it.",
    ),
    (
        BasisOrigin::UserChoice,
        "marks what the user selected or entered in the study.",
    ),
];

/// A label with its first letter as a capital, as it starts a sentence.
fn capitalised(label: &str) -> String {
    let mut letters = label.chars();
    match letters.next() {
        Some(first) => first.to_ascii_uppercase().to_string() + letters.as_str(),
        None => String::new(),
    }
}

/// The effect in words.
pub(crate) fn effect_label(effect: AssumptionEffect) -> &'static str {
    match effect {
        AssumptionEffect::Conservative => "conservative",
        AssumptionEffect::Neutral => "neutral",
        AssumptionEffect::LessConservative => "less conservative",
    }
}

/// The relay type of an element type, by its device number or its trip unit
/// designation. The 67 has two element types.
fn relay_type(code: FunctionCode) -> &'static str {
    use FunctionCode as F;
    match code {
        F::Distance => "21",
        F::Instantaneous => "50",
        F::TimeOvercurrent => "51",
        F::DirectionalInstantaneous | F::DirectionalTimeOvercurrent => "67",
        F::VoltageRestrained => "51V-R",
        F::VoltageControlled => "51V-C",
        F::TripUnitLongTime => "L",
        F::TripUnitShortTime => "S",
        F::TripUnitInstantaneous => "I",
    }
}

/// The relay types of a list of element types, each once, in the order of
/// the list.
fn relay_types(codes: &[FunctionCode]) -> Vec<&'static str> {
    let mut names: Vec<&str> = Vec::new();
    for code in codes {
        let name = relay_type(*code);
        if !names.contains(&name) {
            names.push(name);
        }
    }
    names
}

/// The application in the words of Table 1.
pub(crate) fn application_label(application: Application) -> &'static str {
    use Application as A;
    match application {
        A::SyncGenerator => "Synchronous generating unit",
        A::AsyncGenerator => "Asynchronous generating unit",
        A::GsuSync => "Generator side of the GSU, synchronous generation",
        A::GsuAsync => "Generator side of the GSU, asynchronous generation only",
        A::GsuHybrid => "Generator side of the GSU, synchronous and asynchronous generation",
        A::Uat => "Unit auxiliary transformer (UAT)",
        A::InterconnectionSync => {
            "Elements that connect the GSU to the Transmission system, synchronous generation"
        }
        A::InterconnectionAsync => {
            "Elements that connect the GSU to the Transmission system, asynchronous generation only"
        }
        A::InterconnectionHybrid => {
            "Elements that connect the GSU to the Transmission system, synchronous and asynchronous generation"
        }
    }
}

/// Where the relays of an application are, as the end of a sentence.
fn location_phrase(application: Application) -> &'static str {
    use Application as A;
    match application {
        A::SyncGenerator | A::AsyncGenerator => "at a generating unit",
        A::GsuSync | A::GsuAsync | A::GsuHybrid => "on the generator side of the GSU",
        A::Uat => "at a UAT",
        A::InterconnectionSync | A::InterconnectionAsync | A::InterconnectionHybrid => {
            "on the Elements that connect the GSU to the Transmission system"
        }
    }
}

// ---------------------------------------------------------------------------
// Markdown
// ---------------------------------------------------------------------------

/// The document as it is written: blocks separated by one empty line, one
/// paragraph on one line.
#[derive(Default)]
struct Doc {
    out: String,
}

impl Doc {
    fn heading(&mut self, level: usize, text: &str) {
        self.out.push_str(&"#".repeat(level));
        self.out.push(' ');
        self.out.push_str(text);
        self.out.push_str("\n\n");
    }

    /// One paragraph.
    fn para(&mut self, text: &str) {
        self.out.push_str(text);
        self.out.push_str("\n\n");
    }

    /// A text of any length, as paragraphs of at most four sentences.
    fn text(&mut self, text: &str) {
        for paragraph in paragraphs(text) {
            self.para(&paragraph);
        }
    }

    /// A text of the catalogue that is quoted as a whole, set apart.
    fn quote(&mut self, text: &str) {
        self.out.push_str("> ");
        self.out.push_str(text);
        self.out.push_str("\n\n");
    }

    /// A short heading inside a block, in bold.
    fn lead(&mut self, text: &str) {
        self.out.push_str("**");
        self.out.push_str(text);
        self.out.push_str("**\n\n");
    }

    fn list<I, S>(&mut self, items: I)
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        for item in items {
            self.out.push_str("- ");
            self.out.push_str(item.as_ref());
            self.out.push('\n');
        }
        self.out.push('\n');
    }

    fn numbered<I, S>(&mut self, items: I)
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        for (index, item) in items.into_iter().enumerate() {
            self.out
                .push_str(&format!("{}. {}\n", index + 1, item.as_ref()));
        }
        self.out.push('\n');
    }

    /// A table of two columns.
    fn table<I>(&mut self, head: [&str; 2], rows: I)
    where
        I: IntoIterator<Item = [String; 2]>,
    {
        self.out
            .push_str(&format!("| {} | {} |\n| --- | --- |\n", head[0], head[1]));
        for [first, second] in rows {
            self.out.push_str(&format!("| {first} | {second} |\n"));
        }
        self.out.push('\n');
    }

    fn finish(self) -> String {
        let mut out = self.out;
        while out.ends_with("\n\n") {
            out.pop();
        }
        out
    }
}

/// The sentences of a text. A sentence ends at a full stop, a question mark
/// or an exclamation mark, with a closing quotation mark or bracket after it
/// where there is one, that is followed by a space and a capital letter or
/// an opening quotation mark.
pub(crate) fn sentences(text: &str) -> Vec<&str> {
    let bytes = text.as_bytes();
    let mut found = Vec::new();
    let mut start = 0;
    let mut index = 0;
    while index < bytes.len() {
        if matches!(bytes[index], b'.' | b'?' | b'!') {
            let mut end = index + 1;
            while end < bytes.len() && matches!(bytes[end], b'"' | b')') {
                end += 1;
            }
            let next_starts_a_sentence = bytes.get(end) == Some(&b' ')
                && bytes
                    .get(end + 1)
                    .is_some_and(|next| next.is_ascii_uppercase() || *next == b'"');
            if next_starts_a_sentence {
                found.push(&text[start..end]);
                start = end + 1;
                index = end;
            }
        }
        index += 1;
    }
    if start < text.len() {
        found.push(&text[start..]);
    }
    found
}

/// A text as paragraphs of at most four sentences, of even length.
pub(crate) fn paragraphs(text: &str) -> Vec<String> {
    const LONGEST: usize = 4;
    let all = sentences(text);
    let count = all.len().div_ceil(LONGEST).max(1);
    let (shortest, longer) = (all.len() / count, all.len() % count);
    let mut rest = all.as_slice();
    (0..count)
        .map(|index| {
            let (head, tail) = rest.split_at(shortest + usize::from(index < longer));
            rest = tail;
            head.join(" ")
        })
        .collect()
}

/// "a", "a and b", "a, b and c".
fn join_and<S: AsRef<str>>(items: &[S]) -> String {
    join_with(items, "and")
}

/// "a", "a or b", "a, b or c".
fn join_with<S: AsRef<str>>(items: &[S], word: &str) -> String {
    match items.split_last() {
        None => String::new(),
        Some((only, [])) => only.as_ref().to_string(),
        Some((last, first)) => {
            let first: Vec<&str> = first.iter().map(AsRef::as_ref).collect();
            format!("{} {word} {}", first.join(", "), last.as_ref())
        }
    }
}

/// "Option 3", "Options 3 and 6".
fn options_named<S: AsRef<str>>(ids: &[S]) -> String {
    let word = if ids.len() == 1 { "Option" } else { "Options" };
    format!("{word} {}", join_and(ids))
}

/// A small number in words, as it is written in running text.
fn in_words(number: usize) -> String {
    const WORDS: [&str; 13] = [
        "no", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten",
        "eleven", "twelve",
    ];
    WORDS
        .get(number)
        .map_or_else(|| number.to_string(), |word| word.to_string())
}

/// The running number of a register entry in part 3, counted from 1.
fn entry_number(catalog: &Catalog, id: &str) -> Option<usize> {
    (catalog.assumptions.iter())
        .position(|entry| entry.id == id)
        .map(|index| index + 1)
}

/// The condition of a diagnostic, as the catalogue words it.
fn diagnostic_text(catalog: &Catalog, code: DiagnosticCode) -> Option<&str> {
    (catalog.diagnostics.iter())
        .find(|diagnostic| diagnostic.code == code)
        .map(|diagnostic| diagnostic.when.as_str())
}

/// The option of a choice that the dialog marks as the more conservative.
fn more_conservative(choice: &ChoiceInfo) -> Option<&ChoiceOption> {
    (choice.options.iter()).find(|option| option.effect == AssumptionEffect::Conservative)
}

// ---------------------------------------------------------------------------
// Part 1: how to read the document
// ---------------------------------------------------------------------------

fn introduction(doc: &mut Doc, catalog: &Catalog) {
    doc.heading(2, &format!("1. {}", PARTS[0].0));
    doc.para("The tool evaluates the settings of load-responsive protective elements against PRC-025-2, Attachment 1, Table 1. The user chooses the compliance approach. The tool calculates it and documents it.");
    doc.para("This document is the register of what the tool assumes and of what it leaves to the user to choose. It is written for the user who prepares a study and for the auditor who reads it.");

    // The state of the build, while the calculation is not implemented: the
    // evaluation of an empty project then carries one diagnostic that says
    // so, and the document repeats it.
    let not_implemented = (crate::evaluate(&crate::new_project()).diagnostics.iter())
        .any(|diagnostic| diagnostic.code == DiagnosticCode::EngineNotImplemented);
    if not_implemented {
        if let Some(state) = diagnostic_text(catalog, DiagnosticCode::EngineNotImplemented) {
            doc.para(&format!(
                "State of this build: {state} This document states the rules that the calculation follows."
            ));
        }
    }

    doc.para(&format!(
        "The document has {} parts:",
        in_words(PARTS.len())
    ));
    doc.list(
        (PARTS.iter().enumerate())
            .map(|(index, (title, summary))| format!("Part {}, {title}: {summary}.", index + 1)),
    );

    doc.heading(3, "Words used");
    let applications = applications(catalog);
    let mut words = vec![
        "The tool is the calculation engine with its interface. The software means the same."
            .to_string(),
        "The user is the person who works with the tool. The tool does not assume that the user is an engineer.".to_string(),
    ];
    if let (Some(first), Some(last)) = (catalog.options.first(), catalog.options.last()) {
        words.push(format!(
            "Table 1 is Table 1 of PRC-025-2, Attachment 1. An option is a row of Table 1, from Option {} to Option {}.",
            first.id, last.id
        ));
    }
    words.extend([
        "An element is one protective element of a relay or of a trip unit.".to_string(),
        "A generating unit is a synchronous unit or an asynchronous resource of the diagram. One asynchronous resource symbol may stand for many identical units: one symbol for a feeder, or one for the whole plant.".to_string(),
        "The Real Power basis of a synchronous unit is the gross MW capability reported to the Transmission Planner, or the higher Real Power that the user elected in its place. The MVA basis of an asynchronous resource is the larger of its aggregate nameplate and the capability reported to the Transmission Planner.".to_string(),
        format!(
            "An application is the group of rows of Table 1 that is used for an element. Part 6 lists the {} applications.",
            in_words(applications.len())
        ),
        "The criterion is the Real Power and the Reactive Power of a row of Table 1, with the 115 %, 130 % or 150 % of the row included. The limit is the setting limit that follows from the criterion and the voltage: an impedance for a distance element, a current for an overcurrent element, and a voltage for the voltage control setting of a 51V-C under Options 3 and 6.".to_string(),
        "The relay location is the place of the current transformers of the element. Behind the element is the part of the plant that these current transformers separate from the Transmission system.".to_string(),
        "An operating configuration is a set of generating units that are in service together. The tool forms the operating configurations, and the user de-selects those that do not occur.".to_string(),
        "GSU is the generator step-up transformer, and UAT is the unit auxiliary transformer. CT is a current transformer, and VT is a voltage transformer.".to_string(),
        "Relay types are named by their device numbers: 21 phase distance, 50 and 51 phase overcurrent, 67 directional phase overcurrent, 51V-R voltage-restrained overcurrent and 51V-C voltage-controlled overcurrent. L, S and I are the long-time, short-time and instantaneous elements of a low-voltage trip unit.".to_string(),
    ]);
    doc.list(words);

    doc.heading(3, "The four kinds of basis");
    doc.para("Every assumption and every option of a compliance choice names its basis. There are four kinds:");
    doc.list(
        KINDS_OF_BASIS
            .iter()
            .map(|(origin, marks)| format!("\"{}\" {marks}", capitalised(origin_label(*origin)))),
    );
    let with_origin = |origin: AssumptionOrigin| {
        (catalog.assumptions.iter())
            .filter(|entry| entry.origin == origin)
            .count()
    };
    doc.para(&format!(
        "The first three are the basis of what the software states. The fourth is the basis of what the user selected or entered, and it appears in the report of a study. Count over the {} assumptions of part 3: {} {}, {} {}, {} {}.",
        catalog.assumptions.len(),
        with_origin(AssumptionOrigin::StandardText),
        origin_label(AssumptionOrigin::StandardText.into()),
        with_origin(AssumptionOrigin::StandardWorkedExample),
        origin_label(AssumptionOrigin::StandardWorkedExample.into()),
        with_origin(AssumptionOrigin::EngineeringJudgement),
        origin_label(AssumptionOrigin::EngineeringJudgement.into()),
    ));

    doc.heading(3, "The effect on the result");
    doc.para("Every assumption and every option of a compliance choice states its effect on the result. The effect is stated relative to the literal text of the standard. Where that text is silent, it is stated relative to the method of the worked example of the standard:");
    doc.list([
        "Conservative: the tool is stricter than the text or the example. It gives the more restrictive setting limit, or it withholds a pass.",
        "Neutral: the assumption has no effect on the setting limit. Neutral is also given where the standard has neither a text nor a worked example to compare with.",
        "Less conservative: the tool gives the less restrictive setting limit.",
    ]);
    let with_effect = |effect: AssumptionEffect| {
        (catalog.assumptions.iter())
            .filter(|entry| entry.effect == effect)
            .count()
    };
    doc.para(&format!(
        "Count over the {} assumptions of part 3: {} {}, {} {}, {} {}.",
        catalog.assumptions.len(),
        with_effect(AssumptionEffect::Conservative),
        effect_label(AssumptionEffect::Conservative),
        with_effect(AssumptionEffect::Neutral),
        effect_label(AssumptionEffect::Neutral),
        with_effect(AssumptionEffect::LessConservative),
        effect_label(AssumptionEffect::LessConservative),
    ));

    doc.heading(3, "The mark \"extends Table 1\"");
    doc.para("Attachment 1 states that Table 1 does not directly address every arrangement, for example multiple-winding transformers and multiple lines. Where the tool calculates beyond the literal rows of Table 1, the element receives its verdict and carries the mark \"extends Table 1\". No review step follows: the verdict stands, and the entry says on what it rests.");
    doc.para("An entry of this document extends Table 1 when, by the entry, the element is evaluated although no row of Table 1 is written for its relay type at its location or for its arrangement. These entries do:");
    let mut extending: Vec<String> = (catalog.assumptions.iter().enumerate())
        .filter(|(_, entry)| entry.extends_table1)
        .map(|(index, entry)| format!("Part 3, entry {}: {}", index + 1, entry.title))
        .collect();
    for (index, choice) in catalog.choices.iter().enumerate() {
        for option in choice.options.iter().filter(|option| option.extends_table1) {
            extending.push(format!(
                "Part 2, choice 2.{}, option \"{}\"",
                index + 1,
                option.label
            ));
        }
    }
    doc.list(extending);
    doc.para("An entry that only says how a quantity inside a written row is obtained is not marked. Examples are the ratio chain, the flow for the calculated voltage and the reactive devices added at 130 %. Its effect says in which direction it acts.");
    doc.para("The report shows the mark beside the status of the element, in the summary and on the page of the element. It also counts the verdicts that extend Table 1.");

    doc.heading(3, "References");
    doc.para("A reference names the passage of the standard first, where there is one. It then names the section of the design rules of the tool, in the form \"design rules, section 8.5\". The design rules are the file docs/architecture.md in the repository of the tool. A decision of the owner of the tool is cited in the form \"design decision D2\".");

    doc.heading(3, "Nothing changes silently");
    doc.para("Every choice, selection made through an input, override, exclusion and assumption in effect is part of every result and of the report. Each is marked as a default of the software or as selected by the user, with its basis. A value that is not entered is a missing input: no input has a silent default.");
    doc.para("An assumption of the software is changed where its line \"How to change\" points: by an input, a compliance choice, an operating configuration or an override. Its text is not edited. The user adds wording to it by a note, and the statement of the software is always printed with the note (part 7).");
    doc.para("The count of compliant elements holds only the verdicts that the tool determined itself. A result that rests on an override, a statement or an own evaluation is counted apart (part 6).");
    doc.para("This document lists every assumption of the software. The report of a study prints those that were applied to at least one element, with those elements.");
}

/// The applications, in the order of the table of the derived cells.
fn applications(catalog: &Catalog) -> Vec<Application> {
    let mut found: Vec<Application> = Vec::new();
    for cell in &catalog.derived_cells {
        if !found.contains(&cell.application) {
            found.push(cell.application);
        }
    }
    found
}

// ---------------------------------------------------------------------------
// Part 2: compliance choices
// ---------------------------------------------------------------------------

fn choices_part(doc: &mut Doc, catalog: &Catalog) {
    doc.heading(2, &format!("2. {}", PARTS[1].0));
    doc.para(&format!(
        "Where the standard leaves a point open and practice differs, the user chooses. There are {} compliance choices. Each holds for the whole study. None is selected for one element: the instrument for one element is the override (part 6).",
        in_words(catalog.choices.len())
    ));
    // The choices whose default is itself the more conservative option.
    let exceptions: Vec<String> = (catalog.choices.iter().enumerate())
        .filter(|(_, choice)| {
            more_conservative(choice).is_some_and(|option| option.id == choice.default_option)
        })
        .map(|(index, _)| format!("2.{}", index + 1))
        .collect();
    let exception = match exceptions.as_slice() {
        [] => String::new(),
        [one] => format!(" The exception is choice {one}: there the diagram allows one calculation only, and the other option is the flag \"not supported\"."),
        several => format!(" The exceptions are choices {}.", join_and(several)),
    };
    doc.para(&format!(
        "The default is the reading of the text of the standard or of its worked example. The stricter reading is the other option.{exception}"
    ));
    // The choice whose two readings both come from the Application
    // Guidelines: the example carries the default, the text the other option.
    if let Some(index) =
        (catalog.choices.iter()).position(|choice| choice.id == ChoiceId::CapabilitySum)
    {
        doc.para(&format!(
            "For choice 2.{} both readings come from the Application Guidelines of the standard. The default is the method of their example calculation. The stricter option is the literal reading of their text for Option 5b. The passage of the choice cites both.",
            index + 1
        ));
    }
    doc.para("A choice that the user has not entered takes its default, and the report marks it \"default of the software\". An entered choice, also one equal to the default, is marked \"selected by the user\". The dialog \"Compliance choices\" marks the option with the effect conservative as \"more conservative\".");
    if let Some(warning) = diagnostic_text(catalog, DiagnosticCode::ChoiceChangesOutcome) {
        doc.para("For two of the choices the tool calculates both readings, whichever is in effect. It raises a warning on the element in this case:");
        doc.quote(warning);
    }

    for (index, choice) in catalog.choices.iter().enumerate() {
        doc.heading(3, &format!("2.{} {}", index + 1, choice.question));
        doc.list([
            format!("Where the standard leaves it open: {}", choice.passage),
            format!(
                "Options of Table 1 that the choice acts on: {}.",
                join_and(&choice.affects)
            ),
        ]);
        let conservative = more_conservative(choice).map(|option| option.id.as_str());
        for (position, option) in choice.options.iter().enumerate() {
            let ordinal = ["First", "Second"]
                .get(position)
                .copied()
                .unwrap_or("Other");
            let mut marks: Vec<&str> = Vec::new();
            if option.id == choice.default_option {
                marks.push("the default");
            }
            if conservative == Some(option.id.as_str()) {
                marks.push("the more conservative option");
            }
            let marks = if marks.is_empty() {
                String::new()
            } else {
                format!(" ({})", join_and(&marks))
            };
            doc.lead(&format!("{ordinal} option: {}{marks}", option.label));
            doc.text(&option.statement);
            let mut lines = vec![
                format!("Basis: {}", origin_label(option.origin.into())),
                format!("Effect: {}", effect_label(option.effect)),
            ];
            if option.extends_table1 {
                lines.push("Mark: extends Table 1".to_string());
            }
            doc.list(lines);
        }
        let default = (choice.options.iter()).find(|option| option.id == choice.default_option);
        if let Some(default) = default {
            doc.lead("Why this is the default");
            doc.text(&format!(
                "The default is \"{}\". {}",
                default.label, choice.default_reason
            ));
        }
        doc.lead("What the more conservative option changes");
        doc.text(&choice.conservative_note);
    }
}

// ---------------------------------------------------------------------------
// Part 3: the register of the software's assumptions
// ---------------------------------------------------------------------------

fn register_part(doc: &mut Doc, catalog: &Catalog) {
    doc.heading(2, &format!("3. {}", PARTS[2].0));
    doc.para(&format!(
        "Every rule that the tool adds to the text of the standard, and every convention it takes from the worked examples, is an entry of this register. The register has {} entries in {} topics.",
        catalog.assumptions.len(),
        in_words(catalog.assumption_topics.len())
    ));
    doc.para("Each entry gives the assumption in full sentences, and then four lines:");
    doc.list([
        "Basis: one of the kinds of basis of part 1.",
        "Reference: the passage of the standard, where there is one, and where the design rules state the assumption.",
        "Effect: conservative, neutral or less conservative, as part 1 defines them.",
        "How to change: the input, the compliance choice or the override that changes the assumption. \"Fixed\" means that no input and no compliance choice changes it.",
    ]);
    doc.para("By an entry marked \"extends Table 1\" an element is evaluated although no row of Table 1 is written for it (part 1).");

    // The entries of each topic with their running numbers.
    let numbered: Vec<(usize, &Assumption)> = (catalog.assumptions.iter().enumerate())
        .map(|(index, entry)| (index + 1, entry))
        .collect();
    let topics: Vec<(String, Vec<(usize, &Assumption)>)> = (catalog.assumption_topics.iter())
        .enumerate()
        .map(|(index, topic)| {
            let entries: Vec<(usize, &Assumption)> = (numbered.iter())
                .filter(|(_, entry)| entry.topic == topic.id)
                .copied()
                .collect();
            (format!("3.{} {}", index + 1, topic.title), entries)
        })
        .collect();

    doc.lead("Topics");
    doc.list(topics.iter().map(
        |(heading, entries)| match (entries.first(), entries.last()) {
            (Some((first, _)), Some((last, _))) if first != last => {
                format!("{heading}: entries {first} to {last}")
            }
            (Some((only, _)), _) => format!("{heading}: entry {only}"),
            _ => format!("{heading}: no entry"),
        },
    ));

    for (heading, entries) in &topics {
        doc.heading(3, heading);
        let of_configurations = (entries.first())
            .is_some_and(|(_, entry)| entry.topic == AssumptionTopic::GenerationAndConfigurations);
        if of_configurations {
            configurations_entry(doc, catalog);
        }
        for (number, entry) in entries {
            let mark = if entry.extends_table1 {
                " (extends Table 1)"
            } else {
                ""
            };
            doc.heading(4, &format!("{number}. {}{mark}", entry.title));
            doc.text(&entry.statement);
            doc.list([
                format!("Basis: {}", origin_label(entry.origin.into())),
                format!("Reference: {}", entry.reference),
                format!("Effect: {}", effect_label(entry.effect)),
                format!("How to change: {}", entry.how_to_change),
            ]);
            if entry.id == TYPICAL_XR_ENTRY {
                typical_xr_points(doc);
            }
        }
    }
}

/// The register entry of the typical X/R curve (architecture 8.4).
const TYPICAL_XR_ENTRY: &str = "typical-x-over-r-curve";

/// The points of the typical X/R curve, below its register entry
/// (architecture 8.4 and 22.6, item 1): the user who selects the typical
/// X/R accepts these values, and checks them here against the figure.
fn typical_xr_points(doc: &mut Doc) {
    doc.lead("The points of the curve");
    doc.para("These are the points that the tool read from the medium curve of the figure. A transformer is read at its MVA base times the multiplier of its cooling class, and between two points on a straight line in the logarithm of the MVA.");
    doc.table(
        ["MVA, forced-oil-and-air rating", "X/R at 60 Hz"],
        TYPICAL_XR_CURVE
            .iter()
            .map(|(mva, x_over_r)| [format!("{mva}"), format!("{x_over_r:.1}")]),
    );
}

/// The entry "Operating configurations" of the basis record (architecture
/// 7 and the table of the kinds of section 22). It is no entry of the
/// register: it holds what was in effect in a study.
fn configurations_entry(doc: &mut Doc, catalog: &Catalog) {
    let group = REPORT_GROUPS[1];
    doc.lead(&format!("The record entry \"{group}\""));
    doc.para(&format!(
        "The basis of every study holds one entry \"{group}\". It is no entry of this register, because it holds what was in effect in the study. The report prints it in a group of its own (part 7.3)."
    ));
    doc.para("The tool forms the operating configurations itself, and every one of them is evaluated unless the user de-selects it. The user says which unit runs only when at least one of certain other units is in service: the steam turbine of a combined cycle names its combustion turbines. The tool infers no such dependence from the kind of a unit, so a steam unit that runs on its own names nothing. A unit that depends on others is never taken in service without one of them.");
    doc.para("Units that are tied by such entries form a group, and the tool lists every state of the group: for a 2x1 combined cycle the three simple-cycle states, the two 1x1 states and 2x1. A unit that is tied to no other is a group of its own. The asynchronous resources of the plant are one group, in service or out of service together. Where the plant has several groups, each of them has one more state, out of service.");
    doc.para("For each element the tool combines the states of the groups that are relevant to it. The units relevant to an element are the units behind it and, for a calculated voltage, the units of that calculation. States that are the same for those units are evaluated once, and the result names the states that such a configuration also stands for.");
    let (units, bound) = (catalog.max_group_units, catalog.max_combinations);
    doc.para(&format!(
        "A group holds at most {units} units, and an element is evaluated for at most {bound} combinations. Above {bound} combinations the element is incomplete until the user de-selects states, and the tool selects no reduced set of its own. The page of the operating configurations then offers one action: it de-selects the state out of service of every group that is relevant to the element. The action is the user's de-selection and is recorded as one."
    ));
    doc.para(&format!(
        "A dependence that names what is no synchronous generating unit, or that ties more than {units} units into one group, is an error. While it stands no operating configuration is formed and the elements with generation behind them are incomplete. The entry then says \"No operating configuration was formed: a unit dependence is invalid.\""
    ));
    doc.para("A state that the user de-selects is not evaluated. It stays in the study and is printed in the report as \"not evaluated\", with the reason that the user gave. The entry then says \"Only the operating configurations left selected by the user were evaluated.\"");
    doc.para("Each synchronous unit in service is taken at its Real Power basis. The user can enter a lower Real Power for a unit in a configuration in which the unit cannot reach its reported capability, such as the steam turbine of a 2x1 plant that runs as a 1x1. The entry needs a reference that says where the value is reported or documented, and the report prints it as the user's entry. The Reactive Power criterion is not changed by it, because Table 1 forms it from the nameplate rating.");
    doc.para("Attachment 1 forms the criterion from the maximum gross Real Power capability that is reported to the Transmission Planner. The tool cannot check whether a unit can reach that capability in a configuration: it records the entered value as the user's statement. Where such a value was used in a configuration that is evaluated, the entry of the record also says \"A Real Power entered by the user was used in place of the Real Power basis of a unit.\"");
    doc.para("The entry is marked \"selected by the user\", and its basis is the choice of the user, while a dependence is in effect, a state is de-selected or an entered Real Power is applied. With none of these it is marked \"default of the software\", and its basis is engineering judgement (design decision D2).");
    doc.para("A de-selection, its reason and an entered Real Power are kept when the plant changes, wherever the configuration still exists. An entry whose configuration no longer exists is not applied and is kept in the file: the tool raises a warning and removes nothing by itself. The states are then evaluated, at the full Real Power basis.");
    if let Some(warning) =
        diagnostic_text(catalog, DiagnosticCode::AggregateConfigurationNotEvaluated)
    {
        doc.para("The tool adds no configuration in place of one that is de-selected, and it uses an entered Real Power as entered. It raises a warning on the element in this case:");
        doc.quote(warning);
    }
    if let Some(number) = entry_number(catalog, "most-restrictive-configuration-governs") {
        doc.para(&format!(
            "Entry {number} below says which configuration decides an option."
        ));
    }
}

// ---------------------------------------------------------------------------
// Part 4: selections made through inputs
// ---------------------------------------------------------------------------

fn inputs_part(doc: &mut Doc, catalog: &Catalog) {
    doc.heading(2, &format!("4. {}", PARTS[3].0));
    doc.para(&format!(
        "Some inputs are selections of the user on which a result rests. The tool records them from a closed list of {} inputs. Their basis is the choice of the user.",
        in_words(catalog.basis_inputs.len())
    ));
    doc.para(&format!(
        "The report prints each of them that an element of the study uses, in the group \"{}\". It prints the equipment or the element, the entered value and the reference that the user entered.",
        REPORT_GROUPS[3]
    ));
    doc.para("An input that is not on the list is an input like any other. The report gives it with its provenance on the page of every element that uses it.");
    for input in &catalog.basis_inputs {
        doc.lead(&input.title);
        doc.text(&input.statement);
        doc.list([format!("Reference: {}", input.reference)]);
    }
}

// ---------------------------------------------------------------------------
// Part 5: what the tool does not evaluate
// ---------------------------------------------------------------------------

fn not_evaluated_part(doc: &mut Doc, catalog: &Catalog) {
    doc.heading(2, &format!("5. {}", PARTS[4].0));
    doc.para("The tool is a calculation engine for the plant arrangements listed below. It does not try to cover every arrangement. An arrangement outside its scope is flagged \"not supported\", with what the user can do next. The tool does not guess.");
    doc.para("The tool performs no dynamic simulation, no short-circuit calculation and no coordination study. Simulated quantities are inputs. The tool does not decide whether a facility is subject to the standard: the user draws the facilities that are. The tool does decide, from the drawing, which elements are outside Table 1, and says why (part 3).");

    doc.heading(3, "5.1 Arrangements that the tool evaluates");
    doc.para("The tool evaluates these arrangements without an override:");
    doc.list(ARRANGEMENTS);
    doc.para("Each arrangement may have UATs, a two-winding or three-winding GSU, and relays at the generator terminals, on either side of the GSU, on the high-voltage side of a UAT and on the Elements that connect the GSU to the Transmission system.");
    let three_winding = entry_number(catalog, "three-winding-star-equivalent")
        .map_or_else(String::new, |number| format!(" (part 3, entry {number})"));
    let several_lines = (catalog.choices.iter())
        .position(|choice| choice.id == ChoiceId::ParallelExportPaths)
        .map_or_else(String::new, |index| {
            format!(
                " Several lines between the plant and the Transmission system are evaluated under the default of choice 2.{} (part 2).",
                index + 1
            )
        });
    doc.para(&format!(
        "A three-winding GSU with a unit on each low-voltage winding is within every arrangement{three_winding}.{several_lines}"
    ));

    doc.heading(3, "5.2 Reasons for \"not supported\"");
    doc.para(&format!(
        "The tool knows {} reasons for \"not supported\". For an element with such a reason nothing is calculated, and the tool shows no number. The status stays \"Not supported\" until an override of the user supplies what the reason leaves open, or until the user records an own evaluation (part 6).",
        in_words(catalog.not_supported.len())
    ));
    // Without a contact no request for support is shown (architecture 16.3):
    // the document then names neither the request nor part 5.4.
    let with_request = !catalog.feature_request_sentence.is_empty();
    let without_criterion = cells_without_criterion(catalog);
    let names_relay_types = !without_criterion.is_empty()
        && (catalog.not_supported.iter())
            .any(|reason| reason.code == NotSupportedCode::NoTable1Criterion);
    let mut lead = if with_request {
        "Each reason below gives the message, the way forward that is shown with it, what an override must supply, and whether the request for support of part 5.4 is shown.".to_string()
    } else {
        "Each reason below gives the message, the way forward that is shown with it and what an override must supply.".to_string()
    };
    if names_relay_types {
        if let Some(reason) = (catalog.not_supported.iter())
            .find(|reason| reason.code == NotSupportedCode::NoTable1Criterion)
        {
            lead.push_str(&format!(
                " The reason \"{}\" also names the relay types concerned.",
                reason.title
            ));
        }
    }
    lead.push_str(" A name in braces stands for the equipment that the message names.");
    doc.para(&lead);
    for reason in &catalog.not_supported {
        doc.heading(4, &reason.title);
        let mut lines = vec![
            format!("Message: \"{}\"", reason.text),
            format!("Way forward: \"{}\"", reason.way_forward),
            format!("What an override must supply: {}", reason.lifted_by),
        ];
        if with_request {
            lines.push(if reason.feature_request {
                "Request for support: shown.".to_string()
            } else {
                "Request for support: not shown. The reason is a property of Table 1 and not of the tool.".to_string()
            });
        }
        if reason.code == NotSupportedCode::NoTable1Criterion && !without_criterion.is_empty() {
            lines.insert(
                1,
                format!("Relay types concerned: {}.", without_criterion.join("; ")),
            );
        }
        doc.list(lines);
    }

    if let Some(warning) = diagnostic_text(catalog, DiagnosticCode::ParallelFlowNotDetermined) {
        doc.heading(3, "5.3 An arrangement that is evaluated in part");
        doc.para("One neighbouring arrangement is not flagged. The tool evaluates it in part and raises a warning on the element in this case:");
        doc.quote(warning);
    }

    if !catalog.feature_request_sentence.is_empty() {
        doc.heading(3, "5.4 How to ask for support");
        doc.para(&catalog.feature_request_sentence);
        let never_shown: Vec<String> = (catalog.not_supported.iter())
            .filter(|reason| !reason.feature_request)
            .map(|reason| format!("\"{}\"", reason.title))
            .collect();
        let exception = if never_shown.is_empty() {
            String::new()
        } else {
            format!(", except below {}", join_and(&never_shown))
        };
        doc.para(&format!(
            "The interface shows this sentence below a reason{exception}. The report prints each reason and how the user resolved it, without the sentence."
        ));
    }
}

/// The relay types for which Table 1 has no criterion, by location: the
/// derived cells without an option.
fn cells_without_criterion(catalog: &Catalog) -> Vec<String> {
    let mut by_location: Vec<(&str, Vec<&str>)> = Vec::new();
    for cell in (catalog.derived_cells.iter()).filter(|cell| cell.options.is_empty()) {
        let location = location_phrase(cell.application);
        let index = (by_location.iter())
            .position(|(known, _)| *known == location)
            .unwrap_or_else(|| {
                by_location.push((location, Vec::new()));
                by_location.len() - 1
            });
        for name in relay_types(&cell.element_types) {
            if !by_location[index].1.contains(&name) {
                by_location[index].1.push(name);
            }
        }
    }
    by_location
        .into_iter()
        .map(|(location, types)| {
            let types: Vec<String> = types.iter().map(|name| format!("a {name}")).collect();
            format!("{} {location}", join_with(&types, "or"))
        })
        .collect()
}

// ---------------------------------------------------------------------------
// Part 6: the override of the user
// ---------------------------------------------------------------------------

fn override_part(doc: &mut Doc, catalog: &Catalog) {
    doc.heading(2, &format!("6. {}", PARTS[5].0));
    doc.para("Whatever the tool determines for an element, the user can replace, with a reason. The override is kept for each element. The element dialog holds it in the section \"User's determination\". It has three kinds:");
    doc.list([
        "Another calculation. The user determines the application, the option that decides, the generating units of the criterion or the criterion itself, and the voltage.",
        "Not subject to the standard. The user states that the element is not subject to PRC-025.",
        "Own evaluation. The user records an evaluation made outside the tool, where the tool gives no verdict.",
    ]);

    let applications = applications(catalog);
    doc.heading(3, "6.1 Another calculation: what can be entered");
    doc.para("Each quantity is the value of the override when it is entered. Otherwise it is the value that the tool derives.");
    doc.list([
        format!(
            "The application: the rows of Table 1 to use. It is one of the {} applications of part 6.3.",
            in_words(applications.len())
        ),
        "The option that decides. Under an application with synchronous and asynchronous generation it is the option for synchronous generation of the pair.".to_string(),
        "The generating units of the criterion.".to_string(),
        "The criterion itself, as MW and Mvar including the 115 %, 130 % or 150 % of the row. The tool applies no factor of Table 1 to it.".to_string(),
        "The voltage, in kV line-to-line. The tool applies no per-unit factor, ratio or tap to it.".to_string(),
        "The reason, the reference, the author and the date.".to_string(),
    ]);
    doc.para("The generating units and the criterion exclude each other. A criterion or a voltage needs the option. No entered value is ignored silently: an override that cannot be applied makes the element incomplete, and the tool says why.");

    doc.heading(3, "6.2 The boundary: the measured quantity");
    doc.para("The only boundary is the measured quantity: an impedance criterion for a distance element, a current criterion for an overcurrent element. An overcurrent criterion cannot be selected for a distance element, nor the reverse. The option must also be an option of the application in effect.");
    let mut boundary: Vec<String> = Vec::new();
    for family in &catalog.families {
        let criterion = match family.id {
            OptionFamily::Impedance => "Impedance criterion",
            OptionFamily::Current => "Current criterion",
        };
        let types = relay_types(&family.element_types);
        let word = if types.len() == 1 {
            "relay type"
        } else {
            "relay types"
        };
        boundary.push(format!(
            "{criterion}, for {word} {}: {}.",
            join_and(&types),
            options_named(&family.options)
        ));
        // The options open to some relay types only, grouped by those types.
        let mut restricted: Vec<(Vec<&str>, Vec<&str>)> = Vec::new();
        for option in &family.restricted_options {
            let types = relay_types(&option.element_types);
            match restricted.iter_mut().find(|(known, _)| *known == types) {
                Some((_, options)) => options.push(option.option.as_str()),
                None => restricted.push((types, vec![option.option.as_str()])),
            }
        }
        for (types, options) in restricted {
            let word = if types.len() == 1 {
                "relay type"
            } else {
                "relay types"
            };
            // The options open to a 51V-C alone, Options 3 and 6, test its
            // voltage control setting (architecture 9.2 and 9.4). They are in
            // the family of the current criteria for the override and are no
            // current criterion themselves, so the line does not call them
            // one.
            let tested = if types == ["51V-C"] {
                " They test its control voltage: the voltage control setting is to be less than 75 % of the generator bus voltage."
            } else {
                ""
            };
            boundary.push(format!(
                "For {word} {} only: {}.{tested}",
                join_and(&types),
                options_named(&options)
            ));
        }
    }
    doc.list(boundary);

    doc.heading(3, "6.3 What the tool evaluates without an override");
    doc.para("Without an override the tool evaluates the options below, by application and by relay type. A pair such as 7a+10 is the option for synchronous generation and the option for asynchronous generation of a plant with both.");
    for application in &applications {
        doc.out
            .push_str(&format!("- {}\n", application_label(*application)));
        for cell in (catalog.derived_cells.iter()).filter(|cell| cell.application == *application) {
            let types = relay_types(&cell.element_types).join(", ");
            let options = if cell.options.is_empty() {
                "no criterion in Table 1".to_string()
            } else {
                options_named(&cell.options)
            };
            doc.out.push_str(&format!("  - {types}: {options}\n"));
        }
    }
    doc.out.push('\n');
    doc.para("Naming one of the options of the element's own line, and nothing else, is an election. An election needs no reason and is not counted as an override. The report prints it as \"Elected option\" in the basis of the study.");

    doc.heading(3, "6.4 Not subject to the standard: the statements");
    doc.para(&format!(
        "The user picks one of the {} statements that the standard knows, or enters another reason:",
        in_words(STATEMENTS.len())
    ));
    doc.list(STATEMENTS);
    doc.para("The tool accepts the statement on any element and never verifies it. It still evaluates the element without the statement and shows the outcome. The reader sees what the element would be if the statement did not hold.");
    if let Some(warning) = diagnostic_text(catalog, DiagnosticCode::StatementOnOnlyPath) {
        doc.para("The tool keeps one check. It raises a warning in this case:");
        doc.quote(warning);
    }

    doc.heading(3, "6.5 Own evaluation");
    doc.para("An own evaluation is admissible only where the tool gives no verdict of its own: without the override the status is \"Not supported\" or \"Incomplete\". The override calculates nothing. The status is \"Evaluated by the user\" and never \"Compliant\", and nowhere does the tool state that the setting meets a criterion.");

    doc.heading(3, "6.6 The reason");
    doc.para("An override needs a reason, an author and a date. A reference is also required for a statement, for an own evaluation, and whenever a criterion or a voltage is entered. The tool requires the reason and does not judge it. A required field that is empty makes the element incomplete.");
    doc.para("The exception is the election of part 6.3, which needs no reason.");

    doc.heading(3, "6.7 How an overridden result is shown and counted");
    doc.para("The status of the element says that it rests on the user: \"Compliant (override)\", \"Non-compliant (override)\", \"Not applicable (user's statement)\" or \"Evaluated by the user\". \"Excluded (override)\" and \"Not applicable (override)\" are shown where the element has that status only with its override.");
    doc.para("The result without the override is kept beside it. The detail of the element shows two columns, \"determined by the tool\" and \"set by the user\", and the reason. Beside a statement and an own evaluation the status that the tool determines without the override is shown.");
    if let Some(warning) = diagnostic_text(catalog, DiagnosticCode::OverrideLessRestrictive) {
        doc.para("Where the tool has its own value for an entered quantity, it shows both. It raises a warning in this case:");
        doc.quote(warning);
    }
    doc.para("The count of compliant elements holds only the verdicts that the tool determined itself. The report counts apart: compliant by the user's override, non-compliant by the user's override, evaluated by the user, and not applicable by the user's statement. The roll-up of a relay reads, for example, \"Compliant, 2 by override\".");
    doc.para(&format!(
        "Every override that needs a reason is printed in the basis of the study, in the group \"{}\". It is printed with its kind, reason, reference, author and date, and with what the tool determined without it.",
        REPORT_GROUPS[5]
    ));

    doc.heading(3, "6.8 The notice on an override");
    doc.para("One fixed notice stands beside every result that rests on an override. The element dialog shows it as soon as an override is selected, and the report and the document \"Recommendations\" print it beside each override that needs a reason. It is a notice and no step of the work: nothing is confirmed by it and nothing is blocked.");
    doc.quote(&catalog.override_notice);
    doc.para("The election of part 6.3 carries no notice.");
}

// ---------------------------------------------------------------------------
// Part 7: assumptions and notes of the user
// ---------------------------------------------------------------------------

fn user_part(doc: &mut Doc, catalog: &Catalog) {
    doc.heading(2, &format!("7. {}", PARTS[6].0));
    doc.para("The user can add assumptions of their own and add wording to an entry that the software made. Neither changes a number: a number is changed by an input, a compliance choice or an override.");

    doc.heading(3, "7.1 Assumptions of the user");
    doc.para("The user adds an assumption in the panel \"Basis\" with \"Add assumption\". It has a title, a statement in the user's words, what it applies to, a reference, an author and a date. It applies to the elements, relays or breakers with a trip unit that it names. In every other case it holds for the whole study.");
    if let Some(warning) = diagnostic_text(catalog, DiagnosticCode::UserAssumptionIncomplete) {
        doc.para("The statement, the author and the date are required. The tool raises a warning in this case:");
        doc.quote(warning);
    }
    doc.para("Where the way forward of a \"not supported\" reason changes how the plant is drawn, the interface offers the same dialog, filled in with the equipment concerned.");

    doc.heading(3, "7.2 Notes on what the software states");
    doc.para("A note is the wording of the user on an entry that the software made: a justification, a plant-specific basis or a disagreement. It is written with \"Edit wording\". A note can be written for a compliance choice, an assumption of the software, a selection made through an input and the operating configurations.");
    doc.para("A note never replaces the statement of the software. The statement is always printed, and the note is printed with it under \"User's wording\". The report therefore cannot state something that the calculation did not do.");
    doc.para("A note belongs to the state of its entry at the time it was written: the option of a choice, the entered values, the breakers drawn open. When that state changes, the note is kept and is printed under \"User's wording, written for:\" with what it was written for. No note is dropped silently.");
    if let Some(warning) = diagnostic_text(catalog, DiagnosticCode::BasisNoteStale) {
        doc.para("The tool raises a warning in this case:");
        doc.quote(warning);
    }

    doc.heading(3, "7.3 Where it is printed");
    doc.para(&format!(
        "The report has a part \"Basis of the study\" with {} groups, each a section of its own:",
        in_words(REPORT_GROUPS.len())
    ));
    doc.numbered(REPORT_GROUPS);
    doc.para("A group without an entry is printed with the sentence \"None.\" and is never left out. The panel \"Basis\" of the interface shows the same groups.");
    doc.para("Each element page prints the titles of the basis entries that apply to the element, and the statement in full of every entry that extends Table 1. Where the entry of the operating configurations is marked \"selected by the user\", the page prints its statement too. A verdict that was formed without a de-selected state, or with a Real Power entered by the user, therefore says so on its own page.");
}

// ---------------------------------------------------------------------------
// Part 8: the confirmation and the recommendations
// ---------------------------------------------------------------------------

/// What the tool lays out before the user confirms the plant information,
/// by the rows of the table of architecture 21.3, item 6.
pub(crate) const CONFIRMED: [&str; 7] = [
    "The unit dependences and the generated operating configurations, with every de-selection and every entered Real Power. A state that was not in the list when the plant information was last confirmed is marked \"new\"",
    "For each enabled element, the generating units the tool found behind it and the units of its generator zone",
    "For each enabled element, the application and the rows of Table 1 the tool placed it under",
    "Every value the tool supplied in place of an entry: for each transformer whose resistance was not entered, the X/R read from the typical curve and the MVA it was read at",
    "Every assumption of the software that was applied, with the elements it was applied to",
    "The compliance choices left at the default of the software, labelled \"default of the software\"",
    "The notes of the conversion of an older project file",
];

fn confirmation_part(doc: &mut Doc, catalog: &Catalog) {
    doc.heading(2, &format!("8. {}", PARTS[7].0));
    doc.para("The tool builds parts of the plant information itself, by inference or by default, so that the user does not have to enter them. A report is issued only when the user has confirmed the plant information, these parts included. The results on the screen are never held back.");

    doc.heading(3, "8.1 What the user confirms");
    doc.para("Before a report is issued the tool lays out what it built:");
    doc.list(CONFIRMED.iter().map(|item| format!("{item}.")));
    doc.para("The list is a view of the results on the screen, and nothing in it is formed for the confirmation alone. The user confirms with name and date. The confirmation is stored with the project and printed on the report. There is one confirmation for the whole list, and the operating configurations have no review of their own.");

    doc.heading(3, "8.2 When a confirmation lapses");
    doc.para("The confirmation is tied to the exact inputs. Any later change that can alter a result or a line of the report lapses it, and no report is issued until the user confirms again. The identification of the project, the signatories and the revision history are among these inputs, so the confirmation is the last step before a report. Moving a symbol on the diagram does not lapse it.");
    doc.para("The confirmation is also tied to the version of the tool, because another version can build another list from the same inputs. A project that was confirmed with another version is confirmed again.");
    doc.para("The confirmation is no part of a result, and no verdict depends on it. While the plant information is not confirmed, the tool shows a standing notice:");
    doc.quote(&catalog.not_confirmed_notice);
    doc.para("After a confirmation has lapsed, the notice is this one, with the name and the date of the last confirmation beside it:");
    doc.quote(&catalog.confirmation_lapsed_notice);

    doc.heading(3, "8.3 The document \"Recommendations\"");
    doc.para("The compliance report is evidence of the settings as found and proposes nothing. A separate document, \"Recommendations\", tells the user what the setting of every non-compliant element would have to be. For such an element it holds:");
    doc.list([
        "The present setting, as entered.",
        "The limit under every option that the entered data support, as one value in the unit of the entered setting, with the operating configuration that governs it. The option that allows the most is marked \"allows the most\".",
        "Every option that further data would open, with the inputs that are missing.",
        "What the limits rest on: the statement of the operating configurations where the user de-selected a state or entered a Real Power, every entry that extends Table 1, and the notice on an override.",
    ]);
    doc.para("The limit is rounded to the safe side. It is the first value, at the decimals printed for the unit of the setting, for which the option is met in every operating configuration that was evaluated. The document gives limits and picks no setting, because the tool does not know the setting steps of the relay.");
    doc.para("The document gives the limit in this form alone. The limit that the report prints, in primary quantities and at the relay terminals, is the limit of Table 1 itself, rounded like every other number. For a voltage-restrained overcurrent element (51V-R) that is decided by its effective pickup, it is the limit on the effective pickup and not on the pickup setting. The limit of the report is therefore no bound on a setting.");
    doc.para("An element that the tool did not evaluate has no entry. The head of the document prints the counts of the summary of the report, so the reader sees how many elements are incomplete, not supported or evaluated by the user.");
    doc.para("Where the requirement is no single number, the document states the requirement and shows the plot. These cases are a time-overcurrent curve against the capability curve under Option 5b, and a distance characteristic for which the tool reports no largest reach.");
    doc.para("This notice stands at the top of the document and beside the limits on the screen:");
    doc.quote(&catalog.recommendations_notice);
    doc.para("Like the report, the document is issued only after the plant information is confirmed. The limits are shown on the screen at any time.");
}
