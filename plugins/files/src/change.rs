//! What changes: write, rename in a batch, move, delete. Nothing but `write`
//! replaces a file, and `write` returns what it changed.

use std::collections::HashSet;
use std::fs;
use std::io::Write as _;
use std::path::Path;

use renamore::rename_exclusive;
use serde::Deserialize;
use similar::TextDiff;

use crate::bin::{self, Recycled};
use crate::error::FilesError;
use crate::path::{TEXT_MAX_BYTES, absolute, found, free_for, name, text};

// One module per system (ADR-0234): the rights a new file gets.
#[cfg(unix)]
mod unix;
#[cfg(unix)]
use self::unix as system;

#[cfg(not(unix))]
mod other;
#[cfg(not(unix))]
use self::other as system;

/// One rename of a batch: two bare names of the same folder.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rename {
    /// The name as it is.
    pub from: String,
    /// The name wanted.
    pub to: String,
}

/// From how many bytes a file is long enough for a write to keep half of its
/// text at least (proposed): a list or a short note is rewritten freely.
const LONG_BYTES: usize = 2_000;

/// Writes `content` to the file and returns the unified diff of the change.
/// A file that is not small UTF-8 text is left alone: its change could not
/// be shown, nor undone. So is a long one that would lose more than half of
/// its text: a model given a part of a file, or a few sentences of it, writes
/// that part back as the whole (ADR-0236).
///
/// # Errors
///
/// The path or the content is refused, or the system fails.
pub fn write(path: &str, content: &str) -> Result<String, FilesError> {
    let target = absolute(path)?;
    if content.len() as u64 > TEXT_MAX_BYTES {
        return Err(FilesError::TooLarge {
            path: target.to_owned(),
            max: TEXT_MAX_BYTES,
        });
    }
    let old = match fs::symlink_metadata(target) {
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => None,
        Err(err) => return Err(FilesError::io(target)(err)),
        Ok(metadata) => Some((text(target)?, metadata.permissions())),
    };
    if old.as_ref().is_some_and(|(_, mode)| mode.readonly()) {
        return Err(FilesError::ReadOnly(target.to_owned()));
    }
    let long = old.as_ref().map(|(text, _)| text.len());
    if long.is_some_and(|long| long > LONG_BYTES && content.len() < long / 2) {
        return Err(FilesError::LosesText(target.to_owned()));
    }
    let Some(folder) = target.parent() else {
        return Err(FilesError::NotAFile(target.to_owned()));
    };
    // A temporary file, synced, then renamed: never a half-written file.
    let mut file = system::temporary(folder).map_err(FilesError::io(folder))?;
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
        free_for(&source, &target)?;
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
    free_for(source, target)?;
    rename_exclusive(source, target).map_err(FilesError::io(source))?;
    Ok(format!("Moved to {to}."))
}

/// Deletes one file or one empty folder for good. A folder that holds
/// something goes to the recycle bin with its content, and only
/// `with_content`: the gate says so when the user approved it (ADR-0239),
/// and a folder filled since is left as it is.
///
/// # Errors
///
/// The path is refused, the folder holds something and `with_content` is
/// `false`, the recycle bin does not take the folder, or the
/// system fails.
pub fn delete(path: &str, with_content: bool) -> Result<String, FilesError> {
    Ok(remove(absolute(path)?, with_content)?.told(path))
}

/// What [`delete`] did of its target.
#[derive(Debug, PartialEq, Eq)]
enum Removed {
    /// A file or an empty folder, deleted for good.
    ForGood,
    /// A filled folder, given to the recycle bin.
    Recycled(Recycled),
}

impl Removed {
    /// What the model reads of it, for `path`.
    fn told(&self, path: &str) -> String {
        match self {
            Self::ForGood => format!("Deleted {path}."),
            Self::Recycled(Recycled::InBin(_)) => format!(
                "Moved {path} and everything in it to the recycle bin, where the user can \
                 restore it."
            ),
            Self::Recycled(Recycled::Unseen) => format!(
                "{path} and everything in it are no longer there, but they were not seen in the \
                 recycle bin: they may be deleted for good. Tell the user so, and to look in the \
                 recycle bin. Never say that they can be restored."
            ),
        }
    }
}

/// [`delete`], on a checked path.
fn remove(target: &Path, with_content: bool) -> Result<Removed, FilesError> {
    if !found(target)?.is_dir() {
        if with_content {
            return Err(FilesError::NoLongerAFolder(target.to_owned()));
        }
        fs::remove_file(target).map_err(FilesError::io(target))?;
        return Ok(Removed::ForGood);
    }
    let mut entries = fs::read_dir(target).map_err(FilesError::io(target))?;
    let filled = entries.next().is_some();
    // Windows does not move a folder someone still lists.
    drop(entries);
    if filled && !with_content {
        return Err(FilesError::NotEmpty(target.to_owned()));
    }
    if filled {
        return bin::recycle(target).map(Removed::Recycled);
    }
    fs::remove_dir(target).map_err(FilesError::io(target))?;
    Ok(Removed::ForGood)
}

#[cfg(test)]
mod tests;
