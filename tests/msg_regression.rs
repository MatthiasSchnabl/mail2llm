//! Regression tests for the `.msg` pipeline (parser → NormalizedMessage).

use std::path::PathBuf;

use mail2llm::model::{BodyKind, MessageFormat};
use mail2llm::parser_msg::{parse_msg, parse_msg_parsed};
use mail2llm::warnings::WarningCode;

fn fixture_path(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join(name)
}

fn parse_msg_fixture(name: &str) -> mail2llm::NormalizedMessage {
    let path = fixture_path(name);
    parse_msg(&path).unwrap_or_else(|err| {
        panic!("failed to parse fixture {}: {err:#}", path.display());
    })
}

#[test]
fn msg_parser_plain_parses_core_metadata() {
    let message = parse_msg_fixture("msg_parser_plain.msg");
    assert_eq!(message.source_format, MessageFormat::Msg);
    assert!(
        message.subject().is_some_and(|s| !s.trim().is_empty()),
        "expected non-empty subject"
    );
    let has_core_addressing = message.from().is_some()
        || !message.to().is_empty()
        || message.message_id().is_some()
        || message.date().or_else(|| message.raw_date()).is_some();
    assert!(
        has_core_addressing,
        "expected From, To, Message-ID, or Date metadata"
    );
    let selected = message.selected_body.expect("fixture has body content");
    assert!(
        matches!(selected.kind, BodyKind::Html | BodyKind::GeneratedHtml),
        "plain fixture should select HTML or RTF-generated HTML, got {:?}",
        selected.kind
    );
}

#[test]
fn msg_parser_plain_has_no_attachment_bytes_on_model() {
    let path = fixture_path("msg_parser_plain.msg");
    let parts = parse_msg_parsed(&path).expect("parse_msg_parsed");
    assert!(
        !parts.message.attachments.is_empty(),
        "fixture includes attachment metadata"
    );
    for attachment in &parts.message.attachments {
        assert!(
            attachment.size.is_some(),
            "metadata size should be set when payload exists"
        );
    }
    assert!(
        parts
            .attachment_payloads
            .iter()
            .any(|p| !p.bytes.is_empty()),
        "payloads are returned separately for asset extraction"
    );
    // NormalizedMessage must not carry raw bytes (only Attachment metadata).
    let serialized_debug = format!("{:?}", parts.message.attachments);
    assert!(
        !serialized_debug.contains("bytes"),
        "Attachment metadata must not embed payload bytes"
    );
}

#[test]
fn msg_parser_ascii_plain_body_or_rtf_warning() {
    // ascii.msg: RTF present; HTML often empty — plain text may be selected or RTF warning emitted.
    let message = parse_msg_fixture("msg_parser_ascii.msg");
    assert!(
        message.subject().is_some_and(|s| !s.trim().is_empty()),
        "expected subject"
    );
    let has_plain = message
        .selected_body
        .is_some_and(|s| s.kind == BodyKind::PlainText);
    let has_rtf_warning = message
        .warnings
        .iter()
        .any(|w| w.code == WarningCode::RtfFallbackFailed);
    assert!(
        has_plain || has_rtf_warning || message.selected_body.is_some(),
        "ascii fixture: expect plain selected body, another selected body, or RTF fallback warning (documented in tests/fixtures/README.md)"
    );
}

#[test]
fn msg_parser_attachment_maps_metadata_without_panic() {
    let message = parse_msg_fixture("msg_parser_attachment.msg");
    assert!(message.subject().is_some());
    assert!(
        !message.attachments.is_empty(),
        "attachment.msg should expose attachment metadata"
    );
}

#[test]
fn all_msg_fixtures_parse_without_panic() {
    for name in [
        "msg_parser_plain.msg",
        "msg_parser_ascii.msg",
        "msg_parser_attachment.msg",
    ] {
        let _ = parse_msg_fixture(name);
    }
}
