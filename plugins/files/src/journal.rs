//! The plugin's journal: the last changes it made to the user's files, for
//! `files.recent` and the plugin's window. It keeps the kind of each change,
//! its paths and its time, never a content, in `files-journal.json` of the
//! plugin's own folder, on this computer only.

use std::collections::VecDeque;
use std::fs;
use std::io::{self, Write as _};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use tempfile::NamedTempFile;

use crate::error::FilesError;

/// The most changes the journal keeps; the oldest goes first.
pub const JOURNAL_MAX: usize = 50;

/// Name of the file in the plugin's folder.
pub(crate) const FILE_NAME: &str = "files-journal.json";

/// The version this build writes and reads.
const VERSION: u32 = 1;

/// What a change did.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Action {
    /// A file written, made or replaced (`files.write`).
    Write,
    /// A file renamed in its folder (`files.rename`).
    Rename,
    /// A file or a folder moved (`files.move`).
    Move,
    /// A file or a folder deleted, a folder that held something to the
    /// recycle bin (`files.delete`).
    Delete,
}

/// One change: what it did, to which path, and where to for a rename or a
/// move.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Change {
    /// When it was done, in seconds since 1970-01-01 UTC.
    pub at: u64,
    /// What it did.
    pub action: Action,
    /// The path it acted on.
    pub path: String,
    /// The new path of a rename or a move.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to: Option<String>,
}

impl Change {
    /// A change done now.
    pub(crate) fn now(action: Action, path: impl Into<String>, to: Option<String>) -> Self {
        // A clock set before 1970 reads as 1970: the order of the journal
        // is its own, never the clock's.
        let at = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |since| since.as_secs());
        Self {
            at,
            action,
            path: path.into(),
            to,
        }
    }
}

/// The changes, oldest first, [`JOURNAL_MAX`] at most.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Journal {
    changes: VecDeque<Change>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct File {
    version: u32,
    #[serde(default)]
    changes: Vec<Change>,
}

impl Journal {
    /// Adds `changes` in their order, the oldest dropped past
    /// [`JOURNAL_MAX`].
    pub(crate) fn add(&mut self, changes: impl IntoIterator<Item = Change>) {
        for change in changes {
            if self.changes.len() == JOURNAL_MAX {
                self.changes.pop_front();
            }
            self.changes.push_back(change);
        }
    }

    /// The changes, newest first.
    pub(crate) fn newest_first(&self) -> impl Iterator<Item = &Change> {
        self.changes.iter().rev()
    }

    /// The journal of `folder`; no file means an empty one.
    ///
    /// # Errors
    ///
    /// [`FilesError::Io`] when the file cannot be read,
    /// [`FilesError::Unreadable`] when it is not one this build can use.
    /// Blocking.
    pub(crate) fn load(folder: &Path) -> Result<Self, FilesError> {
        let path = folder.join(FILE_NAME);
        let bytes = match fs::read(&path) {
            Ok(bytes) => bytes,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Self::default()),
            Err(source) => return Err(FilesError::Io { path, source }),
        };
        let file: File =
            serde_json::from_slice(&bytes).map_err(|error| FilesError::Unreadable {
                path: path.clone(),
                reason: format!(
                    "{:?} at line {}, column {}",
                    error.classify(),
                    error.line(),
                    error.column()
                ),
            })?;
        if file.version != VERSION {
            return Err(FilesError::Unreadable {
                path,
                reason: format!(
                    "version {}, and this build reads version {VERSION}",
                    file.version
                ),
            });
        }
        let mut journal = Self::default();
        journal.add(file.changes);
        Ok(journal)
    }

    /// Writes the journal, crash safe: a temporary file in the same folder,
    /// synced, then renamed into place, as the other plugins write theirs.
    ///
    /// # Errors
    ///
    /// [`FilesError::Io`] when the folder or the file cannot be written.
    /// Blocking.
    pub(crate) fn save(&self, folder: &Path) -> Result<(), FilesError> {
        let path = folder.join(FILE_NAME);
        fs::create_dir_all(folder).map_err(FilesError::io(folder))?;
        let file = File {
            version: VERSION,
            changes: self.changes.iter().cloned().collect(),
        };
        let mut temporary = NamedTempFile::new_in(folder).map_err(FilesError::io(folder))?;
        serde_json::to_writer_pretty(&mut temporary, &file)
            .map_err(|error| FilesError::io(&path)(io::Error::other(error)))?;
        temporary.write_all(b"\n").map_err(FilesError::io(&path))?;
        temporary
            .as_file()
            .sync_all()
            .map_err(FilesError::io(&path))?;
        // `keep` then `std::fs::rename`: `persist` is refused on Windows
        // while the file is read, and `keep` clears the temporary attribute
        // first (`jarvis.reminders`' store).
        let kept = temporary
            .into_temp_path()
            .keep()
            .map_err(|error| FilesError::io(&path)(error.error))?;
        if let Err(source) = fs::rename(&kept, &path) {
            if let Err(cleanup) = fs::remove_file(&kept) {
                drop(cleanup);
            }
            return Err(FilesError::Io {
                path: PathBuf::from(&path),
                source,
            });
        }
        Ok(())
    }
}

