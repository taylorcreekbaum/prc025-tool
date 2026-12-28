//! Tests of `docs/engineering-basis.md` (architecture 22.6): the file is the
//! rendering of the catalogue, it holds every text of the catalogue that it
//! is written from, it is worded for the reader, it reads on a narrow
//! screen, and what it quotes from the interface and the report is in the
//! architecture.

use std::collections::BTreeSet;

use serde_json::json;

use super::basis::{
    address_domain, cited_sections, json_name, reader_texts, relay_types, sections_of_the_rules,
    wording_fault,
};
use super::{code_names, flat, rules_between, ARCHITECTURE};
use crate::basis_doc::{
    application_label, effect_label, engineering_basis_markdown, origin_label, paragraphs, render,
    sentences, ARRANGEMENTS, CONFIRMED, GENERATED, KINDS_OF_BASIS, PARTS, REPORT_GROUPS,
    STATEMENTS, TITLE,
};
use crate::catalog::{
    AssumptionEffect, AssumptionOrigin, BasisOrigin, OptionFamily, FEATURE_REQUEST_CONTACT,
};
use crate::{catalog, evaluate, new_project};

/// The file, from the root of the repository.
const FILE: &str = "docs/engineering-basis.md";

/// How the file is written anew. The rules hold the command (architecture
/// 22.6, item 2); the document points to them and does not repeat it.
const UPDATE: &str = "PRC025_UPDATE_DOCS=1 cargo test -p prc025-engine engineering_basis";

/// The path of the file on this machine.
fn file_path() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(FILE)
}

/// The text of a line of the document without the marks of Markdown: the
/// heading, list, quotation and bold marks.
fn plain(line: &str) -> String {
    let line = line.trim_start();
    let line = line.trim_start_matches('#').trim_start();
    let line = line
        .strip_prefix("- ")
        .or_else(|| line.strip_prefix("> "))
        .unwrap_or(line);
    // The running number of an entry ("12. Title") and of an item of a
    // numbered list.
    let numbered = line
        .split_once(". ")
        .filter(|(number, _)| !number.is_empty() && number.chars().all(|c| c.is_ascii_digit()));
    let line = numbered.map_or(line, |(_, rest)| rest);
    line.replace("**", "")
}

/// The blocks of the document: a heading, a paragraph, a quotation or one
/// item of a list, each without its marks.
fn blocks(document: &str) -> Vec<String> {
    document
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(plain)
        .collect()
}

/// The number of sentences of a block, counted without the splitter of the
/// renderer: every full stop, question mark or exclamation mark, with a
/// closing quotation mark or bracket after it, that a space and a capital
/// letter or an opening quotation mark follow, and the end of the block.
fn sentence_count(block: &str) -> usize {
    let chars: Vec<char> = block.chars().collect();
    let mut count = 1;
    for (index, c) in chars.iter().enumerate() {
        if !matches!(c, '.' | '?' | '!') {
            continue;
        }
        let mut next = index + 1;
        while matches!(chars.get(next), Some('"' | ')')) {
            next += 1;
        }
        let starts = chars.get(next) == Some(&' ')
            && chars
                .get(next + 1)
                .is_some_and(|c| c.is_ascii_uppercase() || *c == '"');
        if starts {
            count += 1;
        }
    }
    count
}

/// "a", "a and b", "a, b and c", as the document joins a list.
fn and_list<S: AsRef<str>>(items: &[S]) -> String {
    match items.split_last() {
        None => String::new(),
        Some((only, [])) => only.as_ref().to_string(),
        Some((last, first)) => {
            let first: Vec<&str> = first.iter().map(AsRef::as_ref).collect();
            format!("{} and {}", first.join(", "), last.as_ref())
        }
    }
}

/// "Option 3", "Options 3 and 6".
fn options_named<S: AsRef<str>>(ids: &[S]) -> String {
    let word = if ids.len() == 1 { "Option" } else { "Options" };
    format!("{word} {}", and_list(ids))
}

