//! A TOML file on disk: parsed into a type, or replaced whole. The leaf
//! `config`, `config_store` and `permissions` share.

use std::fs;
use std::io::{self, Write};
use std::path::Path;

use serde::de::DeserializeOwned;
use tempfile::NamedTempFile;

use crate::error::{Result, StorageError};

/// Parses `text`, the content of the TOML file at `path`.
pub(crate) fn parse<T: DeserializeOwned>(path: &Path, text: &str) -> Result<T> {
    toml::from_str(text).map_err(|source| StorageError::toml_read(path, text, source))
}

/// The TOML file at `path` read into `T`; `None` when the file does not
/// exist.
pub(crate) fn read<T: DeserializeOwned>(path: &Path) -> Result<Option<T>> {
    read_text(path)?.map(|text| parse(path, &text)).transpose()
}

/// The text of `path`; `None` when the file does not exist.
pub(crate) fn read_text(path: &Path) -> Result<Option<String>> {
    match fs::read_to_string(path) {
        Ok(text) => Ok(Some(text)),
        Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(source) => Err(StorageError::io(path, source)),
    }
}

/// Replaces `path` with `text`, atomically (see [`write_atomic`]).
pub(crate) fn write_text(path: &Path, text: &str) -> Result<()> {
    write_atomic(path, text.as_bytes()).map_err(|source| StorageError::io(path, source))
}

/// Replaces `path` with `bytes`, atomically.
///
/// The bytes go to a temporary file with a unique name next to `path` (a
/// rename stays on one volume), flushed to the disk with `sync_all` so the
/// rename never exposes an empty or truncated file after a power loss, then
/// renamed over `path` (`persist`: `MoveFileExW` with
/// `MOVEFILE_REPLACE_EXISTING` on Windows). A temporary file that is not
/// persisted is deleted.
///
/// No test covers the power loss: it cannot be simulated in a unit test,
/// and the tools that test crash safety only run on Linux. The rename
/// itself is not written through, so a power loss right after a save can
/// bring back the previous file, complete.
fn write_atomic(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let folder = match path.parent() {
        Some(folder) if !folder.as_os_str().is_empty() => folder,
        _ => Path::new("."),
    };
    let mut file = NamedTempFile::new_in(folder)?;
    file.write_all(bytes)?;
    file.as_file().sync_all()?;
    file.persist(path).map_err(|err| err.error)?;
    Ok(())
}
