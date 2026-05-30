//! Terminal output: sections, colors, and a compact summary table.

use std::fmt::Display;
use std::path::Path;

use console::{style, Term};
use clap::ValueEnum;

use crate::cli::Cli;
use crate::scanner::{MailFileKind, ScanResult, ScanWarning};
use crate::warnings::WarningSeverity;

/// Styled CLI output (respects TTY and `NO_COLOR`).
pub struct Ui {
    term: Term,
    width: usize,
    color: bool,
}

/// Per-run counters for the final summary block.
#[derive(Debug, Default)]
pub struct RunSummaryView {
    pub parsed_eml: usize,
    pub parsed_msg: usize,
    pub rendered_md: usize,
    pub rendered_html: usize,
    pub written_manifests: usize,
    pub written_asset_dirs: usize,
    pub parse_failures: usize,
    pub output_failures: usize,
}

impl RunSummaryView {
    pub fn had_failures(&self) -> bool {
        self.parse_failures > 0 || self.output_failures > 0
    }
}

impl Default for Ui {
    fn default() -> Self {
        Self::new()
    }
}

impl Ui {
    pub fn new() -> Self {
        let term = Term::stdout();
        let width = term.size().1 as usize;
        let color = term.features().colors_supported();
        Self {
            term,
            width: width.clamp(60, 100),
            color,
        }
    }

    pub fn print_banner(&self) {
        let title = if self.color {
            style(" mail2llm ").bold().cyan().to_string()
        } else {
            " mail2llm ".to_string()
        };
        let _ = self.term.write_line(&title);
        self.rule();
    }

    pub fn print_run_config(&self, cli: &Cli) {
        self.kv("Input", &cli.input.display().to_string());
        self.kv("Output", &cli.output.display().to_string());
        self.kv("Format", cli.format.to_possible_value().unwrap().get_name());
        self.kv(
            "Overwrite",
            cli.overwrite.to_possible_value().unwrap().get_name(),
        );
        let flags = run_flags(cli);
        if !flags.is_empty() {
            self.kv("Options", &flags);
        }
        self.blank();
    }

    pub fn print_scan_summary(&self, scan: &ScanResult) {
        self.section("Scan");
        let eml = scan
            .files
            .iter()
            .filter(|f| f.kind == MailFileKind::Eml)
            .count();
        let msg = scan
            .files
            .iter()
            .filter(|f| f.kind == MailFileKind::Msg)
            .count();
        self.bullet(&format!(
            "{} mail file(s)  ·  {} .eml  ·  {} .msg",
            scan.files.len(),
            eml,
            msg
        ));
        for warning in &scan.warnings {
            self.scan_warning(warning);
        }
        if scan.files.is_empty() {
            self.hint("No mail files found under the input path.");
        }
        self.blank();
    }

    pub fn begin_convert_section(&self) {
        self.section("Convert");
    }

    pub fn begin_mail(
        &self,
        path: &Path,
        kind: MailFileKind,
        subject: Option<&str>,
        bodies: usize,
        warnings: usize,
    ) {
        let kind_label = match kind {
            MailFileKind::Eml => "eml",
            MailFileKind::Msg => "msg",
        };
        let file = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("message");
        let headline = format!("{file}  ({kind_label})");
        let headline_line = if self.color {
            self.indent(&style(&headline).bold().to_string())
        } else {
            self.indent(&headline)
        };
        let _ = self.term.write_line(&headline_line);
        let subject_text = subject.filter(|s| !s.is_empty()).unwrap_or("(no subject)");
        self.detail("Subject", subject_text);
        self.detail(
            "Bodies",
            &format!("{bodies}  ·  conversion warnings: {warnings}"),
        );
    }

    pub fn mail_warning(&self, severity: WarningSeverity, code: &str, message: &str) {
        let label = match severity {
            WarningSeverity::Info => "info",
            WarningSeverity::Warning => "warn",
            WarningSeverity::Error => "error",
        };
        let styled = if self.color {
            match severity {
                WarningSeverity::Info => style(label).blue(),
                WarningSeverity::Warning => style(label).yellow(),
                WarningSeverity::Error => style(label).red().bold(),
            }
        } else {
            style(label)
        };
        let line = format!("{styled}  {code}: {message}");
        let _ = self
            .term
            .write_line(&self.indent(&self.indent(&line.to_string())));
    }

    pub fn wrote(&self, kind: &str, path: &Path) {
        let detail = format!("{kind}  {}", path.display());
        self.status_line(StatusTag::Created, &detail);
    }

    pub fn replaced(&self, kind: &str, path: &Path) {
        let detail = format!("{kind}  {}", path.display());
        self.status_line(StatusTag::Replaced, &detail);
    }

    pub fn skipped(&self, kind: &str, path: &Path, reason: &str) {
        let detail = format!("{kind}  {}  ({reason})", path.display());
        self.status_line(StatusTag::Skipped, &detail);
    }

    pub fn failed(&self, context: &str, path: &Path, err: impl Display) {
        let detail = format!("{context}  {}  — {err}", path.display());
        self.status_line(StatusTag::Failed, &detail);
    }

    pub fn parse_failed(&self, path: &Path, err: impl Display) {
        self.failed("parse", path, err);
    }

    pub fn mail_done(&self) {
        self.blank();
    }

