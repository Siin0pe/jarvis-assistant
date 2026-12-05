//! The application's logs (spec §6.6, ENF-10): one JSON object per line in
//! `logs/jarvis.log`, rotated once it passes 10 MB, written by a thread of
//! their own: a turn waits for the disk only when 128,000 lines are already
//! queued, as no line is dropped.
//!
//! Every line written inside a span carries the fields of all its spans, so
//! a line written during a turn carries the `turn_id` of the orchestrator's
//! `turn` span (JAR-47). That span ([`TURN_SPAN`](jarvis_protocol::TURN_SPAN)) is kept whatever
//! [`LEVEL_ENV`] says (JAR-66): every line of a turn that the filter lets
//! through carries its `turn_id`, at any level and from any crate, also
//! under `RUST_LOG=warn` or a filter that names only another crate
//! (`jarvis_model=debug`). The other spans follow the filter: a span a
//! tool opens at `info` is missing from the lines of a `warn` filter.
//! What goes into a line is the caller's choice: never a secret, a token,
//! or the content of a file or a mail.

use std::fs;
use std::path::{Path, PathBuf};

mod filter;

use rolling_file::{BasicRollingFileAppender, RollingConditionBasic};
use tracing_appender::non_blocking::{NonBlockingBuilder, WorkerGuard};
use tracing_subscriber::Layer;
use tracing_subscriber::filter::FilterExt;
use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::util::SubscriberInitExt;
use tracing_subscriber::{EnvFilter, Registry};

use crate::error::{Result, StorageError};
use filter::{filter_from_env, turn_span};

pub use filter::LEVEL_ENV;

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
    rotate_at_bytes: u64,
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

/// Keeps the log writer running. Hold it until the application ends:
/// dropping it stops the writer, waiting about 1.1 s at most for the lines
/// still queued (`tracing-appender`'s `WorkerGuard`: 100 ms to send the stop,
/// then 1 s for the thread); lines still queued after that are lost.
#[derive(Debug)]
#[must_use = "dropping the guard stops writing the logs"]
pub struct LogGuard {
    _worker: WorkerGuard,
}

/// Installs the process's logger: JSON Lines into `files`, filtered by
/// [`LEVEL_ENV`] (`info` when unset). Lines of the `log` crate, used by
/// some dependencies, are written too.
///
/// # Errors
///
/// [`StorageError::LogLevel`] when [`LEVEL_ENV`] cannot be read,
/// [`StorageError::Io`] when the folder or the file cannot be created or
/// opened, [`StorageError::Logger`] when a logger is already installed.
pub fn init(files: &LogFiles) -> Result<LogGuard> {
    let filter = filter_from_env()?;
    let (subscriber, guard) = subscriber(files, filter)?;
    subscriber.try_init()?;
    Ok(guard)
}

/// Sends every panic to the logs, with its message, where it happened and
/// the thread, then runs the hook installed before it (Rust's default one
/// prints to stderr). Call it once, right after [`init`]: a panic before the
/// logger exists is not logged.
pub fn log_panics() {
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        tracing::error!(
            panic = info.payload_as_str().unwrap_or("a panic without a message"),
            location = info.location().map(tracing::field::display),
            thread = std::thread::current().name(),
            "a thread panicked"
        );
        previous(info);
    }));
}

/// The logger, not installed yet, and the guard of its writer thread.
fn subscriber(
    files: &LogFiles,
    filter: EnvFilter,
) -> Result<(impl tracing::Subscriber + Send + Sync + 'static, LogGuard)> {
    let file = open(files)?;
    // Not lossy: under a burst a line waits for room (128,000 lines are
    // queued) instead of being dropped from the logs, and the turn writing
    // it waits meanwhile.
    let (writer, worker) = NonBlockingBuilder::default()
        .lossy(false)
        .thread_name("jarvis-logs")
        .finish(file);
    let layer = tracing_subscriber::fmt::layer()
        .json()
        .with_ansi(false)
        // Every span of the line, outermost first: the `turn` span stays
        // there when a tool or the loop opens one of their own.
        .with_span_list(true)
        .with_current_span(false)
        .with_writer(writer)
        // The filter of `RUST_LOG`, but the turn's span whatever it says.
        .with_filter(filter.or(turn_span()));
    let subscriber = Registry::default().with(layer);
    Ok((subscriber, LogGuard { _worker: worker }))
}