/// The lines of the document below a heading, up to the next heading of the
/// same or of a higher level.
fn lines_under<'a>(document: &'a str, heading: &str) -> Vec<&'a str> {
    let level = |line: &str| match line.split_once(' ') {
        Some((marks, _)) if !marks.is_empty() && marks.chars().all(|c| c == '#') => marks.len(),
        _ => usize::MAX,
    };
    let mut lines = document.lines().skip_while(|line| *line != heading);
    assert_eq!(
        lines.next(),
        Some(heading),
        "the document has no heading {heading}"
    );
    lines
        .take_while(|line| level(line) > level(heading))
        .collect()
}

/// The items of the lists among some lines of the document, nested items
/// included, each as it is written.
fn list_items<'a>(lines: &[&'a str]) -> Vec<&'a str> {
    (lines.iter().copied())
        .filter(|line| line.trim_start().starts_with("- "))
        .collect()
}

/// `docs/engineering-basis.md` is the rendering of the catalogue, byte for
/// byte. With `PRC025_UPDATE_DOCS=1` the test writes the file instead of
/// comparing it.
#[test]
fn engineering_basis_file_is_the_rendering_of_the_catalogue() {
    let rendered = engineering_basis_markdown();
    let path = file_path();
    if std::env::var("PRC025_UPDATE_DOCS").is_ok_and(|value| value == "1") {
        std::fs::write(&path, &rendered)
            .unwrap_or_else(|error| panic!("{FILE} could not be written: {error}"));
        return;
    }
    let stored = std::fs::read_to_string(&path)
        .unwrap_or_else(|error| {
            panic!("{FILE} could not be read ({error}). Write it with: {UPDATE}")
        })
        .replace("\r\n", "\n");
    if stored == rendered {
        return;
    }
    let difference = (stored.lines().zip(rendered.lines()))
        .position(|(stored, rendered)| stored != rendered)
        .unwrap_or_else(|| stored.lines().count().min(rendered.lines().count()));
    panic!(
        "{FILE} is not the rendering of the catalogue. First difference in line {}:\n  file:      {}\n  catalogue: {}\nThe file is generated and is not edited by hand. Write it anew with: {UPDATE}",
        difference + 1,
        stored.lines().nth(difference).unwrap_or("(the file ends)"),
        rendered.lines().nth(difference).unwrap_or("(the rendering ends)"),
    );
}

/// The document starts with its title and with the line that says that it is
/// generated and where the design rules say how. It has the eight parts in
/// their order, and the first citation of the design rules says where they
/// are.
#[test]
fn engineering_basis_names_its_source_and_its_parts() {
    let document = engineering_basis_markdown();
    let mut lines = document.lines();
    assert_eq!(lines.next(), Some(format!("# {TITLE}").as_str()));
    assert_eq!(lines.next(), Some(""));
    let generated = lines.next().unwrap();
    assert_eq!(generated, GENERATED);
    assert!(generated.contains("generated") && generated.contains("Do not edit it by hand."));
    // The line holds no command. It names the section of the design rules
    // that says how the file is written anew, and that section holds the
    // command.
    assert!(
        generated.contains("design rules, section 22.6"),
        "{generated}"
    );
    assert!(
        !generated.contains("cargo") && !generated.contains('='),
        "{generated}"
    );
    assert!(rules_between("### 22.6 ", "## 23. ").contains(UPDATE));
    assert!(document.ends_with('\n') && !document.ends_with("\n\n"));

    let parts: Vec<&str> = (document.lines())
        .filter_map(|line| line.strip_prefix("## "))
        .collect();
    let expected: Vec<String> = (PARTS.iter().enumerate())
        .map(|(index, (title, _))| format!("{}. {title}", index + 1))
        .collect();
    assert_eq!(parts, expected);

    // No heading skips a level.
    let mut level = 1;
    for line in document.lines().filter(|line| line.starts_with('#')) {
        let depth = line.chars().take_while(|c| *c == '#').count();
        assert!(depth <= level + 1, "the heading skips a level: {line}");
        level = depth;
    }

    // The first "design rules, section" of the document is in the paragraph
    // that says where the design rules are.
    let first = (document.lines())
        .find(|line| line.to_ascii_lowercase().contains("design rules, section"))
        .unwrap();
    assert!(first.contains("docs/architecture.md"), "{first}");
}

