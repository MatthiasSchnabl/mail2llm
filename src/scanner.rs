//! Input file and directory scanning for `.eml`, `.msg`, and `.pdf` files.

use std::fs;
use std::path::{Path, PathBuf};

use walkdir::WalkDir;

/// Supported mail file kinds detected by the scanner.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MailFileKind {
    /// RFC 822 / MIME `.eml` file.
    Eml,
    /// Outlook `.msg` file.
    Msg,
    /// PDF document.
    Pdf,
}

/// A mail file discovered during scanning.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScannedMailFile {
    pub path: PathBuf,
    pub kind: MailFileKind,
}

/// Non-fatal issue encountered while scanning.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScanWarning {
    pub path: PathBuf,
    pub message: String,
}

/// Aggregated scan output.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ScanResult {
    pub files: Vec<ScannedMailFile>,
    pub warnings: Vec<ScanWarning>,
}

/// Options controlling directory traversal.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScanOptions {
    pub recursive: bool,
}

/// Scan `input` for `.eml`, `.msg`, and `.pdf` files.
pub fn scan(input: &Path, options: ScanOptions) -> ScanResult {
    let mut result = ScanResult::default();

    if input.is_file() {
        inspect_file(input, &mut result);
        sort_result(&mut result);
        return result;
    }

    if input.is_dir() {
        if options.recursive {
            scan_dir_recursive(input, &mut result);
        } else {
            scan_dir_flat(input, &mut result);
        }
        sort_result(&mut result);
        return result;
    }

    result.warnings.push(ScanWarning {
        path: input.to_path_buf(),
        message: "input path is not a regular file or directory".into(),
    });
    result
}

fn scan_dir_flat(dir: &Path, result: &mut ScanResult) {
    let entries = match fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(err) => {
            result.warnings.push(ScanWarning {
                path: dir.to_path_buf(),
                message: format!("failed to read directory: {err}"),
            });
            return;
        }
    };

    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            continue;
        }
        if is_symlink(&path) {
            continue;
        }
        inspect_file(&path, result);
    }
}

fn scan_dir_recursive(dir: &Path, result: &mut ScanResult) {
    for entry in WalkDir::new(dir)
        .follow_links(false)
        .min_depth(1)
        .into_iter()
        .filter_map(Result::ok)
    {
        if entry.file_type().is_dir() {
            continue;
        }
        let path = entry.into_path();
        if is_symlink(&path) {
            continue;
        }
        inspect_file(&path, result);
    }
}

fn inspect_file(path: &Path, result: &mut ScanResult) {
    if is_symlink(path) {
        return;
    }

    match classify_mail_file(path) {
        Some(kind) => result.files.push(ScannedMailFile {
            path: path.to_path_buf(),
            kind,
        }),
        None => {
            if path.is_file() {
                result.warnings.push(ScanWarning {
                    path: path.to_path_buf(),
                    message: "unsupported file type; expected .eml, .msg, or .pdf".into(),
                });
            }
        }
    }
}

fn classify_mail_file(path: &Path) -> Option<MailFileKind> {
    let ext = path.extension()?.to_str()?;
    if ext.eq_ignore_ascii_case("eml") {
        Some(MailFileKind::Eml)
    } else if ext.eq_ignore_ascii_case("msg") {
        Some(MailFileKind::Msg)
    } else if ext.eq_ignore_ascii_case("pdf") {
        Some(MailFileKind::Pdf)
    } else {
        None
    }
}

fn is_symlink(path: &Path) -> bool {
    path.symlink_metadata()
        .map(|meta| meta.file_type().is_symlink())
        .unwrap_or(false)
}

