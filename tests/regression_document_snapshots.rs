//! Snapshot regression tests for PDF markdown and HTML rendering.

use std::path::PathBuf;

use mail2llm::{
    parse_pdf, render_document_html_message, render_document_markdown_message, NormalizedDocument,
};

fn fixture_path(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join("pdf")
        .join(name)
}

const SNAPSHOT_ROOT: &str = "$MAIL2LLM_ROOT";

fn snapshot_source_path(name: &str) -> PathBuf {
    PathBuf::from(format!("{SNAPSHOT_ROOT}/tests/fixtures/pdf/{name}"))
}

fn html_escape_path(path: &str) -> String {
    path.replace('\\', "&#92;").replace('/', "&#47;")
}

fn stabilize_paths(output: String) -> String {
    let root = env!("CARGO_MANIFEST_DIR");
    let variants = [
        root.to_string(),
        root.replace('\\', "/"),
        root.replace('/', "\\"),
        html_escape_path(root),
        html_escape_path(&root.replace('\\', "/")),
    ];

    let mut result = output;
    for variant in variants {
        if !variant.is_empty() {
            result = result.replace(&variant, SNAPSHOT_ROOT);
        }
    }
    result
}

fn parse_pdf_fixture(name: &str) -> NormalizedDocument {
    let path = fixture_path(name);
    let mut document = parse_pdf(&path).unwrap_or_else(|err| {
        panic!("failed to parse fixture {}: {err:#}", path.display());
    });
    document.source_path = snapshot_source_path(name);
    document
}

fn snapshot_markdown(document: &NormalizedDocument, snapshot: &str) {
    insta::assert_snapshot!(
        snapshot,
        stabilize_paths(render_document_markdown_message(document))
    );
}

fn snapshot_html(document: &NormalizedDocument, snapshot: &str) {
    insta::assert_snapshot!(
        snapshot,
        stabilize_paths(render_document_html_message(document))
    );
}

#[test]
fn snapshot_plain_text_pdf_markdown() {
    let document = parse_pdf_fixture("plain_text.pdf");
    snapshot_markdown(&document, "snapshot_plain_text_pdf_markdown");
}

#[test]
fn snapshot_plain_text_pdf_html() {
    let document = parse_pdf_fixture("plain_text.pdf");
    snapshot_html(&document, "snapshot_plain_text_pdf_html");
}

#[test]
fn snapshot_headings_lists_pdf_markdown() {
    let document = parse_pdf_fixture("headings_lists.pdf");
    snapshot_markdown(&document, "snapshot_headings_lists_pdf_markdown");
}

#[test]
fn snapshot_headings_lists_pdf_html() {
    let document = parse_pdf_fixture("headings_lists.pdf");
    snapshot_html(&document, "snapshot_headings_lists_pdf_html");
}
