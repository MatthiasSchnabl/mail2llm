//! Typed errors for mail2llm operations.

use std::path::PathBuf;

use thiserror::Error;

/// Top-level error type for library operations.
#[derive(Debug, Error)]
pub enum Mail2llmError {
    #[error("input path does not exist: {}", path.display())]
    InputNotFound { path: PathBuf },

    #[error("failed to read {}: {source}", path.display())]
    Read {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },

    #[error("failed to write {}: {source}", path.display())]
    Write {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },

    #[error("failed to create directory {}: {source}", path.display())]
    CreateDir {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },

    #[error("failed to parse .eml: {}", path.display())]
    ParseEml { path: PathBuf },

    #[error("failed to parse .msg at {}: {detail}", path.display())]
    ParseMsg { path: PathBuf, detail: String },

    #[error("failed to parse PDF at {}: {detail}", path.display())]
    PdfParseFailed { path: PathBuf, detail: String },

    #[error("output already exists: {}", path.display())]
    OutputExists { path: PathBuf },

    #[error("attachment {filename} exceeds size limit ({size} bytes, max {max} bytes)")]
    AttachmentTooLarge {
        filename: String,
        size: u64,
        max: u64,
    },

    #[error("failed to serialize manifest: {0}")]
    SerializeManifest(#[from] serde_json::Error),

    #[error(
        "conversion finished with {parse_failures} parse error(s) and {output_failures} output error(s)"
    )]
    RunHadFailures {
        parse_failures: usize,
        output_failures: usize,
    },

    #[error("abgebrochen")]
    Cancelled,

    #[error("keine Mail-Dateien unter {}", path.display())]
    InteractiveNoFiles { path: PathBuf },

    #[error("erforderliches Argument fehlt: {flag}")]
    MissingCliArgument { flag: String },

    #[error("{context}: {source}")]
    Io {
        context: String,
        #[source]
        source: std::io::Error,
    },
}

pub type Result<T> = std::result::Result<T, Mail2llmError>;

impl Mail2llmError {
    /// Stable category for logging and exit-code decisions.
    pub fn is_recoverable_per_file(&self) -> bool {
        !matches!(self, Self::InputNotFound { .. } | Self::CreateDir { .. })
    }
}
