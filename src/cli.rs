//! CLI definition and conversion pipeline orchestration.

use std::fs;
use std::io::IsTerminal;
use std::path::{Path, PathBuf};

use clap::{Parser, ValueEnum};
use indicatif::{ProgressBar, ProgressStyle};

use crate::assets::{self, DocumentManifestInput, ManifestInput};
use crate::error::{Mail2llmError, Result};
use crate::interactive;
use crate::overwrite::{write_output_file, OverwriteMode, WriteOutcome};
use crate::parsed_document::ParsedDocument;
use crate::parsed_mail::ParsedMail;
use crate::paths::MailOutputPaths;
use crate::render_context::build_image_ref_map;
use crate::render_document_html;
use crate::render_document_md;
use crate::render_html;
use crate::render_md::{self, MarkdownRenderOptions};
use crate::scanner::{self, MailFileKind, ScanOptions, ScanResult, ScannedMailFile};
use crate::ui::{RunSummaryView, Ui};

/// Convert `.eml`, `.msg`, and `.pdf` files to Markdown and/or HTML.
#[derive(Debug, Parser, Clone, PartialEq, Eq)]
#[command(
    name = "mail2llm",
    version,
    about = "Konvertiert .eml-, .msg- und .pdf-Dateien nach Markdown und HTML"
)]
pub struct Cli {
    /// Input file or directory.
    #[arg(long, help = "Eingabedatei oder -ordner")]
    pub input: Option<PathBuf>,

    /// Output directory.
    #[arg(long, help = "Ausgabeordner")]
    pub output: Option<PathBuf>,

    /// Output format: `md`, `html`, or `both`.
    #[arg(long, value_enum, help = "Ausgabeformat")]
    pub format: Option<OutputFormat>,

    /// Recursively scan input directories.
    #[arg(
        long,
        default_value_t = false,
        help = "Unterordner rekursiv durchsuchen"
    )]
    pub recursive: bool,

    /// Write a JSON manifest per converted mail.
    #[arg(
        long,
        default_value_t = false,
        help = "JSON-Manifest pro Mail schreiben"
    )]
    pub manifest: bool,

    /// Extract attachments and inline assets to sidecar directories.
    #[arg(
        long,
        default_value_t = false,
        help = "Anhänge und Inline-Assets extrahieren"
    )]
    pub assets: bool,

    /// When an output file or asset directory already exists: skip, fail, or replace.
    #[arg(long, value_enum, default_value_t = OverwriteMode::Skip, help = "Verhalten bei vorhandenen Ausgabedateien")]
    pub overwrite: OverwriteMode,

    /// Non-interactive mode: requires `--input`, `--output`, and `--format`.
    #[arg(long, help = "Batch-Modus ohne Assistenten")]
    pub batch: bool,

    /// Only print errors and the final summary.
    #[arg(
        long,
        short = 'q',
        help = "Weniger Ausgabe (nur Fehler und Zusammenfassung)"
    )]
    pub quiet: bool,

    /// Set by the interactive wizard: subset of files to convert.
    #[arg(skip)]
    pub selected_files: Option<Vec<ScannedMailFile>>,
}

/// Supported output formats for `--format`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
#[value(rename_all = "lower")]
pub enum OutputFormat {
    Md,
    Html,
    Both,
}

impl Cli {
    /// Interactive assistant when stdin is a TTY and required flags are missing.
    pub fn is_interactive_mode(&self) -> bool {
        if self.batch {
            return false;
        }
        if !std::io::stdin().is_terminal() {
            return false;
        }
        self.input.is_none() || self.output.is_none() || self.format.is_none()
    }

    /// Runs the wizard when needed, then validates batch arguments.
    pub fn finalize(mut self) -> Result<Self> {
        if self.is_interactive_mode() {
            interactive::run(&mut self)?;
        }
        self.require_batch_args()?;
        Ok(self)
    }

    fn require_batch_args(&self) -> Result<()> {
        if self.input.is_none() {
            return Err(Mail2llmError::MissingCliArgument {
                flag: "--input".into(),
            });
        }
        if self.output.is_none() {
            return Err(Mail2llmError::MissingCliArgument {
                flag: "--output".into(),
            });
        }
        if self.format.is_none() {
            return Err(Mail2llmError::MissingCliArgument {
                flag: "--format".into(),
            });
        }
        Ok(())
    }

    pub(crate) fn input_path(&self) -> &Path {
        self.input.as_ref().expect("validated input")
    }

    pub(crate) fn output_path(&self) -> &Path {
        self.output.as_ref().expect("validated output")
    }

