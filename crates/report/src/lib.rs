//! Report generation (architecture 21).
//!
//! [`build_report`] turns a project and its evaluation into a
//! [`ReportModel`]: a serialisable document of sections and blocks that
//! holds texts and plot data of the evaluation and nothing else.
//! [`build_recommendations`] does the same for the separate document
//! "Recommendations" (architecture 21.4). The preview in the user interface
//! and the PDF ([`render_pdf`], native builds only) are two renderings of
//! such a model. No function reads a clock, a file or the network.
//!
//! `build_report` and `build_recommendations` make the two consistency
//! checks of architecture 21.2 and the check of the confirmation of
//! architecture 21.3, in this order, and then build the content: the
//! report in `content`, one function for each part of the content table of
//! architecture 21.1, and the document "Recommendations" in
//! `recommendations`. Every fixed text of the two documents stands in
//! `texts`; the requirements on the one-line diagram are held in `assets`.
//! [`render_pdf`] is not built in this revision.

use prc025_engine::model::Project;
use prc025_engine::result::{CalcStep, Evaluation, RxPlot, Severity, TccPlot};
use prc025_engine::ConfirmationState;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

mod assets;
mod content;
mod recommendations;
mod texts;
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
    /// The plant information of the project is not confirmed, or it was
    /// confirmed for other inputs or with another version of the engine
    /// (architecture 21.3, item 5). Holds the state that
    /// `confirmation_state` gives for the project: `notConfirmed` or
    /// `lapsed`. No report and no recommendations are issued.
    #[error("{}", not_issued(*.0))]
    NotConfirmed(ConfirmationState),
    /// An argument or an asset cannot be used (architecture 21.1).
    #[error("the report cannot be built from these data: {0}")]
    InvalidAssets(String),
    /// The function exists with its final signature; its content is not
    /// built in this revision. Returned by `render_pdf` only.
    #[error("the report is not implemented in this build")]
    NotImplemented,
    #[error("report typesetting failed: {0}")]
    Typeset(String),
    #[error("PDF export failed: {0}")]
    Pdf(String),
}

/// Why no document is issued for a project in this state of its
/// confirmation, as the message of [`ReportError::NotConfirmed`]. The
/// interface shows the standing notice of the catalogue for the state
/// (architecture 21.3, item 4).
fn not_issued(state: ConfirmationState) -> &'static str {
    match state {
        ConfirmationState::Lapsed => {
            "the plant information was confirmed for other inputs or with another version of the tool; no report and no recommendations are issued until the user confirms it again"
        }
        ConfirmationState::NotConfirmed | ConfirmationState::Confirmed => {
            "the plant information is not confirmed; no report and no recommendations are issued until the user confirms it"
        }
    }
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
    /// One non-compliant element in the document "Recommendations": its
    /// present setting and the limit of every available option
    /// (architecture 21.4).
    Recommendation,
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

/// The three checks that every document is built behind, in the order of
/// the rules (architecture 21.2 and 21.3, item 5): the evaluation was
/// calculated from `project`, by the engine linked into this crate, and
/// the plant information of `project` is confirmed. Together they leave one
/// evaluation from which a document is built: the one whose list the user
/// confirmed.
fn check_before_building(project: &Project, evaluation: &Evaluation) -> Result<(), ReportError> {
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
    match prc025_engine::confirmation_state(project) {
        ConfirmationState::Confirmed => Ok(()),
        state => Err(ReportError::NotConfirmed(state)),
    }
}

/// Build the report of an evaluation (architecture 21.1). Pure: the same
/// arguments give the same model. Performs no arithmetic and formats no
/// number.
///
/// Refuses an evaluation that was not calculated from `project`
/// ([`ReportError::StaleEvaluation`]) or by another engine version
/// ([`ReportError::EngineVersionMismatch`]), architecture 21.2, and then a
/// project whose plant information is not confirmed
/// ([`ReportError::NotConfirmed`]), architecture 21.3, and then a
/// one-line diagram that does not meet the requirements on an asset
/// ([`ReportError::InvalidAssets`]). The model holds every part of the
/// content table of architecture 21.1, in its order.
pub fn build_report(
    project: &Project,
    evaluation: &Evaluation,
    assets: &ReportAssets,
) -> Result<ReportModel, ReportError> {
    check_before_building(project, evaluation)?;
    content::report(project, evaluation, assets)
}