/// Every text of the catalogue that the document is written from is in it,
/// word for word, and every entry carries its basis, its effect and its
/// mark.
#[test]
fn engineering_basis_holds_the_texts_of_the_catalogue() {
    let catalog = catalog();
    let document = engineering_basis_markdown();
    let flat_document = flat(&document);
    let holds = |place: &str, text: &str| {
        assert!(
            flat_document.contains(text),
            "the document does not hold {place}: {text}"
        );
    };

    // The register: every entry under a heading with its running number, in
    // the order of the catalogue, with its four lines.
    let headings: Vec<&str> = (document.lines())
        .filter_map(|line| line.strip_prefix("#### "))
        .collect();
    for (index, entry) in catalog.assumptions.iter().enumerate() {
        let mark = if entry.extends_table1 {
            " (extends Table 1)"
        } else {
            ""
        };
        let heading = format!("{}. {}{mark}", index + 1, entry.title);
        assert_eq!(headings[index], heading);
        let from = document.find(&format!("#### {heading}\n")).unwrap();
        let block = &document[from..];
        let block = &block[..block[5..].find("\n#").map_or(block.len(), |end| end + 5)];
        let block_flat = flat(block);
        assert!(block_flat.contains(&entry.statement), "{}", entry.id);
        for line in [
            format!("- Basis: {}", origin_label(entry.origin.into())),
            format!("- Reference: {}", entry.reference),
            format!("- Effect: {}", effect_label(entry.effect)),
            format!("- How to change: {}", entry.how_to_change),
        ] {
            assert!(
                block.lines().any(|found| found == line),
                "{}: no line {line}",
                entry.id
            );
        }
    }
    for (index, topic) in catalog.assumption_topics.iter().enumerate() {
        let heading = format!("### 3.{} {}", index + 1, topic.title);
        assert!(document.lines().any(|line| line == heading), "{heading}");
        assert!(
            (document.lines()).any(|line| line.starts_with(&format!("- {}: entr", &heading[4..]))),
            "the list of the topics does not name {}",
            topic.title
        );
    }

    // The choices.
    for (index, choice) in catalog.choices.iter().enumerate() {
        let heading = format!("### 2.{} {}", index + 1, choice.question);
        assert!(document.lines().any(|line| line == heading), "{heading}");
        holds("the passage of a choice", &choice.passage);
        holds("the reason of a default", &choice.default_reason);
        holds("the note of a choice", &choice.conservative_note);
        for id in &choice.affects {
            assert!(catalog.options.iter().any(|option| option.id == *id));
        }
        // The two lines below the question, and for every option its basis,
        // its effect and, exactly where it extends Table 1, its mark.
        let block = lines_under(&document, &heading);
        for line in [
            format!("- Where the standard leaves it open: {}", choice.passage),
            format!(
                "- Options of Table 1 that the choice acts on: {}.",
                and_list(&choice.affects)
            ),
        ] {
            assert!(block.contains(&line.as_str()), "{heading}: no line {line}");
        }
        for option in &choice.options {
            let is_default = option.id == choice.default_option;
            let at = (block.iter())
                .position(|line| line.contains(&format!("option: {}", option.label)))
                .unwrap_or_else(|| panic!("no option {}", option.label));
            let lead = block[at];
            assert_eq!(lead.contains("the default"), is_default, "{lead}");
            assert_eq!(
                lead.contains("the more conservative option"),
                option.effect == AssumptionEffect::Conservative,
                "{lead}"
            );
            holds("the statement of an option", &option.statement);
            let own: Vec<&str> = (block[at + 1..].iter().copied())
                .take_while(|line| !line.starts_with("**"))
                .collect();
            let mut lines = vec![
                format!("- Basis: {}", origin_label(option.origin.into())),
                format!("- Effect: {}", effect_label(option.effect)),
            ];
            if option.extends_table1 {
                lines.push("- Mark: extends Table 1".to_string());
            }
            assert_eq!(list_items(&own), lines, "{}", option.label);
        }
    }

    // Part 1 lists the entries and the options that extend Table 1, all of
    // them and no other.
    let mut extending: Vec<String> = (catalog.assumptions.iter().enumerate())
        .filter(|(_, entry)| entry.extends_table1)
        .map(|(index, entry)| format!("- Part 3, entry {}: {}", index + 1, entry.title))
        .collect();
    for (index, choice) in catalog.choices.iter().enumerate() {
        for option in choice.options.iter().filter(|option| option.extends_table1) {
            extending.push(format!(
                "- Part 2, choice 2.{}, option \"{}\"",
                index + 1,
                option.label
            ));
        }
    }
    assert_eq!(
        list_items(&lines_under(&document, "### The mark \"extends Table 1\"")),
        extending
    );

    // The record entry of the operating configurations, at the head of its
    // topic: the two bounds and the warning on a de-selection are those of
    // the catalogue.
    holds(
        "the bound of a group",
        &format!("A group holds at most {} units", catalog.max_group_units),
    );
    holds(
        "the bound of the combinations",
        &format!(
            "for at most {} combinations. Above {} combinations",
            catalog.max_combinations, catalog.max_combinations
        ),
    );
    let warning = (catalog.diagnostics.iter())
        .find(|diagnostic| {
            diagnostic.code == crate::catalog::DiagnosticCode::AggregateConfigurationNotEvaluated
        })
        .unwrap();
    assert!(document
        .lines()
        .any(|line| line == format!("> {}", warning.when)));

    // The inputs, the reasons and the sentence of the request.
    for input in &catalog.basis_inputs {
        holds("the title of an input", &input.title);
        holds("the statement of an input", &input.statement);
        holds("the reference of an input", &input.reference);
    }
    for reason in &catalog.not_supported {
        let heading = format!("#### {}", reason.title);
        assert!(document.lines().any(|line| line == heading), "{heading}");
        holds("the message of a reason", &reason.text);
        holds("the way forward of a reason", &reason.way_forward);
        holds("what lifts a reason", &reason.lifted_by);
    }
    // The sentence of the request, where a contact is set. The rules allow
    // an empty contact (architecture 16.3): nothing is shown then, and the
    // test below renders that state.
    let request = "### 5.4 How to ask for support";
    let with_request = !catalog.feature_request_sentence.is_empty();
    assert_eq!(document.lines().any(|line| line == request), with_request);
    if with_request {
        assert!(
            lines_under(&document, request).contains(&catalog.feature_request_sentence.as_str())
        );
    }

    // Part 6.2, the boundary: one line for each family, with its relay types
    // and every option an override may name, and one line for the options
    // open to a 51V-C alone, which test its control voltage.
    let mut boundary: Vec<String> = Vec::new();
    for family in &catalog.families {
        let criterion = match family.id {
            OptionFamily::Impedance => "Impedance criterion",
            OptionFamily::Current => "Current criterion",
        };
        let types = relay_types(&family.element_types);
        let types: Vec<&str> = types.split(", ").collect();
        let word = if types.len() == 1 {
            "relay type"
        } else {
            "relay types"
        };
        boundary.push(format!(
            "- {criterion}, for {word} {}: {}.",
            and_list(&types),
            options_named(&family.options)
        ));
        if let Some(first) = family.restricted_options.first() {
            let options: Vec<&str> = (family.restricted_options.iter())
                .map(|restricted| restricted.option.as_str())
                .collect();
            assert_eq!(relay_types(&first.element_types), "51V-C");
            assert_eq!(options, ["3", "6"]);
            boundary.push(format!(
                "- For relay type 51V-C only: {}. They test its control voltage: the voltage control setting is to be less than 75 % of the generator bus voltage.",
                options_named(&options)
            ));
        }
    }
    assert_eq!(
        list_items(&lines_under(
            &document,
            "### 6.2 The boundary: the measured quantity"
        )),
        boundary
    );

    // Part 6.3: every derived cell under its application, in the order of
    // the catalogue, the cells without a criterion included.
    let mut cells: Vec<String> = Vec::new();
    let mut application = None;
    for cell in &catalog.derived_cells {
        if application != Some(cell.application) {
            application = Some(cell.application);
            cells.push(format!("- {}", application_label(cell.application)));
        }
        let options = if cell.options.is_empty() {
            "no criterion in Table 1".to_string()
        } else {
            options_named(&cell.options)
        };
        cells.push(format!(
            "  - {}: {options}",
            relay_types(&cell.element_types)
        ));
    }
    let listed = lines_under(
        &document,
        "### 6.3 What the tool evaluates without an override",
    );
    let listed = list_items(&listed);
    assert_eq!(listed, cells);
    let applications: BTreeSet<&str> = (listed.iter().copied())
        .filter(|line| line.starts_with("- "))
        .collect();
    assert_eq!(applications.len() * 4, catalog.derived_cells.len());

    // The counts that the introduction states.
    for origin in [
        AssumptionOrigin::StandardText,
        AssumptionOrigin::StandardWorkedExample,
        AssumptionOrigin::EngineeringJudgement,
    ] {
        let count = (catalog.assumptions.iter())
            .filter(|entry| entry.origin == origin)
            .count();
        holds(
            "a count",
            &format!("{count} {}", origin_label(origin.into())),
        );
    }
    for effect in [
        AssumptionEffect::Conservative,
        AssumptionEffect::Neutral,
        AssumptionEffect::LessConservative,
    ] {
        let count = (catalog.assumptions.iter())
            .filter(|entry| entry.effect == effect)
            .count();
        holds("a count", &format!("{count} {}", effect_label(effect)));
    }

    // The state of the build is said while the calculation is not
    // implemented, and only then.
    let not_implemented = (evaluate(&new_project()).diagnostics.iter())
        .any(|diagnostic| diagnostic.code == crate::catalog::DiagnosticCode::EngineNotImplemented);
    assert_eq!(document.contains("State of this build:"), not_implemented);
}

