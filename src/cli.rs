//! CLI definition and entry point for future pipeline stages.

use std::path::PathBuf;

use anyhow::{bail, Context, Result};
use clap::{Parser, ValueEnum};

use std::fs;

use crate::assets;
use crate::parser_eml;
use crate::parser_msg;
use crate::render_html;
use crate::render_md;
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
}

/// Supported output formats for `--format`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum OutputFormat {
    /// Markdown only.
    Md,
    /// HTML only.
    Html,
    /// Markdown and HTML.
    Both,
}

/// Validates CLI options and scans for mail files. Conversion follows in later items.
pub fn run(cli: Cli) -> Result<()> {
    validate(&cli)?;

    let scan_result = scanner::scan(
        &cli.input,
        ScanOptions {
            recursive: cli.recursive,
        },
    );

    let eml_count = scan_result
        .files
        .iter()
        .filter(|f| f.kind == scanner::MailFileKind::Eml)
        .count();
    let msg_count = scan_result
        .files
        .iter()
        .filter(|f| f.kind == scanner::MailFileKind::Msg)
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

    let write_md = matches!(cli.format, OutputFormat::Md | OutputFormat::Both);
    let write_html = matches!(cli.format, OutputFormat::Html | OutputFormat::Both);
    if write_md || write_html {
        fs::create_dir_all(&cli.output).with_context(|| {
            format!(
                "failed to create output directory: {}",
                cli.output.display()
            )
        })?;
    }

    let mut parsed_eml = 0usize;
    let mut parsed_msg = 0usize;
    let mut rendered_md = 0usize;
    let mut rendered_html = 0usize;
    let mut written_manifests = 0usize;
    let mut written_asset_dirs = 0usize;
    for file in &scan_result.files {
        let parse_result = match file.kind {
            MailFileKind::Eml => parser_eml::parse_eml(&file.path),
            MailFileKind::Msg => parser_msg::parse_msg(&file.path),
        };

        match parse_result {
            Ok(message) => {
                match file.kind {
                    MailFileKind::Eml => parsed_eml += 1,
                    MailFileKind::Msg => parsed_msg += 1,
                }
                println!(
                    "  parsed {}: subject={:?}, bodies={}, warnings={}",
                    file.path.display(),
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

                if write_md {
                    match write_markdown_file(&cli, &file.path, &message) {
                        Ok(written) => {
                            if written {
                                rendered_md += 1;
                            }
                        }
                        Err(err) => {
                            eprintln!(
                                "  failed to write markdown for {}: {err:#}",
                                file.path.display()
                            );
                        }
                    }
                }
                if write_html {
                    match write_html_file(&cli, &file.path, &message) {
                        Ok(written) => {
                            if written {
                                rendered_html += 1;
                            }
                        }
                        Err(err) => {
                            eprintln!(
                                "  failed to write html for {}: {err:#}",
                                file.path.display()
                            );
                        }
                    }
                }

                let md_path = if write_md {
                    Some(render_md::md_output_path(
                        &cli.output,
                        &cli.input,
                        &file.path,
                    ))
                } else {
                    None
                };
                let html_path = if write_html {
                    Some(render_html::html_output_path(
                        &cli.output,
                        &cli.input,
                        &file.path,
                    ))
                } else {
                    None
                };

                let written_assets = if cli.assets {
                    match assets::write_assets(&cli.output, &cli.input, &file.path, file.kind) {
                        Ok(assets) => {
                            if !assets.is_empty() {
                                written_asset_dirs += 1;
                                println!(
                                    "  wrote {} asset(s) to {}",
                                    assets.len(),
                                    assets::assets_dir_path(&cli.output, &cli.input, &file.path,)
                                        .display()
                                );
                            }
                            assets
                        }
                        Err(err) => {
                            eprintln!(
                                "  failed to write assets for {}: {err:#}",
                                file.path.display()
                            );
                            Vec::new()
                        }
                    }
                } else {
                    Vec::new()
                };

                if cli.manifest {
                    let manifest = assets::build_manifest(assets::ManifestInput {
                        message: &message,
                        output_dir: &cli.output,
                        input_root: &cli.input,
                        source_mail: &file.path,
                        markdown_path: md_path.as_deref(),
                        html_path: html_path.as_deref(),
                        assets: &written_assets,
                        extra_warnings: &[],
                    });
                    match assets::write_manifest_file(
                        &cli.output,
                        &cli.input,
                        &file.path,
                        &manifest,
                    ) {
                        Ok(written) => {
                            if written {
                                written_manifests += 1;
                                println!(
                                    "  wrote {}",
                                    assets::manifest_path(&cli.output, &cli.input, &file.path,)
                                        .display()
                                );
                            }
                        }
                        Err(err) => {
                            eprintln!(
                                "  failed to write manifest for {}: {err:#}",
                                file.path.display()
                            );
                        }
                    }
                }
            }
            Err(err) => {
                eprintln!("  failed to parse {}: {err:#}", file.path.display());
            }
        }
    }

    if parsed_eml > 0 {
        println!("Parsed {parsed_eml} .eml file(s)");
    }
    if parsed_msg > 0 {
        println!("Parsed {parsed_msg} .msg file(s)");
    }
    if write_md && rendered_md > 0 {
        println!(
            "Wrote {rendered_md} markdown file(s) to {}",
            cli.output.display()
        );
    }
    if write_html && rendered_html > 0 {
        println!(
            "Wrote {rendered_html} html file(s) to {}",
            cli.output.display()
        );
    }
    if written_asset_dirs > 0 {
        println!("Wrote assets for {written_asset_dirs} mail file(s)");
    }
    if written_manifests > 0 {
        println!("Wrote {written_manifests} manifest file(s)");
    }

    Ok(())
}

fn write_markdown_file(
    cli: &Cli,
    source_mail: &std::path::Path,
    message: &crate::NormalizedMessage,
) -> Result<bool> {
    let out_path = render_md::md_output_path(&cli.output, &cli.input, source_mail);
    if out_path.exists() {
        eprintln!(
            "  skip markdown {}: file already exists",
            out_path.display()
        );
        return Ok(false);
    }

    if let Some(parent) = out_path.parent() {
        fs::create_dir_all(parent).with_context(|| {
            format!(
                "failed to create output parent directory: {}",
                parent.display()
            )
        })?;
    }

    let markdown = render_md::render_message(message);
    fs::write(&out_path, markdown)
        .with_context(|| format!("failed to write markdown file: {}", out_path.display()))?;
    println!("  wrote {}", out_path.display());
    Ok(true)
}

fn write_html_file(
    cli: &Cli,
    source_mail: &std::path::Path,
    message: &crate::NormalizedMessage,
) -> Result<bool> {
    let out_path = render_html::html_output_path(&cli.output, &cli.input, source_mail);
    if out_path.exists() {
        eprintln!("  skip html {}: file already exists", out_path.display());
        return Ok(false);
    }

    if let Some(parent) = out_path.parent() {
        fs::create_dir_all(parent).with_context(|| {
            format!(
                "failed to create output parent directory: {}",
                parent.display()
            )
        })?;
    }

    let html = render_html::render_message(message);
    fs::write(&out_path, html)
        .with_context(|| format!("failed to write html file: {}", out_path.display()))?;
    println!("  wrote {}", out_path.display());
    Ok(true)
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
        bail!("input path does not exist: {}", cli.input.display());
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

        let parsed = Cli::try_parse_from([
            "mail2llm",
            "--input",
            dir.to_str().unwrap(),
            "--output",
            "/tmp/out",
            "--format",
            "html",
        ])
        .unwrap();
        assert_eq!(parsed.format, OutputFormat::Html);

        let parsed = Cli::try_parse_from([
            "mail2llm",
            "--input",
            dir.to_str().unwrap(),
            "--output",
            "/tmp/out",
            "--format",
            "both",
        ])
        .unwrap();
        assert_eq!(parsed.format, OutputFormat::Both);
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
        };
        let err = run(cli).unwrap_err();
        assert!(err.to_string().contains("input path does not exist"));
    }

    fn tempfile_input() -> PathBuf {
        let dir = std::env::temp_dir().join("mail2llm-cli-test");
        fs::create_dir_all(&dir).unwrap();
        dir
    }
}
