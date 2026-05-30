//! HTML rendering from [`NormalizedMessage`] with sanitization (P7).

use std::path::{Path, PathBuf};

use ammonia::clean_text;

use crate::model::{
    Attachment, BodyKind, InlineResource, Mailbox, MessageBody, MessageFormat, NormalizedMessage,
    StyledRun, TextStyle,
};
use crate::sanitize::sanitize_mail_html;
use crate::warnings::{ConversionWarning, WarningCode, WarningSeverity};

const NO_SUBJECT: &str = "(no subject)";
const MISSING_BODY: &str = "No selected body available.";
const PLAINTEXT_BODY_NOTE: &str = "Plain text body (not HTML).";
const RTF_BODY_NOTE: &str = "RTF body shown as raw text (not rendered).";

/// Render a [`NormalizedMessage`] as a standalone sanitized HTML document.
pub fn render_message(message: &NormalizedMessage) -> String {
    let mut warnings = message.warnings.clone();
    let subject = message
        .subject()
        .filter(|s| !s.is_empty())
        .unwrap_or(NO_SUBJECT);

    let mut out = String::new();
    out.push_str("<!DOCTYPE html>\n<html lang=\"en\">\n<head>\n");
    out.push_str("<meta charset=\"utf-8\">\n");
    out.push_str("<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n");
    out.push_str("<title>");
    out.push_str(&clean_text(subject));
    out.push_str(" - mail2llm</title>\n");
    out.push_str(DOCUMENT_STYLES);
    out.push_str("</head>\n<body>\n");

    out.push_str("<header>\n<h1>");
    out.push_str(&clean_text(subject));
    out.push_str("</h1>\n</header>\n");

    render_metadata_section(&mut out, message);
    render_body_section(&mut out, message, &mut warnings);
    render_attachments_section(&mut out, &message.attachments);
    render_inline_resources_section(&mut out, &message.inline_resources);
    render_styled_runs_section(&mut out, &message.styled_runs);
    render_warnings_section(&mut out, &warnings);

    out.push_str("</body>\n</html>\n");
    out
}

