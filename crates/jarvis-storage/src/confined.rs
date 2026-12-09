//! Keeping a read inside a folder, links followed.

use std::fs;
use std::path::{Path, PathBuf};

use crate::error::{Result, StorageError};

/// `path` resolved, links followed, when it stays inside `root`, itself
/// already resolved.
///
/// # Errors
///
/// [`StorageError::Io`] when `path` cannot be resolved (missing included),
/// [`StorageError::OutsidePlugin`] when it leads anywhere else, `root`
/// itself included.
pub(crate) fn inside(root: &Path, path: &Path) -> Result<PathBuf> {
    let resolved = fs::canonicalize(path).map_err(|source| StorageError::io(path, source))?;
    if resolved != root && resolved.starts_with(root) {
        Ok(resolved)
    } else {
        Err(StorageError::OutsidePlugin(path.to_path_buf()))
    }
}
