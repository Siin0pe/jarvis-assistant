//! A text file put in place of another: whole or not at all, the previous
//! version in the recycle bin, and what changed.

use std::fs::{Metadata, Permissions};
use std::io::Write as _;
use std::path::Path;

use renamore::rename_exclusive;
use serde::Serialize;
use similar::{ChangeTag, TextDiff};
use tempfile::NamedTempFile;

use crate::bin::Recycled;
use crate::error::FilesError;
use crate::path::text;

mod contract;

// One module per system (ADR-0234): the rights a new file gets.
#[cfg(unix)]
mod unix;
#[cfg(windows)]
mod windows;

use contract::NewFile as _;
#[cfg(unix)]
use unix::SystemNewFile;
#[cfg(windows)]
use windows::SystemNewFile;

/// What a write or an edit changed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Edited {
    /// The unified diff, or that nothing changed.
    pub diff: String,
    /// The lines added and removed.
    pub lines: ChangedLines,
}

/// The lines a change added to a file and removed from it, as the core reads
/// them for the receipt.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct ChangedLines {
    /// The lines added.
    pub added: u32,
    /// The lines removed.
    pub removed: u32,
}

/// A text file as it is, before it is replaced.
pub(crate) struct Current {
    /// Its text.
    pub(crate) text: String,
    mode: Permissions,
}

impl Current {
    /// The file at `target`, whose metadata is `metadata`; refused when it is
    /// read-only or not small UTF-8 text.
    pub(crate) fn of(target: &Path, metadata: &Metadata) -> Result<Self, FilesError> {
        let text = text(target)?;
        let mode = metadata.permissions();
        if mode.readonly() {
            return Err(FilesError::ReadOnly(target.to_owned()));
        }
        Ok(Self { text, mode })
    }
}

/// Puts `content` at `target`, where `old` is, given to `recycle` first;
/// returns what changed.
pub(crate) fn save(
    target: &Path,
    old: Option<Current>,
    content: &str,
    recycle: impl FnOnce(&Path) -> Result<Recycled, FilesError>,
) -> Result<Edited, FilesError> {
    let label = target.to_string_lossy();
    let (before, mode) = old.map(|old| (old.text, old.mode)).unzip();
    if before.as_deref() == Some(content) {
        return Ok(Edited {
            diff: format!("{label} is unchanged."),
            lines: ChangedLines {
                added: 0,
                removed: 0,
            },
        });
    }
    let file = ready(target, content, mode.as_ref())?;
    match before.as_deref() {
        None => put(file, target)?,
        // No text to lose.
        Some("") => {
            file.persist(target)
                .map_err(|err| FilesError::io(target)(err.error))?;
        }
        Some(before) => match recycle(target)? {
            Recycled::InBin(binned) => put(file, target).map_err(|refused| {
                // Back in its place, unless something else took it: it is
                // then still in the bin.
                match rename_exclusive(&binned, target) {
                    Ok(()) => refused,
                    Err(_taken) => FilesError::LeftInBin {
                        // Copies, here and below: what is returned owns its path.
                        path: target.to_owned(),
                        source: Box::new(refused),
                    },
                }
            })?,
            Recycled::Unseen => {
                put(ready(target, before, mode.as_ref())?, target)?;
                return Err(FilesError::NotKept {
                    path: target.to_owned(),
                    reason: "it was not seen there".to_owned(),
                });
            }
        },
    }
    let diff = TextDiff::from_lines(before.as_deref().unwrap_or_default(), content);
    let count = |tag| {
        let lines = diff.iter_all_changes().filter(|line| line.tag() == tag);
        u32::try_from(lines.count()).unwrap_or(u32::MAX)
    };
    Ok(Edited {
        diff: diff.unified_diff().header(&label, &label).to_string(),
        lines: ChangedLines {
            added: count(ChangeTag::Insert),
            removed: count(ChangeTag::Delete),
        },
    })
}

/// A temporary file beside `target` that holds `content`, synced, with the
/// rights `mode`: renamed into place, it is never half written.
fn ready(
    target: &Path,
    content: &str,
    mode: Option<&Permissions>,
) -> Result<NamedTempFile, FilesError> {
    let Some(folder) = target.parent() else {
        return Err(FilesError::NotAFile(target.to_owned()));
    };
    let mut file = SystemNewFile::temporary(folder).map_err(FilesError::io(folder))?;
    file.write_all(content.as_bytes())
        .map_err(FilesError::io(target))?;
    if let Some(mode) = mode {
        file.as_file()
            .set_permissions(mode.clone())
            .map_err(FilesError::io(target))?;
    }
    file.as_file().sync_all().map_err(FilesError::io(target))?;
    Ok(file)
}

/// Gives `file` the name `target`, where nothing is.
fn put(file: NamedTempFile, target: &Path) -> Result<(), FilesError> {
    file.persist_noclobber(target)
        .map(drop)
        .map_err(|err| FilesError::io(target)(err.error))
}
