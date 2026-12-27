//! The release notes of the version about to be installed, kept in a file
//! of the data folder until that version runs: the disk side of
//! the [`UpdateNotes`] port. In `jarvis-storage`, which owns the data folder,
//! written atomically, and read with every field known.

use std::fs;
use std::io;
use std::path::PathBuf;

use jarvis_protocol::UpdateNotes;
use serde::{Deserialize, Serialize};

use crate::atomic::write_atomic;

/// The name of the notes file in the data folder.
pub const UPDATE_NOTES_FILE: &str = "update-notes.json";

/// What the notes file holds.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Kept {
    version: String,
    notes: String,
}

/// The notes file at a path. Blocking.
#[derive(Debug, Clone)]
pub struct UpdateNotesFile {
    path: PathBuf,
}

impl UpdateNotesFile {
    /// The notes kept in `path`.
    #[must_use]
    pub fn new(path: PathBuf) -> Self {
        Self { path }
    }
}

impl UpdateNotes for UpdateNotesFile {
    fn keep(&self, version: &str, notes: &str) -> Result<(), String> {
        // Copies: the port lends both texts.
        let kept = Kept {
            version: version.to_owned(),
            notes: notes.to_owned(),
        };
        let json = serde_json::to_vec(&kept).map_err(|error| error.to_string())?;
        write_atomic(&self.path, &json).map_err(|error| format!("{}: {error}", self.path.display()))
    }

    fn take(&self, running: &str) -> Result<Option<String>, String> {
        let bytes = match fs::read(&self.path) {
            Ok(bytes) => bytes,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(format!("{}: {error}", self.path.display())),
        };
        let kept: Kept = match serde_json::from_slice(&bytes) {
            Ok(kept) => kept,
            Err(error) => {
                // Reported, then removed: a file no build can read would be
                // reported at every start. Its kind and place only, never
                // its text.
                let removed = fs::remove_file(&self.path).is_ok();
                return Err(format!(
                    "{}: not release notes ({:?} at line {}, column {}); removed: {removed}",
                    self.path.display(),
                    error.classify(),
                    error.line(),
                    error.column()
                ));
            }
        };
        if kept.version != running {
            return Ok(None);
        }
        // Shown once: a file that cannot be removed would show again.
        fs::remove_file(&self.path).map_err(|error| format!("{}: {error}", self.path.display()))?;
        Ok(Some(kept.notes))
    }
}

#[cfg(test)]
mod tests;
