//! Terminal output: sections, colors, and a compact summary table (German UI).

use std::fmt::Display;
use std::path::Path;

use clap::ValueEnum;
use console::{style, Term};

use crate::cli::Cli;
use crate::scanner::{MailFileKind, ScanResult, ScanWarning};
use crate::warnings::WarningSeverity;

/// Styled CLI output (respects TTY, `NO_COLOR`, and `--quiet`).
pub struct Ui {
    term: Term,
    width: usize,
    color: bool,
    quiet: bool,
}

/// Per-run counters for the final summary block.
#[derive(Debug, Default)]
pub struct RunSummaryView {
    pub parsed_eml: usize,
    pub parsed_msg: usize,
    pub parsed_pdf: usize,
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
        Self::new(false)
    }
}

impl Ui {
    pub fn new(quiet: bool) -> Self {
        let term = Term::stdout();
        let width = term.size().1 as usize;
        let color = term.features().colors_supported();
        Self {
            term,
            width: width.clamp(60, 100),
            color,
            quiet,
        }
    }

    pub fn is_verbose(&self) -> bool {
        !self.quiet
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
        self.kv("Eingabe", &cli.input_path().display().to_string());
        self.kv("Ausgabe", &cli.output_path().display().to_string());
        self.kv(
            "Format",
            cli.output_format().to_possible_value().unwrap().get_name(),
        );
        self.kv(
            "Überschreiben",
            cli.overwrite.to_possible_value().unwrap().get_name(),
        );
        let flags = run_flags(cli);
        if !flags.is_empty() {
            self.kv("Optionen", &flags);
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
        let pdf = scan
            .files
            .iter()
            .filter(|f| f.kind == MailFileKind::Pdf)
            .count();
        self.bullet(&format!(
            "{} Datei(en)  ·  {} .eml  ·  {} .msg  ·  {} .pdf",
            scan.files.len(),
            eml,
            msg,
            pdf
        ));
        for warning in &scan.warnings {
            self.scan_warning(warning);
        }
        if scan.files.is_empty() {
            self.hint("Keine .eml-, .msg- oder .pdf-Dateien im Eingabepfad gefunden.");
        }
        self.blank();
    }

    pub fn begin_convert_section(&self) {
        self.section("Konvertierung");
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
            MailFileKind::Pdf => "pdf",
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
        let subject_text = subject
            .filter(|s| !s.is_empty())
            .unwrap_or("(kein Betreff)");
        self.detail("Betreff", subject_text);
        self.detail(
            "Inhalte",
            &format!("{bodies} Body/ies  ·  {warnings} Warnung(en)"),
        );
    }

    pub fn mail_warning(&self, severity: WarningSeverity, code: &str, message: &str) {
        let label = match severity {
            WarningSeverity::Info => "Info",
            WarningSeverity::Warning => "Warnung",
            WarningSeverity::Error => "Fehler",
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
        self.failed("Parsen", path, err);
    }

    pub fn mail_done(&self) {
        self.blank();
    }

    pub fn begin_document(&self, path: &Path, title: Option<&str>, warnings: usize) {
        let file = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("document");
        let headline = format!("{file}  (pdf)");
        let headline_line = if self.color {
            self.indent(&style(&headline).bold().to_string())
        } else {
            self.indent(&headline)
        };
        let _ = self.term.write_line(&headline_line);
        let title_text = title.filter(|s| !s.is_empty()).unwrap_or("(kein Titel)");
        self.detail("Titel", title_text);
        self.detail("Warnungen", &format!("{warnings}"));
    }

    pub fn document_done(&self) {
        self.blank();
    }

    pub fn hint_public(&self, text: &str) {
        let _ = self.term.write_line(&self.hint_text(text));
    }

    pub fn print_run_summary(
        &self,
        cli: &Cli,
        write_md: bool,
        write_html: bool,
        summary: &RunSummaryView,
    ) {
        if self.is_verbose() {
            self.rule();
        }
        self.section("Zusammenfassung");
        if summary.parsed_eml > 0 {
            self.summary_row("Geparst (.eml)", summary.parsed_eml);
        }
        if summary.parsed_msg > 0 {
            self.summary_row("Geparst (.msg)", summary.parsed_msg);
        }
        if summary.parsed_pdf > 0 {
            self.summary_row("Geparst (.pdf)", summary.parsed_pdf);
        }
        if write_md {
            self.summary_row("Markdown geschrieben", summary.rendered_md);
        }
        if write_html {
            self.summary_row("HTML geschrieben", summary.rendered_html);
        }
        if summary.written_asset_dirs > 0 {
            self.summary_row("Asset-Ordner", summary.written_asset_dirs);
        }
        if summary.written_manifests > 0 {
            self.summary_row("Manifeste", summary.written_manifests);
        }
        if summary.parse_failures > 0 {
            self.summary_row("Parse-Fehler", summary.parse_failures);
        }
        if summary.output_failures > 0 {
            self.summary_row("Ausgabe-Fehler", summary.output_failures);
        }
        self.blank();
        if summary.had_failures() {
            let msg = format!(
                "Fertig mit {} Fehler(n).",
                summary.parse_failures + summary.output_failures
            );
            let _ = self
                .term
                .write_line(&self.status_line_text(StatusTag::Failed, &msg));
        } else if summary.parsed_eml + summary.parsed_msg + summary.parsed_pdf == 0 {
            let _ = self.term.write_line(&self.hint_text(
                "Es wurden keine Dateien konvertiert (.eml, .msg oder .pdf).",
            ));
        } else {
            let msg = format!("Fertig. Ausgabe: {}", cli.output_path().display());
            let _ = self
                .term
                .write_line(&self.status_line_text(StatusTag::Ok, &msg));
        }
    }

    fn status_line(&self, tag: StatusTag, detail: &str) {
        if self.quiet && !matches!(tag, StatusTag::Failed) {
            return;
        }
        let line = format!("{}  {}", self.badge(tag), self.dim(detail));
        let _ = self.term.write_line(&self.indent(&line));
    }

    fn status_line_text(&self, tag: StatusTag, text: &str) -> String {
        format!("{} {text}", self.badge(tag))
    }

    fn badge(&self, tag: StatusTag) -> String {
        let (name, styled) = match tag {
            StatusTag::Created => ("OK", style("[erstellt]").green()),
            StatusTag::Replaced => ("ersetzt", style("[ersetzt]").cyan()),
            StatusTag::Skipped => ("übersprungen", style("[übersprungen]").yellow()),
            StatusTag::Failed => ("Fehler", style("[fehler]").red().bold()),
            StatusTag::ScanWarn => ("Scan", style("[scan]").yellow()),
            StatusTag::Ok => ("fertig", style("[fertig]").green().bold()),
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
        let key_w = 14;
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
        let line = format!("  {:<12} {}", key, self.dim(value));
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
                "  {:<24} {}",
                style(label).dim(),
                style(count.to_string()).bold()
            )
        } else {
            format!("  {label:<24} {count}")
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
        parts.push("rekursiv");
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
        let _ui = Ui::new(false);
        let _quiet = Ui::new(true);
    }

    #[test]
    fn run_summary_detects_failures() {
        let mut s = RunSummaryView::default();
        assert!(!s.had_failures());
        s.parse_failures = 1;
        assert!(s.had_failures());
    }

    #[test]
    fn quiet_is_not_verbose() {
        let ui = Ui::new(true);
        assert!(!ui.is_verbose());
    }
}
