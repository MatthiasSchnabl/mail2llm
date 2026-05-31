//! Output overwrite policy for rendered files and asset directories.

use std::fs;
use std::path::Path;

use clap::ValueEnum;

use crate::error::{Mail2llmError, Result};
use crate::io_util::write_file;

/// What to do when an output path already exists.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, ValueEnum)]
#[value(rename_all = "lower")]
pub enum OverwriteMode {
    /// Leave existing files unchanged (default).
    #[default]
    Skip,
    /// Abort with an error if any output path exists.
    Fail,
    /// Replace existing files and directories.
    Replace,
}

/// Result of a write attempt under an [`OverwriteMode`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WriteOutcome {
    Created,
    Skipped,
    Replaced,
}

impl WriteOutcome {
    pub fn was_written(self) -> bool {
        matches!(self, Self::Created | Self::Replaced)
    }
}

/// Writes a file according to `mode`.
pub fn write_output_file(
    path: &Path,
    contents: &[u8],
    mode: OverwriteMode,
) -> Result<WriteOutcome> {
    if path.exists() {
        match mode {
            OverwriteMode::Skip => return Ok(WriteOutcome::Skipped),
            OverwriteMode::Fail => {
                return Err(Mail2llmError::OutputExists {
                    path: path.to_path_buf(),
                });
            }
            OverwriteMode::Replace => {}
        }
    }
    let existed_before_write = path.exists();
    write_file(path, contents)?;
    Ok(if existed_before_write {
        WriteOutcome::Replaced
    } else {
        WriteOutcome::Created
    })
}

/// Ensures an asset directory is writable under `mode` (may remove an existing directory).
pub fn prepare_asset_directory(path: &Path, mode: OverwriteMode) -> Result<()> {
    if !path.exists() {
        return Ok(());
    }
    match mode {
        OverwriteMode::Skip => Ok(()),
        OverwriteMode::Fail => Err(Mail2llmError::OutputExists {
            path: path.to_path_buf(),
        }),
        OverwriteMode::Replace => {
            fs::remove_dir_all(path).map_err(|source| Mail2llmError::CreateDir {
                path: path.to_path_buf(),
                source,
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[test]
    fn skip_leaves_existing_file() {
        let temp = TempDir::new().unwrap();
        let path = temp.path().join("out.md");
        std::fs::write(&path, b"old").unwrap();
        let outcome = write_output_file(&path, b"new", OverwriteMode::Skip).unwrap();
        assert_eq!(outcome, WriteOutcome::Skipped);
        assert_eq!(std::fs::read(&path).unwrap(), b"old");
    }

    #[test]
    fn replace_overwrites_file() {
        let temp = TempDir::new().unwrap();
        let path = temp.path().join("out.md");
        std::fs::write(&path, b"old").unwrap();
        let outcome = write_output_file(&path, b"new", OverwriteMode::Replace).unwrap();
        assert_eq!(outcome, WriteOutcome::Replaced);
        assert_eq!(std::fs::read(&path).unwrap(), b"new");
    }
}
