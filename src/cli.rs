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
use crate::warnings::WarningSeverity;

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
pub enum OutputFormat {
    Md,
    Html,
    Both,
}

#[derive(Debug, Default)]
struct RunSummary {
    parsed_eml: usize,
    parsed_msg: usize,
    rendered_md: usize,
    rendered_html: usize,
    written_manifests: usize,
    written_asset_dirs: usize,
    parse_failures: usize,
    output_failures: usize,
}

impl RunSummary {
    fn had_failures(&self) -> bool {
        self.parse_failures > 0 || self.output_failures > 0
    }
}

/// Validates CLI options, scans input, and converts each mail file.
pub fn run(cli: Cli) -> Result<()> {
    validate(&cli)?;

    let scan_result = scanner::scan(
        &cli.input,
        ScanOptions {
            recursive: cli.recursive,
        },
    );

    print_scan_summary(&scan_result);

    let write_md = matches!(cli.format, OutputFormat::Md | OutputFormat::Both);
    let write_html = matches!(cli.format, OutputFormat::Html | OutputFormat::Both);

    if write_md || write_html {
        fs::create_dir_all(&cli.output).map_err(|source| Mail2llmError::CreateDir {
            path: cli.output.clone(),
            source,
        })?;
    }

    let mut summary = RunSummary::default();

    for file in &scan_result.files {
        match ParsedMail::load(&file.path, file.kind) {
            Ok(parsed) => {
                if process_mail(&cli, &parsed, write_md, write_html, &mut summary).is_err() {
                    summary.output_failures += 1;
                }
            }
            Err(err) => {
                eprintln!("  failed to load {}: {err}", file.path.display());
                summary.parse_failures += 1;
            }
        }
    }

    print_run_summary(&cli, write_md, write_html, &summary);

    if summary.had_failures() {
        return Err(Mail2llmError::RunHadFailures {
            parse_failures: summary.parse_failures,
            output_failures: summary.output_failures,
        });
    }

    Ok(())
}

fn process_mail(
    cli: &Cli,
    parsed: &ParsedMail,
    write_md: bool,
    write_html: bool,
    summary: &mut RunSummary,
) -> Result<()> {
    match parsed.kind {
        MailFileKind::Eml => summary.parsed_eml += 1,
        MailFileKind::Msg => summary.parsed_msg += 1,
    }

    let message = &parsed.message;
    println!(
        "  parsed {}: subject={:?}, bodies={}, warnings={}",
        parsed.source_path.display(),
        message.subject(),
        message.bodies.len(),
        message.warnings.len()
    );
    for warning in &message.warnings {
        eprintln!(
            "    [{}] {}: {}",
            severity_label(warning.severity),
            warning.code.as_str(),
            warning.message
        );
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
                    println!(
                        "  wrote {} asset(s) to {}",
                        assets.len(),
                        paths.assets_dir().display()
                    );
                } else if paths.assets_dir().exists() && cli.overwrite == OverwriteMode::Skip {
                    eprintln!(
                        "  skip assets {}: directory already exists",
                        paths.assets_dir().display()
                    );
                }
                assets
            }
            Err(err) => {
                eprintln!(
                    "  failed to write assets for {}: {err}",
                    parsed.source_path.display()
                );
                return Err(err);
            }
        }
    } else {
        Vec::new()
    };

    let image_refs = build_image_ref_map(&paths.markdown(), &paths, &written_assets);

    let md_written = if write_md {
        let md = render_md::render_message_with_options(
            message,
            &MarkdownRenderOptions {
                image_refs: &image_refs,
            },
        );
        write_rendered_file(&paths.markdown(), &md, cli.overwrite)?
    } else {
        false
    };
    if md_written {
        summary.rendered_md += 1;
        println!("  wrote {}", paths.markdown().display());
    }

    let html_written = if write_html {
        write_rendered_file(
            &paths.html(),
            &render_html::render_message(message),
            cli.overwrite,
        )?
    } else {
        false
    };
    if html_written {
        summary.rendered_html += 1;
        println!("  wrote {}", paths.html().display());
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
        if let Err(err) = assets::write_manifest_file(&paths, &manifest, cli.overwrite) {
            eprintln!(
                "  failed to write manifest for {}: {err}",
                parsed.source_path.display()
            );
            return Err(err);
        }
        summary.written_manifests += 1;
        println!("  wrote {}", paths.manifest().display());
    }

    Ok(())
}

fn write_rendered_file(path: &Path, contents: &str, mode: OverwriteMode) -> Result<bool> {
    match write_output_file(path, contents.as_bytes(), mode)? {
        WriteOutcome::Skipped => {
            eprintln!("  skip {}: file already exists", path.display());
            Ok(false)
        }
        WriteOutcome::Created | WriteOutcome::Replaced => Ok(true),
    }
}

fn print_scan_summary(scan_result: &scanner::ScanResult) {
    let eml_count = scan_result
        .files
        .iter()
        .filter(|f| f.kind == MailFileKind::Eml)
        .count();
    let msg_count = scan_result
        .files
        .iter()
        .filter(|f| f.kind == MailFileKind::Msg)
        .count();

    println!(
        "Found {} mail file(s) ({} .eml, {} .msg)",
        scan_result.files.len(),
        eml_count,
        msg_count
    );

    if !scan_result.warnings.is_empty() {
        eprintln!("{} scan warning(s):", scan_result.warnings.len());
        for warning in &scan_result.warnings {
            eprintln!("  {}: {}", warning.path.display(), warning.message);
        }
    }
}

fn print_run_summary(cli: &Cli, write_md: bool, write_html: bool, summary: &RunSummary) {
    if summary.parsed_eml > 0 {
        println!("Parsed {} .eml file(s)", summary.parsed_eml);
    }
    if summary.parsed_msg > 0 {
        println!("Parsed {} .msg file(s)", summary.parsed_msg);
    }
    if write_md && summary.rendered_md > 0 {
        println!(
            "Wrote {} markdown file(s) to {}",
            summary.rendered_md,
            cli.output.display()
        );
    }
    if write_html && summary.rendered_html > 0 {
        println!(
            "Wrote {} html file(s) to {}",
            summary.rendered_html,
            cli.output.display()
        );
    }
    if summary.written_asset_dirs > 0 {
        println!(
            "Wrote assets for {} mail file(s)",
            summary.written_asset_dirs
        );
    }
    if summary.written_manifests > 0 {
        println!("Wrote {} manifest file(s)", summary.written_manifests);
    }
}

fn severity_label(severity: WarningSeverity) -> &'static str {
    match severity {
        WarningSeverity::Info => "info",
        WarningSeverity::Warning => "warning",
        WarningSeverity::Error => "error",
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