/// `files.recent`'s text: the changes, newest first, as JSON.
pub(crate) fn recent_text(journal: &Journal) -> String {
    let changes: Vec<&Change> = journal.newest_first().collect();
    serde_json::json!({ "changes": changes }).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn change(n: u64) -> Change {
        Change {
            at: n,
            action: Action::Write,
            path: format!("/home/u/{n}.txt"),
            to: None,
        }
    }

    #[test]
    fn the_journal_keeps_the_last_changes_and_gives_the_newest_first() {
        let mut journal = Journal::default();
        journal.add((0..JOURNAL_MAX as u64 + 3).map(change));
        let kept: Vec<u64> = journal.newest_first().map(|one| one.at).collect();
        assert_eq!(kept.len(), JOURNAL_MAX);
        assert_eq!(kept.first(), Some(&(JOURNAL_MAX as u64 + 2)));
        assert_eq!(kept.last(), Some(&3));
    }

    #[test]
    fn a_journal_round_trips_and_a_foreign_version_is_refused() {
        let folder = tempfile::tempdir().unwrap();
        assert_eq!(Journal::load(folder.path()).unwrap(), Journal::default());
        let mut journal = Journal::default();
        journal.add([
            change(1),
            Change {
                at: 2,
                action: Action::Move,
                path: "/home/u/a.txt".to_owned(),
                to: Some("/home/u/b/a.txt".to_owned()),
            },
        ]);
        journal.save(folder.path()).unwrap();
        assert_eq!(Journal::load(folder.path()).unwrap(), journal);
        assert_eq!(
            recent_text(&journal),
            r#"{"changes":[{"action":"move","at":2,"path":"/home/u/a.txt","to":"/home/u/b/a.txt"},{"action":"write","at":1,"path":"/home/u/1.txt"}]}"#
        );
        fs::write(
            folder.path().join(FILE_NAME),
            r#"{"version": 9, "changes": []}"#,
        )
        .unwrap();
        assert!(matches!(
            Journal::load(folder.path()),
            Err(FilesError::Unreadable { .. })
        ));
    }

    #[test]
    fn a_stored_journal_longer_than_its_bound_keeps_its_newest_changes() {
        let folder = tempfile::tempdir().unwrap();
        let changes: Vec<Change> = (0..JOURNAL_MAX as u64 + 5).map(change).collect();
        let text = serde_json::json!({ "version": 1, "changes": changes }).to_string();
        fs::write(folder.path().join(FILE_NAME), text).unwrap();
        let journal = Journal::load(folder.path()).unwrap();
        assert_eq!(journal.newest_first().count(), JOURNAL_MAX);
        assert_eq!(journal.newest_first().last().map(|one| one.at), Some(5));
    }
}
