//! `.msg` parsing into [`NormalizedMessage`] via `msg_parser`.

use std::path::Path;

use msg_parser::{Attachment as MsgAttachment, Outlook, Person};

use crate::error::{Mail2llmError, Result};
use crate::limits::MAX_ATTACHMENT_BYTES;
use crate::model::{
    Attachment, AttachmentPayload, BodyKind, BodyOrigin, HeaderField, InlineResource, Mailbox,
    MessageBody, MessageFormat, MessageHeaders, NormalizedMessage, SelectedBody,
};
use crate::warnings::{ConversionWarning, WarningCode, WarningSeverity};

/// Result of a single-pass `.msg` parse (message + extractable attachment bytes).
#[derive(Debug, Clone)]
pub struct ParsedMsgParts {
    pub message: NormalizedMessage,
    pub attachment_payloads: Vec<AttachmentPayload>,
}

/// Parse a `.msg` file from disk into a [`NormalizedMessage`].
pub fn parse_msg(path: impl AsRef<Path>) -> Result<NormalizedMessage> {
    Ok(parse_msg_parsed(path)?.message)
}

/// Parse a `.msg` file in one pass (message + attachment payloads).
pub fn parse_msg_parsed(path: impl AsRef<Path>) -> Result<ParsedMsgParts> {
    let path = path.as_ref();
    let bytes = crate::io_util::read_file(path)?;
    parse_msg_bytes(path, &bytes)
}

/// Parse `.msg` bytes (used by tests and [`parse_msg_parsed`]).
pub fn parse_msg_bytes(path: impl AsRef<Path>, bytes: &[u8]) -> Result<ParsedMsgParts> {
    let path = path.as_ref();
    let outlook = Outlook::from_slice(bytes).map_err(|err| Mail2llmError::ParseMsg {
        path: path.to_path_buf(),
        detail: err.to_string(),
    })?;
    Ok(map_outlook(path, &outlook))
}

fn map_outlook(path: &Path, outlook: &Outlook) -> ParsedMsgParts {
    let mut normalized = NormalizedMessage::new(path, MessageFormat::Msg);
    normalized.headers = map_headers(outlook);
    normalized.bodies = collect_bodies(outlook, &mut normalized.warnings);
    select_body(&mut normalized);
    let attachment_payloads = map_attachments(outlook, &mut normalized);
    ParsedMsgParts {
        message: normalized,
        attachment_payloads,
    }
}

fn map_headers(outlook: &Outlook) -> MessageHeaders {
    let raw_date = first_non_empty(&[
        &outlook.message_delivery_time,
        &outlook.creation_time,
        &outlook.headers.date,
    ]);

    let message_id = first_non_empty_str(&[&outlook.headers.message_id])
        .or_else(|| named_property(outlook, "Message-ID"));

    MessageHeaders {
        message_id,
        subject: non_empty_string(&outlook.subject),
        from: map_person(&outlook.sender),
        to: map_people(&outlook.to),
        cc: map_people(&outlook.cc),
        bcc: map_people(&outlook.bcc),
        raw_date: raw_date.clone(),
        date: raw_date,
        extra: collect_extra_headers(outlook),
    }
}

fn collect_extra_headers(outlook: &Outlook) -> Vec<HeaderField> {
    let mut extra = Vec::new();

    if !outlook.headers.content_type.is_empty() {
        extra.push(HeaderField {
            name: "Content-Type".into(),
            value: outlook.headers.content_type.clone(),
        });
    }
    if !outlook.headers.reply_to.is_empty() {
        extra.push(HeaderField {
            name: "Reply-To".into(),
            value: outlook.headers.reply_to.clone(),
        });
    }
    if !outlook.headers.raw.is_empty() {
        extra.push(HeaderField {
            name: "Transport-Headers".into(),
            value: outlook.headers.raw.clone(),
        });
    }

    for (name, value) in &outlook.named_properties {
        if value.is_empty() {
            continue;
        }
        let lower = name.to_ascii_lowercase();
        if matches!(
            lower.as_str(),
            "message-id" | "subject" | "from" | "to" | "cc" | "bcc" | "date"
        ) {
            continue;
        }
        extra.push(HeaderField {
            name: name.clone(),
            value: value.clone(),
        });
    }

    extra
}

