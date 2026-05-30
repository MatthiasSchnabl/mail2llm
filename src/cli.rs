//! CLI definition and conversion pipeline orchestration.

use std::fs;
use std::path::{Path, PathBuf};

use clap::{Parser, ValueEnum};

use crate::assets::{self, ManifestInput};
use crate::error::{Mail2llmError, Result};
use crate::overwrite::{write_output_file, OverwriteMode, WriteOutcome};
use crate::parsed_mail::ParsedMail;
use crate::paths::MailOutputPaths;
use crate::render_context::build_image_ref_map;
use crate::render_html;
use crate::render_md::{self, MarkdownRenderOptions};
use crate::scanner::{self, MailFileKind, ScanOptions};
use crate::ui::{RunSummaryView, Ui};

/// Convert `.eml` and `.msg` mail files to Markdown and/or HTML.
#[derive(Debug, Parser, Clone, PartialEq, Eq)]
#[command(name = "mail2llm", version, about)]
pub struct Cli {
    /// Input file or directory.
    #[arg(long)]
    pub input: PathBuf,

    /// Output directory.
    #[arg(long)]
    pub output: PathBuf,

    /// Output format: `md`, `html`, or `both`.
    #[arg(long, value_enum)]
    pub format: OutputFormat,

    /// Recursively scan input directories.
    #[arg(long, default_value_t = false)]
    pub recursive: bool,

    /// Write a JSON manifest per converted mail.
    #[arg(long, default_value_t = false)]
    pub manifest: bool,

    /// Extract attachments and inline assets to sidecar directories.
    #[arg(long, default_value_t = false)]
    pub assets: bool,

    /// When an output file or asset directory already exists: skip, fail, or replace.
    #[arg(long, value_enum, default_value_t = OverwriteMode::Skip)]
    pub overwrite: OverwriteMode,
}

/// Supported output formats for `--format`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
#[value(rename_all = "lower")]
pub enum OutputFormat {
    Md,
    Html,
    Both,
}

/// Validates CLI options, scans input, and converts each mail file.
pub fn run(cli: Cli) -> Result<()> {
    let ui = Ui::new();
    ui.print_banner();
    validate(&cli)?;
    ui.print_run_config(&cli);

    let scan_result = scanner::scan(
        &cli.input,
        ScanOptions {
            recursive: cli.recursive,
        },
    );

    ui.print_scan_summary(&scan_result);

    let write_md = matches!(cli.format, OutputFormat::Md | OutputFormat::Both);
    let write_html = matches!(cli.format, OutputFormat::Html | OutputFormat::Both);

    if write_md || write_html {
        fs::create_dir_all(&cli.output).map_err(|source| Mail2llmError::CreateDir {
            path: cli.output.clone(),
            source,
        })?;
    }

    let mut summary = RunSummaryView::default();

    for (index, file) in scan_result.files.iter().enumerate() {
        if index == 0 {
            ui.begin_convert_section();
        }
        match ParsedMail::load(&file.path, file.kind) {
            Ok(parsed) => {
                if process_mail(&ui, &cli, &parsed, write_md, write_html, &mut summary).is_err() {
                    summary.output_failures += 1;
                }
            }
            Err(err) => {
                ui.parse_failed(&file.path, err);
                summary.parse_failures += 1;
            }
        }
    }

    ui.print_run_summary(&cli, write_md, write_html, &summary);

    if summary.had_failures() {
        return Err(Mail2llmError::RunHadFailures {
            parse_failures: summary.parse_failures,
            output_failures: summary.output_failures,
        });
    }

    Ok(())
}

