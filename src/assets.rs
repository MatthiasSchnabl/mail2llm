//! Asset extraction and manifest output (P8).

use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use serde::Serialize;

use crate::model::{MessageFormat, NormalizedMessage};
use crate::parser_eml;
use crate::parser_msg;
use crate::scanner::MailFileKind;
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

/// Shared stem path logic for `.assets/` and `.manifest.json` sidecars.
pub fn mail_base_path(output_dir: &Path, input_root: &Path, source_mail: &Path) -> PathBuf {
    let file_name = source_mail
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("message");

    if input_root == source_mail || input_root.is_file() {
        return output_dir.join(file_name);
    }

    if let Ok(relative) = source_mail.strip_prefix(input_root) {
        if relative.as_os_str().is_empty() {
            return output_dir.join(file_name);
        }
        let mut path = output_dir.join(relative);
        path.set_extension("");
        return path;
    }

    output_dir.join(file_name)
}

/// Directory for extracted assets: `{base}.assets/`.
pub fn assets_dir_path(output_dir: &Path, input_root: &Path, source_mail: &Path) -> PathBuf {
    let base = mail_base_path(output_dir, input_root, source_mail);
    PathBuf::from(format!("{}.assets", base.display()))
}

/// JSON manifest path: `{base}.manifest.json`.
pub fn manifest_path(output_dir: &Path, input_root: &Path, source_mail: &Path) -> PathBuf {
    let base = mail_base_path(output_dir, input_root, source_mail);
    PathBuf::from(format!("{}.manifest.json", base.display()))
}

/// Relative path from `output_dir` when possible.
pub fn relative_output_path(output_dir: &Path, path: &Path) -> String {
    path.strip_prefix(output_dir)
        .map(|relative| relative.display().to_string())
        .unwrap_or_else(|_| path.display().to_string())
}

/// Extract attachment bytes and write them to `{mail}.assets/`.
pub fn write_assets(
    output_dir: &Path,
    input_root: &Path,
    source_mail: &Path,
    kind: MailFileKind,
) -> Result<Vec<WrittenAsset>> {
    let payloads = match kind {
        MailFileKind::Eml => parser_eml::list_eml_attachment_payloads(source_mail)?,
        MailFileKind::Msg => parser_msg::list_msg_attachment_payloads(source_mail)?,
    };

    if payloads.is_empty() {
        return Ok(Vec::new());
    }

    let assets_dir = assets_dir_path(output_dir, input_root, source_mail);
    if assets_dir.exists() {
        anyhow::bail!("asset directory already exists: {}", assets_dir.display());
    }
    fs::create_dir_all(&assets_dir)
        .with_context(|| format!("failed to create asset directory: {}", assets_dir.display()))?;

    let mut written = Vec::new();
    let mut used_names = std::collections::HashSet::new();
    for (index, payload) in payloads.into_iter().enumerate() {
        let filename = unique_asset_filename(&payload.metadata, index, &used_names);
        used_names.insert(filename.clone());
        let file_path = assets_dir.join(&filename);
        fs::write(&file_path, &payload.bytes)
            .with_context(|| format!("failed to write asset file: {}", file_path.display()))?;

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

/// Inputs required to build a mail manifest.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ManifestInput<'a> {
    pub message: &'a NormalizedMessage,
    pub output_dir: &'a Path,
    pub input_root: &'a Path,
    pub source_mail: &'a Path,
    pub markdown_path: Option<&'a Path>,
    pub html_path: Option<&'a Path>,
    pub assets: &'a [WrittenAsset],
    pub extra_warnings: &'a [ConversionWarning],
}

/// Build a manifest for one converted mail.
pub fn build_manifest(input: ManifestInput<'_>) -> MailManifest {
    let ManifestInput {
        message,
        output_dir,
        input_root,
        source_mail,
        markdown_path,
        html_path,
        assets,
        extra_warnings,
    } = input;
    let assets_dir = if assets.is_empty() {
        None
    } else {
        Some(relative_output_path(
            output_dir,
            &assets_dir_path(output_dir, input_root, source_mail),
        ))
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
            markdown: markdown_path.map(|path| relative_output_path(output_dir, path)),
            html: html_path.map(|path| relative_output_path(output_dir, path)),
        },
        assets_dir,
        assets: assets.to_vec(),
        warnings,
    }
}