const DOCUMENT_STYLES: &str = r#"<style>
body { font-family: system-ui, sans-serif; max-width: 48rem; margin: 2rem auto; padding: 0 1rem; line-height: 1.5; color: #1a1a1a; }
header { border-bottom: 1px solid #ddd; margin-bottom: 1.5rem; padding-bottom: 0.5rem; }
section { margin-bottom: 1.5rem; }
section h2 { font-size: 1.1rem; margin-bottom: 0.5rem; }
.metadata dl { display: grid; grid-template-columns: max-content 1fr; gap: 0.25rem 1rem; margin: 0; }
.metadata dt { font-weight: 600; }
.metadata dd { margin: 0; }
.body-content { border: 1px solid #eee; border-radius: 4px; padding: 1rem; background: #fafafa; }
.body-note { color: #666; font-style: italic; margin-bottom: 0.75rem; }
.plain-body { white-space: pre-wrap; font-family: inherit; margin: 0; }
.warnings li { color: #8a4b00; }
ul.plain-list { padding-left: 1.25rem; }
</style>
"#;

/// Deterministic output path for a source mail file under `output_dir`.
pub fn html_output_path(output_dir: &Path, input_root: &Path, source_mail: &Path) -> PathBuf {
    let file_name = source_mail
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("message");

    if input_root == source_mail || input_root.is_file() {
        return output_dir.join(format!("{file_name}.html"));
    }

    if let Ok(relative) = source_mail.strip_prefix(input_root) {
        if relative.as_os_str().is_empty() {
            return output_dir.join(format!("{file_name}.html"));
        }
        let mut path = output_dir.join(relative);
        path.set_extension("html");
        return path;
    }

    output_dir.join(format!("{file_name}.html"))
}

fn render_metadata_section(out: &mut String, message: &NormalizedMessage) {
    out.push_str("<section class=\"metadata\">\n<h2>Metadata</h2>\n<dl>\n");
    write_metadata_row(out, "Source", &message.source_path.display().to_string());
    write_metadata_row(out, "Format", format_source_format(message.source_format));
    write_metadata_row(out, "Message-ID", &optional_str(message.message_id()));
    write_metadata_row(out, "From", &format_optional_mailbox(message.from()));
    write_metadata_row(out, "To", &format_mailbox_list(message.to()));
    write_metadata_row(out, "Cc", &format_mailbox_list(message.cc()));
    write_metadata_row(
        out,
        "Date",
        &optional_str(message.date().or_else(|| message.raw_date())),
    );
    out.push_str("</dl>\n</section>\n");
}

fn render_body_section(
    out: &mut String,
    message: &NormalizedMessage,
    warnings: &mut Vec<ConversionWarning>,
) {
    out.push_str("<section class=\"body\">\n<h2>Body</h2>\n<div class=\"body-content\">\n");
    match resolve_selected_body(message) {
        None => {
            out.push_str("<p><em>");
            out.push_str(MISSING_BODY);
            out.push_str("</em></p>\n");
        }
        Some(body) => match body.kind {
            BodyKind::PlainText => {
                out.push_str("<p class=\"body-note\">");
                out.push_str(PLAINTEXT_BODY_NOTE);
                out.push_str("</p>\n<pre class=\"plain-body\">");
                out.push_str(&clean_text(&body.content));
                out.push_str("</pre>\n");
            }
            BodyKind::Rtf => {
                out.push_str("<p class=\"body-note\">");
                out.push_str(RTF_BODY_NOTE);
                out.push_str("</p>\n<pre class=\"plain-body\">");
                out.push_str(&clean_text(&body.content));
                out.push_str("</pre>\n");
            }
            BodyKind::Html | BodyKind::GeneratedHtml => {
                render_html_body(out, &body.content, warnings);
            }
        },
    }
    out.push_str("</div>\n</section>\n");
}

fn render_html_body(out: &mut String, html: &str, warnings: &mut Vec<ConversionWarning>) {
    let result = sanitize_mail_html(html);
    if result.had_unsafe_content {
        push_unique_warning(
            warnings,
            ConversionWarning::new(
                WarningCode::UnsafeHtmlRemoved,
                "unsafe or disallowed HTML was removed during sanitization",
                WarningSeverity::Warning,
            ),
        );
    }
    if result.html.trim().is_empty() {
        out.push_str("<p><em>HTML body was empty after sanitization.</em></p>\n");
        return;
    }
    out.push_str(&result.html);
    if !result.html.ends_with('\n') {
        out.push('\n');
    }
}

fn render_attachments_section(out: &mut String, attachments: &[Attachment]) {
    if attachments.is_empty() {
        return;
    }
    out.push_str(
        "<section class=\"attachments\">\n<h2>Attachments</h2>\n<ul class=\"plain-list\">\n",
    );
    for attachment in attachments {
        out.push_str("<li>");
        out.push_str(&clean_text(&format_attachment_line(attachment)));
        out.push_str("</li>\n");
    }
    out.push_str("</ul>\n</section>\n");
}

fn render_inline_resources_section(out: &mut String, resources: &[InlineResource]) {
    if resources.is_empty() {
        return;
    }
    out.push_str("<section class=\"inline-resources\">\n<h2>Inline Resources</h2>\n<ul class=\"plain-list\">\n");
    for resource in resources {
        out.push_str("<li>cid:");
        out.push_str(&clean_text(&resource.content_id));
        out.push_str(" (");
        out.push_str(&clean_text(&format_mime_and_size(
            resource.content_type.as_deref(),
            resource.size,
        )));
        out.push_str(")</li>\n");
    }
    out.push_str("</ul>\n</section>\n");
}

fn render_styled_runs_section(out: &mut String, runs: &[StyledRun]) {
    if runs.is_empty() {
        return;
    }
    out.push_str(
        "<section class=\"styled-runs\">\n<h2>Styled Runs</h2>\n<ul class=\"plain-list\">\n",
    );
    for run in runs {
        out.push_str("<li>");
        out.push_str(&format_styled_run_html(run));
        out.push_str("</li>\n");
    }
    out.push_str("</ul>\n</section>\n");
}

fn render_warnings_section(out: &mut String, warnings: &[ConversionWarning]) {
    if warnings.is_empty() {
        return;
    }
    out.push_str("<section class=\"warnings\">\n<h2>Warnings</h2>\n<ul class=\"plain-list\">\n");
    for warning in warnings {
        out.push_str("<li>[");
        out.push_str(severity_label(warning.severity));
        out.push('/');
        out.push_str(warning.code.as_str());
        out.push_str("] ");
        out.push_str(&clean_text(&warning.message));
        out.push_str("</li>\n");
    }
    out.push_str("</ul>\n</section>\n");
}

fn format_styled_run_html(run: &StyledRun) -> String {
    let style = inline_style_attr(&run.style);
    let text = clean_text(&run.text);
    if style.is_empty() {
        format!("<span>{text}</span>")
    } else {
        format!("<span style=\"{style}\">{text}</span>")
    }
}

fn inline_style_attr(style: &TextStyle) -> String {
    let mut parts = Vec::new();
    if style.bold {
        parts.push("font-weight: bold".into());
    }
    if style.italic {
        parts.push("font-style: italic".into());
    }
    if style.underline {
        parts.push("text-decoration: underline".into());
    }
    if let Some(color) = &style.color_hex {
        let trimmed = color.trim();
        if !trimmed.is_empty() {
            let value = if trimmed.starts_with('#') {
                trimmed.to_owned()
            } else {
                format!("#{trimmed}")
            };
            parts.push(format!("color: {value}"));
        }
    }
    parts.join("; ")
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

fn write_metadata_row(out: &mut String, key: &str, value: &str) {
    out.push_str("<dt>");
    out.push_str(&clean_text(key));
    out.push_str("</dt><dd>");
    out.push_str(&clean_text(value));
    out.push_str("</dd>\n");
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

fn severity_label(severity: WarningSeverity) -> &'static str {
    match severity {
        WarningSeverity::Info => "info",
        WarningSeverity::Warning => "warning",
        WarningSeverity::Error => "error",
    }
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
    use crate::model::{BodyOrigin, MessageBody, MessageHeaders, SelectedBody, TextStyle};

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
    fn renders_standalone_html_document() {
        let html = render_message(&sample_message());
        assert!(html.starts_with("<!DOCTYPE html>"));
        assert!(html.contains("<title>"));
        assert!(html.contains("Test"));
        assert!(html.contains("Subject"));
        assert!(html.contains("mail2llm</title>"));
        assert!(html.contains("<h1>"));
        assert!(html.contains("Hello"));
        assert!(html.contains("plain"));
        assert!(html.contains("<pre class=\"plain-body\">"));
        assert!(html.ends_with("</html>\n"));
    }

    #[test]
    fn html_body_is_sanitized() {
        let mut msg = sample_message();
        msg.bodies = vec![MessageBody {
            kind: BodyKind::Html,
            content: "<p>Safe</p><script>alert(1)</script>".into(),
            origin: BodyOrigin::NativePart,
            priority: Some(1),
            is_preferred: true,
        }];
        msg.selected_body = Some(SelectedBody {
            kind: BodyKind::Html,
            body_index: Some(0),
        });

        let html = render_message(&msg);
        assert!(html.contains("Safe"));
        assert!(!html.contains("<script"));
        assert!(html.contains("unsafe_html_removed"));
    }

    #[test]
    fn html_output_path_is_deterministic() {
        let out = PathBuf::from("/out");
        let input_dir = PathBuf::from("/mails");
        let source = PathBuf::from("/mails/nested/mail.eml");
        assert_eq!(
            html_output_path(&out, &input_dir, &source),
            PathBuf::from("/out/nested/mail.html")
        );
    }

    #[test]
    fn renders_styled_runs_with_inline_style() {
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

        let html = render_message(&msg);
        assert!(html.contains("text-decoration: underline"));
        assert!(html.contains("color: #ff0000"));
    }

    #[test]
    fn missing_body_renders_placeholder() {
        let msg = NormalizedMessage::new("/x.eml", MessageFormat::Eml);
        let html = render_message(&msg);
        assert!(html.contains(MISSING_BODY));
    }

    #[test]
    fn omits_empty_optional_sections() {
        let html = render_message(&sample_message());
        assert!(!html.contains("<h2>Attachments</h2>"));
        assert!(!html.contains("<h2>Warnings</h2>"));
    }
}