fn map_person(person: &Person) -> Option<Mailbox> {
    if person.email.is_empty() && person.name.is_empty() {
        return None;
    }

    let address = if person.email.is_empty() {
        person.name.clone()
    } else {
        person.email.clone()
    };

    Some(Mailbox {
        display_name: non_empty_string(&person.name),
        address,
    })
}

fn map_people(people: &[Person]) -> Vec<Mailbox> {
    people.iter().filter_map(map_person).collect()
}

fn collect_bodies(outlook: &Outlook, warnings: &mut Vec<ConversionWarning>) -> Vec<MessageBody> {
    let mut bodies = Vec::new();

    if let Some(content) = non_empty_string(&outlook.html) {
        bodies.push(MessageBody {
            kind: BodyKind::Html,
            content,
            origin: BodyOrigin::NativePart,
            priority: Some(1),
            is_preferred: false,
        });
    }

    if outlook.html.trim().is_empty() {
        match outlook.html_from_rtf() {
            Some(html) if !html.trim().is_empty() => {
                bodies.push(MessageBody {
                    kind: BodyKind::GeneratedHtml,
                    content: html,
                    origin: BodyOrigin::GeneratedFromRtf,
                    priority: Some(2),
                    is_preferred: false,
                });
            }
            _ if !outlook.rtf_compressed.trim().is_empty() => {
                let message = if outlook.body.trim().is_empty() {
                    "RTF body present but HTML could not be extracted from RTF"
                } else {
                    "RTF body present; HTML could not be extracted from RTF (plain text body is used)"
                };
                push_unique_warning(
                    warnings,
                    ConversionWarning::new(
                        WarningCode::RtfFallbackFailed,
                        message,
                        WarningSeverity::Warning,
                    ),
                );
            }
            _ => {}
        }
    }

    if let Some(content) = non_empty_string(&outlook.body) {
        bodies.push(MessageBody {
            kind: BodyKind::PlainText,
            content,
            origin: BodyOrigin::NativePart,
            priority: Some(3),
            is_preferred: false,
        });
    }

    if let Some(rtf_bytes) = outlook.rtf_decompressed() {
        if let Ok(rtf) = String::from_utf8(rtf_bytes) {
            if !rtf.trim().is_empty() {
                bodies.push(MessageBody {
                    kind: BodyKind::Rtf,
                    content: rtf,
                    origin: BodyOrigin::NativePart,
                    priority: Some(4),
                    is_preferred: false,
                });
            }
        }
    }

    bodies
}

/// Selects the preferred body for `.msg` messages (Html → GeneratedHtml → PlainText).
pub(crate) fn select_body(message: &mut NormalizedMessage) {
    let html_index = message
        .bodies
        .iter()
        .position(|body| body.kind == BodyKind::Html);
    let generated_html_index = message
        .bodies
        .iter()
        .position(|body| body.kind == BodyKind::GeneratedHtml);
    let plain_index = message
        .bodies
        .iter()
        .position(|body| body.kind == BodyKind::PlainText);

    let selected = if let Some(index) = html_index {
        Some((index, message.bodies[index].kind))
    } else if let Some(index) = generated_html_index {
        Some((index, message.bodies[index].kind))
    } else if let Some(index) = plain_index {
        Some((index, message.bodies[index].kind))
    } else {
        push_unique_warning(
            &mut message.warnings,
            ConversionWarning::new(
                WarningCode::MissingBody,
                "no HTML, generated HTML, or plain text body found",
                WarningSeverity::Error,
            ),
        );
        None
    };

    if let Some((index, kind)) = selected {
        for (body_index, body) in message.bodies.iter_mut().enumerate() {
            body.is_preferred = body_index == index;
        }
        message.selected_body = Some(SelectedBody {
            kind,
            body_index: Some(index),
        });
    }
}

