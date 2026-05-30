//! Snapshot regression tests for markdown and HTML rendering (P9).

use std::path::PathBuf;

use mail2llm::{parse_eml, render_html_message, render_markdown_message, NormalizedMessage};

fn fixture_path(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join(name)
}

fn parse_fixture(name: &str) -> NormalizedMessage {
    let path = fixture_path(name);
    let mut message = parse_eml(&path).unwrap_or_else(|err| {
        panic!("failed to parse fixture {}: {err:#}", path.display());
    });
    message.source_path = path;
    message
}

#[test]
fn snapshot_plain_eml_markdown() {
    let message = parse_fixture("plain.eml");
    insta::assert_snapshot!(render_markdown_message(&message));
}

#[test]
fn snapshot_html_multipart_eml_markdown() {
    let message = parse_fixture("html_multipart.eml");
    insta::assert_snapshot!(render_markdown_message(&message));
}

#[test]
fn snapshot_with_attachment_eml_markdown() {
    let message = parse_fixture("with_attachment.eml");
    insta::assert_snapshot!(render_markdown_message(&message));
}

#[test]
fn snapshot_unsafe_html_eml_markdown() {
    let message = parse_fixture("unsafe_html.eml");
    insta::assert_snapshot!(render_markdown_message(&message));
}

#[test]
fn snapshot_plain_eml_html() {
    let message = parse_fixture("plain.eml");
    insta::assert_snapshot!(render_html_message(&message));
}

#[test]
fn snapshot_html_multipart_eml_html() {
    let message = parse_fixture("html_multipart.eml");
    insta::assert_snapshot!(render_html_message(&message));
}

#[test]
fn snapshot_unsafe_html_eml_html() {
    let message = parse_fixture("unsafe_html.eml");
    insta::assert_snapshot!(render_html_message(&message));
}