    pub(crate) fn output_format(&self) -> OutputFormat {
        self.format.expect("validated format")
    }
}

/// Validates CLI options, scans input, and converts each input file.
pub fn run(cli: Cli) -> Result<()> {
    let cli = cli.finalize()?;
    let ui = Ui::new(cli.quiet);
    if ui.is_verbose() {
        ui.print_banner();
    }
    validate(&cli)?;
    if ui.is_verbose() {
        ui.print_run_config(&cli);
    }

    let scan_result = resolve_scan(&cli);
    if ui.is_verbose() {
        ui.print_scan_summary(&scan_result);
    }

    let files = scan_result.files.clone();
    if files.is_empty() {
        if ui.is_verbose() {
            ui.hint_public("Keine Dateien zum Konvertieren.");
        }
        return Ok(());
    }

    let write_md = matches!(cli.output_format(), OutputFormat::Md | OutputFormat::Both);
    let write_html = matches!(cli.output_format(), OutputFormat::Html | OutputFormat::Both);

    if write_md || write_html {
        fs::create_dir_all(cli.output_path()).map_err(|source| Mail2llmError::CreateDir {
            path: cli.output.clone().unwrap(),
            source,
        })?;
    }

    let progress = (!cli.quiet && files.len() > 1).then(|| conversion_progress_bar(files.len()));

    let mut summary = RunSummaryView::default();
    let mut convert_section = false;

    for file in &files {
        if let Some(bar) = &progress {
            let name = file
                .path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("?");
            bar.set_message(name.to_owned());
        }

        if !convert_section && ui.is_verbose() {
            ui.begin_convert_section();
            convert_section = true;
        }

        match file.kind {
            MailFileKind::Pdf => match ParsedDocument::load(&file.path) {
                Ok(parsed) => {
                    if process_document(&ui, &cli, &parsed, write_md, write_html, &mut summary)
                        .is_err()
                    {
                        summary.output_failures += 1;
                    }
                }
                Err(err) => {
                    ui.parse_failed(&file.path, &err);
                    summary.parse_failures += 1;
                }
            },
            MailFileKind::Eml | MailFileKind::Msg => match ParsedMail::load(&file.path, file.kind)
            {
                Ok(parsed) => {
                    if process_mail(&ui, &cli, &parsed, write_md, write_html, &mut summary)
                        .is_err()
                    {
                        summary.output_failures += 1;
                    }
                }
                Err(err) => {
                    ui.parse_failed(&file.path, &err);
                    summary.parse_failures += 1;
                }
            },
        }

        if let Some(bar) = &progress {
            bar.inc(1);
        }
    }

    if let Some(bar) = progress {
        bar.finish_and_clear();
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

fn resolve_scan(cli: &Cli) -> ScanResult {
    if let Some(files) = &cli.selected_files {
        return ScanResult {
            files: files.clone(),
            warnings: Vec::new(),
        };
    }
    scanner::scan(
        cli.input_path(),
        ScanOptions {
            recursive: cli.recursive,
        },
    )
}

fn conversion_progress_bar(len: usize) -> ProgressBar {
    let bar = ProgressBar::new(len as u64);
    bar.set_style(
        ProgressStyle::with_template("{spinner:.green} [{bar:40.cyan/blue}] {pos}/{len} {msg}")
            .unwrap()
            .progress_chars("=>-"),
    );
    bar.set_message("Konvertiere …");
    bar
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
        MailFileKind::Pdf => unreachable!("process_mail is only for mail files"),
    }

    let message = &parsed.message;
    if ui.is_verbose() {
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
    }

    let paths = MailOutputPaths::new(cli.output_path(), cli.input_path(), &parsed.source_path);

    let written_assets = if cli.assets {
        match assets::write_asset_payloads(&paths, &parsed.attachment_payloads, cli.overwrite) {
            Ok(assets) => {
                if !assets.is_empty() {
                    summary.written_asset_dirs += 1;
                    ui.wrote(&format!("Assets ({})", assets.len()), &paths.assets_dir());
                } else if paths.assets_dir().exists() && cli.overwrite == OverwriteMode::Skip {
                    ui.skipped("Assets", &paths.assets_dir(), "Ordner existiert bereits");
                }
                assets
            }
            Err(err) => {
                ui.failed("Assets", &parsed.source_path, &err);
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
        if write_rendered_file(ui, "Markdown", &paths.markdown(), &md, cli.overwrite)? {
            summary.rendered_md += 1;
            md_written = true;
        }
    }

    if write_html
        && write_rendered_file(
            ui,
            "HTML",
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
            output_dir: cli.output_path(),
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
                    ui.wrote("Manifest", &paths.manifest());
                } else {
                    ui.skipped("Manifest", &paths.manifest(), "existiert bereits");
                }
            }
            Err(err) => {
                ui.failed("Manifest", &paths.manifest(), &err);
                return Err(err);
            }
        }
    }

    if ui.is_verbose() {
        ui.mail_done();
    }
    Ok(())
}

