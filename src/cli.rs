//! CLI definition and entry point for future pipeline stages.

use std::path::PathBuf;

use anyhow::{bail, Result};
use clap::{Parser, ValueEnum};

use crate::parser_eml;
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

    let mut parsed_eml = 0usize;
    for file in &scan_result.files {
        if file.kind != MailFileKind::Eml {
            continue;
        }
        match parser_eml::parse_eml(&file.path) {
            Ok(message) => {
                parsed_eml += 1;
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
            }
            Err(err) => {
                eprintln!("  failed to parse {}: {err:#}", file.path.display());
            }
        }
    }

    if parsed_eml > 0 {
        println!("Parsed {parsed_eml} .eml file(s)");
    }

    Ok(())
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