/// Write `{mail}.manifest.json` when it does not already exist.
pub fn write_manifest_file(
    output_dir: &Path,
    input_root: &Path,
    source_mail: &Path,
    manifest: &MailManifest,
) -> Result<bool> {
    let path = manifest_path(output_dir, input_root, source_mail);
    if path.exists() {
        anyhow::bail!("manifest already exists: {}", path.display());
    }
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).with_context(|| {
            format!(
                "failed to create manifest parent directory: {}",
                parent.display()
            )
        })?;
    }
    let json = serde_json::to_string_pretty(manifest).context("failed to serialize manifest")?;
    fs::write(&path, json)
        .with_context(|| format!("failed to write manifest: {}", path.display()))?;
    Ok(true)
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

fn unique_asset_filename(
    metadata: &crate::model::Attachment,
    index: usize,
    used: &std::collections::HashSet<String>,
) -> String {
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
    let mut out = String::new();
    for ch in name.chars() {
        if matches!(ch, '/' | '\\' | ':' | '\0') {
            out.push('_');
        } else if ch.is_control() {
            continue;
        } else {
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
    use crate::model::{Attachment, MessageFormat};
    use tempfile::TempDir;

    #[test]
    fn sanitize_filename_rejects_traversal() {
        assert_eq!(sanitize_filename("../evil.pdf"), ".._evil.pdf");
        assert_eq!(sanitize_filename("doc.pdf"), "doc.pdf");
        assert!(sanitize_filename("..").is_empty());
    }

    #[test]
    fn unique_asset_filename_adds_suffix_on_collision() {
        let mut used = std::collections::HashSet::new();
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

        let output = temp.path().join("out");
        fs::create_dir_all(&output).unwrap();
        let assets = write_assets(&output, temp.path(), &mail_path, MailFileKind::Eml).unwrap();
        assert_eq!(assets.len(), 1);
        assert_eq!(assets[0].filename, "doc.pdf");
        assert!(assets[0].size > 0);

        let asset_file = assets_dir_path(&output, temp.path(), &mail_path).join("doc.pdf");
        assert!(asset_file.exists());
    }

    #[test]
    fn manifest_includes_outputs_and_warnings() {
        let temp = TempDir::new().unwrap();
        let mut msg = NormalizedMessage::new("/mails/test.eml", MessageFormat::Eml);
        msg.headers.subject = Some("Test".into());
        msg.headers.message_id = Some("<id@example.com>".into());

        let output = temp.path().join("out");
        let md_path = output.join("test.md");
        let manifest = build_manifest(ManifestInput {
            message: &msg,
            output_dir: &output,
            input_root: temp.path(),
            source_mail: temp.path().join("test.eml").as_path(),
            markdown_path: Some(&md_path),
            html_path: None,
            assets: &[],
            extra_warnings: &[],
        });

        assert_eq!(manifest.version, MANIFEST_VERSION);
        assert_eq!(manifest.subject.as_deref(), Some("Test"));
        assert_eq!(manifest.outputs.markdown.as_deref(), Some("test.md"));
        assert!(manifest.outputs.html.is_none());
    }

    #[test]
    fn write_manifest_file_is_idempotent_guarded() {
        let temp = TempDir::new().unwrap();
        let output = temp.path().join("out");
        fs::create_dir_all(&output).unwrap();
        let source = temp.path().join("mail.eml");
        fs::write(&source, b"From: a@b\nSubject: x\n\nbody\n").unwrap();

        let manifest = build_manifest(ManifestInput {
            message: &NormalizedMessage::new(&source, MessageFormat::Eml),
            output_dir: &output,
            input_root: temp.path(),
            source_mail: &source,
            markdown_path: None,
            html_path: None,
            assets: &[],
            extra_warnings: &[],
        });
        assert!(write_manifest_file(&output, temp.path(), &source, &manifest).unwrap());
        assert!(write_manifest_file(&output, temp.path(), &source, &manifest).is_err());
    }
}
