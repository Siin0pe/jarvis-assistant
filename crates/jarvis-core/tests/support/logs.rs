//! Captures the log lines of a test in memory, in the JSON Lines format the
//! application writes (`jarvis_storage::logs`): every span of a line, at
//! every level or from a given one.

use std::io;
use std::sync::{Arc, LazyLock};

use parking_lot::Mutex;
use serde_json::Value;
use tracing::Dispatch;
use tracing::dispatcher::DefaultGuard;
use tracing::subscriber::NoSubscriber;
use tracing_subscriber::filter::LevelFilter;
use tracing_subscriber::fmt::MakeWriter;
use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::util::SubscriberInitExt;

/// Keeps a second subscriber alive. With a single one, `tracing-core` asks
/// only the default subscriber of the thread that first reaches a log line:
/// a line first reached by another test's thread, which captures nothing,
/// is then cached as unwanted for every thread and never captured here
/// (tracing-core 0.1.36, `callsite::dispatchers`).
static SECOND_DISPATCH: LazyLock<Dispatch> = LazyLock::new(|| Dispatch::new(NoSubscriber::new()));

/// The bytes written so far.
#[derive(Debug, Clone, Default)]
pub(crate) struct Captured(Arc<Mutex<Vec<u8>>>);

impl Captured {
    /// Captures the lines logged on this thread until the guard drops; a
    /// `#[tokio::test]` runtime runs every task on it.
    pub(crate) fn start() -> (Self, DefaultGuard) {
        Self::start_at(LevelFilter::TRACE)
    }

    /// Captures as [`Captured::start`] does, only the lines at `level` or
    /// more severe, as `RUST_LOG=<level>` does.
    pub(crate) fn start_at(level: LevelFilter) -> (Self, DefaultGuard) {
        let captured = Self::default();
        let layer = tracing_subscriber::fmt::layer()
            .json()
            .with_ansi(false)
            .with_span_list(true)
            .with_current_span(false)
            .with_writer(captured.clone());
        let guard = tracing_subscriber::registry()
            .with(level)
            .with(layer)
            .set_default();
        LazyLock::force(&SECOND_DISPATCH);
        (captured, guard)
    }

    /// Everything written, as text.
    pub(crate) fn text(&self) -> String {
        String::from_utf8(self.0.lock().clone()).unwrap()
    }

    /// Each line, parsed as JSON.
    pub(crate) fn lines(&self) -> Vec<Value> {
        self.text()
            .lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect()
    }
}

impl io::Write for Captured {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.0.lock().extend_from_slice(buf);
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl MakeWriter<'_> for Captured {
    type Writer = Self;

    fn make_writer(&self) -> Self {
        self.clone()
    }
}

/// The `turn_id` of the outermost span of `line`, if any.
pub(crate) fn turn_id(line: &Value) -> Option<&str> {
    line["spans"][0]["turn_id"].as_str()
}
