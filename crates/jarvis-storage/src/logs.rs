//! The application's logs (spec §6.6, ENF-10): one JSON object per line in
//! `logs/jarvis.log`, rotated once it passes 10 MB, written by a thread of
//! their own: a turn waits for the disk only when 128,000 lines are already
//! queued, as no line is dropped.
//!
//! Every line written inside a span carries the fields of all its spans, so
//! a line written during a turn carries the `turn_id` of the orchestrator's
//! `turn` span. That span ([`TURN_SPAN`](jarvis_protocol::TURN_SPAN)) is kept whatever
//! [`LEVEL_ENV`] says: every line of a turn that the filter lets
//! through carries its `turn_id`, at any level and from any crate, also
//! under `RUST_LOG=warn` or a filter that names only another crate
//! (`jarvis_model=debug`). The other spans follow the filter: a span a
//! tool opens at `info` is missing from the lines of a `warn` filter.
//! What goes into a line is the caller's choice: never a secret, a token,
//! or the content of a file or a mail.

mod files;
mod filter;
mod redact;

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
/// (docs/rules/code.md, « Edges hold the outside »).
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
use redact::Redacted;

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
/// [`StorageError::LogLevel`] when [`LEVEL_ENV`] cannot be read,
/// [`StorageError::Io`] when the folder or the file cannot be created or
/// opened, [`StorageError::Logger`] when a logger is already installed.
pub fn init(files: &LogFiles) -> Result<LogGuard> {
    let filter = filter_from_env()?;
    let (subscriber, guard) = subscriber(files, filter)?;
    subscriber.try_init().logger()?;
    Ok(guard)
}

/// Sends every panic to the logs, with where it happened and the thread, its
/// message only when it is a constant of the code (a built one may quote the
/// user), then runs the hook installed before it (Rust's default one
/// prints to stderr). Call it once, right after [`init`]: a panic before the
/// logger exists is not logged.
pub fn log_panics() {
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let message = match info.payload().downcast_ref::<&'static str>() {
            Some(&message) => message,
            None if info.payload().is::<String>() => "a built message, not logged",
            None => "a panic without a message",
        };
        tracing::error!(
            panic = message,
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
        .finish(Redacted(file));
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
mod tests;
