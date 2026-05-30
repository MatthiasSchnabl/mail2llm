//! Interaktiver Assistent (TTY): Ordner, Dateiauswahl, Konvertierungsoptionen.
//!
//! Auswahl per Pfeiltasten, Leertaste (Mehrfachauswahl) und Enter.

use std::path::{Path, PathBuf};

use console::Term;
use dialoguer::{theme::ColorfulTheme, Confirm, Input, MultiSelect, Select};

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
        "Steuerung: Pfeiltasten bewegen, Leertaste an/aus, Enter bestätigen.",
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

    let selected = select_files_with_arrows(&theme, &scan)?;
    if selected.is_empty() {
        return Err(Mail2llmError::Cancelled);
    }

    let output = prompt_path(&theme, "Ausgabeordner", DEFAULT_OUTPUT)?;

    let options = select_conversion_with_arrows(&theme, recursive)?;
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
    cli.batch = true;
    cli.quiet = false;
}

fn select_files_with_arrows(
    theme: &ColorfulTheme,
    scan: &ScanResult,
) -> Result<Vec<ScannedMailFile>> {
    let labels: Vec<String> = scan.files.iter().map(file_list_label).collect();
    let defaults = vec![true; labels.len()];

    let picked = MultiSelect::with_theme(theme)
        .with_prompt("Welche Dateien konvertieren? (↑↓ · Leertaste · Enter)")
        .items(&labels)
        .defaults(&defaults)
        .interact()
        .map_err(dialoguer_error)?;

    if picked.is_empty() {
        return Ok(Vec::new());
    }

    Ok(picked
        .into_iter()
        .map(|index| scan.files[index].clone())
        .collect())
}

fn select_conversion_with_arrows(
    theme: &ColorfulTheme,
    scan_was_recursive: bool,
) -> Result<ConversionChoices> {
    let format_idx = Select::with_theme(theme)
        .with_prompt("Ausgabeformat (↑↓ · Enter)")
        .items(&[
            "Nur Markdown (.md)",
            "Nur HTML",
            "Markdown und HTML",
        ])
        .default(2)
        .interact()
        .map_err(dialoguer_error)?;

    let format = format_from_menu_index(format_idx).ok_or(Mail2llmError::Cancelled)?;

    const EXTRA_ASSETS: usize = 0;
    const EXTRA_MANIFEST: usize = 1;
    let extras = MultiSelect::with_theme(theme)
        .with_prompt("Zusatzoptionen — optional (↑↓ · Leertaste · Enter)")
        .items(&[
            "Anhänge und Inline-Bilder extrahieren",
            "JSON-Manifest pro Mail schreiben",
        ])
        .interact()
        .map_err(dialoguer_error)?;

    let overwrite_idx = Select::with_theme(theme)
        .with_prompt("Bestehende Ausgabedateien (↑↓ · Enter)")
        .items(&[
            "Überspringen (skip)",
            "Abbrechen bei Konflikt (fail)",
            "Ersetzen (replace)",
        ])
        .default(0)
        .interact()
        .map_err(dialoguer_error)?;

    let overwrite = overwrite_from_menu_index(overwrite_idx).ok_or(Mail2llmError::Cancelled)?;

    let choices = ConversionChoices {
        format,
        assets: extras.contains(&EXTRA_ASSETS),
        manifest: extras.contains(&EXTRA_MANIFEST),
        recursive: scan_was_recursive,
        overwrite,
    };

    print_conversion_summary(&choices)?;
    Ok(choices)
}

fn file_list_label(file: &ScannedMailFile) -> String {
    let kind = match file.kind {
        MailFileKind::Eml => "eml",
        MailFileKind::Msg => "msg",
    };
    let name = file
        .path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("?");
    format!("{name}  ({kind})")
}

fn format_from_menu_index(index: usize) -> Option<OutputFormat> {
    match index {
        0 => Some(OutputFormat::Md),
        1 => Some(OutputFormat::Html),
        2 => Some(OutputFormat::Both),
        _ => None,
    }
}

fn overwrite_from_menu_index(index: usize) -> Option<OverwriteMode> {
    match index {
        0 => Some(OverwriteMode::Skip),
        1 => Some(OverwriteMode::Fail),
        2 => Some(OverwriteMode::Replace),
        _ => None,
    }
}

fn print_conversion_summary(choices: &ConversionChoices) -> Result<()> {
    let term = Term::stdout();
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
    writeln_steps(&term, "Gewählt:")?;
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

/// Parst Dateiauswahl per Text (Tests): `A`, `1`, `1,3`.
#[cfg(test)]
fn parse_file_selection(line: &str, file_count: usize) -> std::result::Result<Vec<usize>, &'static str> {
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

/// Parst Konvertierungszeile per Text (Tests); leer = Standard both + skip.
#[cfg(test)]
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
    fn format_menu_indices() {
        assert_eq!(format_from_menu_index(0), Some(OutputFormat::Md));
        assert_eq!(format_from_menu_index(2), Some(OutputFormat::Both));
        assert_eq!(format_from_menu_index(9), None);
    }

    #[test]
    fn overwrite_menu_indices() {
        assert_eq!(overwrite_from_menu_index(2), Some(OverwriteMode::Replace));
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

    #[test]
    fn file_list_label_contains_name_and_kind() {
        let label = file_list_label(&ScannedMailFile {
            path: PathBuf::from("/tmp/test.eml"),
            kind: MailFileKind::Eml,
        });
        assert!(label.contains("test.eml"));
        assert!(label.contains("(eml)"));
    }
}
