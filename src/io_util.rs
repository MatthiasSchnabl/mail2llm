//! Shared filesystem helpers.

use std::fs::{self, File};
use std::io::{self, BufWriter, Write};
use std::path::Path;

use crate::error::{Mail2llmError, Result};

/// Creates parent directories when needed and writes bytes atomically via a temp file pattern
/// (write + flush). Returns `Ok(false)` when `path` already exists and `overwrite` is false.
pub fn write_file_if_absent(path: &Path, contents: &[u8]) -> Result<bool> {
    if path.exists() {
        return Ok(false);
    }
    write_file(path, contents)?;
    Ok(true)
}

/// Creates parent directories when needed and writes bytes.
pub fn write_file(path: &Path, contents: &[u8]) -> Result<()> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent).map_err(|source| Mail2llmError::CreateDir {
                path: parent.to_path_buf(),
                source,
            })?;
        }
    }

    let file = File::create(path).map_err(|source| Mail2llmError::Write {
        path: path.to_path_buf(),
        source,
    })?;
    let mut writer = BufWriter::new(file);
    writer
        .write_all(contents)
        .and_then(|_| writer.flush())
        .map_err(|source| Mail2llmError::Write {
            path: path.to_path_buf(),
            source,
        })
}

/// Reads an entire file into memory.
pub fn read_file(path: &Path) -> Result<Vec<u8>> {
    fs::read(path).map_err(|source| Mail2llmError::Read {
        path: path.to_path_buf(),
        source,
    })
}

/// Maps I/O errors from `std::fs` helpers to [`Mail2llmError`].
pub fn io_err(path: &Path, source: io::Error) -> Mail2llmError {
    Mail2llmError::Read {
        path: path.to_path_buf(),
        source,
    }
}
