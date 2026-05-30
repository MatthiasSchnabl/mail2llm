//! HTML sanitization for untrusted mail content (P7).

use std::borrow::Cow;
use std::collections::HashSet;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock};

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
    let sanitized = configured_builder(Arc::clone(&removed))
        .clean(html)
        .to_string();
    let had_unsafe = removed.load(Ordering::Relaxed) || input_had_blocked_patterns(html);
    SanitizeResult {
        html: sanitized,
        had_unsafe_content: had_unsafe,
    }
}

fn configured_builder(removed: Arc<AtomicBool>) -> Builder<'static> {
    let mut builder = Builder::default();
    builder
        .url_relative(UrlRelative::PassThrough)
        .url_schemes(url_schemes().clone())
        .generic_attributes(generic_attributes().clone())
        .filter_style_properties(style_properties().clone())
        .clean_content_tags(clean_content_tags().clone())
        .attribute_filter(move |element, attribute, value| {
            filter_attribute(element, attribute, value, removed.as_ref())
        });
    builder
}

fn style_properties() -> &'static HashSet<&'static str> {
    static PROPS: OnceLock<HashSet<&'static str>> = OnceLock::new();
    PROPS.get_or_init(|| {
        [
            "color",
            "font-weight",
            "font-style",
            "text-decoration",
            "text-align",
        ]
        .into_iter()
        .collect()
    })
}

fn url_schemes() -> &'static HashSet<&'static str> {
    static SCHEMES: OnceLock<HashSet<&'static str>> = OnceLock::new();
    SCHEMES.get_or_init(|| ["http", "https", "mailto", "cid"].into_iter().collect())
}

fn clean_content_tags() -> &'static HashSet<&'static str> {
    static TAGS: OnceLock<HashSet<&'static str>> = OnceLock::new();
    TAGS.get_or_init(|| {
        [
            "script", "style", "iframe", "object", "embed", "form", "input",
        ]
        .into_iter()
        .collect()
    })
}

fn generic_attributes() -> &'static HashSet<&'static str> {
    static ATTRS: OnceLock<HashSet<&'static str>> = OnceLock::new();
    ATTRS.get_or_init(|| ["style"].into_iter().collect())
}

fn filter_attribute<'a>(
    element: &str,
    attribute: &str,
    value: &'a str,
    removed: &AtomicBool,
) -> Option<Cow<'a, str>> {
    if attribute.len() >= 2 && attribute[..2].eq_ignore_ascii_case("on") {
        removed.store(true, Ordering::Relaxed);
        return None;
    }

    match (element, attribute) {
        ("img", "src") => filter_img_src(value, removed),
        ("a", "href") => filter_href(value, removed),
        _ => Some(Cow::Borrowed(value)),
    }
}

fn filter_img_src<'a>(value: &'a str, removed: &AtomicBool) -> Option<Cow<'a, str>> {
    let trimmed = value.trim();
    if starts_with_ci(trimmed, "cid:") {
        return Some(Cow::Borrowed(trimmed));
    }
    if starts_with_ci(trimmed, "data:")
        || starts_with_ci(trimmed, "http://")
        || starts_with_ci(trimmed, "https://")
    {
        removed.store(true, Ordering::Relaxed);
        return None;
    }
    removed.store(true, Ordering::Relaxed);
    None
}

fn filter_href<'a>(value: &'a str, removed: &AtomicBool) -> Option<Cow<'a, str>> {
    let trimmed = value.trim();
    if starts_with_ci(trimmed, "javascript:") || starts_with_ci(trimmed, "data:") {
        removed.store(true, Ordering::Relaxed);
        return None;
    }
    Some(Cow::Borrowed(trimmed))
}

fn starts_with_ci(haystack: &str, prefix: &str) -> bool {
    haystack
        .as_bytes()
        .get(..prefix.len())
        .is_some_and(|head| head.eq_ignore_ascii_case(prefix.as_bytes()))
}

fn input_had_blocked_patterns(html: &str) -> bool {
    const NEEDLES: &[&str] = &[
        "<script",
        "<iframe",
        "<object",
        "<embed",
        "<form",
        "javascript:",
        "onerror=",
        "onclick=",
        "onload=",
    ];
    NEEDLES.iter().any(|needle| contains_ci(html, needle))
}

fn contains_ci(haystack: &str, needle: &str) -> bool {
    if needle.is_empty() {
        return true;
    }
    let needle_bytes = needle.as_bytes();
    let haystack_bytes = haystack.as_bytes();
    if haystack_bytes.len() < needle_bytes.len() {
        return false;
    }
    haystack_bytes
        .windows(needle_bytes.len())
        .any(|window| window.eq_ignore_ascii_case(needle_bytes))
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
