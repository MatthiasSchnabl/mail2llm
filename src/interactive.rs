//! Interaktiver Assistent (TTY): Ordner, Dateiauswahl, Konvertierungsoptionen.

use std::io::{self, Write};
use std::path::{Path, PathBuf};

use console::{style, Term};
use dialoguer::{theme::ColorfulTheme, Confirm, Input};

use crate::cli::{Cli, OutputFormat};
use crate::error::{Mail2llmError, Result};
use crate::overwrite::OverwriteMode;
use crate::scanner::{self, MailFileKind, ScanOptions, ScanResult, ScannedMailFile};

const DEFAULT_INPUT: &str = "local_samples";
const DEFAULT_OUTPUT: &str = "local_out";

/// Führt den geführten Dialog aus und füllt `cli` für [`crate::cli::run`].
pub fn run(cli: &mut Cli) -> Result<()> {
    let term = Term::stdout();
    let theme = ColorfulTheme::default();

    writeln_steps(&term, "Willkommen bei mail2llm")?;
    writeln_steps(
        &term,
        "Sie werden durch Eingabe, Dateiauswahl und Konvertierung geführt.",
    )?;
    let _ = term.write_line("");

    let input = prompt_path(&theme, "Eingabeordner oder -datei", DEFAULT_INPUT)?;

    let input_meta = fs_meta(&input)?;
    let recursive = if input_meta.is_dir {
        Confirm::with_theme(&theme)
            .with_prompt("Unterordner rekursiv durchsuchen?")
            .default(true)
            .interact()
            .map_err(dialoguer_error)?
    } else {
        false
    };

    writeln_steps(&term, "Scanne Eingabe …")?;
    let scan = scanner::scan(&input, ScanOptions { recursive });
    if scan.files.is_empty() {
        return Err(Mail2llmError::InteractiveNoFiles {
            path: input.clone(),
        });
    }

    let selected = select_files_interactive(&term, &scan)?;
    if selected.is_empty() {
        return Err(Mail2llmError::Cancelled);
    }

    let output = prompt_path(&theme, "Ausgabeordner", DEFAULT_OUTPUT)?;

    let options = select_conversion_options(&term, recursive)?;
    apply_options(cli, input, output, selected, options);
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct ConversionChoices {
    format: OutputFormat,
    assets: bool,
    manifest: bool,
    recursive: bool,
    overwrite: OverwriteMode,
}

fn apply_options(
    cli: &mut Cli,
    input: PathBuf,
    output: PathBuf,
    selected: Vec<ScannedMailFile>,
    options: ConversionChoices,
) {
    cli.input = Some(input);
    cli.output = Some(output);
    cli.format = Some(options.format);
    cli.assets = options.assets;
    cli.manifest = options.manifest;
    cli.recursive = options.recursive;
    cli.overwrite = options.overwrite;
    cli.selected_files = Some(selected);
    // Nach dem Assistenten nicht erneut interaktiv starten.
    cli.batch = true;
    cli.quiet = false;
}

fn select_files_interactive(term: &Term, scan: &ScanResult) -> Result<Vec<ScannedMailFile>> {
    writeln_steps(term, "Gefundene Dateien:")?;
    for (index, file) in scan.files.iter().enumerate() {
        let kind = match file.kind {
            MailFileKind::Eml => "eml",
            MailFileKind::Msg => "msg",
        };
        let name = file
            .path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("?");
        let _ = term.write_line(&format!(
            "  {:>2}. {}  ({kind})",
            index + 1,
            style(name).bold()
        ));
    }
    let _ = term.write_line("");
    writeln_steps(
        term,
        "Auswahl: Nummern durch Komma (z. B. 1,3), A = alle, Enter = bestätigen",
    )?;

    loop {
        print!("> ");
        io::stdout().flush().map_err(std_io_error)?;
        let mut line = String::new();
        io::stdin().read_line(&mut line).map_err(std_io_error)?;
        let line = line.trim();
        if line.is_empty() {
            writeln_steps(term, "Bitte mindestens eine Nummer oder A eingeben.")?;
            continue;
        }
        match parse_file_selection(line, scan.files.len()) {
            Ok(indices) => {
                let selected: Vec<_> = indices
                    .into_iter()
                    .map(|i| scan.files[i].clone())
                    .collect();
                let _ = term.write_line(&format!(
                    "{} Datei(en) ausgewählt.",
                    selected.len()
                ));
                return Ok(selected);
            }
            Err(message) => {
                let _ = term.write_line(&style(message).yellow().to_string());
            }
        }
    }
}

fn select_conversion_options(term: &Term, scan_was_recursive: bool) -> Result<ConversionChoices> {
    let _ = term.write_line("");
    writeln_steps(term, "Konvertierung — Optionen per Nummer wählen:")?;
    let _ = term.write_line("  [1] Nur Markdown (.md)");
    let _ = term.write_line("  [2] Nur HTML");
    let _ = term.write_line("  [3] Markdown und HTML");
    let _ = term.write_line("  [4] Anhänge und Inline-Bilder extrahieren (--assets)");
    let _ = term.write_line("  [5] JSON-Manifest pro Mail (--manifest)");
    let _ = term.write_line("  [6] Bestehende Ausgaben überspringen (skip)");
    let _ = term.write_line("  [7] Bei vorhandener Ausgabe abbrechen (fail)");
    let _ = term.write_line("  [8] Vorhandene Ausgaben ersetzen (replace)");
    let _ = term.write_line("");
    writeln_steps(
        term,
        "Eingabe: Format (1–3) und Zusatzoptionen (4–8), z. B. \"3 4 5 8\"",
    )?;
    writeln_steps(term, "Leer + Enter = Standard: Markdown + HTML, skip")?;

    loop {
        print!("> ");
        io::stdout().flush().map_err(std_io_error)?;
        let mut line = String::new();
        io::stdin().read_line(&mut line).map_err(std_io_error)?;
        match parse_conversion_selection(line.trim(), scan_was_recursive) {
            Ok(choices) => {
                print_conversion_summary(term, &choices)?;
                return Ok(choices);
            }
            Err(message) => {
                let _ = term.write_line(&style(message).yellow().to_string());
            }
        }
    }
}

fn print_conversion_summary(term: &Term, choices: &ConversionChoices) -> Result<()> {
    let format = match choices.format {
        OutputFormat::Md => "Markdown",
        OutputFormat::Html => "HTML",
        OutputFormat::Both => "Markdown + HTML",
    };
    let overwrite = match choices.overwrite {
        OverwriteMode::Skip => "überspringen",
        OverwriteMode::Fail => "abbrechen",
        OverwriteMode::Replace => "ersetzen",
    };
    let _ = term.write_line("");
    writeln_steps(term, "Gewählt:")?;
    let _ = term.write_line(&format!("  Format: {format}"));
    let _ = term.write_line(&format!(
        "  Anhänge: {}",
        if choices.assets { "ja" } else { "nein" }
    ));
    let _ = term.write_line(&format!(
        "  Manifest: {}",
        if choices.manifest { "ja" } else { "nein" }
    ));
    let _ = term.write_line(&format!(
        "  Rekursiv: {}",
        if choices.recursive { "ja" } else { "nein" }
    ));
    let _ = term.write_line(&format!("  Bei Konflikt: {overwrite}"));
    Ok(())
}

/// Parst Dateiauswahl: `A`, `1`, `1,3`, `1 3`.
pub fn parse_file_selection(line: &str, file_count: usize) -> std::result::Result<Vec<usize>, &'static str> {
    if file_count == 0 {
        return Err("Keine Dateien vorhanden.");
    }
    let normalized = line.trim();
    if normalized.eq_ignore_ascii_case("a") || normalized.eq_ignore_ascii_case("alle") {
        return Ok((0..file_count).collect());
    }
    let mut indices = Vec::new();
    for part in normalized.split([',', ' ', ';']) {
        let part = part.trim();
        if part.is_empty() {
            continue;
        }
        let num: usize = part
            .parse()
            .map_err(|_| "Ungültige Nummer — bitte 1 bis N oder A.")?;
        if num == 0 || num > file_count {
            return Err("Nummer außerhalb des gültigen Bereichs.");
        }
        let index = num - 1;
        if !indices.contains(&index) {
            indices.push(index);
        }
    }
    if indices.is_empty() {
        return Err("Keine gültige Auswahl erkannt.");
    }
    indices.sort_unstable();
    Ok(indices)
}