/// Opens the rotating file. It names its files after the one being
/// written (`.1` newest), so a failed rotation never adds a file.
fn open(files: &LogFiles) -> Result<BasicRollingFileAppender> {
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
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};

    use jarvis_protocol::TURN_SPAN;
    use serde_json::Value;

    use super::filter::filter;
    use super::*;

    /// Runs `log` under the logger of `files`, then waits for its lines.
    fn write_logs(files: &LogFiles, directives: &str, log: impl FnOnce()) {
        let (subscriber, guard) = subscriber(files, filter(directives).unwrap()).unwrap();
        tracing::subscriber::with_default(subscriber, log);
        drop(guard);
    }

    /// The lines of a file, each parsed as JSON.
    fn lines(path: &Path) -> Vec<Value> {
        fs::read_to_string(path)
            .unwrap()
            .lines()
            .map(|line| serde_json::from_str(line).unwrap_or_else(|err| panic!("{err}: {line:?}")))
            .collect()
    }

    #[test]
    fn each_line_is_a_json_object() {
        let temp = tempfile::tempdir().unwrap();
        let files = LogFiles::new(temp.path().join("logs"), LOG_FILES_KEPT).unwrap();
        write_logs(&files, "", || {
            tracing::info!(profile = "default", "model ready");
            tracing::warn!(attempt = 2, "health check failed");
            tracing::debug!("filtered out at info");
        });

        let lines = lines(&files.current());
        assert_eq!(lines.len(), 2, "{lines:?}");
        assert_eq!(lines[0]["level"], "INFO");
        assert_eq!(lines[0]["fields"]["message"], "model ready");
        assert_eq!(lines[0]["fields"]["profile"], "default");
        assert!(lines[0]["timestamp"].is_string());
        assert_eq!(lines[1]["level"], "WARN");
        assert_eq!(lines[1]["fields"]["attempt"], 2);
    }

    #[test]
    fn lines_in_a_turn_carry_its_id() {
        let temp = tempfile::tempdir().unwrap();
        let files = LogFiles::new(temp.path(), LOG_FILES_KEPT).unwrap();
        write_logs(&files, "", || {
            tracing::info!("before the turn");
            // As the orchestrator opens it.
            let turn = tracing::error_span!(TURN_SPAN, turn_id = "t-42");
            turn.in_scope(|| {
                tracing::info!("in the turn");
                // A span opened inside the turn keeps the turn's id.
                tracing::info_span!("tool", tool = "files.search").in_scope(|| {
                    tracing::info!("in a tool");
                });
            });
        });

        let lines = lines(&files.current());
        assert_eq!(lines.len(), 3, "{lines:?}");
        assert!(lines[0].get("spans").is_none(), "{}", lines[0]);
        for line in &lines[1..] {
            assert_eq!(line["spans"][0]["name"], "turn", "{line}");
            assert_eq!(line["spans"][0]["turn_id"], "t-42", "{line}");
        }
        assert_eq!(lines[2]["spans"][1]["tool"], "files.search");
    }

    /// Logs, under `directives`, a turn whose lines come from this crate
    /// and from `jarvis_model`, at every level.
    fn turn_lines(directives: &str) -> Vec<Value> {
        let temp = tempfile::tempdir().unwrap();
        let files = LogFiles::new(temp.path(), LOG_FILES_KEPT).unwrap();
        write_logs(&files, directives, || {
            tracing::error_span!(TURN_SPAN, turn_id = "t-7").in_scope(|| {
                tracing::info!("an info line of the turn");
                tracing::warn!("a warning of the turn");
                tracing::error!("an error of the turn");
                tracing::debug!(target: "jarvis_model::chat", "a model line of the turn");
                tracing::info_span!("tool", tool = "files.search").in_scope(|| {
                    tracing::warn!("a warning of a tool");
                });
            });
            tracing::warn!("a warning outside any turn");
        });
        lines(&files.current())
    }

    /// The messages of `lines`, in order.
    fn messages(lines: &[Value]) -> Vec<&str> {
        lines
            .iter()
            .map(|line| line["fields"]["message"].as_str().unwrap())
            .collect()
    }

    #[test]
    fn a_level_filter_keeps_the_turn_id_on_the_lines_it_lets_through() {
        let lines = turn_lines("warn");
        assert_eq!(
            messages(&lines),
            [
                "a warning of the turn",
                "an error of the turn",
                "a warning of a tool",
                "a warning outside any turn",
            ]
        );
        for line in &lines[..3] {
            assert_eq!(line["spans"][0]["name"], TURN_SPAN, "{line}");
            assert_eq!(line["spans"][0]["turn_id"], "t-7", "{line}");
        }
        // The other spans follow the filter: the tool's is dropped.
        assert_eq!(
            lines[2]["spans"].as_array().unwrap().len(),
            1,
            "{}",
            lines[2]
        );
        assert!(lines[3].get("spans").is_none(), "{}", lines[3]);
    }

    #[test]
    fn a_filter_naming_another_crate_keeps_the_turn_id() {
        // No default level: only `jarvis_model` is enabled, at `debug`.
        let lines = turn_lines("jarvis_model=debug");
        assert_eq!(messages(&lines), ["a model line of the turn"]);
        assert_eq!(lines[0]["target"], "jarvis_model::chat");
        assert_eq!(lines[0]["spans"][0]["name"], TURN_SPAN, "{}", lines[0]);
        assert_eq!(lines[0]["spans"][0]["turn_id"], "t-7", "{}", lines[0]);
    }

    #[test]
    fn only_the_turn_span_escapes_the_filter() {
        // A span of the same name at another level, or another span at the
        // same level, still follows the filter.
        let temp = tempfile::tempdir().unwrap();
        let files = LogFiles::new(temp.path(), LOG_FILES_KEPT).unwrap();
        write_logs(&files, "jarvis_model=debug", || {
            tracing::info_span!(TURN_SPAN, turn_id = "t-8").in_scope(|| {
                tracing::error_span!("other", id = 1).in_scope(|| {
                    tracing::debug!(target: "jarvis_model::chat", "a model line");
                });
            });
        });
        let lines = lines(&files.current());
        assert_eq!(messages(&lines), ["a model line"]);
        assert!(lines[0].get("spans").is_none(), "{}", lines[0]);
    }

    #[test]
    fn rotates_past_the_size_and_keeps_the_files_asked_for() {
        let temp = tempfile::tempdir().unwrap();
        let mut files = LogFiles::new(temp.path(), 3).unwrap();
        files.rotate_at_bytes = 300;
        write_logs(&files, "", || {
            for line in 0..40 {
                tracing::info!(line, "a line long enough to fill a small file quickly");
            }
        });

        let mut names: Vec<String> = fs::read_dir(temp.path())
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        // At most 3 files, the one being written included.
        assert_eq!(names, ["jarvis.log", "jarvis.log.1", "jarvis.log.2"]);
        // No line is cut in two, and each file is at most one line over.
        let mut numbers = Vec::new();
        for name in ["jarvis.log.2", "jarvis.log.1", "jarvis.log"] {
            let path = temp.path().join(name);
            let size = fs::metadata(&path).unwrap().len();
            assert!(size < 300 + 200, "{name}: {size} bytes");
            numbers.extend(
                lines(&path)
                    .iter()
                    .map(|line| line["fields"]["line"].clone()),
            );
        }
        // The newest lines are kept, in order, the last one in the current file.
        let last: Vec<Value> = (40 - numbers.len()..40).map(Value::from).collect();
        assert_eq!(numbers, last);
        assert!(numbers.len() < 40, "the oldest file was not deleted");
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
    fn appends_to_the_file_of_a_previous_run() {
        let temp = tempfile::tempdir().unwrap();
        let files = LogFiles::new(temp.path(), LOG_FILES_KEPT).unwrap();
        write_logs(&files, "", || tracing::info!("first run"));
        write_logs(&files, "", || tracing::info!("second run"));
        let messages: Vec<Value> = lines(&files.current())
            .into_iter()
            .map(|line| line["fields"]["message"].clone())
            .collect();
        assert_eq!(messages, ["first run", "second run"]);
    }

    #[test]
    fn the_filter_sets_the_level() {
        let temp = tempfile::tempdir().unwrap();
        let files = LogFiles::new(temp.path(), LOG_FILES_KEPT).unwrap();
        write_logs(&files, "debug", || {
            tracing::debug!("shown at debug");
            tracing::trace!("still filtered out");
        });
        assert_eq!(lines(&files.current()).len(), 1);
    }

    #[test]
    fn a_panic_is_logged_then_passed_to_the_previous_hook() {
        // Panic hooks are global: nextest runs each test in its own process.
        let previous_ran = Arc::new(AtomicBool::new(false));
        let default = std::panic::take_hook();
        let ran = Arc::clone(&previous_ran);
        std::panic::set_hook(Box::new(move |info| {
            ran.store(true, Ordering::SeqCst);
            default(info);
        }));
        log_panics();

        let temp = tempfile::tempdir().unwrap();
        let files = LogFiles::new(temp.path(), LOG_FILES_KEPT).unwrap();
        write_logs(&files, "", || {
            let result = std::panic::catch_unwind(|| panic!("model profile missing"));
            assert!(result.is_err());
        });
        drop(std::panic::take_hook());

        let lines = lines(&files.current());
        assert_eq!(lines.len(), 1, "{lines:?}");
        assert_eq!(lines[0]["level"], "ERROR");
        assert_eq!(lines[0]["fields"]["panic"], "model profile missing");
        let location = lines[0]["fields"]["location"].as_str().unwrap();
        assert!(location.contains("logs.rs:"), "{location}");
        assert!(previous_ran.load(Ordering::SeqCst));
    }

    #[test]
    fn refuses_what_it_cannot_honor() {
        assert!(matches!(
            filter("jarvis_core=loud"),
            Err(StorageError::LogLevel(_))
        ));
        for files in [0, 1] {
            assert!(matches!(
                LogFiles::new("logs", files),
                Err(StorageError::LogFiles(_))
            ));
        }
        // A file where the folder should be.
        let temp = tempfile::tempdir().unwrap();
        let blocked = temp.path().join("logs");
        fs::write(&blocked, "").unwrap();
        let files = LogFiles::new(&blocked, LOG_FILES_KEPT).unwrap();
        assert!(matches!(
            subscriber(&files, filter("").unwrap()),
            Err(StorageError::Io { .. })
        ));
    }
}
