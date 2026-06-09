//! Deterministic output path layout for converted mails.

use std::path::{Path, PathBuf};

/// All output paths derived from one mail source file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MailOutputPaths {
    /// Stem path under `output_dir` (no trailing extension).
    pub base: PathBuf,
}

impl MailOutputPaths {
    /// Computes output paths for `source_mail` relative to `input_root`.
    pub fn new(output_dir: &Path, input_root: &Path, source_mail: &Path) -> Self {
        Self {
            base: mail_base_path(output_dir, input_root, source_mail),
        }
    }

    pub fn markdown(&self) -> PathBuf {
        self.with_extension("md")
    }

    pub fn html(&self) -> PathBuf {
        self.with_extension("html")
    }

    pub fn assets_dir(&self) -> PathBuf {
        PathBuf::from(format!("{}.assets", self.base.display()))
    }

    pub fn manifest(&self) -> PathBuf {
        PathBuf::from(format!("{}.manifest.json", self.base.display()))
    }

    fn with_extension(&self, ext: &str) -> PathBuf {
        let mut path = self.base.clone();
        path.set_extension(ext);
        path
    }
}

fn mail_base_path(output_dir: &Path, input_root: &Path, source_mail: &Path) -> PathBuf {
    let file_name = source_mail
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("message");

    if input_root == source_mail || input_root.is_file() {
        return output_dir.join(file_name);
    }

    if let Ok(relative) = source_mail.strip_prefix(input_root) {
        if relative.as_os_str().is_empty() {
            return output_dir.join(file_name);
        }
        let mut path = output_dir.join(relative);
        path.set_extension("");
        return path;
    }

    output_dir.join(file_name)
}

/// Formats a path for portable output (forward slashes on all platforms).
pub fn portable_path_display(path: &Path) -> String {
    path.display().to_string().replace('\\', "/")
}

/// Relative path from `output_dir` when possible.
pub fn relative_output_path(output_dir: &Path, path: &Path) -> String {
    path.strip_prefix(output_dir)
        .map(portable_path_display)
        .unwrap_or_else(|_| portable_path_display(path))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nested_mail_paths_are_deterministic() {
        let out = PathBuf::from("/out");
        let input = PathBuf::from("/mails");
        let source = PathBuf::from("/mails/nested/mail.eml");
        let paths = MailOutputPaths::new(&out, &input, &source);
        assert_eq!(paths.markdown(), PathBuf::from("/out/nested/mail.md"));
        assert_eq!(paths.html(), PathBuf::from("/out/nested/mail.html"));
        assert_eq!(paths.assets_dir(), PathBuf::from("/out/nested/mail.assets"));
        assert_eq!(
            paths.manifest(),
            PathBuf::from("/out/nested/mail.manifest.json")
        );
    }

    #[test]
    fn single_file_input_flattens_to_output_dir() {
        let out = PathBuf::from("/out");
        let source = PathBuf::from("/mails/one.eml");
        let paths = MailOutputPaths::new(&out, &source, &source);
        assert_eq!(paths.markdown(), PathBuf::from("/out/one.md"));
    }
}
