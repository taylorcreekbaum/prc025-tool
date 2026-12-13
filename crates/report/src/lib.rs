//! Report generation (architecture 21).
//!
//! [`build_report`] turns a project and its evaluation into a
//! [`ReportModel`]: a serialisable document of sections and blocks that
//! holds texts and plot data of the evaluation and nothing else. The preview
//! in the user interface and the PDF ([`render_pdf`], native builds only)
//! are two renderings of that model. Neither function reads a clock, a file
//! or the network.
//!
//! State of this revision: the types and the signatures are fixed.
//! `build_report` makes the consistency checks of architecture 21.2 and then
//! returns [`ReportError::NotImplemented`]; the content of the report is
//! built together with the calculation engine.

use prc025_engine::model::Project;
use prc025_engine::result::{CalcStep, Evaluation, RxPlot, Severity, TccPlot};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[cfg(feature = "pdf")]
mod typst_world;

#[cfg(feature = "pdf")]
pub use typst_world::ReportWorld;

/// Version of this crate, printed with the engine version on every page.
pub fn version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

/// Errors from report generation. Serialisable, so that the browser build
/// can hand the reason to the user interface.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum ReportError {
    /// The evaluation was not calculated from this project: the fingerprint
    /// of the study data differs (architecture 21.2).
    #[error("the evaluation does not belong to this project: the study data have changed since it was calculated (project {project_fingerprint}, evaluation {evaluation_fingerprint})")]
    #[serde(rename_all = "camelCase")]
    StaleEvaluation {
        project_fingerprint: String,
        evaluation_fingerprint: String,
    },
    /// The evaluation was calculated by another version of the engine than
    /// the one linked into the report crate.
    #[error("the evaluation was calculated by engine version {evaluation}; this report is built with engine version {report}")]
    EngineVersionMismatch { evaluation: String, report: String },
    /// An argument or an asset cannot be used (architecture 21.1).
    #[error("the report cannot be built from these data: {0}")]
    InvalidAssets(String),
    /// The function exists with its final signature; its content is not
    /// built in this revision.
    #[error("the report is not implemented in this build")]
    NotImplemented,
    #[error("report typesetting failed: {0}")]
    Typeset(String),
    #[error("PDF export failed: {0}")]
    Pdf(String),
}

/// What the engine does not have and the report needs.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct ReportAssets {
    /// The one-line diagram as drawn by the user interface: one SVG
    /// document, no `foreignObject`, no script, no external reference, text
    /// in the font bundled with the report or converted to outlines. `None`
    /// leaves the diagram section out.
    pub diagram_svg: Option<String>,
}

/// The report as data: what was evaluated, and the sections to print.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ReportModel {
    /// Standard evaluated against, e.g. `PRC-025-2`.
    pub standard: String,
    /// Version of the engine that calculated the evaluation.
    pub engine_version: String,
    /// Version of the report crate that built this model.
    pub report_version: String,
    /// File format version of the project.
    pub schema_version: u32,
    /// Fingerprint of the study data (architecture 21.2).
    pub input_fingerprint: String,
    pub title: String,
    /// Printed on every page: the fingerprint and both versions.
    pub footer: String,
    /// In printing order.
    pub sections: Vec<ReportSection>,
}

/// Part of the report a section belongs to (architecture 21.1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum ReportSectionKind {
    /// Entity, facility, document number, revision, signatories, history.
    Identification,
    /// Standard, versions, fingerprint, study settings, configurations.
    Basis,
    /// The one-line diagram.
    Diagram,
    /// Status, governing option and margin by device and element.
    Summary,
    /// One protective element in full.
    Element,
    /// Elements not supported: each reason with its message and the
    /// equipment concerned, and how it was resolved.
    NotSupported,
    Exclusions,
    /// The register entries applied.
    Assumptions,
    /// Diagnostics and missing inputs.
    Diagnostics,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ReportSection {
    /// Unique within the report and the same for the same project, so that
    /// the preview can link to it.
    pub id: String,
    pub kind: ReportSectionKind,
    pub title: String,
    /// `ElementResult.element_id` for a section of kind `element`.
    pub element_id: Option<String>,
    pub blocks: Vec<ReportBlock>,
}

