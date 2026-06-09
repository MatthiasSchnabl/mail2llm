//! Markdown rendering for [`NormalizedDocument`] (PDF spike).

use std::path::{Path, PathBuf};

use crate::model_document::NormalizedDocument;
use crate::warnings::ConversionWarning;

/// Render a [`NormalizedDocument`] as Markdown.
pub fn render_message(document: &NormalizedDocument) -> String {
    let mut out = String::new();
    let title = document.display_title();
    out.push_str("# ");
    out.push_str(&escape_heading_text(title));
    out.push('\n');
    render_metadata_section(&mut out, document);
    render_body_section(&mut out, document);
    render_warnings_section(&mut out, &document.warnings);
    out
}

/// Deterministic output path for a source PDF under `output_dir`.
pub fn doc_md_output_path(output_dir: &Path, source_pdf: &Path) -> PathBuf {
    crate::paths::MailOutputPaths::new(output_dir, source_pdf, source_pdf).markdown()
}

fn render_metadata_section(out: &mut String, document: &NormalizedDocument) {
    out.push_str("\n## Metadata\n");
    writeln_metadata(out, "Source", &document.source_path.display().to_string());
    writeln_metadata(out, "Format", "Pdf");
    writeln_metadata(out, "Author", &optional_str(document.author.as_deref()));
    writeln_metadata(
        out,
        "Pages",
        &document
            .page_count
            .map(|n| n.to_string())
            .unwrap_or_else(|| "—".into()),
    );
    writeln_metadata(out, "Created", &optional_str(document.created.as_deref()));
}

fn render_body_section(out: &mut String, document: &NormalizedDocument) {
    out.push_str("\n## Body\n");
    if document.body_markdown.trim().is_empty() {
        out.push_str("_No extractable text content._\n");
    } else {
        out.push_str(&document.body_markdown);
        if !document.body_markdown.ends_with('\n') {
            out.push('\n');
        }
    }
}

fn render_warnings_section(out: &mut String, warnings: &[ConversionWarning]) {
    if warnings.is_empty() {
        return;
    }
    out.push_str("\n## Warnings\n");
    for warning in warnings {
        out.push_str("- **[");
        out.push_str(warning.code.as_str());
        out.push_str("]** ");
        out.push_str(&warning.message);
        out.push('\n');
    }
}

fn writeln_metadata(out: &mut String, key: &str, value: &str) {
    out.push_str("- ");
    out.push_str(key);
    out.push_str(": ");
    out.push_str(value);
    out.push('\n');
}

fn optional_str(value: Option<&str>) -> String {
    value.filter(|s| !s.is_empty()).unwrap_or("—").to_string()
}

fn escape_heading_text(text: &str) -> String {
    text.replace('\n', " ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model_document::{DocumentFormat, NormalizedDocument};
    use std::path::PathBuf;

    #[test]
    fn plain_text_renders_markdown_sections() {
        let doc = NormalizedDocument {
            source_path: PathBuf::from("/in/plain.pdf"),
            source_format: DocumentFormat::Pdf,
            title: Some("Test".into()),
            author: None,
            created: None,
            page_count: Some(1),
            body_markdown: "Hello fixture body".into(),
            warnings: Vec::new(),
        };
        let md = render_message(&doc);
        assert!(md.contains("## Metadata"));
        assert!(md.contains("## Body"));
        assert!(md.contains("Hello fixture body"));
    }
}
