//! What changes: write, rename in a batch, move, delete. Nothing but `write`
//! replaces a file, and `write` returns what it changed.

use std::collections::HashSet;
use std::fs;
use std::io::Write as _;
use std::path::Path;

use renamore::rename_exclusive;
use serde::Deserialize;
use similar::TextDiff;
use tempfile::NamedTempFile;

use crate::error::FilesError;
use crate::path::{READ_MAX_BYTES, absolute, found, free, name, text};

/// One rename of a batch: two bare names of the same folder.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rename {
    /// The name as it is.
    pub from: String,
    /// The name wanted.
    pub to: String,
}

/// Writes `content` to the file and returns the unified diff of the change.
/// A file that is not small UTF-8 text is left alone: its change could not
/// be shown, nor undone.
///
/// # Errors
///
/// The path or the content is refused, or the system fails.
pub fn write(path: &str, content: &str) -> Result<String, FilesError> {
    let target = absolute(path)?;
    if content.len() as u64 > READ_MAX_BYTES {
        return Err(FilesError::TooLarge(target.to_owned()));
    }
    let old = match fs::symlink_metadata(target) {
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => None,
        Err(err) => return Err(FilesError::io(target)(err)),
        Ok(metadata) => Some((text(target)?, metadata.permissions())),
    };
    if old.as_ref().is_some_and(|(_, mode)| mode.readonly()) {
        return Err(FilesError::ReadOnly(target.to_owned()));
    }
    let Some(folder) = target.parent() else {
        return Err(FilesError::NotAFile(target.to_owned()));
    };
    // A temporary file, synced, then renamed: never a half-written file.
    let mut file = temporary(folder).map_err(FilesError::io(folder))?;
    file.write_all(content.as_bytes())
        .map_err(FilesError::io(target))?;
    if let Some((_, mode)) = &old {
        file.as_file()
            .set_permissions(mode.clone())
            .map_err(FilesError::io(target))?;
    }
    file.as_file().sync_all().map_err(FilesError::io(target))?;
    let persisted = if old.is_some() {
        file.persist(target)
    } else {
        file.persist_noclobber(target)
    };
    persisted.map_err(|err| FilesError::io(target)(err.error))?;
    let before = old.as_ref().map_or("", |(text, _)| text.as_str());
    let label = target.to_string_lossy();
    let diff = TextDiff::from_lines(before, content)
        .unified_diff()
        .header(&label, &label)
        .to_string();
    if diff.is_empty() {
        return Ok(format!("{label} is unchanged."));
    }
    Ok(diff)
}

/// A new file gets the rights any program's new file gets, not the owner-only
/// ones of a temporary file.
#[cfg(unix)]
fn temporary(folder: &Path) -> std::io::Result<NamedTempFile> {
    use std::os::unix::fs::PermissionsExt as _;
    // The process's umask still applies.
    tempfile::Builder::new()
        .permissions(fs::Permissions::from_mode(0o666))
        .tempfile_in(folder)
}

#[cfg(not(unix))]
fn temporary(folder: &Path) -> std::io::Result<NamedTempFile> {
    NamedTempFile::new_in(folder)
}

/// Renames files of one folder. The whole batch is checked first; no file is
/// overwritten, so a swap or a chain is refused.
///
/// # Errors
///
/// A name is refused, a source is missing or a target taken (nothing is
/// renamed), or the system fails part way ([`FilesError::Partly`]).
pub fn rename(folder: &str, renames: &[Rename]) -> Result<String, FilesError> {
    let folder = absolute(folder)?;
    found(folder)?;
    if renames.is_empty() {
        return Err(FilesError::Empty("the list of renames"));
    }
    let mut named = HashSet::new();
    let mut pairs = Vec::with_capacity(renames.len());
    for Rename { from, to } in renames {
        let source = folder.join(name(from)?);
        let target = folder.join(name(to)?);
        for one in [from, to] {
            if !named.insert(one.as_str()) {
                return Err(FilesError::Twice(one.clone()));
            }
        }
        // A link is renamed as itself: its target is not touched.
        fs::symlink_metadata(&source).map_err(FilesError::io(&source))?;
        free(&target)?;
        pairs.push((source, target));
    }
    for (done, (source, target)) in pairs.iter().enumerate() {
        // The system refuses a target taken since the check.
        rename_exclusive(source, target).map_err(|err| FilesError::Partly {
            done,
            source: Box::new(FilesError::io(source)(err)),
        })?;
    }
    Ok(format!("{} renamed.", pairs.len()))
}

/// Moves a file or a folder to a path where nothing is. On the same volume
/// only: nothing is copied then deleted.
///
/// # Errors
///
/// A path is refused, the target is taken, or the system fails.
pub fn move_to(from: &str, to: &str) -> Result<String, FilesError> {
    let source = absolute(from)?;
    let target = absolute(to)?;
    found(source)?;
    free(target)?;
    rename_exclusive(source, target).map_err(FilesError::io(source))?;
    Ok(format!("Moved to {to}."))
}

/// Deletes one file or one empty folder, never a tree.
///
/// # Errors
///
/// The path is refused, the folder is not empty, or the system fails.
pub fn delete(path: &str) -> Result<String, FilesError> {
    let target = absolute(path)?;
    let removed = if found(target)?.is_dir() {
        fs::remove_dir(target)
    } else {
        fs::remove_file(target)
    };
    removed.map_err(FilesError::io(target))?;
    Ok(format!("Deleted {path}."))
}

#[cfg(test)]
mod tests;