fn sort_result(result: &mut ScanResult) {
    result
        .files
        .sort_by(|a, b| a.path.as_os_str().cmp(b.path.as_os_str()));
    result
        .warnings
        .sort_by(|a, b| a.path.as_os_str().cmp(b.path.as_os_str()));
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[test]
    fn recognizes_eml() {
        let tmp = TempDir::new().unwrap();
        let path = tmp.path().join("mail.eml");
        std::fs::File::create(&path).unwrap();

        let result = scan(tmp.path(), ScanOptions { recursive: false });
        assert_eq!(result.files.len(), 1);
        assert_eq!(result.files[0].kind, MailFileKind::Eml);
        assert_eq!(result.files[0].path, path);
        assert!(result.warnings.is_empty());
    }

    #[test]
    fn recognizes_msg() {
        let tmp = TempDir::new().unwrap();
        let path = tmp.path().join("mail.msg");
        std::fs::File::create(&path).unwrap();

        let result = scan(tmp.path(), ScanOptions { recursive: false });
        assert_eq!(result.files.len(), 1);
        assert_eq!(result.files[0].kind, MailFileKind::Msg);
    }

    #[test]
    fn recognizes_case_insensitive_extensions() {
        let tmp = TempDir::new().unwrap();
        std::fs::File::create(tmp.path().join("a.EML")).unwrap();
        std::fs::File::create(tmp.path().join("b.MSG")).unwrap();

        let result = scan(tmp.path(), ScanOptions { recursive: false });
        assert_eq!(result.files.len(), 2);
        assert!(result.files.iter().any(|f| f.kind == MailFileKind::Eml));
        assert!(result.files.iter().any(|f| f.kind == MailFileKind::Msg));
    }

    #[test]
    fn unknown_file_produces_warning() {
        let tmp = TempDir::new().unwrap();
        std::fs::File::create(tmp.path().join("readme.txt")).unwrap();

        let result = scan(tmp.path(), ScanOptions { recursive: false });
        assert!(result.files.is_empty());
        assert_eq!(result.warnings.len(), 1);
        assert!(result.warnings[0].message.contains("unsupported"));
    }

    #[test]
    fn non_recursive_skips_subdirectories() {
        let tmp = TempDir::new().unwrap();
        std::fs::File::create(tmp.path().join("top.eml")).unwrap();
        let sub = tmp.path().join("nested");
        std::fs::create_dir(&sub).unwrap();
        std::fs::File::create(sub.join("nested.eml")).unwrap();

        let result = scan(tmp.path(), ScanOptions { recursive: false });
        assert_eq!(result.files.len(), 1);
        assert_eq!(result.files[0].path.file_name().unwrap(), "top.eml");
    }

    #[test]
    fn recursive_includes_subdirectories() {
        let tmp = TempDir::new().unwrap();
        std::fs::File::create(tmp.path().join("top.eml")).unwrap();
        let sub = tmp.path().join("nested");
        std::fs::create_dir(&sub).unwrap();
        std::fs::File::create(sub.join("nested.eml")).unwrap();

        let result = scan(tmp.path(), ScanOptions { recursive: true });
        assert_eq!(result.files.len(), 2);
    }

    #[test]
    fn single_input_file_eml() {
        let tmp = TempDir::new().unwrap();
        let path = tmp.path().join("one.eml");
        std::fs::File::create(&path).unwrap();

        let result = scan(&path, ScanOptions { recursive: false });
        assert_eq!(result.files.len(), 1);
        assert!(result.warnings.is_empty());
    }

    #[test]
    fn single_input_file_pdf() {
        let tmp = TempDir::new().unwrap();
        let path = tmp.path().join("notes.pdf");
        std::fs::File::create(&path).unwrap();

        let result = scan(&path, ScanOptions { recursive: false });
        assert_eq!(result.files.len(), 1);
        assert_eq!(result.files[0].kind, MailFileKind::Pdf);
        assert!(result.warnings.is_empty());
    }

    #[test]
    fn mixed_known_and_unknown_files() {
        let tmp = TempDir::new().unwrap();
        std::fs::File::create(tmp.path().join("a.eml")).unwrap();
        std::fs::File::create(tmp.path().join("b.txt")).unwrap();
        std::fs::File::create(tmp.path().join("c.msg")).unwrap();

        let result = scan(tmp.path(), ScanOptions { recursive: false });
        assert_eq!(result.files.len(), 2);
        assert_eq!(result.warnings.len(), 1);
    }
}
