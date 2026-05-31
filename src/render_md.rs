//! Markdown rendering from [`NormalizedMessage`] (P5).

use std::path::{Path, PathBuf};

use crate::html_to_md::html_to_markdown_with_refs;
use crate::model::{
    Attachment, BodyKind, InlineResource, Mailbox, MessageBody, MessageFormat, NormalizedMessage,
    StyledRun, TextStyle,
};
use crate::render_context::ImageRefMap;
use crate::warnings::{ConversionWarning, WarningSeverity};

const NO_SUBJECT: &str = "(no subject)";
const MISSING_BODY: &str = "_No selected body available._";
pub(crate) const HTML_CONVERTED_NOTE: &str =
    "_Body was HTML. Basic HTML-to-Markdown conversion was applied._";
pub(crate) const HTML_CONVERSION_FAILED: &str =
    "_Body was HTML, but conversion failed. Raw HTML omitted._";

/// Options for markdown rendering (e.g. resolved inline image paths).
#[derive(Debug, Clone, Copy)]
pub struct MarkdownRenderOptions<'a> {
    pub image_refs: &'a ImageRefMap,
}

/// Render a [`NormalizedMessage`] as Markdown.
pub fn render_message(message: &NormalizedMessage) -> String {
    let empty_refs = ImageRefMap::default();
    render_message_with_options(
        message,
        &MarkdownRenderOptions {
            image_refs: &empty_refs,
        },
    )
}

/// Render a [`NormalizedMessage`] as Markdown with asset/image resolution.
pub fn render_message_with_options(
    message: &NormalizedMessage,
    options: &MarkdownRenderOptions<'_>,
) -> String {
    let mut out = String::new();
    render_heading(&mut out, message);
    render_metadata_section(&mut out, message);
    render_body_section(&mut out, message, options);
    render_attachments_section(&mut out, &message.attachments);
    render_inline_resources_section(&mut out, &message.inline_resources);
    render_styled_runs_section(&mut out, &message.styled_runs);
    render_warnings_section(&mut out, &message.warnings);
    out
}

/// Deterministic output path for a source `.eml` under `output_dir`.
pub fn md_output_path(output_dir: &Path, input_root: &Path, source_eml: &Path) -> PathBuf {
    crate::paths::MailOutputPaths::new(output_dir, input_root, source_eml).markdown()
}

fn render_heading(out: &mut String, message: &NormalizedMessage) {
    let subject = message
        .subject()
        .filter(|s| !s.is_empty())
        .unwrap_or(NO_SUBJECT);
    out.push_str("# ");
    out.push_str(&escape_heading_text(subject));
    out.push('\n');
}

fn render_metadata_section(out: &mut String, message: &NormalizedMessage) {
    out.push_str("\n## Metadata\n");
    writeln_metadata(out, "Source", &message.source_path.display().to_string());
    writeln_metadata(out, "Format", format_source_format(message.source_format));
    writeln_metadata(out, "Message-ID", &optional_str(message.message_id()));
    writeln_metadata(out, "From", &format_optional_mailbox(message.from()));
    writeln_metadata(out, "To", &format_mailbox_list(message.to()));
    writeln_metadata(out, "Cc", &format_mailbox_list(message.cc()));
    writeln_metadata(
        out,
        "Date",
        &optional_str(message.date().or_else(|| message.raw_date())),
    );
}

fn render_body_section(
    out: &mut String,
    message: &NormalizedMessage,
    options: &MarkdownRenderOptions<'_>,
) {
    out.push_str("\n## Body\n");
    match resolve_selected_body(message) {
        None => {
            out.push_str(MISSING_BODY);
            out.push('\n');
        }
        Some(body) => match body.kind {
            BodyKind::PlainText | BodyKind::Rtf => {
                out.push_str(&body.content);
                if !body.content.ends_with('\n') {
                    out.push('\n');
                }
            }
            BodyKind::Html | BodyKind::GeneratedHtml => {
                render_html_body(out, &body.content, options.image_refs);
            }
        },
    }
}