/// A label and its value, both as text.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ReportField {
    pub label: String,
    pub value: String,
}

/// One piece of a section. Every text is a text of the evaluation or of the
/// project (a `Quantity.text`, a statement, a name); the report formats no
/// number.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "camelCase")]
#[ts(export)]
pub enum ReportBlock {
    Paragraph {
        text: String,
    },
    /// Label and value pairs, one per line.
    Fields {
        rows: Vec<ReportField>,
    },
    /// A table of texts: every row has one cell per column.
    Table {
        caption: String,
        columns: Vec<String>,
        rows: Vec<Vec<String>>,
    },
    /// A calculation, step by step.
    Steps {
        caption: String,
        steps: Vec<CalcStep>,
    },
    /// R-X diagram of a distance element, drawn from the points the user
    /// interface draws.
    RxPlot {
        caption: String,
        plot: RxPlot,
    },
    /// Time-current diagram of an element or a device.
    TccPlot {
        caption: String,
        plot: TccPlot,
    },
    /// The one-line diagram of `ReportAssets`.
    Diagram {
        caption: String,
        svg: String,
    },
    /// A diagnostic, a missing input or a mark such as "claimed, not
    /// verified by the tool".
    Notice {
        severity: Severity,
        text: String,
    },
}

/// Build the report of an evaluation (architecture 21.1). Pure: the same
/// arguments give the same model. Performs no arithmetic and formats no
/// number.
///
/// Refuses an evaluation that was not calculated from `project`
/// ([`ReportError::StaleEvaluation`]) or by another engine version
/// ([`ReportError::EngineVersionMismatch`]), architecture 21.2. The content
/// is not built in this revision: after the two checks the result is
/// [`ReportError::NotImplemented`].
pub fn build_report(
    project: &Project,
    evaluation: &Evaluation,
    assets: &ReportAssets,
) -> Result<ReportModel, ReportError> {
    let project_fingerprint = prc025_engine::study_fingerprint(project);
    if project_fingerprint != evaluation.input_fingerprint {
        return Err(ReportError::StaleEvaluation {
            project_fingerprint,
            evaluation_fingerprint: evaluation.input_fingerprint.clone(),
        });
    }
    if evaluation.engine_version != prc025_engine::version() {
        return Err(ReportError::EngineVersionMismatch {
            evaluation: evaluation.engine_version.clone(),
            report: prc025_engine::version().to_string(),
        });
    }
    let _ = assets;
    Err(ReportError::NotImplemented)
}

/// JSON in, JSON out form of [`build_report`] for the browser build: the
/// `ReportModel` as JSON, or the `ReportError` as JSON. Arguments that are
/// not a project, an evaluation and report assets give
/// [`ReportError::InvalidAssets`] with the reason.
pub fn build_report_json(
    project_json: &str,
    evaluation_json: &str,
    assets_json: &str,
) -> Result<String, String> {
    let error = |e: ReportError| serde_json::to_string(&e).expect("a report error serialises");
    let invalid =
        |what: &str, reason: String| error(ReportError::InvalidAssets(format!("{what}: {reason}")));
    let project = prc025_engine::parse_project(project_json)
        .map_err(|e| invalid("project", e.to_string()))?;
    let evaluation: Evaluation =
        serde_json::from_str(evaluation_json).map_err(|e| invalid("evaluation", e.to_string()))?;
    let assets: ReportAssets =
        serde_json::from_str(assets_json).map_err(|e| invalid("assets", e.to_string()))?;
    let model = build_report(&project, &evaluation, &assets).map_err(error)?;
    Ok(serde_json::to_string(&model).expect("a report model serialises"))
}

/// Render a report model to PDF bytes (architecture 21.1). `today` is
/// (year, month, day): the report reads no clock. Native builds only. Not
/// built in this revision: the result is [`ReportError::NotImplemented`].
#[cfg(feature = "pdf")]
pub fn render_pdf(model: &ReportModel, today: (i32, u8, u8)) -> Result<Vec<u8>, ReportError> {
    let _ = (model, today);
    Err(ReportError::NotImplemented)
}

