//! Asset extraction and manifest output (P8).

use std::collections::HashSet;
use std::fs;
use std::path::Path;

use serde::Serialize;

use crate::error::{Mail2llmError, Result};
use crate::io_util::write_file;
use crate::model::{Attachment, AttachmentPayload, MessageFormat, NormalizedMessage};
use crate::model_document::NormalizedDocument;
use crate::overwrite::{prepare_asset_directory, write_output_file, OverwriteMode};
use crate::paths::{self, MailOutputPaths};
use crate::warnings::{ConversionWarning, WarningSeverity};

const MANIFEST_VERSION: u8 = 1;

/// One extracted file written under a mail's `.assets/` directory.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct WrittenAsset {
    pub filename: String,
    pub relative_path: String,
    pub mime_type: Option<String>,
    pub content_id: Option<String>,
    pub inline: bool,
    pub size: u64,
}

/// JSON manifest describing conversion outputs for one mail.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct MailManifest {
    pub version: u8,
    pub source_path: String,
    pub source_format: String,
    pub subject: Option<String>,
    pub message_id: Option<String>,
    pub outputs: ManifestOutputs,
    pub assets_dir: Option<String>,
    pub assets: Vec<WrittenAsset>,
    pub warnings: Vec<ManifestWarning>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ManifestOutputs {
    pub markdown: Option<String>,
    pub html: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ManifestWarning {
    pub code: String,
    pub severity: String,
    pub message: String,
}

/// Inputs required to build a mail manifest.
#[derive(Debug, Clone, Copy)]
pub struct ManifestInput<'a> {
    pub message: &'a NormalizedMessage,
    pub output_dir: &'a Path,
    pub paths: &'a MailOutputPaths,
    pub markdown_written: bool,
    pub html_written: bool,
    pub assets: &'a [WrittenAsset],
    pub extra_warnings: &'a [ConversionWarning],
}

/// Inputs required to build a PDF document manifest.
#[derive(Debug, Clone, Copy)]
pub struct DocumentManifestInput<'a> {
    pub document: &'a NormalizedDocument,
    pub output_dir: &'a Path,
    pub paths: &'a MailOutputPaths,
    pub markdown_written: bool,
    pub html_written: bool,
}

pub use paths::MailOutputPaths as OutputPaths;

/// Relative path from `output_dir` when possible.
pub fn relative_output_path(output_dir: &Path, path: &Path) -> String {
    paths::relative_output_path(output_dir, path)
}

/// Extract pre-loaded attachment payloads to `{mail}.assets/`.
pub fn write_asset_payloads(
    paths: &MailOutputPaths,
    payloads: &[AttachmentPayload],
    overwrite: OverwriteMode,
) -> Result<Vec<WrittenAsset>> {
    if payloads.is_empty() {
        return Ok(Vec::new());
    }

    let assets_dir = paths.assets_dir();
    if assets_dir.exists() {
        match overwrite {
            OverwriteMode::Skip => return Ok(Vec::new()),
            OverwriteMode::Fail => {
                return Err(Mail2llmError::OutputExists { path: assets_dir });
            }
            OverwriteMode::Replace => {
                prepare_asset_directory(&assets_dir, overwrite)?;
            }
        }
    }

    fs::create_dir_all(&assets_dir).map_err(|source| Mail2llmError::CreateDir {
        path: assets_dir.clone(),
        source,
    })?;
    let mut written = Vec::with_capacity(payloads.len());
    let mut used_names = HashSet::with_capacity(payloads.len());

    for (index, payload) in payloads.iter().enumerate() {
        let filename = unique_asset_filename(&payload.metadata, index, &used_names);
        used_names.insert(filename.clone());
        let file_path = assets_dir.join(&filename);
        write_file(&file_path, &payload.bytes)?;

        written.push(WrittenAsset {
            filename: filename.clone(),
            relative_path: filename,
            mime_type: payload.metadata.mime_type.clone(),
            content_id: payload.metadata.content_id.clone(),
            inline: payload.metadata.is_inline,
            size: payload.bytes.len() as u64,
        });
    }

    Ok(written)
}

