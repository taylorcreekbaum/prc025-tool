//! Tests of `docs/engineering-basis.md` (architecture 22.6): the file is the
//! rendering of the catalogue, it holds every text of the catalogue that it
//! is written from, it is worded for the reader, it reads on a narrow
//! screen, and what it quotes from the interface and the report is in the
//! architecture.

use super::basis::{address_domain, reader_texts, wording_fault};
use super::{flat, ARCHITECTURE};
use crate::basis_doc::{
    effect_label, engineering_basis_markdown, origin_label, paragraphs, sentences, ARRANGEMENTS,
    GENERATED, PARTS, REPORT_GROUPS, STATEMENTS, TITLE,
};
use crate::catalog::{AssumptionEffect, AssumptionOrigin, FEATURE_REQUEST_CONTACT};
use crate::{catalog, evaluate, new_project};

/// The file, from the root of the repository.
const FILE: &str = "docs/engineering-basis.md";

/// How the file is written anew.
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
/// generated and how. It has the seven parts in their order, and the first
/// citation of the design rules says where they are.
#[test]
fn engineering_basis_names_its_source_and_its_parts() {
    let document = engineering_basis_markdown();
    let mut lines = document.lines();
    assert_eq!(lines.next(), Some(format!("# {TITLE}").as_str()));
    assert_eq!(lines.next(), Some(""));
    let generated = lines.next().unwrap();
    assert_eq!(generated, GENERATED);
    assert!(generated.contains("generated"));
    assert!(generated.ends_with(UPDATE), "{generated}");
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
            format!("- Basis: {}", origin_label(entry.origin)),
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
        for option in &choice.options {
            let is_default = option.id == choice.default_option;
            let lead = (document.lines())
                .find(|line| line.contains(&format!("option: {}", option.label)))
                .unwrap_or_else(|| panic!("no option {}", option.label));
            assert_eq!(lead.contains("the default"), is_default, "{lead}");
            assert_eq!(
                lead.contains("the more conservative option"),
                option.effect == AssumptionEffect::Conservative,
                "{lead}"
            );
            holds("the statement of an option", &option.statement);
        }
    }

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
    assert!(!FEATURE_REQUEST_CONTACT.is_empty());
    holds("the request for support", &catalog.feature_request_sentence);

    // Every option of Table 1 that an override may name is in the boundary
    // of its family, and every derived cell is listed.
    for family in &catalog.families {
        for option in &family.options {
            assert!(catalog.options.iter().any(|known| known.id == *option));
        }
    }
    for cell in catalog
        .derived_cells
        .iter()
        .filter(|cell| !cell.options.is_empty())
    {
        let word = if cell.options.len() == 1 {
            "Option"
        } else {
            "Options"
        };
        let (last, first) = cell.options.split_last().unwrap();
        let options = if first.is_empty() {
            last.clone()
        } else {
            format!("{} and {last}", first.join(", "))
        };
        let end = format!(": {word} {options}");
        assert!(
            (document.lines()).any(|line| line.starts_with("  - ") && line.ends_with(&end)),
            "no derived cell reads{end}"
        );
    }

    // The counts that the introduction states.
    for origin in [
        AssumptionOrigin::StandardText,
        AssumptionOrigin::StandardWorkedExample,
        AssumptionOrigin::EngineeringJudgement,
    ] {
        let count = (catalog.assumptions.iter())
            .filter(|entry| entry.origin == origin)
            .count();
        holds("a count", &format!("{count} {}", origin_label(origin)));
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
/// e-mail address, the tool never as "we". The two places that must name a
/// file or an address are the line that says how the file is generated and
/// the paragraphs that say where the design rules and the Issues page are.
#[test]
fn engineering_basis_is_worded_for_the_reader() {
    let catalog = catalog();
    let document = engineering_basis_markdown();
    assert!(!document.contains('`'), "code font");
    assert_eq!(address_domain(&document), None);
    let contact = FEATURE_REQUEST_CONTACT.trim();
    let mut faults: Vec<String> = Vec::new();
    for (number, line) in document.lines().enumerate() {
        if line.trim().is_empty() || line == GENERATED {
            continue;
        }
        assert_eq!(
            line,
            line.trim_end(),
            "line {} ends in white space",
            number + 1
        );
        let text = plain(line)
            .replace("docs/architecture.md", "of the design rules")
            .replace(contact, "the Issues page");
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
        if block == GENERATED {
            continue;
        }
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
        "choice of the engineer",
        "default of the software",
        "selected by the engineer",
        "extends Table 1",
        "more conservative",
        "Compliance choices",
        "Engineer's determination",
        "Elected option",
        "Compliant (override)",
        "Non-compliant (override)",
        "Not applicable (engineer's statement)",
        "Evaluated by the engineer",
        "Excluded (override)",
        "Not applicable (override)",
        "determined by the tool",
        "set by the engineer",
        "compliant by the engineer's override",
        "non-compliant by the engineer's override",
        "evaluated by the engineer",
        "by the engineer's statement",
        "Compliant, 2 by override",
        "Add assumption",
        "Edit wording",
        "Engineer's wording",
        "Engineer's wording, written for:",
        "Basis of the study",
        "\"None.\"",
        "MW and Mvar including the 115 %, 130 % or 150 % of the row",
        "kV line-to-line",
        "Each arrangement may have UATs, a two-winding or three-winding GSU, and relays at the generator terminals, on either side of the GSU, on the high-voltage side of a UAT and on the Elements that connect the GSU to the Transmission system.",
        "No review step follows",
        "The tool does not guess.",
        "no dynamic simulation, no short-circuit calculation and no coordination study",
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
}