/// Lists attachment payloads from a `.msg` file on disk (re-parses; prefer [`parse_msg_parsed`]).
pub fn list_msg_attachment_payloads(path: impl AsRef<Path>) -> Result<Vec<AttachmentPayload>> {
    Ok(parse_msg_parsed(path)?.attachment_payloads)
}

/// Lists attachment payloads from parsed `.msg` bytes (used by tests).
pub fn list_msg_attachment_payloads_from_bytes(bytes: &[u8]) -> Result<Vec<AttachmentPayload>> {
    Ok(parse_msg_bytes(Path::new("<bytes>"), bytes)?.attachment_payloads)
}

fn map_attachments(
    outlook: &Outlook,
    normalized: &mut NormalizedMessage,
) -> Vec<AttachmentPayload> {
    let mut payloads = Vec::new();

    for attach in &outlook.attachments {
        let attachment = map_attachment(attach);
        if attachment.is_inline {
            if let Some(content_id) = attachment.content_id.as_deref() {
                normalized.inline_resources.push(InlineResource {
                    content_id: normalize_content_id(content_id),
                    content_type: attachment.mime_type.clone(),
                    filename: attachment.filename.clone(),
                    size: attachment.size,
                });
            }
        }

        if !attach.payload_bytes.is_empty() {
            let size = attach.payload_bytes.len() as u64;
            if size > MAX_ATTACHMENT_BYTES {
                push_unique_warning(
                    &mut normalized.warnings,
                    ConversionWarning::new(
                        WarningCode::AttachmentSkipped,
                        format!(
                            "attachment {:?} skipped: {size} bytes exceeds limit",
                            attachment.filename
                        ),
                        WarningSeverity::Warning,
                    ),
                );
            } else {
                payloads.push(AttachmentPayload {
                    metadata: attachment.clone(),
                    bytes: attach.payload_bytes.clone(),
                });
            }
        }

        normalized.attachments.push(attachment);
    }

    payloads
}

/// Maps `msg_parser` attachment metadata without retaining payload bytes.
pub(crate) fn map_attachment(attach: &MsgAttachment) -> Attachment {
    map_attachment_meta(
        attachment_filename(attach),
        attachment_mime_type(attach),
        u64::try_from(attach.payload_bytes.len()).ok(),
        non_empty_string(&attach.content_id).map(|cid| normalize_content_id(&cid)),
    )
}

/// Builds attachment metadata (testable without constructing `msg_parser::Attachment`).
pub(crate) fn map_attachment_meta(
    filename: Option<String>,
    mime_type: Option<String>,
    size: Option<u64>,
    content_id: Option<String>,
) -> Attachment {
    let is_inline = content_id.is_some();
    Attachment {
        filename,
        mime_type,
        size,
        content_id,
        is_inline,
    }
}

fn attachment_filename(attach: &MsgAttachment) -> Option<String> {
    first_non_empty_str(&[
        &attach.long_file_name,
        &attach.file_name,
        &attach.display_name,
    ])
}

fn attachment_mime_type(attach: &MsgAttachment) -> Option<String> {
    non_empty_string(&attach.mime_tag).or_else(|| {
        attachment_filename(attach).and_then(|name| {
            Path::new(&name)
                .extension()
                .and_then(|ext| ext.to_str())
                .map(|ext| format!("application/{}", ext.to_ascii_lowercase()))
        })
    })
}

fn normalize_content_id(content_id: &str) -> String {
    content_id
        .trim()
        .trim_matches(|c| c == '<' || c == '>')
        .to_owned()
}

fn non_empty_string(value: &str) -> Option<String> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_owned())
    }
}

fn first_non_empty(values: &[&String]) -> Option<String> {
    values
        .iter()
        .find_map(|value| non_empty_string(value.as_str()))
}

fn first_non_empty_str(values: &[&str]) -> Option<String> {
    values.iter().find_map(|value| non_empty_string(value))
}

fn named_property(outlook: &Outlook, key: &str) -> Option<String> {
    outlook
        .named_properties
        .get(key)
        .and_then(|value| non_empty_string(value))
}