/// Build a manifest for one converted mail.
pub fn build_manifest(input: ManifestInput<'_>) -> MailManifest {
    let ManifestInput {
        message,
        output_dir,
        paths,
        markdown_written,
        html_written,
        assets,
        extra_warnings,
    } = input;

    let assets_dir = if assets.is_empty() {
        None
    } else {
        Some(relative_output_path(output_dir, &paths.assets_dir()))
    };

    let mut warnings: Vec<ManifestWarning> = message
        .warnings
        .iter()
        .chain(extra_warnings.iter())
        .map(manifest_warning)
        .collect();
    warnings.sort_by(|a, b| {
        (a.code.as_str(), a.message.as_str()).cmp(&(b.code.as_str(), b.message.as_str()))
    });
    warnings.dedup_by(|a, b| a.code == b.code && a.message == b.message);

    MailManifest {
        version: MANIFEST_VERSION,
        source_path: message.source_path.display().to_string(),
        source_format: format_source_format(message.source_format),
        subject: message.subject().map(str::to_owned),
        message_id: message.message_id().map(str::to_owned),
        outputs: ManifestOutputs {
            markdown: markdown_written.then(|| relative_output_path(output_dir, &paths.markdown())),
            html: html_written.then(|| relative_output_path(output_dir, &paths.html())),
        },
        assets_dir,
        assets: assets.to_vec(),
        warnings,
    }
}

/// Build a manifest for one converted PDF document.
pub fn build_document_manifest(input: DocumentManifestInput<'_>) -> MailManifest {
    let DocumentManifestInput {
        document,
        output_dir,
        paths,
        markdown_written,
        html_written,
    } = input;

    let mut warnings: Vec<ManifestWarning> = document
        .warnings
        .iter()
        .map(manifest_warning)
        .collect();
    warnings.sort_by(|a, b| {
        (a.code.as_str(), a.message.as_str()).cmp(&(b.code.as_str(), b.message.as_str()))
    });
    warnings.dedup_by(|a, b| a.code == b.code && a.message == b.message);

    MailManifest {
        version: MANIFEST_VERSION,
        source_path: document.source_path.display().to_string(),
        source_format: "pdf".to_owned(),
        subject: document.title.clone(),
        message_id: None,
        outputs: ManifestOutputs {
            markdown: markdown_written.then(|| relative_output_path(output_dir, &paths.markdown())),
            html: html_written.then(|| relative_output_path(output_dir, &paths.html())),
        },
        assets_dir: None,
        assets: Vec::new(),
        warnings,
    }
}

/// Write `{mail}.manifest.json` according to `overwrite`.
pub fn write_manifest_file(
    paths: &MailOutputPaths,
    manifest: &MailManifest,
    overwrite: OverwriteMode,
) -> Result<bool> {
    let path = paths.manifest();
    let json = serde_json::to_string_pretty(manifest)?;
    Ok(write_output_file(&path, json.as_bytes(), overwrite)?.was_written())
}

fn manifest_warning(warning: &ConversionWarning) -> ManifestWarning {
    ManifestWarning {
        code: warning.code.as_str().to_owned(),
        severity: match warning.severity {
            WarningSeverity::Info => "info",
            WarningSeverity::Warning => "warning",
            WarningSeverity::Error => "error",
        }
        .to_owned(),
        message: warning.message.clone(),
    }
}

fn format_source_format(format: MessageFormat) -> String {
    match format {
        MessageFormat::Eml => "eml",
        MessageFormat::Msg => "msg",
    }
    .to_owned()
}

fn unique_asset_filename(metadata: &Attachment, index: usize, used: &HashSet<String>) -> String {
    let preferred = metadata
        .filename
        .as_deref()
        .map(sanitize_filename)
        .filter(|name| !name.is_empty());

    if let Some(name) = preferred {
        if !used.contains(&name) {
            return name;
        }
        let stem = Path::new(&name)
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("attachment");
        let ext = Path::new(&name)
            .extension()
            .and_then(|s| s.to_str())
            .map(|ext| format!(".{ext}"))
            .unwrap_or_default();
        for suffix in 1..=999 {
            let candidate = format!("{stem}-{suffix}{ext}");
            if !used.contains(&candidate) {
                return candidate;
            }
        }
    }

    if let Some(content_id) = &metadata.content_id {
        let cid_name = sanitize_filename(content_id);
        if !cid_name.is_empty() && !used.contains(&cid_name) {
            return cid_name;
        }
    }

    let fallback = format!("attachment-{index:03}");
    if !used.contains(&fallback) {
        return fallback;
    }
    format!("attachment-{index:03}-extra")
}

