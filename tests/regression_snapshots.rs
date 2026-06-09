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

const SNAPSHOT_ROOT: &str = "$MAIL2LLM_ROOT";

/// Stable fixture path for snapshot output (OS-independent).
fn snapshot_source_path(name: &str) -> PathBuf {
    PathBuf::from(format!("{SNAPSHOT_ROOT}/tests/fixtures/{name}"))
}

/// Escapes a path the way `ammonia::clean_text` does in HTML metadata fields.
fn html_escape_path(path: &str) -> String {
    path.replace('\\', "&#92;").replace('/', "&#47;")
}

/// Replaces manifest-dir and legacy absolute paths so insta output is stable across machines/OSes.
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

    replace_legacy_fixture_paths(&result)
}

/// Normalizes historical absolute paths that end in `tests/fixtures/<file>`.
fn replace_legacy_fixture_paths(output: &str) -> String {
    let markers = ["tests/fixtures/", "tests&#47;fixtures&#47;"];
    let mut result = output.to_string();
    for marker in markers {
        let replacement = if marker.contains("&#47;") {
            format!("{SNAPSHOT_ROOT}/tests&#47;fixtures&#47;")
        } else {
            format!("{SNAPSHOT_ROOT}/tests/fixtures/")
        };
        result = replace_path_prefix_before_marker(&result, marker, &replacement);
    }
    result
}

fn replace_path_prefix_before_marker(output: &str, marker: &str, replacement: &str) -> String {
    let mut result = String::with_capacity(output.len());
    let mut rest = output;
    while let Some(idx) = rest.find(marker) {
        let (before, after_marker) = rest.split_at(idx);
        if let Some(start) = absolute_path_start_in_suffix(before) {
            let path_part = &before[start..];
            if path_part.starts_with(SNAPSHOT_ROOT) {
                result.push_str(before);
            } else {
                result.push_str(&before[..start]);
                result.push_str(replacement);
            }
        } else {
            result.push_str(before);
        }
        result.push_str(marker);
        rest = &after_marker[marker.len()..];
    }
    result.push_str(rest);
    result
}

fn absolute_path_start_in_suffix(before: &str) -> Option<usize> {
    if let Some(pos) = before.rfind("- Source: ") {
        return Some(pos + "- Source: ".len());
    }
    if let Some(pos) = before.rfind("<dd>") {
        return Some(pos + "<dd>".len());
    }
    None
}

fn parse_eml_fixture(name: &str) -> NormalizedMessage {
    let path = fixture_path(name);
    let mut message = parse_eml(&path).unwrap_or_else(|err| {
        panic!("failed to parse fixture {}: {err:#}", path.display());
    });
    message.source_path = snapshot_source_path(name);
    message
}

fn parse_msg_fixture(name: &str) -> NormalizedMessage {
    let path = fixture_path(name);
    let mut message = parse_msg(&path).unwrap_or_else(|err| {
        panic!("failed to parse fixture {}: {err:#}", path.display());
    });
    message.source_path = snapshot_source_path(name);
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
