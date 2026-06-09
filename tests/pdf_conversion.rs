//! Integration tests for PDF conversion.

use std::path::PathBuf;

use mail2llm::assets::{build_document_manifest, DocumentManifestInput};
use mail2llm::parser_pdf::parse_pdf;
use mail2llm::render_document_md::render_message;
use mail2llm::paths::MailOutputPaths;
use mail2llm::warnings::WarningCode;

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join("pdf")
        .join(name)
}

#[test]
fn plain_text_pdf_parses_fixture() {
    let doc = parse_pdf(&fixture("plain_text.pdf")).expect("parse plain_text.pdf");
    assert!(
        doc.body_markdown.to_ascii_lowercase().contains("mail2llm")
            || doc.body_markdown.to_ascii_lowercase().contains("fixture"),
        "body: {}",
        doc.body_markdown
    );
}

#[test]
fn scanned_empty_pdf_emits_warning() {
    let doc = parse_pdf(&fixture("scanned_empty.pdf")).expect("parse scanned_empty.pdf");
    assert!(
        doc.warnings
            .iter()
            .any(|w| w.code == WarningCode::PdfScannedNoText)
            || doc.warnings.iter().any(|w| {
                w.code == WarningCode::PdfPartialExtraction
                    && w.message.to_ascii_lowercase().contains("no text")
            })
    );
}

#[test]
fn plain_text_renders_markdown_sections() {
    let doc = parse_pdf(&fixture("plain_text.pdf")).expect("parse");
    let md = render_message(&doc);
    assert!(md.contains("## Metadata"));
    assert!(md.contains("## Body"));
    assert!(md.contains("- Format: Pdf"));
}

#[test]
fn document_manifest_uses_pdf_source_format() {
    let doc = parse_pdf(&fixture("plain_text.pdf")).expect("parse");
    let output_dir = PathBuf::from("/tmp/out");
    let paths = MailOutputPaths::new(&output_dir, &fixture("plain_text.pdf"), &doc.source_path);
    let manifest = build_document_manifest(DocumentManifestInput {
        document: &doc,
        output_dir: &output_dir,
        paths: &paths,
        markdown_written: true,
        html_written: false,
    });
    assert_eq!(manifest.source_format, "pdf");
    assert!(manifest.message_id.is_none());
}
