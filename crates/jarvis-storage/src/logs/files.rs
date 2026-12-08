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
mod tests {
    use serde_json::Value;

    use super::*;

    /// The lines of a file, each parsed as JSON.
    fn lines(path: &Path) -> Vec<Value> {
        fs::read_to_string(path)
            .unwrap()
            .lines()
            .map(|line| serde_json::from_str(line).unwrap_or_else(|err| panic!("{err}: {line:?}")))
            .collect()
    }

    /// A program that keeps a rotated file open for a moment, as an
    /// antivirus scanning it does, makes a rename fail now and then: every
    /// line is written, the last one in the current file, and the files
    /// stay within the count. `file-rotate` lost track of its files on such
    /// a failure and panicked in the writer thread, after which no line was
    /// written.
    #[cfg(windows)]
    #[test]
    fn a_rotated_file_held_open_by_another_program_stops_nothing() {
        use std::fs::OpenOptions;
        use std::io::Write;
        use std::os::windows::fs::OpenOptionsExt;
        use std::sync::Arc;
        use std::sync::atomic::{AtomicBool, Ordering};
        use std::time::Duration;

        /// `FILE_SHARE_READ` alone: the file cannot be renamed or deleted
        /// while it is open.
        const SHARE_READ_ONLY: u32 = 1;

        let temp = tempfile::tempdir().unwrap();
        let mut files = LogFiles::new(temp.path(), 3).unwrap();
        files.rotate_at_bytes = 300;
        let stop = Arc::new(AtomicBool::new(false));
        let scanner = {
            let dir = temp.path().to_path_buf();
            let stop = Arc::clone(&stop);
            std::thread::spawn(move || {
                while !stop.load(Ordering::Relaxed) {
                    for name in ["jarvis.log.1", "jarvis.log.2"] {
                        let held = OpenOptions::new()
                            .read(true)
                            .share_mode(SHARE_READ_ONLY)
                            .open(dir.join(name));
                        if held.is_ok() {
                            std::thread::sleep(Duration::from_millis(2));
                        }
                    }
                }
            })
        };
        // Straight into the rotating file, one write per line as the writer
        // thread does. Not through the logger: closing it waits about 1.1 s
        // for its thread, and under load this test writes for longer, so
        // the files were read while lines were still being written.
        let mut file = open(&files).unwrap();
        for line in 0..1000 {
            let text = format!(
                "{{\"fields\":{{\"line\":{line},\"message\":\"a line long enough to fill a small file quickly\"}}}}
"
            );
            file.write_all(text.as_bytes()).unwrap();
        }
        file.flush().unwrap();
        drop(file);
        stop.store(true, Ordering::Relaxed);
        scanner.join().unwrap();

        let names: Vec<String> = fs::read_dir(temp.path())
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        // At most the 3 files asked for: a refused rename can leave one
        // fewer (the oldest was deleted first), never one more.
        assert!(names.contains(&LOG_FILE.to_owned()), "{names:?}");
        assert!(
            names
                .iter()
                .all(|name| ["jarvis.log", "jarvis.log.1", "jarvis.log.2"].contains(&name.as_str())),
            "{names:?}"
        );
        let last = lines(&files.current()).last().cloned().unwrap();
        assert_eq!(last["fields"]["line"], 999, "{last}");
    }