fn render_attachments_section(out: &mut String, attachments: &[Attachment]) {
    if attachments.is_empty() {
        return;
    }
    out.push_str("\n## Attachments\n");
    for attachment in attachments {
        out.push_str("- ");
        out.push_str(&format_attachment_line(attachment));
        out.push('\n');
    }
}

fn render_inline_resources_section(out: &mut String, resources: &[InlineResource]) {
    if resources.is_empty() {
        return;
    }
    out.push_str("\n## Inline Resources\n");
    for resource in resources {
        out.push_str("- cid:");
        out.push_str(&resource.content_id);
        out.push_str(" (");
        out.push_str(&format_mime_and_size(
            resource.content_type.as_deref(),
            resource.size,
        ));
        out.push_str(")\n");
    }
}

fn render_styled_runs_section(out: &mut String, runs: &[StyledRun]) {
    if runs.is_empty() {
        return;
    }
    out.push_str("\n## Styled Runs\n");
    for run in runs {
        out.push_str("- ");
        out.push_str(&format_styled_run(run));
        out.push('\n');
    }
}

fn render_warnings_section(out: &mut String, warnings: &[ConversionWarning]) {
    if warnings.is_empty() {
        return;
    }
    out.push_str("\n## Warnings\n");
    for warning in warnings {
        out.push_str("- [");
        out.push_str(severity_label(warning.severity));
        out.push('/');
        out.push_str(warning.code.as_str());
        out.push_str("] ");
        out.push_str(&warning.message);
        out.push('\n');
    }
}

fn render_html_body(out: &mut String, html: &str, image_refs: &ImageRefMap) {
    match html_to_markdown_with_refs(html, image_refs) {
        Some(markdown) => {
            out.push_str(HTML_CONVERTED_NOTE);
            out.push_str("\n\n");
            out.push_str(&markdown);
            if !markdown.ends_with('\n') {
                out.push('\n');
            }
        }
        None => {
            out.push_str(HTML_CONVERSION_FAILED);
            out.push('\n');
        }
    }
}

fn resolve_selected_body(message: &NormalizedMessage) -> Option<&MessageBody> {
    let selected = message.selected_body.as_ref()?;
    if let Some(index) = selected.body_index {
        let body = message.bodies.get(index)?;
        if body.kind == selected.kind {
            return Some(body);
        }
    }
    message
        .bodies
        .iter()
        .find(|body| body.kind == selected.kind)
}

fn writeln_metadata(out: &mut String, key: &str, value: &str) {
    out.push_str("- ");
    out.push_str(key);
    out.push_str(": ");
    out.push_str(&escape_metadata_value(value));
    out.push('\n');
}

fn format_source_format(format: MessageFormat) -> &'static str {
    match format {
        MessageFormat::Eml => "Eml",
        MessageFormat::Msg => "Msg",
    }
}

fn optional_str(value: Option<&str>) -> String {
    value
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .unwrap_or_else(|| "—".into())
}

fn format_optional_mailbox(mailbox: Option<&Mailbox>) -> String {
    mailbox.map(format_mailbox).unwrap_or_else(|| "—".into())
}

fn format_mailbox_list(mailboxes: &[Mailbox]) -> String {
    if mailboxes.is_empty() {
        return "—".into();
    }
    mailboxes
        .iter()
        .map(format_mailbox)
        .collect::<Vec<_>>()
        .join(", ")
}

fn format_mailbox(mailbox: &Mailbox) -> String {
    match &mailbox.display_name {
        Some(name) if !name.is_empty() => format!("{} <{}>", name, mailbox.address),
        _ => mailbox.address.clone(),
    }
}

fn format_attachment_line(attachment: &Attachment) -> String {
    let filename = attachment
        .filename
        .as_deref()
        .filter(|name| !name.is_empty())
        .unwrap_or("(unnamed)");
    format!(
        "{filename} ({}, {} bytes, inline: {})",
        attachment
            .mime_type
            .as_deref()
            .filter(|m| !m.is_empty())
            .unwrap_or("unknown"),
        attachment.size.unwrap_or(0),
        attachment.is_inline
    )
}