    pub fn print_run_summary(
        &self,
        cli: &Cli,
        write_md: bool,
        write_html: bool,
        summary: &RunSummaryView,
    ) {
        self.rule();
        self.section("Summary");
        if summary.parsed_eml > 0 {
            self.summary_row("Parsed (.eml)", summary.parsed_eml);
        }
        if summary.parsed_msg > 0 {
            self.summary_row("Parsed (.msg)", summary.parsed_msg);
        }
        if write_md {
            self.summary_row("Markdown written", summary.rendered_md);
        }
        if write_html {
            self.summary_row("HTML written", summary.rendered_html);
        }
        if summary.written_asset_dirs > 0 {
            self.summary_row("Asset directories", summary.written_asset_dirs);
        }
        if summary.written_manifests > 0 {
            self.summary_row("Manifests", summary.written_manifests);
        }
        if summary.parse_failures > 0 {
            self.summary_row("Parse failures", summary.parse_failures);
        }
        if summary.output_failures > 0 {
            self.summary_row("Output failures", summary.output_failures);
        }
        self.blank();
        if summary.had_failures() {
            let msg = format!(
                "Finished with {} error(s).",
                summary.parse_failures + summary.output_failures
            );
            let _ = self
                .term
                .write_line(&self.status_line_text(StatusTag::Failed, &msg));
        } else if summary.parsed_eml + summary.parsed_msg == 0 {
            let _ = self.term.write_line(&self.hint_text("No mail files were converted."));
        } else {
            let msg = format!("All done. Output: {}", cli.output.display());
            let _ = self
                .term
                .write_line(&self.status_line_text(StatusTag::Ok, &msg));
        }
    }

    fn status_line(&self, tag: StatusTag, detail: &str) {
        let line = format!("{}  {}", self.badge(tag), self.dim(detail));
        let _ = self.term.write_line(&self.indent(&line));
    }

    fn status_line_text(&self, tag: StatusTag, text: &str) -> String {
        format!("{} {text}", self.badge(tag))
    }

    fn badge(&self, tag: StatusTag) -> String {
        let (name, styled) = match tag {
            StatusTag::Created => ("created", style("[created]").green()),
            StatusTag::Replaced => ("replaced", style("[replaced]").cyan()),
            StatusTag::Skipped => ("skipped", style("[skipped]").yellow()),
            StatusTag::Failed => ("failed", style("[failed]").red().bold()),
            StatusTag::ScanWarn => ("scan warn", style("[scan warn]").yellow()),
            StatusTag::Ok => ("ok", style("[ok]").green().bold()),
        };
        if self.color {
            styled.to_string()
        } else {
            format!("[{name}]")
        }
    }

    fn scan_warning(&self, warning: &ScanWarning) {
        let line = format!("{}  {}", path_basename(&warning.path), warning.message);
        self.status_line(StatusTag::ScanWarn, &line);
    }

    fn section(&self, title: &str) {
        let line = if self.color {
            style(title).bold().underlined().to_string()
        } else {
            title.to_owned()
        };
        let _ = self.term.write_line(&line);
    }

    fn kv(&self, key: &str, value: &str) {
        let key_w = 10;
        let line = if self.color {
            format!(
                "  {:key_w$}  {}",
                style(key).dim(),
                style(value).bold(),
                key_w = key_w
            )
        } else {
            format!("  {key:>key_w$}  {value}", key_w = key_w)
        };
        let _ = self.term.write_line(&line);
    }

    fn detail(&self, key: &str, value: &str) {
        let line = format!("  {:<10} {}", key, self.dim(value));
        let _ = self.term.write_line(&self.indent(&line));
    }

    fn bullet(&self, text: &str) {
        let _ = self.term.write_line(&format!("  • {}", self.dim(text)));
    }

    fn hint(&self, text: &str) {
        let _ = self.term.write_line(&self.indent(&self.hint_text(text)));
    }

    fn hint_text(&self, text: &str) -> String {
        if self.color {
            style(text).italic().dim().to_string()
        } else {
            text.to_owned()
        }
    }

    fn summary_row(&self, label: &str, count: usize) {
        let line = if self.color {
            format!(
                "  {:<22} {}",
                style(label).dim(),
                style(count.to_string()).bold()
            )
        } else {
            format!("  {label:<22} {count}")
        };
        let _ = self.term.write_line(&line);
    }

    fn dim(&self, text: &str) -> String {
        if self.color {
            style(text).dim().to_string()
        } else {
            text.to_owned()
        }
    }

    fn indent(&self, line: &str) -> String {
        format!("  {line}")
    }

    fn blank(&self) {
        let _ = self.term.write_line("");
    }

    fn rule(&self) {
        let ch = if self.color { '─' } else { '-' };
        let _ = self.term.write_line(&ch.to_string().repeat(self.width));
    }
}

fn run_flags(cli: &Cli) -> String {
    let mut parts = Vec::new();
    if cli.recursive {
        parts.push("recursive");
    }
    if cli.assets {
        parts.push("assets");
    }
    if cli.manifest {
        parts.push("manifest");
    }
    parts.join(" · ")
}

enum StatusTag {
    Created,
    Replaced,
    Skipped,
    Failed,
    ScanWarn,
    Ok,
}

fn path_basename(path: &Path) -> String {
    path.file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("?")
        .to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ui_constructs_without_panic() {
        let _ui = Ui::new();
    }

    #[test]
    fn run_summary_detects_failures() {
        let mut s = RunSummaryView::default();
        assert!(!s.had_failures());
        s.parse_failures = 1;
        assert!(s.had_failures());
    }
}