fn push_unique_warning(warnings: &mut Vec<ConversionWarning>, warning: ConversionWarning) {
    if warnings
        .iter()
        .any(|existing| existing.code == warning.code && existing.message == warning.message)
    {
        return;
    }
    warnings.push(warning);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::MessageFormat;
    use crate::warnings::WarningCode;
    use std::io::Write;
    use tempfile::NamedTempFile;

    #[test]
    fn unreadable_file_returns_error() {
        let err = parse_msg("/nonexistent/mail2llm-missing.msg").unwrap_err();
        assert!(err.to_string().contains("failed to read"));
    }

    #[test]
    fn invalid_msg_is_handled_safely() {
        let mut file = NamedTempFile::new().unwrap();
        file.write_all(b"not a valid ole compound document")
            .unwrap();

        let err = parse_msg(file.path()).unwrap_err();
        assert!(err.to_string().contains("failed to parse .msg"));
    }

    #[test]
    fn empty_bytes_fail_to_parse() {
        let err = parse_msg_bytes("/tmp/empty.msg", b"").unwrap_err();
        assert!(err.to_string().contains("failed to parse .msg"));
    }

    #[test]
    fn attachment_metadata_mapping_without_fixture() {
        let mapped = map_attachment_meta(
            Some("inline.png".into()),
            Some("image/png".into()),
            Some(128),
            Some("logo@cid".into()),
        );
        assert_eq!(mapped.filename.as_deref(), Some("inline.png"));
        assert_eq!(mapped.mime_type.as_deref(), Some("image/png"));
        assert_eq!(mapped.size, Some(128));
        assert_eq!(mapped.content_id.as_deref(), Some("logo@cid"));
        assert!(mapped.is_inline);
    }

    #[test]
    fn attachment_without_content_id_is_not_inline() {
        let mapped = map_attachment_meta(
            Some("doc.pdf".into()),
            Some("application/pdf".into()),
            Some(4),
            None,
        );
        assert!(!mapped.is_inline);
        assert!(mapped.content_id.is_none());
        assert_eq!(mapped.size, Some(4));
    }

    #[test]
    fn msg_body_selection_prefers_html_then_generated_then_plain() {
        let mut msg = NormalizedMessage::new("x.msg", MessageFormat::Msg);
        msg.bodies = vec![
            MessageBody {
                kind: BodyKind::PlainText,
                content: "plain".into(),
                origin: BodyOrigin::NativePart,
                priority: Some(3),
                is_preferred: false,
            },
            MessageBody {
                kind: BodyKind::GeneratedHtml,
                content: "<p>gen</p>".into(),
                origin: BodyOrigin::GeneratedFromRtf,
                priority: Some(2),
                is_preferred: false,
            },
            MessageBody {
                kind: BodyKind::Html,
                content: "<p>html</p>".into(),
                origin: BodyOrigin::NativePart,
                priority: Some(1),
                is_preferred: false,
            },
        ];

        select_body(&mut msg);
        assert_eq!(msg.selected_body.unwrap().kind, BodyKind::Html);

        msg.bodies.retain(|b| b.kind != BodyKind::Html);
        msg.selected_body = None;
        select_body(&mut msg);
        assert_eq!(msg.selected_body.unwrap().kind, BodyKind::GeneratedHtml);

        msg.bodies
            .retain(|b| !matches!(b.kind, BodyKind::GeneratedHtml | BodyKind::Html));
        msg.selected_body = None;
        select_body(&mut msg);
        assert_eq!(msg.selected_body.unwrap().kind, BodyKind::PlainText);
    }

    #[test]
    fn missing_body_emits_warning_for_msg_selection() {
        let mut msg = NormalizedMessage::new("x.msg", MessageFormat::Msg);
        msg.bodies.push(MessageBody {
            kind: BodyKind::Rtf,
            content: r"{\rtf1}".into(),
            origin: BodyOrigin::NativePart,
            priority: Some(4),
            is_preferred: false,
        });

        select_body(&mut msg);
        assert!(msg.selected_body.is_none());
        assert!(msg
            .warnings
            .iter()
            .any(|w| w.code == WarningCode::MissingBody));
    }
}