fn format_mime_and_size(mime_type: Option<&str>, size: Option<u64>) -> String {
    format!(
        "{}, {} bytes",
        mime_type.filter(|m| !m.is_empty()).unwrap_or("unknown"),
        size.unwrap_or(0)
    )
}

pub(crate) fn format_styled_run(run: &StyledRun) -> String {
    let attrs = style_attributes(&run.style);
    if attrs.is_empty() {
        format!("⟦style⟧{}⟦/style⟧", run.text)
    } else {
        format!("⟦style {}⟧{}⟦/style⟧", attrs.join(" "), run.text)
    }
}

fn style_attributes(style: &TextStyle) -> Vec<String> {
    let mut attrs = Vec::new();
    if style.bold {
        attrs.push("bold".into());
    }
    if style.italic {
        attrs.push("italic".into());
    }
    if style.underline {
        attrs.push("underline".into());
    }
    if let Some(color) = &style.color_hex {
        let trimmed = color.trim();
        if !trimmed.is_empty() {
            let normalized = if trimmed.starts_with("color=") {
                trimmed.to_owned()
            } else if trimmed.starts_with('#') {
                format!("color={trimmed}")
            } else {
                format!("color=#{trimmed}")
            };
            attrs.push(normalized);
        }
    }
    attrs
}

fn severity_label(severity: WarningSeverity) -> &'static str {
    match severity {
        WarningSeverity::Info => "info",
        WarningSeverity::Warning => "warning",
        WarningSeverity::Error => "error",
    }
}

fn escape_heading_text(text: &str) -> String {
    text.replace(['\n', '\r'], " ")
}

