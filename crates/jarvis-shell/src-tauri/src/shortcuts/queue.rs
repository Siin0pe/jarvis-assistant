//! Handing the pressed shortcuts' commands to the core, in the order they
//! were pressed; the tray icon's menu hands its own the same way (JAR-186),
//! in a queue of its own.

use std::sync::Arc;

use jarvis_core::Orchestrator;
use jarvis_protocol::{Command, CommandOutcome};
use tokio::sync::mpsc::{self, error::TrySendError};

use super::ports::CommandSink;

/// Presses waiting for the core, at most; past that, a press is dropped and
/// logged. An input queue is bounded, never left to grow: QEMU caps its
/// keyboard queue at 1,024 events and drops the new ones (CVE-2017-8379).
const PRESSES_KEPT: usize = 1024;

/// A sink that hands each command to `orchestrator`, in order (see
/// [`in_order`]); `source` names where they come from in the logs.
pub(crate) fn to_core(orchestrator: Arc<Orchestrator>, source: &'static str) -> CommandSink {
    in_order(PRESSES_KEPT, source, move |command| {
        let orchestrator = Arc::clone(&orchestrator);
        async move {
            match orchestrator.try_handle(command).await {
                Ok(CommandOutcome::Accepted) => {}
                Ok(outcome) => tracing::warn!(source, ?outcome, "command refused"),
                Err(command) => tracing::warn!(source, ?command, "no service handles this command"),
            }
        }
    })
}

/// A sink that queues each command for one task of the async runtime,
/// which runs `handle` on them one after the other: a press runs on the
/// shortcuts' thread, which must not wait, and a task per press could let
/// `listen.stop` overtake the `listen.wake` pressed just before it. At most
/// `kept` commands wait: a press past that is dropped and logged.
fn in_order<F, Fut>(kept: usize, source: &'static str, handle: F) -> CommandSink
where
    F: Fn(Command) -> Fut + Send + 'static,
    Fut: Future<Output = ()> + Send,
{
    let (queue, mut commands) = mpsc::channel(kept);
    tauri::async_runtime::spawn(async move {
        while let Some(command) = commands.recv().await {
            handle(command).await;
        }
    });
    Arc::new(move |command| match queue.try_send(command) {
        Ok(()) => {}
        Err(TrySendError::Full(command)) => {
            tracing::warn!(source, ?command, "command dropped: the core is behind");
        }
        Err(TrySendError::Closed(command)) => {
            tracing::debug!(source, ?command, "command after the end of Jarvis");
        }
    })
}

#[cfg(test)]
#[expect(
    clippy::disallowed_methods,
    reason = "the tests' own channels carry a few commands each"
)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn commands_reach_the_core_in_the_order_pressed() {
        // The first command is the slowest to handle: run each in a task of
        // its own and the second would overtake it.
        let (done, mut handled) = mpsc::unbounded_channel();
        let sink = in_order(PRESSES_KEPT, "test", move |command| {
            let done = done.clone();
            async move {
                if command == Command::ListenWake {
                    tokio::time::sleep(std::time::Duration::from_millis(100)).await;
                }
                done.send(command).unwrap();
            }
        });
        sink(Command::ListenWake);
        sink(Command::ListenStop);
        assert_eq!(handled.recv().await, Some(Command::ListenWake));
        assert_eq!(handled.recv().await, Some(Command::ListenStop));
    }

    #[tokio::test]
    async fn a_press_past_the_queue_is_dropped() {
        // The core holds the first command; one more waits in the queue of
        // one, and the third is dropped instead of growing the queue.
        let (started, mut handling) = mpsc::unbounded_channel();
        let (done, mut handled) = mpsc::unbounded_channel();
        let release = Arc::new(tokio::sync::Notify::new());
        let held = Arc::clone(&release);
        let sink = in_order(1, "test", move |command| {
            let (started, done, held) = (started.clone(), done.clone(), Arc::clone(&held));
            async move {
                if command == Command::ListenWake {
                    started.send(()).unwrap();
                    held.notified().await;
                }
                done.send(command).unwrap();
            }
        });
        sink(Command::ListenWake);
        handling.recv().await.unwrap();
        sink(Command::ListenPause);
        sink(Command::ListenStop);
        drop(sink);
        release.notify_one();
        assert_eq!(handled.recv().await, Some(Command::ListenWake));
        assert_eq!(handled.recv().await, Some(Command::ListenPause));
        assert_eq!(handled.recv().await, None);
    }
}