fn process_mail(
    ui: &Ui,
    cli: &Cli,
    parsed: &ParsedMail,
    write_md: bool,
    write_html: bool,
    summary: &mut RunSummaryView,
) -> Result<()> {
    match parsed.kind {
        MailFileKind::Eml => summary.parsed_eml += 1,
        MailFileKind::Msg => summary.parsed_msg += 1,
    }

    let message = &parsed.message;
    ui.begin_mail(
        &parsed.source_path,
        parsed.kind,
        message.subject(),
        message.bodies.len(),
        message.warnings.len(),
    );
    for warning in &message.warnings {
        ui.mail_warning(warning.severity, warning.code.as_str(), &warning.message);
    }

    let paths = MailOutputPaths::new(&cli.output, &cli.input, &parsed.source_path);

    let written_assets = if cli.assets {
        match assets::write_asset_payloads(
            &paths,
            &parsed.attachment_payloads,
            cli.overwrite,
        ) {
            Ok(assets) => {
                if !assets.is_empty() {
                    summary.written_asset_dirs += 1;
                    ui.wrote(
                        &format!("assets ({})", assets.len()),
                        &paths.assets_dir(),
                    );
                } else if paths.assets_dir().exists() && cli.overwrite == OverwriteMode::Skip {
                    ui.skipped(
                        "assets",
                        &paths.assets_dir(),
                        "directory already exists",
                    );
                }
                assets
            }
            Err(err) => {
                ui.failed("assets", &parsed.source_path, &err);
                return Err(err);
            }
        }
    } else {
        Vec::new()
    };

    let image_refs = build_image_ref_map(&paths.markdown(), &paths, &written_assets);

    let mut md_written = false;
    let mut html_written = false;

    if write_md {
        let md = render_md::render_message_with_options(
            message,
            &MarkdownRenderOptions {
                image_refs: &image_refs,
            },
        );
        if write_rendered_file(ui, "markdown", &paths.markdown(), &md, cli.overwrite)? {
            summary.rendered_md += 1;
            md_written = true;
        }
    }

    if write_html
        && write_rendered_file(
            ui,
            "html",
            &paths.html(),
            &render_html::render_message(message),
            cli.overwrite,
        )?
    {
        summary.rendered_html += 1;
        html_written = true;
    }

    if cli.manifest {
        let manifest = assets::build_manifest(ManifestInput {
            message,
            output_dir: &cli.output,
            paths: &paths,
            markdown_written: md_written,
            html_written,
            assets: &written_assets,
            extra_warnings: &[],
        });
        match assets::write_manifest_file(&paths, &manifest, cli.overwrite) {
            Ok(written) => {
                if written {
                    summary.written_manifests += 1;
                    ui.wrote("manifest", &paths.manifest());
                } else {
                    ui.skipped("manifest", &paths.manifest(), "already exists");
                }
            }
            Err(err) => {
                ui.failed("manifest", &paths.manifest(), &err);
                return Err(err);
            }
        }
    }

    ui.mail_done();
    Ok(())
}

fn write_rendered_file(
    ui: &Ui,
    kind: &str,
    path: &Path,
    contents: &str,
    mode: OverwriteMode,
) -> Result<bool> {
    match write_output_file(path, contents.as_bytes(), mode)? {
        WriteOutcome::Skipped => {
            ui.skipped(kind, path, "already exists");
            Ok(false)
        }
        WriteOutcome::Created => {
            ui.wrote(kind, path);
            Ok(true)
        }
        WriteOutcome::Replaced => {
            ui.replaced(kind, path);
            Ok(true)
        }
    }
}

fn validate(cli: &Cli) -> Result<()> {
    if !cli.input.exists() {
        return Err(Mail2llmError::InputNotFound {
            path: cli.input.clone(),
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::CommandFactory;
    use std::fs;

    #[test]
    fn cli_has_stable_help() {
        Cli::command().debug_assert();
    }

    #[test]
    fn format_accepts_md_html_both() {
        let dir = tempfile_input();
        let parsed = Cli::try_parse_from([
            "mail2llm",
            "--input",
            dir.to_str().unwrap(),
            "--output",
            "/tmp/out",
            "--format",
            "md",
        ])
        .unwrap();
        assert_eq!(parsed.format, OutputFormat::Md);
    }

    #[test]
    fn format_rejects_unknown_value() {
        let dir = tempfile_input();
        let err = Cli::try_parse_from([
            "mail2llm",
            "--input",
            dir.to_str().unwrap(),
            "--output",
            "/tmp/out",
            "--format",
            "pdf",
        ])
        .unwrap_err();
        assert!(err.to_string().contains("pdf"));
    }

    #[test]
    fn overwrite_flag_parses() {
        let dir = tempfile_input();
        let parsed = Cli::try_parse_from([
            "mail2llm",
            "--input",
            dir.to_str().unwrap(),
            "--output",
            "/tmp/out",
            "--format",
            "md",
            "--overwrite",
            "replace",
        ])
        .unwrap();
        assert_eq!(parsed.overwrite, OverwriteMode::Replace);
    }

    #[test]
    fn all_flags_parse() {
        let dir = tempfile_input();
        let parsed = Cli::try_parse_from([
            "mail2llm",
            "--input",
            dir.to_str().unwrap(),
            "--output",
            "/tmp/out",
            "--format",
            "both",
            "--recursive",
            "--manifest",
            "--assets",
        ])
        .unwrap();
        assert!(parsed.recursive);
        assert!(parsed.manifest);
        assert!(parsed.assets);
    }

    #[test]
    fn run_fails_when_input_missing() {
        let cli = Cli {
            input: PathBuf::from("/nonexistent/mail2llm-test-input"),
            output: PathBuf::from("/tmp/out"),
            format: OutputFormat::Md,
            recursive: false,
            manifest: false,
            assets: false,
            overwrite: OverwriteMode::Skip,
        };
        let err = run(cli).unwrap_err();
        assert!(matches!(err, Mail2llmError::InputNotFound { .. }));
    }

    fn tempfile_input() -> PathBuf {
        let dir = std::env::temp_dir().join("mail2llm-cli-test");
        fs::create_dir_all(&dir).unwrap();
        dir
    }
}