/// Parst Konvertierungszeile; leer = Standard both + skip.
fn parse_conversion_selection(
    line: &str,
    scan_was_recursive: bool,
) -> std::result::Result<ConversionChoices, &'static str> {
    if line.is_empty() {
        return Ok(ConversionChoices {
            format: OutputFormat::Both,
            assets: false,
            manifest: false,
            recursive: scan_was_recursive,
            overwrite: OverwriteMode::Skip,
        });
    }

    let mut format: Option<OutputFormat> = None;
    let mut assets = false;
    let mut manifest = false;
    let mut overwrite = OverwriteMode::Skip;

    for part in line.split_whitespace() {
        let num: u8 = part
            .parse()
            .map_err(|_| "Ungültige Eingabe — nur Nummern 1–8.")?;
        match num {
            1 => format = Some(OutputFormat::Md),
            2 => format = Some(OutputFormat::Html),
            3 => format = Some(OutputFormat::Both),
            4 => assets = true,
            5 => manifest = true,
            6 => overwrite = OverwriteMode::Skip,
            7 => overwrite = OverwriteMode::Fail,
            8 => overwrite = OverwriteMode::Replace,
            _ => return Err("Unbekannte Option — nur 1–8."),
        }
    }

    let format = format.ok_or("Bitte ein Format wählen: 1, 2 oder 3.")?;
    Ok(ConversionChoices {
        format,
        assets,
        manifest,
        recursive: scan_was_recursive,
        overwrite,
    })
}