/// The document is worded as the texts of the catalogue are (architecture
/// 22.1, "Wording"): no code font, no field path, no name of the code, no
/// e-mail address, the tool never as "we". The places that must name a file
/// or an address are the line and the paragraph that say where the design
/// rules are, and the paragraph that says where the Issues page is.
#[test]
fn engineering_basis_is_worded_for_the_reader() {
    let catalog = catalog();
    let document = engineering_basis_markdown();
    assert!(!document.contains('`'), "code font");
    assert_eq!(address_domain(&document), None);
    let contact = FEATURE_REQUEST_CONTACT.trim();
    let mut faults: Vec<String> = Vec::new();
    for (number, line) in document.lines().enumerate() {
        if line.trim().is_empty() {
            continue;
        }
        assert_eq!(
            line,
            line.trim_end(),
            "line {} ends in white space",
            number + 1
        );
        let mut text = plain(line).replace("docs/architecture.md", "of the design rules");
        if !contact.is_empty() {
            text = text.replace(contact, "the Issues page");
        }
        if let Some(fault) = wording_fault(&text) {
            faults.push(format!("line {}: {fault}: {text}", number + 1));
        }
    }
    assert!(
        faults.is_empty(),
        "the document holds what it must not:\n{}",
        faults.join("\n")
    );

    // A text of the catalogue is written into the document as it is, so it
    // holds no mark of Markdown.
    for (place, text) in reader_texts(&catalog) {
        assert!(
            !text.contains(['*', '<', '>', '|', '#', '\n']),
            "{place} holds a mark of Markdown: {text}"
        );
    }
}