/// Compile Typst markup (plus virtual files) to PDF bytes.
#[cfg(feature = "pdf")]
pub fn typst_to_pdf(
    markup: String,
    files: Vec<(String, Vec<u8>)>,
    today: Option<(i32, u8, u8)>,
) -> Result<Vec<u8>, ReportError> {
    use typst_layout::PagedDocument;
    use typst_pdf::PdfOptions;
    let world = ReportWorld::new(markup, files, today);
    let doc: PagedDocument = typst::compile(&world)
        .output
        .map_err(|errs| ReportError::Typeset(join(errs.iter().map(|e| e.message.to_string()))))?;
    typst_pdf::pdf(&doc, &PdfOptions::default())
        .map_err(|errs| ReportError::Pdf(join(errs.iter().map(|e| e.message.to_string()))))
}

#[cfg(feature = "pdf")]
fn join(it: impl Iterator<Item = String>) -> String {
    it.collect::<Vec<_>>().join("; ")
}

#[cfg(test)]
mod contract_tests {
    use super::*;
    use prc025_engine::{evaluate, new_project, study_fingerprint};

    /// Architecture 21.2: a report is never built from an evaluation of
    /// other study data or of another engine version.
    #[test]
    fn build_report_checks_the_evaluation_before_anything_else() {
        let project = new_project();
        let evaluation = evaluate(&project);
        let assets = ReportAssets::default();
        assert_eq!(evaluation.input_fingerprint, study_fingerprint(&project));
        // Content is not built in this revision.
        assert_eq!(
            build_report(&project, &evaluation, &assets),
            Err(ReportError::NotImplemented)
        );

        let mut changed = project.clone();
        changed.info.revision.push('B');
        match build_report(&changed, &evaluation, &assets) {
            Err(ReportError::StaleEvaluation {
                project_fingerprint,
                evaluation_fingerprint,
            }) => {
                assert_eq!(project_fingerprint, study_fingerprint(&changed));
                assert_eq!(evaluation_fingerprint, evaluation.input_fingerprint);
            }
            other => panic!("{other:?}"),
        }

        let mut other_engine = evaluation.clone();
        other_engine.engine_version = "0.0.0-other".to_string();
        assert_eq!(
            build_report(&project, &other_engine, &assets),
            Err(ReportError::EngineVersionMismatch {
                evaluation: "0.0.0-other".to_string(),
                report: prc025_engine::version().to_string(),
            })
        );
    }

    #[test]
    fn json_form_returns_the_error_as_json() {
        let project = new_project();
        let project_json = serde_json::to_string(&project).unwrap();
        let evaluation_json = serde_json::to_string(&evaluate(&project)).unwrap();
        let error = build_report_json(&project_json, &evaluation_json, "{}").unwrap_err();
        assert_eq!(error, "\"notImplemented\"");
        let back: ReportError = serde_json::from_str(&error).unwrap();
        assert_eq!(back, ReportError::NotImplemented);
        let error = build_report_json(&project_json, "{}", "{}").unwrap_err();
        assert!(
            error.starts_with("{\"invalidAssets\":\"evaluation: "),
            "{error}"
        );
    }

