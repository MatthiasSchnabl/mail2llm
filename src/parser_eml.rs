//! `.eml` parsing into [`NormalizedMessage`] via `mail-parser`.

use std::path::Path;

use anyhow::{Context, Result};
use mail_parser::{
    Addr, Address, HeaderName, HeaderValue, Message, MessageParser, MimeHeaders, PartType,
};

use crate::model::{
    Attachment, AttachmentPayload, BodyKind, BodyOrigin, HeaderField, InlineResource, Mailbox,
    MessageBody, MessageFormat, MessageHeaders, NormalizedMessage, SelectedBody,
};
use crate::warnings::{ConversionWarning, WarningCode, WarningSeverity};

/// Parse an `.eml` file from disk into a [`NormalizedMessage`].
pub fn parse_eml(path: impl AsRef<Path>) -> Result<NormalizedMessage> {
    let path = path.as_ref();
    let bytes = std::fs::read(path)
        .with_context(|| format!("failed to read eml file: {}", path.display()))?;
    parse_eml_bytes(path, &bytes)
}

/// Parse `.eml` bytes (used by tests and [`parse_eml`]).
pub fn parse_eml_bytes(path: impl AsRef<Path>, bytes: &[u8]) -> Result<NormalizedMessage> {
    let path = path.as_ref();
    let message = MessageParser::default()
        .parse(bytes)
        .ok_or_else(|| anyhow::anyhow!("failed to parse eml: {}", path.display()))?;
    Ok(map_message(path, &message))
}

fn map_message(path: &Path, message: &Message<'_>) -> NormalizedMessage {
    let mut normalized = NormalizedMessage::new(path, MessageFormat::Eml);
    normalized.headers = map_headers(message);
    normalized.bodies = collect_bodies(message, &mut normalized.warnings);
    select_body(&mut normalized);
    map_attachments(message, &mut normalized);
    normalized
}

fn map_headers(message: &Message<'_>) -> MessageHeaders {
    let raw_date = message
        .date()
        .map(|dt| dt.to_rfc822())
        .or_else(|| header_text(message, &HeaderName::Date));

    MessageHeaders {
        message_id: message.message_id().map(str::to_owned),
        subject: message.subject().map(str::to_owned),
        from: message.from().and_then(map_first_mailbox),
        to: message.to().map(map_mailboxes).unwrap_or_default(),
        cc: message.cc().map(map_mailboxes).unwrap_or_default(),
        bcc: message.bcc().map(map_mailboxes).unwrap_or_default(),
        raw_date: raw_date.clone(),
        date: message.date().map(|dt| dt.to_rfc3339()),
        extra: collect_extra_headers(message),
    }
}

fn collect_extra_headers(message: &Message<'_>) -> Vec<HeaderField> {
    const KNOWN: &[&str] = &[
        "message-id",
        "subject",
        "from",
        "to",
        "cc",
        "bcc",
        "date",
        "mime-version",
        "content-type",
        "content-transfer-encoding",
    ];

    message
        .headers()
        .iter()
        .filter(|header| {
            let name = header.name().to_ascii_lowercase();
            !KNOWN.contains(&name.as_str())
        })
        .filter_map(|header| {
            header_value_to_string(header.value()).map(|value| HeaderField {
                name: header.name().to_owned(),
                value,
            })
        })
        .collect()
}

fn header_text(message: &Message<'_>, name: &HeaderName<'_>) -> Option<String> {
    message
        .headers()
        .iter()
        .find(|h| &h.name == name)
        .and_then(|h| header_value_to_string(h.value()))
}

fn header_value_to_string(value: &HeaderValue<'_>) -> Option<String> {
    match value {
        HeaderValue::Text(text) => Some(text.to_string()),
        HeaderValue::TextList(list) => Some(list.join(", ")),
        HeaderValue::DateTime(dt) => Some(dt.to_rfc3339()),
        _ => None,
    }
}

fn map_first_mailbox(address: &Address<'_>) -> Option<Mailbox> {
    address.first().and_then(map_addr)
}

fn map_mailboxes(address: &Address<'_>) -> Vec<Mailbox> {
    address.iter().filter_map(map_addr).collect()
}

fn map_addr(addr: &Addr<'_>) -> Option<Mailbox> {
    let email = addr.address()?.to_owned();
    Some(Mailbox {
        display_name: addr.name().map(str::to_owned),
        address: email,
    })
}

fn collect_bodies(
    message: &Message<'_>,
    warnings: &mut Vec<ConversionWarning>,
) -> Vec<MessageBody> {
    let mut bodies = Vec::new();

    for index in 0..message.html_body_count() {
        if let Some(body) = map_html_body(message, index, warnings) {
            bodies.push(body);
        }
    }

    for index in 0..message.text_body_count() {
        if let Some(body) = map_text_body(message, index, warnings) {
            bodies.push(body);
        }
    }

    bodies
}