/// The document reads on a narrow screen: no table wider than three short
/// columns, and no paragraph, quotation or item of a list of more than four
/// sentences.
#[test]
fn engineering_basis_reads_on_a_narrow_screen() {
    let document = engineering_basis_markdown();
    for line in document.lines().filter(|line| line.starts_with('|')) {
        let cells: Vec<&str> = line.trim_matches('|').split('|').collect();
        assert!(cells.len() <= 3, "a table wider than three columns: {line}");
        assert!(
            cells.iter().all(|cell| cell.trim().chars().count() <= 40),
            "a table with a long cell: {line}"
        );
    }
    for block in blocks(&document) {
        let count = sentence_count(&block);
        assert!(count <= 4, "{count} sentences in one block: {block}");
    }

    // The splitter of the renderer: sentences as the count above finds them,
    // and paragraphs of even length.
    let text =
        "One. Two (in brackets). \"Three\" is quoted. Four is e.g. this, at 0.85 per unit. Five?";
    assert_eq!(sentences(text).len(), 5);
    assert_eq!(sentence_count(text), 5);
    assert_eq!(
        paragraphs(text),
        [
            "One. Two (in brackets). \"Three\" is quoted.",
            "Four is e.g. this, at 0.85 per unit. Five?"
        ]
    );
    assert_eq!(
        paragraphs("One. Two. Three. Four."),
        ["One. Two. Three. Four."]
    );
    for entry in catalog().assumptions {
        let split = paragraphs(&entry.statement);
        assert_eq!(split.join(" "), entry.statement, "{}", entry.id);
        assert!(
            split.iter().all(|part| sentence_count(part) <= 4),
            "{}",
            entry.id
        );
    }
}