fn sanitize_filename(name: &str) -> String {
    let mut out = String::with_capacity(name.len());
    for ch in name.chars() {
        if matches!(ch, '/' | '\\' | ':' | '\0') {
            out.push('_');
        } else if !ch.is_control() {
            out.push(ch);
        }
    }
    let trimmed = out.trim();
    if trimmed.is_empty() || trimmed == "." || trimmed == ".." {
        return String::new();
    }
    trimmed.to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::MessageFormat;
    use crate::parser_eml::parse_eml_parsed;
    use tempfile::TempDir;

    #[test]
    fn sanitize_filename_rejects_traversal() {
        assert_eq!(sanitize_filename("../evil.pdf"), ".._evil.pdf");
        assert_eq!(sanitize_filename("doc.pdf"), "doc.pdf");
        assert!(sanitize_filename("..").is_empty());
    }

    #[test]
    fn unique_asset_filename_adds_suffix_on_collision() {
        let mut used = HashSet::new();
        used.insert("doc.pdf".into());
        let name = unique_asset_filename(
            &Attachment {
                filename: Some("doc.pdf".into()),
                mime_type: None,
                size: None,
                content_id: None,
                is_inline: false,
            },
            1,
            &used,
        );
        assert_eq!(name, "doc-1.pdf");
    }

    #[test]
    fn extracts_eml_attachment_bytes_to_assets_dir() {
        let temp = TempDir::new().unwrap();
        let mail_path = temp.path().join("with-attach.eml");
        std::fs::write(
            &mail_path,
            "\
From: sender@example.com
Subject: With attachment
MIME-Version: 1.0
Content-Type: multipart/mixed; boundary=\"mix\"

--mix
Content-Type: text/plain; charset=utf-8

Hello
--mix
Content-Type: application/pdf; name=\"doc.pdf\"
Content-Disposition: attachment; filename=\"doc.pdf\"
Content-Transfer-Encoding: base64

JVBERi0x
--mix--
",
        )
        .unwrap();

        let parsed = parse_eml_parsed(&mail_path).unwrap();
        let output = temp.path().join("out");
        let paths = MailOutputPaths::new(&output, temp.path(), &mail_path);
        let assets =
            write_asset_payloads(&paths, &parsed.attachment_payloads, OverwriteMode::Fail).unwrap();
        assert_eq!(assets.len(), 1);
        assert_eq!(assets[0].filename, "doc.pdf");
        assert!(assets[0].size > 0);
        assert!(paths.assets_dir().join("doc.pdf").exists());
    }

    #[test]
    fn manifest_includes_outputs_and_warnings() {
        let temp = TempDir::new().unwrap();
        let mut msg = NormalizedMessage::new("/mails/test.eml", MessageFormat::Eml);
        msg.headers.subject = Some("Test".into());
        msg.headers.message_id = Some("<id@example.com>".into());

        let output = temp.path().join("out");
        let source = temp.path().join("test.eml");
        let paths = MailOutputPaths::new(&output, temp.path(), &source);
        let manifest = build_manifest(ManifestInput {
            message: &msg,
            output_dir: &output,
            paths: &paths,
            markdown_written: true,
            html_written: false,
            assets: &[],
            extra_warnings: &[],
        });

        assert_eq!(manifest.version, MANIFEST_VERSION);
        assert_eq!(manifest.subject.as_deref(), Some("Test"));
        assert!(manifest.outputs.markdown.is_some());
        assert!(manifest.outputs.html.is_none());
    }

    #[test]
    fn write_manifest_file_is_idempotent_guarded() {
        let temp = TempDir::new().unwrap();
        let output = temp.path().join("out");
        let source = temp.path().join("mail.eml");
        std::fs::write(&source, b"From: a@b\nSubject: x\n\nbody\n").unwrap();
        let paths = MailOutputPaths::new(&output, temp.path(), &source);

        let manifest = build_manifest(ManifestInput {
            message: &NormalizedMessage::new(&source, MessageFormat::Eml),
            output_dir: &output,
            paths: &paths,
            markdown_written: false,
            html_written: false,
            assets: &[],
            extra_warnings: &[],
        });
        assert!(write_manifest_file(&paths, &manifest, OverwriteMode::Fail).unwrap());
        assert!(write_manifest_file(&paths, &manifest, OverwriteMode::Fail).is_err());
    }
}