/// Build the document "Recommendations" of an evaluation (architecture
/// 21.4): for every non-compliant element the limit of every available
/// option. Pure; performs no arithmetic and formats no number.
///
/// Makes the three checks of [`build_report`], in the same order. The
/// model has the title "Recommendations", the fixed notice of the
/// catalogue at its top and one section for every enabled element that is
/// non-compliant.
pub fn build_recommendations(
    project: &Project,
    evaluation: &Evaluation,
) -> Result<ReportModel, ReportError> {
    check_before_building(project, evaluation)?;
    Ok(recommendations::recommendations(project, evaluation))
}

/// A `ReportError` as JSON, as the browser build hands it on.
fn error_json(error: ReportError) -> String {
    serde_json::to_string(&error).unwrap_or_default()
}

/// A `ReportModel` as JSON. A model holds texts and plot data and always
/// has a JSON form; should it not, the reason is returned as the
/// `ReportError` `invalidAssets`.
fn model_json(model: &ReportModel) -> Result<String, String> {
    serde_json::to_string(model).map_err(|e| invalid_argument("model", e.to_string()))
}

/// The project and the evaluation of a JSON form. An argument that is not
/// one gives [`ReportError::InvalidAssets`] with the reason, as JSON.
fn parse_arguments(
    project_json: &str,
    evaluation_json: &str,
) -> Result<(Project, Evaluation), String> {
    let project = prc025_engine::parse_project(project_json)
        .map_err(|e| invalid_argument("project", e.to_string()))?;
    let evaluation: Evaluation = serde_json::from_str(evaluation_json)
        .map_err(|e| invalid_argument("evaluation", e.to_string()))?;
    Ok((project, evaluation))
}

fn invalid_argument(what: &str, reason: String) -> String {
    error_json(ReportError::InvalidAssets(format!("{what}: {reason}")))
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
    let (project, evaluation) = parse_arguments(project_json, evaluation_json)?;
    let assets: ReportAssets =
        serde_json::from_str(assets_json).map_err(|e| invalid_argument("assets", e.to_string()))?;
    let model = build_report(&project, &evaluation, &assets).map_err(error_json)?;
    model_json(&model)
}