struct PathMeta {
    is_dir: bool,
}

fn fs_meta(path: &Path) -> Result<PathMeta> {
    if !path.exists() {
        return Err(Mail2llmError::InputNotFound {
            path: path.to_path_buf(),
        });
    }
    Ok(PathMeta {
        is_dir: path.is_dir(),
    })
}

fn writeln_steps(term: &Term, text: &str) -> Result<()> {
    let _ = term.write_line(text);
    Ok(())
}

fn prompt_path(theme: &ColorfulTheme, prompt: &str, default: &str) -> Result<PathBuf> {
    let value: String = Input::with_theme(theme)
        .with_prompt(prompt)
        .default(default.into())
        .interact_text()
        .map_err(dialoguer_error)?;
    Ok(PathBuf::from(value.trim()))
}

fn dialoguer_error(err: dialoguer::Error) -> Mail2llmError {
    let dialoguer::Error::IO(source) = err;
    Mail2llmError::Io {
        context: "interaktive Eingabe".into(),
        source,
    }
}

fn std_io_error(source: std::io::Error) -> Mail2llmError {
    Mail2llmError::Io {
        context: "Eingabe".into(),
        source,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_all_files() {
        let indices = parse_file_selection("A", 3).unwrap();
        assert_eq!(indices, vec![0, 1, 2]);
    }

    #[test]
    fn parse_number_list() {
        let indices = parse_file_selection("3, 1", 5).unwrap();
        assert_eq!(indices, vec![0, 2]);
    }

    #[test]
    fn parse_conversion_default_empty() {
        let c = parse_conversion_selection("", true).unwrap();
        assert_eq!(c.format, OutputFormat::Both);
        assert!(!c.assets);
        assert_eq!(c.overwrite, OverwriteMode::Skip);
        assert!(c.recursive);
    }

    #[test]
    fn parse_conversion_explicit() {
        let c = parse_conversion_selection("1 4 8", false).unwrap();
        assert_eq!(c.format, OutputFormat::Md);
        assert!(c.assets);
        assert_eq!(c.overwrite, OverwriteMode::Replace);
    }
}
