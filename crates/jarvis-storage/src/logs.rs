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

mod files;
mod filter;

pub(crate) mod error;
pub use self::error::LoggerError;

#[cfg(test)]
mod test_support;

use tracing_appender::non_blocking::{NonBlockingBuilder, WorkerGuard};
use tracing_subscriber::Layer;
use tracing_subscriber::filter::FilterExt;
use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::util::SubscriberInitExt;
use tracing_subscriber::{EnvFilter, Registry};

use crate::error::{Result, StorageError};

/// `?` on the subscriber's install: the outside error enters the crate's here,
/// in the module that owns the subscriber, so `error` names no outside crate
/// (AGENTS.md, « Edges hold the outside »).
trait Subscriber<T> {
    /// The result with the crate's error.
    fn logger(self) -> Result<T>;
}

impl<T> Subscriber<T> for std::result::Result<T, tracing_subscriber::util::TryInitError> {
    fn logger(self) -> Result<T> {
        self.map_err(|err| StorageError::from(LoggerError::from(err)))
    }
}
use files::open;
use filter::{filter_from_env, quiet_mcp, turn_span};

pub use files::{LOG_FILE, LOG_FILES_KEPT, LogFiles, ROTATE_AT_BYTES};

pub use filter::LEVEL_ENV;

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
/// [`StorageError::LogLevel`](crate::StorageError::LogLevel) when [`LEVEL_ENV`] cannot be read,
/// [`StorageError::Io`](crate::StorageError::Io) when the folder or the file cannot be created or
/// opened, [`StorageError::Logger`](crate::StorageError::Logger) when a logger is already installed.
pub fn init(files: &LogFiles) -> Result<LogGuard> {
    let filter = filter_from_env()?;
    let (subscriber, guard) = subscriber(files, filter)?;
    subscriber.try_init().logger()?;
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
        // The filter of `RUST_LOG`, but the turn's span whatever it says,
        // and only rmcp's errors.
        .with_filter(filter.and(quiet_mcp()).or(turn_span()));
    let subscriber = Registry::default().with(layer);
    Ok((subscriber, LogGuard { _worker: worker }))
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};

    use jarvis_protocol::TURN_SPAN;
    use serde_json::Value;

    use super::filter::filter;
    use super::*;
    use crate::error::StorageError;
    use crate::logs::test_support::lines;

    /// Runs `log` under the logger of `files`, then waits for its lines.
    fn write_logs(files: &LogFiles, directives: &str, log: impl FnOnce()) {
        let (subscriber, guard) = subscriber(files, filter(directives).unwrap()).unwrap();
        tracing::subscriber::with_default(subscriber, log);
        drop(guard);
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
    fn never_lets_rmcp_log_below_error_whatever_the_filter_says() {
        // A target alone (`rmcp=trace`) drops the `info` default: each list
        // keeps `info` for the other crates.
        for directives in ["", "trace", "rmcp=trace,info", "rmcp::service=trace,info"] {
            let temp = tempfile::tempdir().unwrap();
            let files = LogFiles::new(temp.path(), LOG_FILES_KEPT).unwrap();
            write_logs(&files, directives, || {
                tracing::info!(target: "rmcp::service", "received notification");
                tracing::warn!(target: "rmcp::service", "response error");
                tracing::info!(target: "rmcp", "a notice");
                tracing::error!(target: "rmcp::service", "fail to close sink");
                tracing::info!(target: "rmcpx", "another crate");
                tracing::info!(target: "jarvis_plugins", "plugin running");
            });
            let lines = lines(&files.current());
            assert_eq!(
                messages(&lines),
                ["fail to close sink", "another crate", "plugin running"],
                "{directives:?}"
            );
        }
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
    fn a_panic_without_a_text_is_logged_as_a_panic_without_a_message() {
        // A panic payload is not always a `&str` (`panic_any(42)`); the line
        // still names the panic rather than losing it.
        std::panic::set_hook(Box::new(|_info| {}));
        log_panics();

        let temp = tempfile::tempdir().unwrap();
        let files = LogFiles::new(temp.path(), LOG_FILES_KEPT).unwrap();
        write_logs(&files, "", || {
            let result = std::panic::catch_unwind(|| std::panic::panic_any(42_u32));
            assert!(result.is_err());
        });
        drop(std::panic::take_hook());

        let lines = lines(&files.current());
        assert_eq!(lines.len(), 1, "{lines:?}");
        assert_eq!(
            lines[0]["fields"]["panic"], "a panic without a message",
            "{}",
            lines[0]
        );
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
