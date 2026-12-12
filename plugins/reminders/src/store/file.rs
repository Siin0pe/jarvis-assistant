//! `reminders.json` on disk: its format, its version, and the crash-safe
//! write. The rules about which reminder comes due are `store.rs`'s.

use std::collections::HashSet;
use std::fs;
use std::io::{self, Write as _};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use tempfile::NamedTempFile;

use super::Store;
use crate::error::RemindersError;
use crate::model::Reminder;

/// Name of the file in the plugin's folder.
pub(crate) const FILE_NAME: &str = "reminders.json";

/// The version this build writes and reads.
const VERSION: u32 = 1;

/// `reminders.json`: every reminder, with the file's version.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct File {
    /// The format's version.
    version: u32,
    /// The reminders.
    #[serde(default)]
    reminders: Vec<Reminder>,
}

impl Store {
    /// Reads the reminders of `folder`; no file means no reminder.
    ///
    /// # Errors
    ///
    /// [`RemindersError::Io`] when the file cannot be read, and
    /// [`RemindersError::Unreadable`], [`RemindersError::Version`],
    /// [`RemindersError::Stored`] when it is not one this build can use.
    pub(crate) fn load(folder: &Path) -> Result<Self, RemindersError> {
        let path = folder.join(FILE_NAME);
        let bytes = match fs::read(&path) {
            Ok(bytes) => bytes,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Self::default()),
            Err(source) => return Err(RemindersError::Io { path, source }),
        };
        let file: File =
            serde_json::from_slice(&bytes).map_err(|error| RemindersError::Unreadable {
                path: path.clone(),
                kind: error.classify(),
                line: error.line(),
                column: error.column(),
            })?;
        if file.version != VERSION {
            return Err(RemindersError::Version {
                path,
                found: file.version,
                expected: VERSION,
            });
        }
        let mut ids = HashSet::new();
        let mut problem = None;
        for reminder in &file.reminders {
            if let Err(error) = reminder.check() {
                problem = Some(error.to_string());
                break;
            }
            if !ids.insert(reminder.id.as_str()) {
                problem = Some(format!("the id {:?} is held twice", reminder.id));
                break;
            }
        }
        if let Some(reason) = problem {
            return Err(RemindersError::Stored { path, reason });
        }
        Ok(Self {
            reminders: file.reminders,
        })
    }

    /// Writes every reminder, crash safe: a temporary file in the same
    /// folder, synced, then renamed into place.
    ///
    /// # Errors
    ///
    /// [`RemindersError::Save`] when the folder or the file cannot be
    /// written.
    pub(crate) fn save(&self, folder: &Path) -> Result<(), RemindersError> {
        let path = folder.join(FILE_NAME);
        fs::create_dir_all(folder).map_err(saving(folder))?;
        let file = File {
            version: VERSION,
            reminders: self.reminders.clone(),
        };
        let mut temporary = NamedTempFile::new_in(folder).map_err(saving(folder))?;
        serde_json::to_writer_pretty(&mut temporary, &file).map_err(|error| {
            RemindersError::Save {
                path: path.clone(),
                source: io::Error::other(error),
            }
        })?;
        temporary.write_all(b"\n").map_err(saving(&path))?;
        temporary.as_file().sync_all().map_err(saving(&path))?;
        // `std::fs::rename`, not `NamedTempFile::persist`: on Windows,
        // `persist` calls `MoveFileExW`, refused (access denied) while anyone
        // reads `reminders.json`, and std renames with POSIX semantics since
        // Rust 1.85 (rust-lang/rust#131072), which replace a file open with
        // `FILE_SHARE_DELETE`, as std opens every file (JAR-259).
        // `keep` comes first: on Windows it clears the temporary attribute
        // `tempfile` set, which a rename would carry over to the file.
        let kept = temporary
            .into_temp_path()
            .keep()
            .map_err(|error| RemindersError::Save {
                path: path.clone(),
                source: error.error,
            })?;
        if let Err(source) = fs::rename(&kept, &path) {
            if fs::remove_file(&kept).is_err() {
                // A leftover temporary file is harmless: the next load
                // reads `reminders.json` only. The rename's error is the
                // one to report.
            }
            return Err(RemindersError::Save { path, source });
        }
        Ok(())
    }
}

/// Wraps an I/O failure while saving.
fn saving(path: impl Into<PathBuf>) -> impl FnOnce(io::Error) -> RemindersError {
    let path = path.into();
    move |source| RemindersError::Save { path, source }
}