    /// A rotated file deleted while Jarvis runs (by the user, or by a second
    /// Jarvis sharing the folder) changes nothing: the next rotations go on
    /// and every later line is written. `file-rotate` listed its files once
    /// and panicked in the writer thread on the next rotation
    /// (`assertion failed: old_path.exists()`), after which no line was
    /// written.
    #[test]
    fn a_rotated_file_deleted_between_two_rotations_stops_nothing() {
        use std::io::Write;

        let temp = tempfile::tempdir().unwrap();
        let mut files = LogFiles::new(temp.path(), 3).unwrap();
        files.rotate_at_bytes = 300;
        // Straight into the rotating file, one write per line as the writer
        // thread does, so the deletion falls between two known rotations.
        let mut file = open(&files).unwrap();
        let mut write = |line: usize| {
            let text = format!(
                "{{\"fields\":{{\"line\":{line},\"message\":\"a line long enough to fill a small file quickly\"}}}}\n"
            );
            file.write_all(text.as_bytes()).unwrap();
        };
        for line in 0..12 {
            write(line);
        }
        let rotated = temp.path().join("jarvis.log.1");
        assert!(rotated.exists());
        fs::remove_file(&rotated).unwrap();
        for line in 12..20 {
            write(line);
        }
        drop(file);

        // Rotation went on after the deletion, within the count.
        assert!(rotated.exists());
        assert!(!temp.path().join("jarvis.log.3").exists());
        // Every line written after the deletion is there, in order, the last
        // one in the current file.
        let numbers: Vec<Value> = ["jarvis.log.2", "jarvis.log.1", "jarvis.log"]
            .iter()
            .map(|name| temp.path().join(name))
            .filter(|path| path.exists())
            .flat_map(|path| lines(&path))
            .map(|line| line["fields"]["line"].clone())
            .filter(|number| number.as_u64() >= Some(12))
            .collect();
        let expected: Vec<Value> = (12..20).map(Value::from).collect();
        assert_eq!(numbers, expected);
    }

    /// A folder named like a rotated file (made by the user or another
    /// program) blocks the renames that would replace it: the lines go on
    /// into the current file, which still rotates, and no file is added.
    /// `rolling-file` first moves the folder to `jarvis.log.2`, where it
    /// stays; each later rotation then replaces `jarvis.log.1`, so older
    /// lines go sooner (the limit stated on [`ROTATE_AT_BYTES`]).
    #[test]
    fn a_folder_in_the_way_of_a_rotation_stops_nothing() {
        use std::io::Write;

        let temp = tempfile::tempdir().unwrap();
        let mut files = LogFiles::new(temp.path(), 3).unwrap();
        files.rotate_at_bytes = 300;
        let blocker = temp.path().join("jarvis.log.1");
        fs::create_dir(&blocker).unwrap();
        fs::write(blocker.join("held"), "").unwrap();
        // Straight into the rotating file, one write per line as the writer
        // thread does: through the logger, the files could be read before
        // its thread wrote the last lines.
        let mut file = open(&files).unwrap();
        for line in 0..30 {
            let text = format!(
                "{{\"fields\":{{\"line\":{line},\"message\":\"a line long enough to fill a small file quickly\"}}}}
"
            );
            file.write_all(text.as_bytes()).unwrap();
        }
        drop(file);

        // The folder, and no more files than asked for.
        let mut names: Vec<String> = fs::read_dir(temp.path())
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        assert_eq!(names, ["jarvis.log", "jarvis.log.1", "jarvis.log.2"]);
        assert!(temp.path().join("jarvis.log.2").join("held").is_file());
        // The current file still rotates: at most one line over the size.
        let current = files.current();
        let size = fs::metadata(&current).unwrap().len();
        assert!(size < 300 + 200, "{size} bytes");
        // The lines kept follow each other up to the last one written, in
        // the current file.
        let numbers: Vec<Value> = ["jarvis.log.1", "jarvis.log"]
            .iter()
            .flat_map(|name| lines(&temp.path().join(name)))
            .map(|line| line["fields"]["line"].clone())
            .collect();
        assert!(numbers.len() > 4, "{numbers:?}");
        let last: Vec<Value> = (30 - numbers.len()..30).map(Value::from).collect();
        assert_eq!(numbers, last);
    }

    #[test]
    fn a_zero_rotation_size_is_refused() {
        let temp = tempfile::tempdir().unwrap();
        let mut files = LogFiles::new(temp.path(), 3).unwrap();
        files.rotate_at_bytes = 0;
        assert!(matches!(
            open(&files),
            Err(StorageError::LogFiles("the rotation size is zero"))
        ));
    }
}
