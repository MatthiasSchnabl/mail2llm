//! HTML sanitization for untrusted mail content (P7).

use std::borrow::Cow;
use std::collections::HashSet;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use ammonia::{Builder, UrlRelative};

/// Result of sanitizing a mail HTML body fragment.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SanitizeResult {
    pub html: String,
    /// True when disallowed markup, attributes, or URLs were removed or neutralized.
    pub had_unsafe_content: bool,
}

/// Sanitizes an untrusted HTML mail body fragment for safe embedding in output HTML.
pub fn sanitize_mail_html(html: &str) -> SanitizeResult {
    let removed = Arc::new(AtomicBool::new(false));
    let sanitized = mail_sanitizer(Arc::clone(&removed)).clean(html).to_string();
    let had_unsafe = removed.load(Ordering::Relaxed) || input_had_blocked_patterns(html);
    SanitizeResult {
        html: sanitized,
        had_unsafe_content: had_unsafe,
    }
}

fn mail_sanitizer(removed: Arc<AtomicBool>) -> Builder<'static> {
    let mut style_props = HashSet::new();
    for prop in [
        "color",
        "font-weight",
        "font-style",
        "text-decoration",
        "text-align",
    ] {
        style_props.insert(prop);
    }

    let mut url_schemes = HashSet::new();
    for scheme in ["http", "https", "mailto", "cid"] {
        url_schemes.insert(scheme);
    }

    let mut clean_content = HashSet::new();
    for tag in [
        "script", "style", "iframe", "object", "embed", "form", "input",
    ] {
        clean_content.insert(tag);
    }

    let mut generic_attrs = HashSet::new();
    generic_attrs.insert("style");

    let mut builder = Builder::default();
    builder
        .url_relative(UrlRelative::PassThrough)
        .url_schemes(url_schemes)
        .generic_attributes(generic_attrs)
        .filter_style_properties(style_props)
        .clean_content_tags(clean_content)
        .attribute_filter(move |element, attribute, value| {
            filter_attribute(element, attribute, value, removed.as_ref())
        });
    builder
}

fn filter_attribute<'a>(
    element: &str,
    attribute: &str,
    value: &'a str,
    removed: &AtomicBool,
) -> Option<Cow<'a, str>> {
    let attr = attribute.to_ascii_lowercase();
    if attr.starts_with("on") {
        removed.store(true, Ordering::Relaxed);
        return None;
    }

    match (element, attr.as_str()) {
        ("img", "src") => filter_img_src(value, removed),
        ("a", "href") => filter_href(value, removed),
        _ => Some(Cow::Borrowed(value)),
    }
}

fn filter_img_src<'a>(value: &'a str, removed: &AtomicBool) -> Option<Cow<'a, str>> {
    let trimmed = value.trim();
    let lower = trimmed.to_ascii_lowercase();
    if lower.starts_with("cid:") {
        return Some(Cow::Borrowed(trimmed));
    }
    if lower.starts_with("data:") {
        removed.store(true, Ordering::Relaxed);
        return None;
    }
    if lower.starts_with("http://") || lower.starts_with("https://") {
        removed.store(true, Ordering::Relaxed);
        return None;
    }
    removed.store(true, Ordering::Relaxed);
    None
}

fn filter_href<'a>(value: &'a str, removed: &AtomicBool) -> Option<Cow<'a, str>> {
    let trimmed = value.trim();
    let lower = trimmed.to_ascii_lowercase();
    if lower.starts_with("javascript:") || lower.starts_with("data:") {
        removed.store(true, Ordering::Relaxed);
        return None;
    }
    Some(Cow::Borrowed(trimmed))
}

fn input_had_blocked_patterns(html: &str) -> bool {
    let lower = html.to_ascii_lowercase();
    lower.contains("<script")
        || lower.contains("<iframe")
        || lower.contains("<object")
        || lower.contains("<embed")
        || lower.contains("<form")
        || lower.contains("javascript:")
        || lower.contains("onerror=")
        || lower.contains("onclick=")
        || lower.contains("onload=")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn removes_script_tags() {
        let result = sanitize_mail_html("<p>Hi</p><script>alert(1)</script>");
        assert!(!result.html.contains("script"));
        assert!(!result.html.contains("alert"));
        assert!(result.had_unsafe_content);
    }

    #[test]
    fn strips_event_handlers() {
        let result = sanitize_mail_html(r#"<img src="x" onerror="alert(1)">"#);
        assert!(!result.html.contains("onerror"));
        assert!(result.had_unsafe_content);
    }

    #[test]
    fn blocks_javascript_href() {
        let result = sanitize_mail_html(r#"<a href="javascript:alert(1)">x</a>"#);
        assert!(!result.html.contains("javascript:"));
        assert!(result.had_unsafe_content);
    }

    #[test]
    fn blocks_external_img_src() {
        let result = sanitize_mail_html(r#"<img src="https://evil.example/x.png">"#);
        assert!(!result.html.contains("evil.example"));
        assert!(result.had_unsafe_content);
    }

    #[test]
    fn keeps_cid_img_src() {
        let result = sanitize_mail_html(r#"<img src="cid:logo@example">"#);
        assert!(result.html.contains("cid:logo@example"));
        assert!(!result.had_unsafe_content);
    }

    #[test]
    fn allows_safe_inline_styles() {
        let result = sanitize_mail_html(
            r#"<span style="color: red; font-weight: bold; background: url(javascript:1)">x</span>"#,
        );
        assert!(result.html.contains("color"));
        assert!(result.html.contains("font-weight"));
        assert!(!result.html.contains("background"));
    }

    #[test]
    fn preserves_safe_markup() {
        let input = "<p>Hello <strong>world</strong></p>";
        let result = sanitize_mail_html(input);
        assert!(result.html.contains("Hello"));
        assert!(result.html.contains("strong"));
        assert!(!result.had_unsafe_content);
    }

    #[test]
    fn allows_http_links() {
        let result = sanitize_mail_html(r#"<a href="https://example.org">Site</a>"#);
        assert!(result.html.contains("https://example.org"));
        assert!(!result.had_unsafe_content);
    }
}