/// What the document quotes from the interface and from the report is in the
/// architecture, word for word: the four kinds of basis, the two sources,
/// the marks, the status texts, the names of the dialogs and buttons, the
/// arrangements, the statements and the groups of the report.
#[test]
fn engineering_basis_quotes_the_architecture() {
    let document = flat(&engineering_basis_markdown());
    let rules = flat(ARCHITECTURE);
    let quoted = [
        "text of the standard",
        "worked example",
        "engineering judgement",
        "choice of the user",
        "default of the software",
        "selected by the user",
        "extends Table 1",
        "more conservative",
        "Compliance choices",
        "User's determination",
        "Elected option",
        "Compliant (override)",
        "Non-compliant (override)",
        "Not applicable (user's statement)",
        "Evaluated by the user",
        "Excluded (override)",
        "Not applicable (override)",
        "determined by the tool",
        "set by the user",
        "compliant by the user's override",
        "non-compliant by the user's override",
        "evaluated by the user",
        "by the user's statement",
        "Compliant, 2 by override",
        "Add assumption",
        "Edit wording",
        "User's wording",
        "User's wording, written for:",
        "Basis of the study",
        "\"None.\"",
        "MW and Mvar including the 115 %, 130 % or 150 % of the row",
        "kV line-to-line",
        "Each arrangement may have UATs, a two-winding or three-winding GSU, and relays at the generator terminals, on either side of the GSU, on the high-voltage side of a UAT and on the Elements that connect the GSU to the Transmission system.",
        "No review step follows",
        "The tool does not guess.",
        "no dynamic simulation, no short-circuit calculation and no coordination study",
        "gives the more restrictive setting limit, or it withholds a pass",
        "gives the less restrictive setting limit",
        "neither a text nor a worked example to compare with",
        "Only the operating configurations left selected by the user were evaluated.",
        "not evaluated",
        "nothing is confirmed by it and nothing is blocked",
        "allows the most",
        "needs no reason",
        "is not counted as an override",
        "test its control voltage",
    ];
    let named = (quoted.iter().copied())
        .chain(ARRANGEMENTS)
        .chain(STATEMENTS)
        .chain(REPORT_GROUPS);
    for text in named {
        assert!(
            document.contains(text),
            "the document does not hold: {text}"
        );
        assert!(
            rules.contains(text),
            "the architecture does not hold: {text}"
        );
    }
    // The four notices are those of the catalogue, which the rules give
    // word for word (sections 16.4, 21.3 and 21.4): the notice on an
    // override, the notice of the recommendations and the two standing
    // notices of the confirmation.
    let held = catalog();
    for text in [
        &held.override_notice,
        &held.recommendations_notice,
        &held.not_confirmed_notice,
        &held.confirmation_lapsed_notice,
    ] {
        assert!(
            document.contains(text.as_str()),
            "the document does not hold: {text}"
        );
        assert!(
            rules.contains(text.as_str()),
            "the architecture does not hold: {text}"
        );
    }
    // What the user confirms: the rows of the table of section 21.3, all of
    // them and in their order.
    let laid_out: Vec<&str> = (super::rules_between("### 21.3 ", "### 21.4 ").lines())
        .map(str::trim_start)
        .skip_while(|line| !line.starts_with("| Laid out | Read from |"))
        .skip(2)
        .take_while(|line| line.starts_with('|'))
        .map(|line| super::cells(line)[0])
        .collect();
    assert_eq!(laid_out, CONFIRMED);
    for item in CONFIRMED {
        assert!(
            document.contains(&flat(item)),
            "the document does not hold: {item}"
        );
    }
    // An own evaluation is never shown as compliant (section 16.4).
    assert!(document.contains("never \"Compliant\"") && rules.contains("never `Compliant`"));
    // The arrangements, the statements and the groups are those of the
    // tables of the architecture, all of them and in their order.
    let column = |section: &str, start: &str, index: usize| -> Vec<String> {
        (section.lines())
            .filter(|line| line.starts_with(start))
            .map(|line| super::cells(line)[index].to_string())
            .collect()
    };
    let scope = super::rules_between("### 1.3 Supported arrangements", "*Outside the scope.*");
    assert_eq!(column(scope, "| (", 1), ARRANGEMENTS);
    let statements = super::rules_between("*Kind `notSubject`.*", "*Kind `ownEvaluation`.*");
    let listed: Vec<String> = (statements.lines())
        .filter(|line| line.starts_with("| `") && !line.starts_with("| `statementType`"))
        .map(|line| super::cells(line)[1].to_string())
        .collect();
    assert_eq!(listed, STATEMENTS);
    let groups = super::rules_between("### 22.5 What the report prints", "## 23. ");
    let listed: Vec<String> = (groups.lines())
        .filter(|line| {
            line.starts_with("| ") && line[2..].starts_with(|c: char| c.is_ascii_digit())
        })
        .map(|line| super::cells(line)[1].to_string())
        .collect();
    assert_eq!(listed, REPORT_GROUPS);

    // The labels of the basis are those of the rules, value by value
    // (section 22, field `origin`), and part 1 gives the four kinds in that
    // order.
    let raw = engineering_basis_markdown();
    let record = rules_between("## 22. The basis record", "### 22.1 ");
    let row = (record.lines())
        .find(|line| line.starts_with("| `origin` |"))
        .unwrap();
    let cell = super::cells(row)[1];
    let shown: Vec<&str> = (cell.split_once("Shown as ").unwrap().1)
        .split('"')
        .skip(1)
        .step_by(2)
        .collect();
    assert_eq!(shown.len(), 4, "{cell}");
    let origins: Vec<BasisOrigin> = (code_names(cell)[..4].iter())
        .map(|name| serde_json::from_value(json!(name)).unwrap())
        .collect();
    assert_eq!(origins, KINDS_OF_BASIS.map(|(origin, _)| origin));
    for ((origin, marks), label) in KINDS_OF_BASIS.iter().zip(&shown) {
        assert_eq!(origin_label(*origin), *label);
        let kind = format!(
            "- \"{}{}\" {marks}",
            label[..1].to_ascii_uppercase(),
            &label[1..]
        );
        assert!(raw.lines().any(|line| line == kind), "no line {kind}");
    }
    // The labels of the effect are its values, written as words.
    let effects = [
        AssumptionEffect::Conservative,
        AssumptionEffect::Neutral,
        AssumptionEffect::LessConservative,
    ]
    .map(|effect| {
        let mut words = String::new();
        for letter in json_name(&effect).chars() {
            if letter.is_ascii_uppercase() {
                words.push(' ');
            }
            words.push(letter.to_ascii_lowercase());
        }
        assert_eq!(effect_label(effect), words);
        words
    });
    // Every line "Basis" and "Effect" of an entry ends with one of them: an
    // entry of the catalogue has one of the first three origins. The lead of
    // part 3 explains the two lines and is no entry.
    let lead_of_part_3: Vec<&str> = lines_under(&raw, &format!("## 3. {}", PARTS[2].0))
        .into_iter()
        .take_while(|line| !line.starts_with("### "))
        .collect();
    let mut labelled = 0;
    for line in (raw.lines()).filter(|line| !lead_of_part_3.contains(line)) {
        labelled += usize::from(line.starts_with("- Basis: ") || line.starts_with("- Effect: "));
        if let Some(label) = line.strip_prefix("- Basis: ") {
            assert!(shown[..3].contains(&label), "{line}");
        }
        if let Some(label) = line.strip_prefix("- Effect: ") {
            assert!(effects.iter().any(|effect| effect == label), "{line}");
        }
    }
    let options: usize = catalog()
        .choices
        .iter()
        .map(|choice| choice.options.len())
        .sum();
    assert_eq!(labelled, 2 * (catalog().assumptions.len() + options));

    // Every section of the design rules that the document cites is a section
    // of the rules.
    let sections = sections_of_the_rules();
    let mut cited = 0;
    for line in raw.lines() {
        for number in cited_sections(line) {
            assert!(
                sections.contains(number.as_str()),
                "the document cites section {number}, which the design rules do not have: {line}"
            );
            cited += 1;
        }
    }
    assert!(cited > 0);
}