fn map_html_body(
    message: &Message<'_>,
    index: usize,
    warnings: &mut Vec<ConversionWarning>,
) -> Option<MessageBody> {
    let content = message.body_html(index)?.into_owned();
    if content.is_empty() {
        return None;
    }

    let part = message.html_part(index as u32)?;
    note_encoding_problem(part, warnings);

    let (kind, origin) = match &part.body {
        PartType::Html(_) => (BodyKind::Html, BodyOrigin::NativePart),
        PartType::Text(_) => (BodyKind::GeneratedHtml, BodyOrigin::GeneratedFromPlain),
        _ => (BodyKind::Html, BodyOrigin::NativePart),
    };

    Some(MessageBody {
        kind,
        content,
        origin,
        priority: Some(1),
        is_preferred: false,
    })
}

fn map_text_body(
    message: &Message<'_>,
    index: usize,
    warnings: &mut Vec<ConversionWarning>,
) -> Option<MessageBody> {
    let content = message.body_text(index)?.into_owned();
    if content.is_empty() {
        return None;
    }

    let part = message.text_part(index as u32)?;
    note_encoding_problem(part, warnings);

    let (kind, origin) = match &part.body {
        PartType::Text(_) => (BodyKind::PlainText, BodyOrigin::NativePart),
        PartType::Html(_) => (BodyKind::PlainText, BodyOrigin::NativePart),
        _ => (BodyKind::PlainText, BodyOrigin::NativePart),
    };

    Some(MessageBody {
        kind,
        content,
        origin,
        priority: Some(2),
        is_preferred: false,
    })
}

fn note_encoding_problem(
    part: &mail_parser::MessagePart<'_>,
    warnings: &mut Vec<ConversionWarning>,
) {
    if part.is_encoding_problem {
        push_unique_warning(
            warnings,
            ConversionWarning::new(
                WarningCode::UnsupportedCharset,
                "character set decoding issue in body part",
                WarningSeverity::Warning,
            ),
        );
    }
}

