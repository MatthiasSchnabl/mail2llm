//! HTML rendering for [`NormalizedDocument`] (PDF spike).

use std::path::{Path, PathBuf};

use ammonia::clean_text;

use crate::model_document::{DocumentFormat, NormalizedDocument};
use crate::warnings::{ConversionWarning, WarningSeverity};

/// Render a [`NormalizedDocument`] as a standalone HTML document.
pub fn render_message(document: &NormalizedDocument) -> String {
    let title = document.display_title();
    let mut out = String::with_capacity(512 + document.body_markdown.len());
    out.push_str("<!DOCTYPE html>\n<html lang=\"en\">\n<head>\n");
    out.push_str("<meta charset=\"utf-8\">\n");
    out.push_str("<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n");
    out.push_str("<title>");
    out.push_str(&clean_text(title));
    out.push_str(" - mail2llm</title>\n");
    out.push_str(DOCUMENT_STYLES);
    out.push_str("</head>\n<body>\n");
    out.push_str("<header>\n<h1>");
    out.push_str(&clean_text(title));
    out.push_str("</h1>\n</header>\n");
    render_metadata_section(&mut out, document);
    render_body_section(&mut out, document);
    render_warnings_section(&mut out, &document.warnings);
    out.push_str("</body>\n</html>\n");
    out
}

const DOCUMENT_STYLES: &str = r#"<style>
body { font-family: system-ui, sans-serif; max-width: 48rem; margin: 2rem auto; padding: 0 1rem; line-height: 1.5; color: #1a1a1a; }
header { border-bottom: 1px solid #ddd; margin-bottom: 1.5rem; padding-bottom: 0.5rem; }
section { margin-bottom: 1.5rem; }
section h2 { font-size: 1.1rem; margin-bottom: 0.5rem; }
.metadata dl { display: grid; grid-template-columns: max-content 1fr; gap: 0.25rem 1rem; margin: 0; }
.metadata dt { font-weight: 600; }
.metadata dd { margin: 0; }
.body-content { border: 1px solid #eee; border-radius: 4px; padding: 1rem; background: #fafafa; }
.body-note { color: #666; font-style: italic; margin-bottom: 0.75rem; }
.plain-body { white-space: pre-wrap; font-family: inherit; margin: 0; }
.warnings li { color: #8a4b00; }
ul.plain-list { padding-left: 1.25rem; }
</style>
"#;

/// Deterministic output path for a source PDF under `output_dir`.
pub fn doc_html_output_path(output_dir: &Path, source_pdf: &Path) -> PathBuf {
    crate::paths::MailOutputPaths::new(output_dir, source_pdf, source_pdf).html()
}

fn render_metadata_section(out: &mut String, document: &NormalizedDocument) {
    out.push_str("<section class=\"metadata\">\n<h2>Metadata</h2>\n<dl>\n");
    write_metadata_row(out, "Source", &document.source_path.display().to_string());
    write_metadata_row(
        out,
        "Format",
        format_document_format(document.source_format),
    );
    write_metadata_row(out, "Author", &optional_str(document.author.as_deref()));
    write_metadata_row(
        out,
        "Pages",
        &document
            .page_count
            .map(|n| n.to_string())
            .unwrap_or_else(|| "—".into()),
    );
    write_metadata_row(out, "Created", &optional_str(document.created.as_deref()));
    out.push_str("</dl>\n</section>\n");
}

fn render_body_section(out: &mut String, document: &NormalizedDocument) {
    out.push_str("<section class=\"body\">\n<h2>Body</h2>\n<div class=\"body-content\">\n");
    if document.body_markdown.trim().is_empty() {
        out.push_str("<p><em>No extractable text content.</em></p>\n");
    } else {
        out.push_str("<p class=\"body-note\">Markdown body (PDF extraction).</p>\n");
        out.push_str("<pre class=\"plain-body\">");
        out.push_str(&clean_text(&document.body_markdown));
        out.push_str("</pre>\n");
    }
    out.push_str("</div>\n</section>\n");
}

fn render_warnings_section(out: &mut String, warnings: &[ConversionWarning]) {
    if warnings.is_empty() {
        return;
    }
    out.push_str("<section class=\"warnings\">\n<h2>Warnings</h2>\n<ul class=\"plain-list\">\n");
    for warning in warnings {
        out.push_str("<li>[");
        out.push_str(severity_label(warning.severity));
        out.push('/');
        out.push_str(warning.code.as_str());
        out.push_str("] ");
        out.push_str(&clean_text(&warning.message));
        out.push_str("</li>\n");
    }
    out.push_str("</ul>\n</section>\n");
}

fn write_metadata_row(out: &mut String, key: &str, value: &str) {
    out.push_str("<dt>");
    out.push_str(&clean_text(key));
    out.push_str("</dt><dd>");
    out.push_str(&clean_text(value));
    out.push_str("</dd>\n");
}

fn format_document_format(format: DocumentFormat) -> &'static str {
    match format {
        DocumentFormat::Pdf => "Pdf",
    }
}

fn optional_str(value: Option<&str>) -> String {
    value.filter(|s| !s.is_empty()).unwrap_or("—").to_string()
}

fn severity_label(severity: WarningSeverity) -> &'static str {
    match severity {
        WarningSeverity::Info => "info",
        WarningSeverity::Warning => "warning",
        WarningSeverity::Error => "error",
    }
}
