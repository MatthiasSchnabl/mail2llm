//! Conversion warnings produced by parsers and renderers (distinct from scanner warnings).

/// Stable machine-readable warning codes for conversion issues.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum WarningCode {
    MissingBody,
    UnsupportedCharset,
    RtfFallbackFailed,
    UnsafeHtmlRemoved,
    AttachmentSkipped,
    InlineResourceUnresolved,
    PdfScannedNoText,
    PdfEncryptedUnreadable,
    PdfPartialExtraction,
    PdfParserError,
}

impl WarningCode {
    /// Stable string identifier for logs, manifests, and tests.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::MissingBody => "missing_body",
            Self::UnsupportedCharset => "unsupported_charset",
            Self::RtfFallbackFailed => "rtf_fallback_failed",
            Self::UnsafeHtmlRemoved => "unsafe_html_removed",
            Self::AttachmentSkipped => "attachment_skipped",
            Self::InlineResourceUnresolved => "inline_resource_unresolved",
            Self::PdfScannedNoText => "pdf_scanned_no_text",
            Self::PdfEncryptedUnreadable => "pdf_encrypted_unreadable",
            Self::PdfPartialExtraction => "pdf_partial_extraction",
            Self::PdfParserError => "pdf_parser_error",
        }
    }
}

/// How severely a conversion issue affects output quality.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum WarningSeverity {
    Info,
    Warning,
    Error,
}

/// A non-fatal issue encountered while parsing or rendering a mail file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConversionWarning {
    pub code: WarningCode,
    pub message: String,
    pub severity: WarningSeverity,
}

impl ConversionWarning {
    pub fn new(code: WarningCode, message: impl Into<String>, severity: WarningSeverity) -> Self {
        Self {
            code,
            message: message.into(),
            severity,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn conversion_warning_has_code_and_severity() {
        let warning = ConversionWarning::new(
            WarningCode::MissingBody,
            "no usable body part found",
            WarningSeverity::Error,
        );
        assert_eq!(warning.code, WarningCode::MissingBody);
        assert_eq!(warning.code.as_str(), "missing_body");
        assert_eq!(warning.severity, WarningSeverity::Error);
        assert!(warning.message.contains("body"));
    }

    #[test]
    fn warning_codes_are_stable_strings() {
        assert_eq!(
            WarningCode::UnsafeHtmlRemoved.as_str(),
            "unsafe_html_removed"
        );
    }
}
