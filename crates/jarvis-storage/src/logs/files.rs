//! The log files on disk (spec §6.6): where they go, when they rotate, how
//! many are kept, and the rotating file the logger writes to.

use std::fs;
use std::path::{Path, PathBuf};

use rolling_file::{BasicRollingFileAppender, RollingConditionBasic};

use crate::error::{Result, StorageError};

/// Name of the file being written; the rotated ones get `.1` (newest) to
/// `.N` (oldest) after it.
pub const LOG_FILE: &str = "jarvis.log";

/// Size at which the file is rotated: 10 MB (spec §6.6). The file is
/// rotated before the first line written once it reaches this size, so a
/// line is never cut in two and a file ends up at most one line over it.
/// When Windows refuses the rotation (another program holds a rotated file
/// open), the lines go on into the same file and the next line tries again;
/// if only the older renames were refused, the newest rotated file replaces
/// the one in its way, so older lines may go sooner than the count says.
pub const ROTATE_AT_BYTES: u64 = 10_000_000;

/// Log files kept on disk, the one being written included: 5 (decided by
/// the user, 2026-12-04). At most about 50 MB of logs.
pub const LOG_FILES_KEPT: usize = 5;

/// Where the logs go and how many files are kept.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LogFiles {
    dir: PathBuf,
    files: usize,
    /// Changed by the tests, to rotate small files.
    pub(super) rotate_at_bytes: u64,
}

impl LogFiles {
    /// Logs in `dir`, at most `files` files on disk, the one being written
    /// included, each rotated at [`ROTATE_AT_BYTES`]. The application passes
    /// [`LOG_FILES_KEPT`].
    ///
    /// # Errors
    ///
    /// [`StorageError::LogFiles`] when `files` is below 2: the file being
    /// written, and one rotated file to make room for it.
    pub fn new(dir: impl Into<PathBuf>, files: usize) -> Result<Self> {
        if files < 2 {
            return Err(StorageError::LogFiles("at least two files must be kept"));
        }
        Ok(Self {
            dir: dir.into(),
            files,
            rotate_at_bytes: ROTATE_AT_BYTES,
        })
    }

    /// The folder of the logs.
    #[must_use]
    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// The file being written.
    #[must_use]
    pub fn current(&self) -> PathBuf {
        self.dir.join(LOG_FILE)
    }

    /// Files kept on disk, the one being written included.
    #[must_use]
    pub fn files(&self) -> usize {
        self.files
    }
}

/// Opens the rotating file. It names its files after the one being
/// written (`.1` newest), so a failed rotation never adds a file.
pub(super) fn open(files: &LogFiles) -> Result<BasicRollingFileAppender> {
    if files.rotate_at_bytes == 0 {
        return Err(StorageError::LogFiles("the rotation size is zero"));
    }
    let io = |path: &Path| {
        let path = path.to_path_buf();
        move |source| StorageError::Io { path, source }
    };
    fs::create_dir_all(&files.dir).map_err(io(&files.dir))?;
    let current = files.current();
    // Opens the file now: one it cannot write is an error at start.
    BasicRollingFileAppender::new(
        &current,
        RollingConditionBasic::new().max_size(files.rotate_at_bytes),
        // Counts the rotated files only.
        files.files - 1,
    )
    .map_err(io(&current))
}

#[cfg(test)]
mod tests;