    /// The model, the assets and the error are part of the contract: they
    /// round-trip through JSON with the documented names and export to
    /// TypeScript.
    #[test]
    fn report_types_serialise_and_export() {
        let model = ReportModel {
            standard: "PRC-025-2".to_string(),
            engine_version: prc025_engine::version().to_string(),
            report_version: version().to_string(),
            schema_version: 2,
            input_fingerprint: "00".repeat(32),
            title: "Relay loadability evaluation".to_string(),
            footer: "PRC-025-2 | engine 0.1.0 | report 0.1.0 | 0000".to_string(),
            sections: vec![ReportSection {
                id: "element-e21".to_string(),
                kind: ReportSectionKind::Element,
                title: "21P1".to_string(),
                element_id: Some("e21".to_string()),
                blocks: vec![
                    ReportBlock::Paragraph {
                        text: "On the GSU.".to_string(),
                    },
                    ReportBlock::Fields {
                        rows: vec![ReportField {
                            label: "Limit".to_string(),
                            value: "7.735 ohm sec".to_string(),
                        }],
                    },
                    ReportBlock::Table {
                        caption: "Options".to_string(),
                        columns: vec!["Option".to_string(), "Margin".to_string()],
                        rows: vec![vec!["1b".to_string(), "+10.8 %".to_string()]],
                    },
                    ReportBlock::Steps {
                        caption: "Option 1b".to_string(),
                        steps: Vec::new(),
                    },
                    ReportBlock::Diagram {
                        caption: "One-line diagram".to_string(),
                        svg: "<svg xmlns=\"http://www.w3.org/2000/svg\"/>".to_string(),
                    },
                    ReportBlock::Notice {
                        severity: Severity::Warning,
                        text: "Claimed, not verified by the tool.".to_string(),
                    },
                ],
            }],
        };
        let json = serde_json::to_value(&model).unwrap();
        assert_eq!(json["sections"][0]["kind"], "element");
        assert_eq!(json["sections"][0]["elementId"], "e21");
        assert_eq!(json["sections"][0]["blocks"][2]["type"], "table");
        assert_eq!(json["sections"][0]["blocks"][5]["severity"], "warning");
        let back: ReportModel = serde_json::from_value(json).unwrap();
        assert_eq!(back, model);

        let assets: ReportAssets = serde_json::from_str("{}").unwrap();
        assert_eq!(assets, ReportAssets::default());
        assert_eq!(
            serde_json::to_value(ReportAssets {
                diagram_svg: Some("<svg/>".to_string())
            })
            .unwrap()["diagramSvg"],
            "<svg/>"
        );
        let stale = serde_json::to_value(ReportError::StaleEvaluation {
            project_fingerprint: "a".to_string(),
            evaluation_fingerprint: "b".to_string(),
        })
        .unwrap();
        assert_eq!(stale["staleEvaluation"]["projectFingerprint"], "a");

        let cfg = ts_rs::Config::default();
        let model_ts = ReportModel::export_to_string(&cfg).unwrap();
        for name in ["inputFingerprint", "ReportSection", "reportVersion"] {
            assert!(model_ts.contains(name), "ReportModel.ts lacks {name}");
        }
        let block_ts = ReportBlock::export_to_string(&cfg).unwrap();
        for name in ["\"rxPlot\"", "\"tccPlot\"", "CalcStep", "\"notice\""] {
            assert!(block_ts.contains(name), "ReportBlock.ts lacks {name}");
        }
        assert!(ReportAssets::export_to_string(&cfg)
            .unwrap()
            .contains("diagramSvg"));
        assert!(ReportError::export_to_string(&cfg)
            .unwrap()
            .contains("staleEvaluation"));
    }

    #[cfg(feature = "pdf")]
    #[test]
    fn render_pdf_has_its_signature() {
        let model = ReportModel {
            standard: String::new(),
            engine_version: String::new(),
            report_version: String::new(),
            schema_version: 2,
            input_fingerprint: String::new(),
            title: String::new(),
            footer: String::new(),
            sections: Vec::new(),
        };
        assert_eq!(
            render_pdf(&model, (2026, 12, 7)),
            Err(ReportError::NotImplemented)
        );
    }
}

#[cfg(all(test, feature = "pdf"))]
mod tests {
    use super::*;

    #[test]
    fn compiles_markup_with_math_table_and_svg() {
        let svg = br##"<svg xmlns="http://www.w3.org/2000/svg" width="120" height="60" viewBox="0 0 120 60"><circle cx="30" cy="30" r="20" fill="none" stroke="#000"/><text x="60" y="34" font-size="12">G1</text></svg>"##;
        let markup = r#"
#set page(paper: "us-letter", margin: 2cm, numbering: "1 / 1")
#set text(size: 10pt)
= PRC-025-2 Evidence
#datetime.today().display()
$ Z_"limit" = V^2 / (1.15 dot S) $
#table(columns: 2, [Item], [Value], [MW], [700.0])
#image("oneline.svg", width: 4cm)
"#;
        let pdf = typst_to_pdf(
            markup.into(),
            vec![("oneline.svg".into(), svg.to_vec())],
            Some((2026, 12, 7)),
        )
        .unwrap();
        assert!(pdf.starts_with(b"%PDF"));
        assert!(pdf.len() > 2000);
        std::fs::write(std::env::temp_dir().join("prc025-probe.pdf"), &pdf).unwrap();
    }
}