/// Without a contact for feature requests nothing is shown (architecture
/// 16.3: an empty constant gives an empty sentence). The document then has
/// no part 5.4 and names no request for support, and nothing else changes.
#[test]
fn engineering_basis_without_a_contact_names_no_request() {
    let mut catalog = catalog();
    catalog.feature_request_sentence.clear();
    let document = render(&catalog);
    assert!(!document.contains("### 5.4") && !document.contains("part 5.4"));
    assert!(!document
        .to_ascii_lowercase()
        .contains("request for support"));
    assert!(document.lines().any(|line| line.starts_with("### 5.3 ")));
    for reason in &catalog.not_supported {
        let lines = lines_under(&document, &format!("#### {}", reason.title));
        let last = list_items(&lines).last().copied().unwrap();
        assert_eq!(
            last,
            format!("- What an override must supply: {}", reason.lifted_by)
        );
    }
    for block in blocks(&document) {
        assert!(sentence_count(&block) <= 4, "{block}");
    }

    // Against the document of the build, where that has a contact: one line
    // is worded anew, the lead of part 5.2, and every other line is a line
    // of the document of the build.
    let full = engineering_basis_markdown();
    if full != document {
        let known: BTreeSet<&str> = full.lines().collect();
        let new: Vec<&str> = (document.lines())
            .filter(|line| !known.contains(line))
            .collect();
        assert_eq!(new.len(), 1, "{new:?}");
        assert!(
            new[0].starts_with("Each reason below gives the message, the way forward that is shown with it and what an override must supply."),
            "{}",
            new[0]
        );
    }
}

