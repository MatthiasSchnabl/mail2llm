//! PDF parser using `unpdf` with LLM-oriented render and post-processing.

use std::fs;
use std::path::Path;

use unpdf::{model::Document, parse_bytes, render};

use crate::error::{Mail2llmError, Result};
use crate::model_document::{DocumentFormat, NormalizedDocument};
use crate::pdf_postprocess::{llm_render_options, pdf_quality_warnings, postprocess_pdf_markdown};
use crate::warnings::{ConversionWarning, WarningCode, WarningSeverity};

/// Parse a PDF file from disk.
pub fn parse_pdf(path: &Path) -> Result<NormalizedDocument> {
    let bytes = fs::read(path).map_err(|source| Mail2llmError::Read {
        path: path.to_path_buf(),
        source,
    })?;
    parse_pdf_bytes(path, &bytes)
}

/// Parse PDF bytes (for future mail attachment conversion).
pub fn parse_pdf_bytes(path_label: &Path, bytes: &[u8]) -> Result<NormalizedDocument> {
    let doc = parse_bytes(bytes).map_err(|err| map_parse_error(path_label, err))?;
    build_document(path_label, doc)
}

fn build_document(path: &Path, doc: Document) -> Result<NormalizedDocument> {
    let metadata = &doc.metadata;

    let mut warnings = Vec::new();
    if metadata.encrypted {
        warnings.push(ConversionWarning::new(
            WarningCode::PdfEncryptedUnreadable,
            "PDF is encrypted; only empty-password decryption was attempted by the parser",
            WarningSeverity::Warning,
        ));
    }

    let options = llm_render_options();
    let raw_markdown =
        render::to_markdown(&doc, &options).map_err(|err| map_parse_error(path, err))?;
    let plain_text = doc.plain_text();

    let postprocessed = postprocess_pdf_markdown(&raw_markdown);
    let body_markdown = if postprocessed.text.trim().is_empty() {
        plain_text.clone()
    } else {
        postprocessed.text
    };

    if body_markdown.trim().is_empty() && plain_text.trim().is_empty() {
        warnings.push(ConversionWarning::new(
            WarningCode::PdfScannedNoText,
            "no extractable text found (image-only or scanned PDF)",
            WarningSeverity::Warning,
        ));
    } else if body_markdown.trim().is_empty() && !plain_text.trim().is_empty() {
        warnings.push(ConversionWarning::new(
            WarningCode::PdfPartialExtraction,
            "markdown conversion empty; plain text was present in the PDF",
            WarningSeverity::Info,
        ));
    }

    let quality = &doc.extraction_quality;
    if quality.replacement_char_count > 0 {
        warnings.push(ConversionWarning::new(
            WarningCode::PdfPartialExtraction,
            format!(
                "text extraction contains {} replacement character(s)",
                quality.replacement_char_count
            ),
            WarningSeverity::Warning,
        ));
    }

    if let Some(message) = quality.warning_message() {
        warnings.push(ConversionWarning::new(
            WarningCode::PdfPartialExtraction,
            message,
            WarningSeverity::Warning,
        ));
    }

    warnings.extend(pdf_quality_warnings(None, &postprocessed.metrics));
    dedupe_warnings(&mut warnings);

    let created = metadata
        .created
        .map(|dt| dt.to_rfc3339())
        .or_else(|| metadata.modified.map(|dt| dt.to_rfc3339()));

    Ok(NormalizedDocument {
        source_path: path.to_path_buf(),
        source_format: DocumentFormat::Pdf,
        title: metadata.title.clone().or_else(|| metadata.subject.clone()),
        author: metadata.author.clone(),
        created,
        page_count: Some(metadata.page_count),
        body_markdown,
        warnings,
    })
}

fn dedupe_warnings(warnings: &mut Vec<ConversionWarning>) {
    warnings.sort_by(|a, b| {
        (a.code.as_str(), a.message.as_str()).cmp(&(b.code.as_str(), b.message.as_str()))
    });
    warnings.dedup_by(|a, b| a.code == b.code && a.message == b.message);
}

fn map_parse_error(path: &Path, err: unpdf::Error) -> Mail2llmError {
    let detail = err.to_string();
    if detail.to_ascii_lowercase().contains("password")
        || detail.to_ascii_lowercase().contains("encrypt")
    {
        return Mail2llmError::PdfParseFailed {
            path: path.to_path_buf(),
            detail: format!("encrypted or password-protected PDF: {detail}"),
        };
    }
    Mail2llmError::PdfParseFailed {
        path: path.to_path_buf(),
        detail,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn fixture(name: &str) -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("tests")
            .join("fixtures")
            .join("pdf")
            .join(name)
    }

    #[test]
    fn plain_text_pdf_parses() {
        let path = fixture("plain_text.pdf");
        let doc = parse_pdf(&path).expect("fixture should parse");
        let combined = format!("{} {}", doc.body_markdown, doc.display_title());
        assert!(
            combined.to_ascii_lowercase().contains("mail2llm")
                || doc.body_markdown.to_ascii_lowercase().contains("fixture"),
            "unexpected body: {}",
            doc.body_markdown
        );
    }

    #[test]
    fn scanned_empty_pdf_warns() {
        let path = fixture("scanned_empty.pdf");
        let doc = parse_pdf(&path).expect("fixture should parse");
        assert!(
            doc.warnings.iter().any(|w| w.code == WarningCode::PdfScannedNoText)
                || doc.warnings.iter().any(|w| {
                    w.code == WarningCode::PdfPartialExtraction
                        && w.message.to_ascii_lowercase().contains("no text")
                }),
            "warnings: {:?}",
            doc.warnings
        );
    }
}
