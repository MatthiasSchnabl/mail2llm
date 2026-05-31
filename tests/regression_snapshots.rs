//! Snapshot regression tests for markdown and HTML rendering (P9 / MSG extension).

use std::path::PathBuf;

use mail2llm::{
    parse_eml, parse_msg, render_html_message, render_markdown_message, NormalizedMessage,
};

fn fixture_path(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join(name)
}

/// Replaces the manifest dir so insta output is stable across machines.
fn stabilize_paths(output: String) -> String {
    output.replace(env!("CARGO_MANIFEST_DIR"), "$MAIL2LLM_ROOT")
}

fn parse_eml_fixture(name: &str) -> NormalizedMessage {
    let path = fixture_path(name);
    let mut message = parse_eml(&path).unwrap_or_else(|err| {
        panic!("failed to parse fixture {}: {err:#}", path.display());
    });
    message.source_path = path;
    message
}

fn parse_msg_fixture(name: &str) -> NormalizedMessage {
    let path = fixture_path(name);
    let mut message = parse_msg(&path).unwrap_or_else(|err| {
        panic!("failed to parse fixture {}: {err:#}", path.display());
    });
    message.source_path = path;
    message
}

fn snapshot_markdown(message: &NormalizedMessage, snapshot: &str) {
    insta::assert_snapshot!(snapshot, stabilize_paths(render_markdown_message(message)));
}

fn snapshot_html(message: &NormalizedMessage, snapshot: &str) {
    insta::assert_snapshot!(snapshot, stabilize_paths(render_html_message(message)));
}

#[test]
fn snapshot_plain_eml_markdown() {
    let message = parse_eml_fixture("plain.eml");
    snapshot_markdown(&message, "snapshot_plain_eml_markdown");
}

#[test]
fn snapshot_html_multipart_eml_markdown() {
    let message = parse_eml_fixture("html_multipart.eml");
    snapshot_markdown(&message, "snapshot_html_multipart_eml_markdown");
}

#[test]
fn snapshot_with_attachment_eml_markdown() {
    let message = parse_eml_fixture("with_attachment.eml");
    snapshot_markdown(&message, "snapshot_with_attachment_eml_markdown");
}

#[test]
fn snapshot_unsafe_html_eml_markdown() {
    let message = parse_eml_fixture("unsafe_html.eml");
    snapshot_markdown(&message, "snapshot_unsafe_html_eml_markdown");
}

#[test]
fn snapshot_plain_eml_html() {
    let message = parse_eml_fixture("plain.eml");
    snapshot_html(&message, "snapshot_plain_eml_html");
}

#[test]
fn snapshot_html_multipart_eml_html() {
    let message = parse_eml_fixture("html_multipart.eml");
    snapshot_html(&message, "snapshot_html_multipart_eml_html");
}

#[test]
fn snapshot_unsafe_html_eml_html() {
    let message = parse_eml_fixture("unsafe_html.eml");
    snapshot_html(&message, "snapshot_unsafe_html_eml_html");
}

// --- `.msg` fixtures (msg_parser MIT test data, see tests/fixtures/README.md) ---

#[test]
fn snapshot_msg_parser_plain_markdown() {
    let message = parse_msg_fixture("msg_parser_plain.msg");
    snapshot_markdown(&message, "snapshot_msg_parser_plain_markdown");
}

#[test]
fn snapshot_msg_parser_plain_html() {
    let message = parse_msg_fixture("msg_parser_plain.msg");
    snapshot_html(&message, "snapshot_msg_parser_plain_html");
}

#[test]
fn snapshot_msg_parser_ascii_markdown() {
    let message = parse_msg_fixture("msg_parser_ascii.msg");
    snapshot_markdown(&message, "snapshot_msg_parser_ascii_markdown");
}

#[test]
fn snapshot_msg_parser_ascii_html() {
    let message = parse_msg_fixture("msg_parser_ascii.msg");
    snapshot_html(&message, "snapshot_msg_parser_ascii_html");
}

#[test]
fn snapshot_msg_parser_attachment_markdown() {
    let message = parse_msg_fixture("msg_parser_attachment.msg");
    snapshot_markdown(&message, "snapshot_msg_parser_attachment_markdown");
}

#[test]
fn snapshot_msg_parser_attachment_html() {
    let message = parse_msg_fixture("msg_parser_attachment.msg");
    snapshot_html(&message, "snapshot_msg_parser_attachment_html");
}
