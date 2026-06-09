//! Format-neutral normalized document model (PDF spike).

use std::path::PathBuf;

use crate::warnings::ConversionWarning;

/// Source container format of a normalized document.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DocumentFormat {
    Pdf,
}

/// A parsed document ready for rendering (PDF spike).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NormalizedDocument {
    pub source_path: PathBuf,
    pub source_format: DocumentFormat,
    pub title: Option<String>,
    pub author: Option<String>,
    pub created: Option<String>,
    pub page_count: Option<u32>,
    pub body_markdown: String,
    pub warnings: Vec<ConversionWarning>,
}

impl NormalizedDocument {
    pub fn display_title(&self) -> &str {
        self.title
            .as_deref()
            .filter(|s| !s.is_empty())
            .unwrap_or("(no title)")
    }
}
