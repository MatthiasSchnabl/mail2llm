//! Single-pass mail loading: parse once, retain attachment payloads for extraction.

use std::path::{Path, PathBuf};

use crate::error::Result;
use crate::io_util::read_file;
use crate::model::{AttachmentPayload, NormalizedMessage};
use crate::parser_eml;
use crate::parser_msg;
use crate::scanner::MailFileKind;

/// A mail file read and parsed exactly once.
#[derive(Debug, Clone)]
pub struct ParsedMail {
    pub source_path: PathBuf,
    pub kind: MailFileKind,
    pub message: NormalizedMessage,
    pub attachment_payloads: Vec<AttachmentPayload>,
}

impl ParsedMail {
    /// Loads and parses a mail file from disk.
    pub fn load(path: impl AsRef<Path>, kind: MailFileKind) -> Result<Self> {
        let path = path.as_ref().to_path_buf();
        let bytes = read_file(&path)?;
        Self::from_bytes(path, kind, bytes)
    }

    /// Parses in-memory bytes (tests and advanced callers).
    pub fn from_bytes(path: PathBuf, kind: MailFileKind, bytes: Vec<u8>) -> Result<Self> {
        match kind {
            MailFileKind::Eml => parser_eml::parse_eml_bytes(&path, &bytes).map(|parsed| Self {
                source_path: path,
                kind,
                message: parsed.message,
                attachment_payloads: parsed.attachment_payloads,
            }),
            MailFileKind::Msg => parser_msg::parse_msg_bytes(&path, &bytes).map(|parsed| Self {
                source_path: path,
                kind,
                message: parsed.message,
                attachment_payloads: parsed.attachment_payloads,
            }),
            MailFileKind::Pdf => Err(crate::error::Mail2llmError::PdfParseFailed {
                path,
                detail: "use ParsedDocument::load for PDF files".into(),
            }),
        }
    }
}

/// Backward-compatible access to the normalized message only.
pub fn parse_mail(path: impl AsRef<Path>, kind: MailFileKind) -> Result<NormalizedMessage> {
    Ok(ParsedMail::load(path, kind)?.message)
}
