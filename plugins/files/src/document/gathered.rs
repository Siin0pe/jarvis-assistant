//! What every reader of a document shares: the text it gathers, bounded, and
//! how it stops.

use std::path::Path;

use bytesize::ByteSize;
use tokio_util::sync::CancellationToken;

use crate::error::FilesError;

/// The most the parts of a `ZIP` document may hold together once
/// decompressed, when a library reads them whatever their size (proposed).
pub(super) const UNPACKED_MAX_BYTES: u64 = 4 * jarvis_ooxml::MAX_PART_BYTES;

/// The text gathered so far, at most `max` bytes of it.
pub(super) struct Gathered {
    text: String,
    max: usize,
    full: bool,
}

impl Gathered {
    pub(super) fn new(max: usize) -> Self {
        Self {
            text: String::new(),
            max,
            full: false,
        }
    }

    /// How many bytes it still takes.
    pub(super) fn room(&self) -> usize {
        self.max.saturating_sub(self.text.len())
    }

    /// Adds a line; `false` once the text is full, and nothing more is read.
    pub(super) fn line(&mut self, line: &str) -> bool {
        if self.full {
            return false;
        }
        let room = self.room();
        if line.len() < room {
            self.text.push_str(line);
            self.text.push('\n');
        } else {
            self.text.push_str(&line[..line.floor_char_boundary(room)]);
            self.full = true;
        }
        !self.full
    }

    pub(super) fn done(mut self) -> String {
        if self.full {
            let max = ByteSize(self.max as u64);
            let note = format!("\n[the text stops here: only its first {max} are given]");
            self.text.push_str(&note);
        }
        self.text
    }
}

pub(super) fn unreadable(path: &Path, error: &impl std::fmt::Display) -> FilesError {
    FilesError::Document {
        path: path.to_owned(),
        reason: error.to_string(),
    }
}

pub(super) fn wanted(cancel: &CancellationToken) -> Result<(), FilesError> {
    if cancel.is_cancelled() {
        return Err(FilesError::Cancelled);
    }
    Ok(())
}