fn process_document(
    ui: &Ui,
    cli: &Cli,
    parsed: &ParsedDocument,
    write_md: bool,
    write_html: bool,
    summary: &mut RunSummaryView,
) -> Result<()> {
    summary.parsed_pdf += 1;

    let document = &parsed.document;
    if ui.is_verbose() {
        ui.begin_document(
            &parsed.source_path,
            document.title.as_deref(),
            document.warnings.len(),
        );
        for warning in &document.warnings {
            ui.mail_warning(warning.severity, warning.code.as_str(), &warning.message);
        }
    }

    let paths = MailOutputPaths::new(cli.output_path(), cli.input_path(), &parsed.source_path);

    let mut md_written = false;
    let mut html_written = false;

    if write_md {
        let md = render_document_md::render_message(document);
        if write_rendered_file(ui, "Markdown", &paths.markdown(), &md, cli.overwrite)? {
            summary.rendered_md += 1;
            md_written = true;
        }
    }

    if write_html
        && write_rendered_file(
            ui,
            "HTML",
            &paths.html(),
            &render_document_html::render_message(document),
            cli.overwrite,
        )?
    {
        summary.rendered_html += 1;
        html_written = true;
    }

    if cli.manifest {
        let manifest = assets::build_document_manifest(DocumentManifestInput {
            document,
            output_dir: cli.output_path(),
            paths: &paths,
            markdown_written: md_written,
            html_written,
        });
        match assets::write_manifest_file(&paths, &manifest, cli.overwrite) {
            Ok(written) => {
                if written {
                    summary.written_manifests += 1;
                    ui.wrote("Manifest", &paths.manifest());
                } else {
                    ui.skipped("Manifest", &paths.manifest(), "existiert bereits");
                }
            }
            Err(err) => {
                ui.failed("Manifest", &paths.manifest(), &err);
                return Err(err);
            }
        }
    }

    if ui.is_verbose() {
        ui.document_done();
    }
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
            ui.skipped(kind, path, "existiert bereits");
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
    if !cli.input_path().exists() {
        return Err(Mail2llmError::InputNotFound {
            path: cli.input.clone().unwrap(),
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
            "--batch",
            "--input",
            dir.to_str().unwrap(),
            "--output",
            "/tmp/out",
            "--format",
            "md",
        ])
        .unwrap();
        assert_eq!(parsed.format, Some(OutputFormat::Md));
        assert!(parsed.batch);
    }

    #[test]
    fn format_rejects_unknown_value() {
        let dir = tempfile_input();
        let err = Cli::try_parse_from([
            "mail2llm",
            "--batch",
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
            "--batch",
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
    fn quiet_flag_parses() {
        let dir = tempfile_input();
        let parsed = Cli::try_parse_from([
            "mail2llm",
            "--batch",
            "--input",
            dir.to_str().unwrap(),
            "--output",
            "/tmp/out",
            "--format",
            "md",
            "-q",
        ])
        .unwrap();
        assert!(parsed.quiet);
    }

    #[test]
    fn all_flags_parse() {
        let dir = tempfile_input();
        let parsed = Cli::try_parse_from([
            "mail2llm",
            "--batch",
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
            input: Some(PathBuf::from("/nonexistent/mail2llm-test-input")),
            output: Some(PathBuf::from("/tmp/out")),
            format: Some(OutputFormat::Md),
            recursive: false,
            manifest: false,
            assets: false,
            overwrite: OverwriteMode::Skip,
            batch: true,
            quiet: false,
            selected_files: None,
        };
        let err = run(cli).unwrap_err();
        assert!(matches!(err, Mail2llmError::InputNotFound { .. }));
    }

    #[test]
    fn interactive_mode_when_flags_missing_on_tty() {
        let cli = Cli::try_parse_from(["mail2llm"]).unwrap();
        if std::io::stdin().is_terminal() {
            assert!(cli.is_interactive_mode());
        }
    }

    fn tempfile_input() -> PathBuf {
        let dir = std::env::temp_dir().join("mail2llm-cli-test");
        fs::create_dir_all(&dir).unwrap();
        dir
    }
}
