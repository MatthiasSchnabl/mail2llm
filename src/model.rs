//! Format-neutral normalized message model shared by parsers and renderers.

use std::ops::Range;
use std::path::{Path, PathBuf};

use crate::scanner::MailFileKind;
use crate::warnings::ConversionWarning;

/// Source container format of the normalized message.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum MessageFormat {
    #[default]
    Eml,
    Msg,
}

impl From<MailFileKind> for MessageFormat {
    fn from(kind: MailFileKind) -> Self {
        match kind {
            MailFileKind::Eml => Self::Eml,
            MailFileKind::Msg => Self::Msg,
            MailFileKind::Pdf => {
                unreachable!("PDF inputs use DocumentFormat, not MessageFormat")
            }
        }
    }
}

/// A single mailbox in a From/To/Cc/Bcc header.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Mailbox {
    pub display_name: Option<String>,
    pub address: String,
}

/// One RFC-style header field (name/value).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HeaderField {
    pub name: String,
    pub value: String,
}

/// Core message headers in a format-neutral shape.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct MessageHeaders {
    pub message_id: Option<String>,
    pub subject: Option<String>,
    pub from: Option<Mailbox>,
    pub to: Vec<Mailbox>,
    pub cc: Vec<Mailbox>,
    pub bcc: Vec<Mailbox>,
    /// Unparsed or original Date header value.
    pub raw_date: Option<String>,
    /// Normalized date string when the parser could derive one.
    pub date: Option<String>,
    /// Additional headers not mapped to dedicated fields.
    pub extra: Vec<HeaderField>,
}

/// Kind of body part in a normalized message.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BodyKind {
    PlainText,
    Html,
    Rtf,
    /// HTML synthesized from another representation (e.g. plain or RTF).
    GeneratedHtml,
}

/// Where a body part originated in the source file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BodyOrigin {
    NativePart,
    GeneratedFromPlain,
    GeneratedFromRtf,
    RtfToHtmlFallback,
}

/// One candidate body part before renderer selection.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MessageBody {
    pub kind: BodyKind,
    pub content: String,
    pub origin: BodyOrigin,
    /// Lower values are preferred when the parser has not set `selected_body` yet.
    pub priority: Option<u8>,
    pub is_preferred: bool,
}

/// Reference to the body part chosen for rendering (set in P4/P6).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SelectedBody {
    pub kind: BodyKind,
    /// Index into `NormalizedMessage::bodies` when applicable.
    pub body_index: Option<usize>,
}

/// Attachment metadata with extracted bytes (P8).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AttachmentPayload {
    pub metadata: Attachment,
    pub bytes: Vec<u8>,
}

/// Attachment metadata without extracted bytes (extraction in P8).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Attachment {
    pub filename: Option<String>,
    pub mime_type: Option<String>,
    pub size: Option<u64>,
    pub content_id: Option<String>,
    pub is_inline: bool,
}

/// Inline resource referenced from HTML (e.g. `cid:`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InlineResource {
    pub content_id: String,
    pub content_type: Option<String>,
    pub filename: Option<String>,
    pub size: Option<u64>,
}

/// Inline formatting attributes for a text span (no color semantics).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TextStyle {
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub color_hex: Option<String>,
}

/// A styled fragment of body text for later Markdown/HTML annotation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StyledRun {
    pub text: String,
    pub style: TextStyle,
    /// Optional byte range in the selected body content.
    pub range: Option<Range<usize>>,
}

/// Normalized, format-neutral representation of one mail message.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct NormalizedMessage {
    pub source_path: PathBuf,
    pub source_format: MessageFormat,
    pub headers: MessageHeaders,
    pub bodies: Vec<MessageBody>,
    pub selected_body: Option<SelectedBody>,
    pub attachments: Vec<Attachment>,
    pub inline_resources: Vec<InlineResource>,
    pub styled_runs: Vec<StyledRun>,
    pub warnings: Vec<ConversionWarning>,
}

impl NormalizedMessage {
    /// Creates an empty message for the given source path and format.
    pub fn new(source_path: impl AsRef<Path>, source_format: MessageFormat) -> Self {
        Self {
            source_path: source_path.as_ref().to_path_buf(),
            source_format,
            ..Self::default()
        }
    }