/// JSON in, JSON out form of [`build_recommendations`] for the browser
/// build: the `ReportModel` as JSON, or the `ReportError` as JSON.
/// Arguments that are not a project and an evaluation give
/// [`ReportError::InvalidAssets`] with the reason.
pub fn build_recommendations_json(
    project_json: &str,
    evaluation_json: &str,
) -> Result<String, String> {
    let (project, evaluation) = parse_arguments(project_json, evaluation_json)?;
    let model = build_recommendations(&project, &evaluation).map_err(error_json)?;
    model_json(&model)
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
#[path = "tests/samples.rs"]
mod samples;

#[cfg(test)]
#[path = "tests/content.rs"]
mod content_tests;

#[cfg(test)]
mod contract_tests {
    use super::*;
    use prc025_engine::model::Confirmation;
    use prc025_engine::{confirmation_state, evaluate, new_project, study_fingerprint};

    /// The record the interface writes when the user confirms the plant
    /// information laid out from `evaluation` (architecture 21.3, item 1).
    fn confirmed(mut project: Project, evaluation: &Evaluation) -> Project {
        project.confirmation = Some(Confirmation {
            by: "A. Reviewer".to_string(),
            date: "2026-12-21".to_string(),
            fingerprint: evaluation.input_fingerprint.clone(),
            engine_version: evaluation.engine_version.clone(),
            states: Vec::new(),
        });
        project
    }

    /// Both documents, as (report, recommendations).
    fn both(project: &Project, evaluation: &Evaluation) -> [Result<ReportModel, ReportError>; 2] {
        [
            build_report(project, evaluation, &ReportAssets::default()),
            build_recommendations(project, evaluation),
        ]
    }

    /// Architecture 21.2 and 21.3, item 5: neither document is built from
    /// an evaluation of other study data or of another engine version, nor
    /// for a project whose plant information is not confirmed; the three
    /// checks are made in this order, and a project that passes all three
    /// has both documents.
    ///
    /// Fails when a document is built for a stale evaluation, another
    /// engine version, a project without a record or with a lapsed one;
    /// when the confirmation is checked before the fingerprint or the
    /// version; when the error does not carry the state; when the two
    /// functions differ; and when a confirmed project is refused or
    /// answered with "not implemented".
    #[test]
    fn documents_are_refused_in_the_order_of_the_checks() {
        let fresh = new_project();
        let evaluation = evaluate(&fresh);
        assert_eq!(evaluation.input_fingerprint, study_fingerprint(&fresh));
        let project = confirmed(fresh.clone(), &evaluation);
        // The record is outside the fingerprint: the evaluation is that of
        // the confirmed project as well.
        assert_eq!(study_fingerprint(&project), evaluation.input_fingerprint);
        assert_eq!(confirmation_state(&project), ConfirmationState::Confirmed);
        // Confirmed: all three checks pass, and each document is built for
        // this evaluation.
        let titles = ["Relay loadability evaluation", "Recommendations"];
        for (built, title) in both(&project, &evaluation).into_iter().zip(titles) {
            let model = built.unwrap();
            assert_eq!(model.title, title);
            assert_eq!(model.input_fingerprint, evaluation.input_fingerprint);
            assert_eq!(model.engine_version, prc025_engine::version());
            assert!(!model.sections.is_empty());
        }

        // 3. Not confirmed: no record, or a record without a name.
        let not_confirmed = Err(ReportError::NotConfirmed(ConfirmationState::NotConfirmed));
        for built in both(&fresh, &evaluation) {
            assert_eq!(built, not_confirmed);
        }
        let mut unnamed = project.clone();
        unnamed.confirmation.as_mut().unwrap().by = " ".to_string();
        for built in both(&unnamed, &evaluation) {
            assert_eq!(built, not_confirmed);
        }

        // 3. Lapsed: an input was changed after the confirmation and the
        // project was evaluated again. The evaluation is that of the
        // project; the record is not.
        let mut changed = project.clone();
        changed.info.revision.push('B');
        let again = evaluate(&changed);
        for built in both(&changed, &again) {
            assert_eq!(
                built,
                Err(ReportError::NotConfirmed(ConfirmationState::Lapsed))
            );
        }

        // 1. A stale evaluation is refused first, whatever the record says:
        // with the changed project and the first evaluation the record has
        // lapsed as well.
        for project in [&changed, &confirmed(changed.clone(), &again)] {
            for built in both(project, &evaluation) {
                match built {
                    Err(ReportError::StaleEvaluation {
                        project_fingerprint,
                        evaluation_fingerprint,
                    }) => {
                        assert_eq!(project_fingerprint, study_fingerprint(&changed));
                        assert_eq!(evaluation_fingerprint, evaluation.input_fingerprint);
                    }
                    other => panic!("{other:?}"),
                }
            }
        }
        // Stale and of another engine version at once: the fingerprints
        // are compared first, as the errors are listed (21.1, item 6).
        let mut stale_and_other = evaluation.clone();
        stale_and_other.engine_version = "0.0.0-other".to_string();
        for built in both(&changed, &stale_and_other) {
            assert!(
                matches!(built, Err(ReportError::StaleEvaluation { .. })),
                "{built:?}"
            );
        }

        // 2. Another engine version is refused before the confirmation is
        // read: without a record, and with a record made for that version,
        // which is lapsed for this engine.
        let mut other_engine = evaluation.clone();
        other_engine.engine_version = "0.0.0-other".to_string();
        let for_other = confirmed(fresh.clone(), &other_engine);
        assert_eq!(confirmation_state(&for_other), ConfirmationState::Lapsed);
        for project in [&fresh, &for_other, &project] {
            for built in both(project, &other_engine) {
                assert_eq!(
                    built,
                    Err(ReportError::EngineVersionMismatch {
                        evaluation: "0.0.0-other".to_string(),
                        report: prc025_engine::version().to_string(),
                    })
                );
            }
        }
        // With the evaluation of this engine that record is what is left.
        for built in both(&for_other, &evaluation) {
            assert_eq!(
                built,
                Err(ReportError::NotConfirmed(ConfirmationState::Lapsed))
            );
        }
    }

    /// The JSON forms return the model as JSON, and the error as JSON with
    /// the state of the confirmation where that is the reason.
    ///
    /// Fails when a JSON form answers otherwise than its function, when
    /// the state is not carried under `notConfirmed`, when the JSON of a
    /// model does not read back as the model of the function, and when an
    /// argument that cannot be read is not reported as such.
    #[test]
    fn json_forms_return_the_error_as_json() {
        let fresh = new_project();
        let evaluation = evaluate(&fresh);
        let evaluation_json = serde_json::to_string(&evaluation).unwrap();
        let forms = |project: &Project| {
            let project_json = serde_json::to_string(project).unwrap();
            [
                build_report_json(&project_json, &evaluation_json, "{}").unwrap_err(),
                build_recommendations_json(&project_json, &evaluation_json).unwrap_err(),
            ]
        };
        for error in forms(&fresh) {
            assert_eq!(error, "{\"notConfirmed\":\"notConfirmed\"}");
            let back: ReportError = serde_json::from_str(&error).unwrap();
            assert_eq!(
                back,
                ReportError::NotConfirmed(ConfirmationState::NotConfirmed)
            );
        }
        let project = confirmed(fresh.clone(), &evaluation);
        let confirmed_json = serde_json::to_string(&project).unwrap();
        let report: ReportModel = serde_json::from_str(
            &build_report_json(&confirmed_json, &evaluation_json, "{}").unwrap(),
        )
        .unwrap();
        assert_eq!(
            Ok(report),
            build_report(&project, &evaluation, &ReportAssets::default())
        );
        let recommendations: ReportModel = serde_json::from_str(
            &build_recommendations_json(&confirmed_json, &evaluation_json).unwrap(),
        )
        .unwrap();
        assert_eq!(
            Ok(recommendations),
            build_recommendations(&project, &evaluation)
        );
        let project_json = serde_json::to_string(&fresh).unwrap();
        for error in [
            build_report_json(&project_json, "{}", "{}").unwrap_err(),
            build_recommendations_json(&project_json, "{}").unwrap_err(),
        ] {
            assert!(
                error.starts_with("{\"invalidAssets\":\"evaluation: "),
                "{error}"
            );
        }
        let error = build_recommendations_json("[]", &evaluation_json).unwrap_err();
        assert!(
            error.starts_with("{\"invalidAssets\":\"project: "),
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
        assert_eq!(
            serde_json::to_value(ReportSectionKind::Recommendation).unwrap(),
            "recommendation"
        );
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
        let lapsed =
            serde_json::to_value(ReportError::NotConfirmed(ConfirmationState::Lapsed)).unwrap();
        assert_eq!(lapsed["notConfirmed"], "lapsed");
        // The message names the reason and uses the words of the rules for
        // the person at the tool.
        for state in [ConfirmationState::NotConfirmed, ConfirmationState::Lapsed] {
            let message = ReportError::NotConfirmed(state).to_string();
            assert!(message.contains("until the user confirms it"), "{message}");
        }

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
        let error_ts = ReportError::export_to_string(&cfg).unwrap();
        for name in ["staleEvaluation", "\"notConfirmed\": ConfirmationState"] {
            assert!(error_ts.contains(name), "ReportError.ts lacks {name}");
        }
        assert!(ReportSectionKind::export_to_string(&cfg)
            .unwrap()
            .contains("\"recommendation\""));
    }

    /// Words used (architecture, before statement 1; owner's addition of
    /// 2026-12-20): the tool does not assume that the user is an engineer,
    /// and this crate says "the user". The engine holds the same check over
    /// its own texts and bindings.
    ///
    /// Fails when the source of this crate, outside its tests, calls the
    /// person at the tool an engineer: in the name or a doc comment of a
    /// type, a field or a variant that is exported to TypeScript (the
    /// declaration of a binding does not carry the comment of a variant,
    /// so the source is read), or in a message.
    #[test]
    fn the_report_says_the_user_and_not_the_engineer() {
        // Every place where the word stands outside "engineering", with
        // its line. `EngineError`, the error type of the engine, holds the
        // letters without the word.
        fn found(text: &str) -> Vec<String> {
            let lower = text.to_ascii_lowercase();
            (lower.match_indices("engineer"))
                .filter(|(at, word)| {
                    !lower[at + word.len()..].starts_with("ing")
                        && !text[*at..].starts_with("EngineError")
                })
                .map(|(at, _)| {
                    let from = text[..at].rfind('\n').map_or(0, |start| start + 1);
                    let to = text[at..].find('\n').map_or(text.len(), |end| at + end);
                    text[from..to].trim().to_string()
                })
                .collect()
        }
        let none = Vec::<String>::new();
        assert_eq!(found("/// The engineer's document.").len(), 1);
        assert_eq!(found("Engineering basis, EngineError"), none);

        let sources = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let mut exported = 0;
        for entry in std::fs::read_dir(&sources).unwrap() {
            let path = entry.unwrap().path();
            if path.extension().is_none_or(|extension| extension != "rs") {
                continue;
            }
            let source = std::fs::read_to_string(&path).unwrap();
            // The tests follow the code of a file; they hold names of
            // persons and the examples of this check, which are data.
            let tests = ["\n#[cfg(test)]", "\n#[cfg(all(test"];
            let end = (tests.iter().filter_map(|mark| source.find(mark))).min();
            let code = &source[..end.unwrap_or(source.len())];
            assert_eq!(found(code), none, "{}", path.display());
            exported += code.matches("#[ts(export)]").count();
        }
        // The part that was read holds the exported types of the crate.
        assert_eq!(exported, 7);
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
