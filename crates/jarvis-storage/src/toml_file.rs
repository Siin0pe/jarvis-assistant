//! A TOML file on disk: parsed into a type, or replaced whole. The leaf
//! `config`, `config_store` and `permissions` share.

use std::fs;
use std::io;
use std::path::Path;

use crate::atomic::write_atomic;
use crate::error::{Result, StorageError};
use serde::de::DeserializeOwned;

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