fn select_body(message: &mut NormalizedMessage) {
    let html_index = message
        .bodies
        .iter()
        .position(|body| matches!(body.kind, BodyKind::Html | BodyKind::GeneratedHtml));
    let plain_index = message
        .bodies
        .iter()
        .position(|body| body.kind == BodyKind::PlainText);

    let selected = if let Some(index) = html_index {
        Some((index, message.bodies[index].kind))
    } else if let Some(index) = plain_index {
        Some((index, message.bodies[index].kind))
    } else {
        push_unique_warning(
            &mut message.warnings,
            ConversionWarning::new(
                WarningCode::MissingBody,
                "no HTML or plain text body found",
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

/// Lists attachment payloads from an `.eml` file on disk.
pub fn list_eml_attachment_payloads(path: impl AsRef<Path>) -> Result<Vec<AttachmentPayload>> {
    let path = path.as_ref();
    let bytes = std::fs::read(path)
        .with_context(|| format!("failed to read eml file: {}", path.display()))?;
    list_eml_attachment_payloads_from_bytes(&bytes)
}

/// Lists attachment payloads from parsed `.eml` bytes (used by tests).
pub fn list_eml_attachment_payloads_from_bytes(bytes: &[u8]) -> Result<Vec<AttachmentPayload>> {
    let message = MessageParser::default()
        .parse(bytes)
        .ok_or_else(|| anyhow::anyhow!("failed to parse eml for attachment extraction"))?;
    Ok(message
        .attachments()
        .filter_map(|part| {
            let payload = attachment_part_bytes(part)?;
            Some(AttachmentPayload {
                metadata: map_attachment_part(part),
                bytes: payload,
            })
        })
        .collect())
}

fn attachment_part_bytes(part: &mail_parser::MessagePart<'_>) -> Option<Vec<u8>> {
    match &part.body {
        PartType::Binary(bytes) | PartType::InlineBinary(bytes) => Some(bytes.to_vec()),
        _ => None,
    }
}

fn map_attachments(message: &Message<'_>, normalized: &mut NormalizedMessage) {
    for part in message.attachments() {
        let attachment = map_attachment_part(part);
        let cid = attachment.content_id.clone();

        if attachment.is_inline {
            if let Some(content_id) = cid.clone() {
                normalized.inline_resources.push(InlineResource {
                    content_id: normalize_content_id(&content_id),
                    content_type: attachment.mime_type.clone(),
                    filename: attachment.filename.clone(),
                    size: attachment.size,
                });
            }
        }

        normalized.attachments.push(attachment);
    }
}

fn map_attachment_part(part: &mail_parser::MessagePart<'_>) -> Attachment {
    let is_inline = part.content_disposition().is_some_and(|cd| cd.is_inline())
        || matches!(part.body, PartType::InlineBinary(_));

    Attachment {
        filename: part.attachment_name().map(str::to_owned),
        mime_type: mime_type(part),
        size: u64::try_from(part.len()).ok(),
        content_id: part.content_id().map(normalize_content_id),
        is_inline,
    }
}

fn mime_type(part: &mail_parser::MessagePart<'_>) -> Option<String> {
    part.content_type().map(|ct| {
        ct.subtype()
            .map(|subtype| format!("{}/{}", ct.ctype(), subtype))
            .unwrap_or_else(|| ct.ctype().to_string())
    })
}

fn normalize_content_id(content_id: &str) -> String {
    content_id
        .trim()
        .trim_matches(|c| c == '<' || c == '>')
        .to_owned()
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
    use crate::warnings::WarningCode;
    use std::io::Write;
    use tempfile::NamedTempFile;

    fn parse_fixture(content: &str) -> NormalizedMessage {
        let mut file = NamedTempFile::new().unwrap();
        file.write_all(content.as_bytes()).unwrap();
        parse_eml(file.path()).unwrap()
    }

    #[test]
    fn parses_simple_plaintext_eml() {
        let msg = parse_fixture(
            "\
From: sender@example.com
To: recipient@example.com
Subject: Plain test
Date: Sat, 01 Jan 2022 12:00:00 +0000
Message-ID: <plain-test@example.com>
Content-Type: text/plain; charset=utf-8

Hello plain world.
",
        );

        assert_eq!(msg.source_format, MessageFormat::Eml);
        assert_eq!(msg.subject(), Some("Plain test"));
        assert_eq!(msg.from().unwrap().address, "sender@example.com");
        assert_eq!(msg.to().len(), 1);
        assert!(msg.bodies.iter().any(|b| b.kind == BodyKind::PlainText));
        let selected = msg.selected_body.unwrap().kind;
        assert!(
            matches!(
                selected,
                BodyKind::Html | BodyKind::GeneratedHtml | BodyKind::PlainText
            ),
            "expected HTML preference or plain, got {selected:?}"
        );
    }

    #[test]
    fn multipart_alternative_prefers_html() {
        let msg = parse_fixture(
            "\
From: sender@example.com
To: recipient@example.com
Subject: Alt test
MIME-Version: 1.0
Content-Type: multipart/alternative; boundary=\"alt\"

--alt
Content-Type: text/plain; charset=utf-8

Plain part
--alt
Content-Type: text/html; charset=utf-8

<html><body>Html part</body></html>
--alt--
",
        );

        assert!(msg.bodies.iter().any(|b| b.kind == BodyKind::PlainText));
        assert!(msg.bodies.iter().any(|b| b.kind == BodyKind::Html));
        assert_eq!(msg.selected_body.unwrap().kind, BodyKind::Html);
        let preferred = msg.bodies.iter().find(|b| b.is_preferred).unwrap();
        assert_eq!(preferred.kind, BodyKind::Html);
    }

    #[test]
    fn missing_body_emits_warning() {
        let msg = parse_fixture(
            "\
From: sender@example.com
Subject: Attachment only
MIME-Version: 1.0
Content-Type: multipart/mixed; boundary=\"only-att\"

--only-att
Content-Type: application/octet-stream
Content-Disposition: attachment; filename=\"data.bin\"
Content-Transfer-Encoding: base64

QUJD
--only-att--
",
        );

        assert!(msg.bodies.is_empty());
        assert!(msg
            .warnings
            .iter()
            .any(|w| w.code == WarningCode::MissingBody));
    }

    #[test]
    fn attachment_metadata_is_mapped() {
        let msg = parse_fixture(
            "\
From: sender@example.com
Subject: With attachment
MIME-Version: 1.0
Content-Type: multipart/mixed; boundary=\"mix\"

--mix
Content-Type: text/plain; charset=utf-8

Hello
--mix
Content-Type: application/pdf; name=\"doc.pdf\"
Content-Disposition: attachment; filename=\"doc.pdf\"
Content-Transfer-Encoding: base64

JVBERi0x
--mix--
",
        );

        assert_eq!(msg.attachments.len(), 1);
        let attachment = &msg.attachments[0];
        assert_eq!(attachment.filename.as_deref(), Some("doc.pdf"));
        assert_eq!(attachment.mime_type.as_deref(), Some("application/pdf"));
        assert!(!attachment.is_inline);
        assert!(attachment.size.unwrap_or(0) > 0);
    }

    #[test]
    fn invalid_eml_is_handled_safely() {
        let mut file = NamedTempFile::new().unwrap();
        file.write_all(b"not a valid rfc5322 message at all")
            .unwrap();

        match parse_eml(file.path()) {
            Err(err) => assert!(err.to_string().contains("failed to parse eml")),
            Ok(msg) => {
                assert!(
                    msg.warnings
                        .iter()
                        .any(|w| w.code == WarningCode::MissingBody),
                    "liberal parse should still surface missing body"
                );
            }
        }

        let empty = parse_eml_bytes(file.path(), b"");
        assert!(
            empty.is_err()
                || empty
                    .unwrap()
                    .warnings
                    .iter()
                    .any(|w| { w.code == WarningCode::MissingBody }),
            "empty input must error or warn, not panic"
        );
    }

    #[test]
    fn unreadable_file_returns_error() {
        let err = parse_eml("/nonexistent/mail2llm-missing.eml").unwrap_err();
        assert!(err.to_string().contains("failed to read eml file"));
    }
}
