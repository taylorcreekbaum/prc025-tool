//! Report generation: Typst markup compiled in-process to PDF.

#[cfg(feature = "pdf")]
mod typst_world;

#[cfg(feature = "pdf")]
pub use typst_world::ReportWorld;

/// Errors from report generation.
#[derive(Debug, thiserror::Error)]
pub enum ReportError {
    #[error("report typesetting failed: {0}")]
    Typeset(String),
    #[error("PDF export failed: {0}")]
    Pdf(String),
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
        let pdf = typst_to_pdf(markup.into(), vec![("oneline.svg".into(), svg.to_vec())], Some((2026, 12, 7))).unwrap();
        assert!(pdf.starts_with(b"%PDF"));
        assert!(pdf.len() > 2000);
        std::fs::write(std::env::temp_dir().join("prc025-probe.pdf"), &pdf).unwrap();
    }
}