fn escape_metadata_value(text: &str) -> String {
    text.replace(['\n', '\r'], " ")
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;
    use crate::model::{
        BodyKind, BodyOrigin, MessageBody, MessageFormat, MessageHeaders, SelectedBody, TextStyle,
    };
    use crate::warnings::{WarningCode, WarningSeverity};

    fn sample_message() -> NormalizedMessage {
        let mut msg = NormalizedMessage::new("/data/mail/sample.eml", MessageFormat::Eml);
        msg.headers = MessageHeaders {
            message_id: Some("<id@example.com>".into()),
            subject: Some("Test Subject".into()),
            from: Some(Mailbox {
                display_name: Some("Alice".into()),
                address: "alice@example.com".into(),
            }),
            to: vec![Mailbox {
                display_name: None,
                address: "bob@example.com".into(),
            }],
            cc: vec![],
            date: Some("2022-01-01T12:00:00Z".into()),
            ..MessageHeaders::default()
        };
        msg.bodies.push(MessageBody {
            kind: BodyKind::PlainText,
            content: "Hello plain.".into(),
            origin: BodyOrigin::NativePart,
            priority: Some(2),
            is_preferred: true,
        });
        msg.selected_body = Some(SelectedBody {
            kind: BodyKind::PlainText,
            body_index: Some(0),
        });
        msg
    }

    #[test]
    fn renders_subject_and_metadata() {
        let md = render_message(&sample_message());
        assert!(md.starts_with("# Test Subject\n"));
        assert!(md.contains("## Metadata\n"));
        assert!(md.contains("- Source: /data/mail/sample.eml"));
        assert!(md.contains("- Format: Eml"));
        assert!(md.contains("- Message-ID: <id@example.com>"));
        assert!(md.contains("- From: Alice <alice@example.com>"));
        assert!(md.contains("- To: bob@example.com"));
        assert!(md.contains("- Cc: —"));
        assert!(md.contains("- Date: 2022-01-01T12:00:00Z"));
    }

    #[test]
    fn renders_plaintext_body() {
        let md = render_message(&sample_message());
        assert!(md.contains("## Body\nHello plain.\n"));
        assert!(!md.contains(HTML_CONVERTED_NOTE));
        assert!(!md.contains(HTML_CONVERSION_FAILED));
    }

    #[test]
    fn html_body_paragraph_is_readable() {
        let mut msg = sample_message();
        msg.bodies = vec![MessageBody {
            kind: BodyKind::Html,
            content: "<p>Hello <strong>world</strong></p>".into(),
            origin: BodyOrigin::NativePart,
            priority: Some(1),
            is_preferred: true,
        }];
        msg.selected_body = Some(SelectedBody {
            kind: BodyKind::Html,
            body_index: Some(0),
        });

        let md = render_message(&msg);
        assert!(md.contains(HTML_CONVERTED_NOTE));
        assert!(md.contains("Hello"));
        assert!(md.contains("**world**"));
        assert!(!md.contains("<p>"));
        assert!(!md.contains("<strong>"));
    }

    #[test]
    fn html_body_em_and_i_italic() {
        let mut msg = sample_message();
        for tag in ["em", "i"] {
            msg.bodies = vec![MessageBody {
                kind: BodyKind::Html,
                content: format!("<{tag}>italic</{tag}>"),
                origin: BodyOrigin::NativePart,
                priority: Some(1),
                is_preferred: true,
            }];
            msg.selected_body = Some(SelectedBody {
                kind: BodyKind::Html,
                body_index: Some(0),
            });
            let md = render_message(&msg);
            assert!(md.contains("*italic*"), "tag {tag}");
            assert!(!md.contains(&format!("<{tag}>")));
        }
    }

    #[test]
    fn html_body_br_line_break() {
        let mut msg = sample_message();
        msg.bodies = vec![MessageBody {
            kind: BodyKind::Html,
            content: "a<br>b".into(),
            origin: BodyOrigin::NativePart,
            priority: Some(1),
            is_preferred: true,
        }];
        msg.selected_body = Some(SelectedBody {
            kind: BodyKind::Html,
            body_index: Some(0),
        });

        let md = render_message(&msg);
        assert!(md.contains("a\nb"));
    }

    #[test]
    fn html_body_anchor_link() {
        let mut msg = sample_message();
        msg.bodies = vec![MessageBody {
            kind: BodyKind::Html,
            content: r#"<a href="https://example.org">Site</a>"#.into(),
            origin: BodyOrigin::NativePart,
            priority: Some(1),
            is_preferred: true,
        }];
        msg.selected_body = Some(SelectedBody {
            kind: BodyKind::Html,
            body_index: Some(0),
        });

        let md = render_message(&msg);
        assert!(md.contains("[Site](https://example.org)"));
    }

    #[test]
    fn html_body_underline_not_lost() {
        let mut msg = sample_message();
        msg.bodies = vec![MessageBody {
            kind: BodyKind::Html,
            content: "<u>underlined</u>".into(),
            origin: BodyOrigin::NativePart,
            priority: Some(1),
            is_preferred: true,
        }];
        msg.selected_body = Some(SelectedBody {
            kind: BodyKind::Html,
            body_index: Some(0),
        });

        let md = render_message(&msg);
        assert!(md.contains("⟦style underline⟧"));
        assert!(md.contains("underlined"));
    }

    #[test]
    fn generated_html_body_converted_like_html() {
        let mut msg = sample_message();
        msg.bodies = vec![MessageBody {
            kind: BodyKind::GeneratedHtml,
            content: "<b>Gen</b>".into(),
            origin: BodyOrigin::GeneratedFromPlain,
            priority: Some(1),
            is_preferred: true,
        }];
        msg.selected_body = Some(SelectedBody {
            kind: BodyKind::GeneratedHtml,
            body_index: Some(0),
        });

        let md = render_message(&msg);
        assert!(md.contains(HTML_CONVERTED_NOTE));
        assert!(md.contains("**Gen**"));
        assert!(!md.contains("<b>"));
    }

    #[test]
    fn html_conversion_failure_omits_raw_html() {
        let mut msg = NormalizedMessage::new("/x.eml", MessageFormat::Eml);
        msg.bodies = vec![MessageBody {
            kind: BodyKind::Html,
            content: "<p>   </p>".into(),
            origin: BodyOrigin::NativePart,
            priority: Some(1),
            is_preferred: true,
        }];
        msg.selected_body = Some(SelectedBody {
            kind: BodyKind::Html,
            body_index: Some(0),
        });

        let md = render_message(&msg);
        let body = md.split("## Body\n").nth(1).unwrap();
        assert!(body.contains(HTML_CONVERSION_FAILED));
        assert!(!body.contains("<p>"));
        assert!(!body.contains("</p>"));
    }

    #[test]
    fn renders_attachments_as_metadata() {
        let mut msg = sample_message();
        msg.attachments.push(Attachment {
            filename: Some("doc.pdf".into()),
            mime_type: Some("application/pdf".into()),
            size: Some(4096),
            content_id: None,
            is_inline: false,
        });

        let md = render_message(&msg);
        assert!(md.contains("## Attachments\n"));
        assert!(md.contains("- doc.pdf (application/pdf, 4096 bytes, inline: false)"));
    }

    #[test]
    fn renders_warnings() {
        let mut msg = sample_message();
        msg.warnings.push(ConversionWarning::new(
            WarningCode::MissingBody,
            "no body found",
            WarningSeverity::Error,
        ));

        let md = render_message(&msg);
        assert!(md.contains("## Warnings\n"));
        assert!(md.contains("- [error/missing_body] no body found"));
    }

    #[test]
    fn renders_styled_runs_with_style_annotation() {
        let mut msg = sample_message();
        msg.styled_runs.push(StyledRun {
            text: "Text".into(),
            style: TextStyle {
                underline: true,
                color_hex: Some("#ff0000".into()),
                ..TextStyle::default()
            },
            range: None,
        });

        let md = render_message(&msg);
        assert!(md.contains("## Styled Runs\n"));
        assert!(md.contains("- ⟦style underline color=#ff0000⟧Text⟦/style⟧"));
    }

    #[test]
    fn stable_output_for_missing_selected_body() {
        let msg = NormalizedMessage::new("/x.eml", MessageFormat::Eml);
        let md = render_message(&msg);
        assert!(md.contains("## Body\n"));
        assert!(md.contains(MISSING_BODY));
        assert!(!md.contains("## Attachments\n"));
        assert!(!md.contains("## Warnings\n"));
    }

    #[test]
    fn no_subject_placeholder() {
        let msg = NormalizedMessage::new("/x.eml", MessageFormat::Eml);
        let md = render_message(&msg);
        assert!(md.starts_with("# (no subject)\n"));
    }

    #[test]
    fn md_output_path_is_deterministic() {
        let out = PathBuf::from("/out");
        let input_dir = PathBuf::from("/mails");
        let source = PathBuf::from("/mails/nested/mail.eml");
        assert_eq!(
            md_output_path(&out, &input_dir, &source),
            PathBuf::from("/out/nested/mail.md")
        );
        assert_eq!(
            md_output_path(
                &out,
                &PathBuf::from("/mails/one.eml"),
                &PathBuf::from("/mails/one.eml")
            ),
            PathBuf::from("/out/one.md")
        );
    }

    #[test]
    fn omits_empty_optional_sections() {
        let md = render_message(&sample_message());
        assert!(!md.contains("## Attachments\n"));
        assert!(!md.contains("## Inline Resources\n"));
        assert!(!md.contains("## Warnings\n"));
        assert!(!md.contains("## Styled Runs\n"));
    }

    #[test]
    fn renders_inline_resources() {
        let mut msg = sample_message();
        msg.inline_resources.push(InlineResource {
            content_id: "logo@cid".into(),
            content_type: Some("image/png".into()),
            filename: Some("logo.png".into()),
            size: Some(512),
        });
        let md = render_message(&msg);
        assert!(md.contains("## Inline Resources\n"));
        assert!(md.contains("- cid:logo@cid (image/png, 512 bytes)"));
    }
}
