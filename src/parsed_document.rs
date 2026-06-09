//! Single-pass PDF loading for the conversion pipeline.

use std::path::{Path, PathBuf};

use crate::error::Result;
use crate::model_document::NormalizedDocument;
use crate::parser_pdf;
use crate::scanner::MailFileKind;

/// A PDF file parsed exactly once.
#[derive(Debug, Clone)]
pub struct ParsedDocument {
    pub source_path: PathBuf,
    pub kind: MailFileKind,
    pub document: NormalizedDocument,
}

impl ParsedDocument {
    pub fn load(path: impl AsRef<Path>) -> Result<Self> {
        let path = path.as_ref().to_path_buf();
        let document = parser_pdf::parse_pdf(&path)?;
        Ok(Self {
            source_path: path,
            kind: MailFileKind::Pdf,
            document,
        })
    }
}