    /// Convenience accessors mirroring common header fields.
    pub fn message_id(&self) -> Option<&str> {
        self.headers.message_id.as_deref()
    }

    pub fn subject(&self) -> Option<&str> {
        self.headers.subject.as_deref()
    }

    pub fn from(&self) -> Option<&Mailbox> {
        self.headers.from.as_ref()
    }

    pub fn to(&self) -> &[Mailbox] {
        &self.headers.to
    }

    pub fn cc(&self) -> &[Mailbox] {
        &self.headers.cc
    }

    pub fn bcc(&self) -> &[Mailbox] {
        &self.headers.bcc
    }

    pub fn raw_date(&self) -> Option<&str> {
        self.headers.raw_date.as_deref()
    }

    pub fn date(&self) -> Option<&str> {
        self.headers.date.as_deref()
    }

    pub fn extra_headers(&self) -> &[HeaderField] {
        &self.headers.extra
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::warnings::{WarningCode, WarningSeverity};

    #[test]
    fn empty_normalized_message_can_be_constructed() {
        let msg = NormalizedMessage::new("/tmp/mail.eml", MessageFormat::Eml);
        assert_eq!(msg.source_path, PathBuf::from("/tmp/mail.eml"));
        assert_eq!(msg.source_format, MessageFormat::Eml);
        assert!(msg.bodies.is_empty());
        assert!(msg.selected_body.is_none());
        assert!(msg.attachments.is_empty());
        assert!(msg.warnings.is_empty());
        assert!(msg.message_id().is_none());
    }

    #[test]
    fn message_format_distinguishes_eml_and_msg() {
        assert_ne!(MessageFormat::Eml, MessageFormat::Msg);
        assert_eq!(MessageFormat::from(MailFileKind::Eml), MessageFormat::Eml);
        assert_eq!(MessageFormat::from(MailFileKind::Msg), MessageFormat::Msg);
    }

    #[test]
    fn body_kind_covers_plain_html_rtf_generated() {
        let kinds = [
            BodyKind::PlainText,
            BodyKind::Html,
            BodyKind::Rtf,
            BodyKind::GeneratedHtml,
        ];
        assert_eq!(kinds.len(), 4);
        assert_ne!(BodyKind::Html, BodyKind::GeneratedHtml);
    }

    #[test]
    fn attachment_inline_flag() {
        let inline = Attachment {
            filename: Some("logo.png".into()),
            mime_type: Some("image/png".into()),
            size: Some(1024),
            content_id: Some("<logo@cid>".into()),
            is_inline: true,
        };
        let regular = Attachment {
            filename: Some("report.pdf".into()),
            mime_type: Some("application/pdf".into()),
            size: Some(4096),
            content_id: None,
            is_inline: false,
        };
        assert!(inline.is_inline);
        assert!(!regular.is_inline);
    }

    #[test]
    fn text_style_color_and_underline() {
        let style = TextStyle {
            bold: false,
            italic: true,
            underline: true,
            color_hex: Some("#ff0000".into()),
        };
        assert!(style.italic);
        assert!(style.underline);
        assert_eq!(style.color_hex.as_deref(), Some("#ff0000"));
    }

    #[test]
    fn styled_run_can_carry_text_and_range() {
        let run = StyledRun {
            text: "important".into(),
            style: TextStyle {
                bold: true,
                ..TextStyle::default()
            },
            range: Some(10..19),
        };
        assert_eq!(run.text, "important");
        assert_eq!(run.range, Some(10..19));
    }

    #[test]
    fn message_body_holds_kind_origin_and_priority() {
        let body = MessageBody {
            kind: BodyKind::Html,
            content: "<p>Hi</p>".into(),
            origin: BodyOrigin::NativePart,
            priority: Some(1),
            is_preferred: false,
        };
        assert_eq!(body.kind, BodyKind::Html);
        assert_eq!(body.origin, BodyOrigin::NativePart);
        assert_eq!(body.priority, Some(1));
    }

    #[test]
    fn normalized_message_can_hold_conversion_warnings() {
        let mut msg = NormalizedMessage::new("x.msg", MessageFormat::Msg);
        msg.warnings.push(crate::warnings::ConversionWarning::new(
            WarningCode::MissingBody,
            "no body",
            WarningSeverity::Warning,
        ));
        assert_eq!(msg.warnings.len(), 1);
    }
}