/// Below the register entry of the typical X/R curve the document prints
/// the 24 points of `spec/typical-xr.json`, MVA and X/R, in their order
/// (architecture 8.4 and 22.6, item 1; decided by the owner on 2026-12-28:
/// the user who selects the typical X/R accepts the points, and is given
/// them to check against the figure). Neither the document nor the
/// catalogue speaks of a check that is outstanding.
#[test]
fn engineering_basis_prints_the_points_of_the_typical_curve() {
    let spec: serde_json::Value =
        serde_json::from_str(include_str!("../../../../spec/typical-xr.json")).unwrap();
    let points = spec["medium_curve"].as_array().unwrap();
    assert_eq!(points.len(), 24);
    let document = engineering_basis_markdown();
    let entry = (catalog().assumptions.into_iter())
        .find(|entry| entry.id == "typical-x-over-r-curve")
        .expect("the register entry of the curve");
    let heading = (document.lines())
        .find(|line| line.starts_with("#### ") && line.ends_with(&entry.title))
        .expect("the heading of the entry");
    let below = lines_under(&document, heading);
    let rows: Vec<&str> = (below.iter().copied())
        .filter(|line| line.starts_with('|'))
        .skip(2)
        .collect();
    // The MVA as the file holds it, the X/R to the one decimal it was
    // read to.
    let expected: Vec<String> = (points.iter())
        .map(|point| {
            let (mva, x_over_r) = (
                point["mva"].as_f64().unwrap(),
                point["x_over_r"].as_f64().unwrap(),
            );
            format!("| {mva} | {x_over_r:.1} |")
        })
        .collect();
    assert_eq!(rows, expected);
    assert_eq!(rows.first().copied(), Some("| 2.5 | 9.5 |"));
    assert_eq!(rows.last().copied(), Some("| 500 | 48.4 |"));
    // The table stands nowhere else, and after the four lines of the entry.
    assert_eq!(document.matches("| 2.5 | 9.5 |").count(), 1);
    let lead = below
        .iter()
        .position(|line| *line == "**The points of the curve**");
    let how = below
        .iter()
        .position(|line| line.starts_with("- How to change:"));
    assert!(lead > how && how.is_some(), "{lead:?} {how:?}");

    // No marker of a check by the owner is left.
    assert!(spec["source"].get("verified_by_user").is_none());
    let source = spec["source"].to_string();
    for text in [&entry.statement, &document, &source] {
        assert!(!text.contains("not yet checked") && !text.contains("verified_by_user"));
    }
    for text in [&entry.statement, &source] {
        assert!(!text.contains("owner"), "{text}");
    }
    for phrase in [
        "The tool read the 24 points of the curve from the published figure",
        "typical values and not data of the transformer",
        "The user who selects the typical X/R for a transformer accepts them for it",
    ] {
        assert!(entry.statement.contains(phrase), "{phrase}");
    }
}
