//! The global shortcuts (JAR-108): Ctrl+Space wakes Jarvis (EF-01),
//! Ctrl+Shift+P pauses the conversation (EF-26), Ctrl+Shift+S ends it
//! (EF-27), with the application in the background.
//!
//! The shell decides nothing (ADR-0005): a press sends its `listen.*`
//! command to the core, which owns every listening state. Registering goes
//! through [`GlobalKeys`], so a test without a screen checks it with a
//! fake; `tauri-plugin-global-shortcut` implements it in the application.
//!
//! A shortcut that cannot be had never stops the start: it is logged, and
//! Jarvis runs without it (ADR-0014, a degraded function says so).

use std::sync::Arc;

use jarvis_core::Orchestrator;
use jarvis_protocol::{Command, CommandOutcome};
use tokio::sync::mpsc::{self, error::TrySendError};

#[cfg(target_os = "linux")]
mod linux;
mod plugin;

pub(crate) use plugin::PluginKeys;

/// Whether the session gives global shortcuts: Linux needs an X11 session.
#[cfg(target_os = "linux")]
use linux as system;

/// Windows and macOS give global shortcuts to every session.
#[cfg(not(target_os = "linux"))]
mod system {
    /// Never a reason: every session has global shortcuts.
    pub(super) fn unavailable() -> Option<&'static str> {
        None
    }
}

/// Presses waiting for the core, at most; past that, a press is dropped and
/// logged. An input queue is bounded, never left to grow: QEMU caps its
/// keyboard queue at 1,024 events and drops the new ones (CVE-2017-8379).
pub(crate) const PRESSES_KEPT: usize = 1024;

/// One shortcut: its keys, in the syntax of `global-hotkey`, and the
/// command a press sends.
#[derive(Debug)]
pub(crate) struct Shortcut {
    /// The keys, such as `Control+Space`.
    pub(crate) keys: &'static str,
    /// The command sent to the core on each press.
    pub(crate) command: Command,
}

/// The shortcuts of the specification. `Control` is the Ctrl key on every
/// system, macOS included: the specification names Ctrl, not Command.
pub(crate) const SHORTCUTS: [Shortcut; 3] = [
    Shortcut {
        keys: "Control+Space",
        command: Command::ListenWake,
    },
    Shortcut {
        keys: "Control+Shift+KeyP",
        command: Command::ListenPause,
    },
    Shortcut {
        keys: "Control+Shift+KeyS",
        command: Command::ListenStop,
    },
];

/// Runs on each press of a shortcut.
pub(crate) type OnPress = Box<dyn Fn() + Send + Sync>;

/// Receives the command of a pressed shortcut.
pub(crate) type CommandSink = Arc<dyn Fn(Command) + Send + Sync>;

/// The system's global shortcuts.
pub(crate) trait GlobalKeys {
    /// Registers `keys`, system-wide; `on_press` runs at each press, not at
    /// the release.
    ///
    /// # Errors
    ///
    /// When `keys` cannot be read, or the system refuses them (another
    /// application holds them).
    fn register(&self, keys: &str, on_press: OnPress) -> anyhow::Result<()>;
}

/// Registers [`SHORTCUTS`] on the system's shortcuts, opened by `open`;
/// each press sends its command to `sink`. Nothing here fails the start:
/// shortcuts that cannot open (a Wayland session) or a refused one are
/// logged.
pub(crate) fn start<K: GlobalKeys>(open: impl FnOnce() -> anyhow::Result<K>, sink: &CommandSink) {
    let keys = match open() {
        Ok(keys) => keys,
        Err(err) => {
            tracing::warn!(
                error = %format!("{err:#}"),
                "global shortcuts off: use the wake word or the HUD instead"
            );
            return;
        }
    };
    let mut registered = 0;
    for shortcut in SHORTCUTS {
        let sink = Arc::clone(sink);
        let command = shortcut.command;
        match keys.register(shortcut.keys, Box::new(move || sink(command.clone()))) {
            Ok(()) => registered += 1,
            Err(err) => tracing::warn!(
                keys = shortcut.keys,
                error = %format!("{err:#}"),
                "global shortcut not registered"
            ),
        }
    }
    if registered == 0 {
        tracing::warn!("global shortcuts off: the system refused every one");
    } else {
        tracing::info!(registered, "global shortcuts registered");
    }
}

/// A sink that hands each command to `orchestrator`, in order (see
/// [`in_order`]).
pub(crate) fn to_core(orchestrator: Arc<Orchestrator>) -> CommandSink {
    in_order(PRESSES_KEPT, move |command| {
        let orchestrator = Arc::clone(&orchestrator);
        async move {
            match orchestrator.try_handle(command).await {
                Ok(CommandOutcome::Accepted) => {}
                Ok(outcome) => tracing::warn!(?outcome, "shortcut command refused"),
                Err(command) => tracing::warn!(?command, "no service handles this shortcut"),
            }
        }
    })
}

/// A sink that queues each command for one task of the async runtime,
/// which runs `handle` on them one after the other: a press runs on the
/// shortcuts' thread, which must not wait, and a task per press could let
/// `listen.stop` overtake the `listen.wake` pressed just before it. At most
/// `kept` commands wait: a press past that is dropped and logged.
fn in_order<F, Fut>(kept: usize, handle: F) -> CommandSink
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
            tracing::warn!(?command, "shortcut press dropped: the core is behind");
        }
        Err(TrySendError::Closed(command)) => {
            tracing::debug!(?command, "shortcut command after the end of Jarvis");
        }
    })
}

#[cfg(test)]
mod tests {
    use std::str::FromStr;

    use anyhow::bail;
    use parking_lot::Mutex;

    use super::*;

    /// Records what is registered, refuses the keys it is told to, and
    /// presses a shortcut on demand.
    #[derive(Default)]
    struct FakeKeys {
        refused: Vec<&'static str>,
        registered: Mutex<Vec<(String, OnPress)>>,
    }

    impl FakeKeys {
        fn refusing(keys: &'static str) -> Self {
            Self {
                refused: vec![keys],
                ..Self::default()
            }
        }

        fn keys(&self) -> Vec<String> {
            self.registered
                .lock()
                .iter()
                .map(|(keys, _)| keys.clone())
                .collect()
        }

        fn press(&self, keys: &str) {
            let registered = self.registered.lock();
            let (_, on_press) = registered
                .iter()
                .find(|(registered, _)| registered == keys)
                .unwrap();
            on_press();
        }
    }

    impl GlobalKeys for &FakeKeys {
        fn register(&self, keys: &str, on_press: OnPress) -> anyhow::Result<()> {
            if self.refused.contains(&keys) {
                bail!("{keys} is held by another application");
            }
            self.registered.lock().push((keys.to_owned(), on_press));
            Ok(())
        }
    }

    fn recording() -> (CommandSink, Arc<Mutex<Vec<Command>>>) {
        let sent = Arc::new(Mutex::new(Vec::new()));
        let record = Arc::clone(&sent);
        (Arc::new(move |command| record.lock().push(command)), sent)
    }

    #[test]
    fn each_press_sends_its_listen_command() {
        let keys = FakeKeys::default();
        let (sink, sent) = recording();
        start(|| Ok(&keys), &sink);
        assert_eq!(
            keys.keys(),
            ["Control+Space", "Control+Shift+KeyP", "Control+Shift+KeyS"]
        );
        // Registering sends nothing: only a press does.
        assert!(sent.lock().is_empty());

        keys.press("Control+Shift+KeyP");
        keys.press("Control+Space");
        keys.press("Control+Shift+KeyS");
        keys.press("Control+Space");
        assert_eq!(
            *sent.lock(),
            [
                Command::ListenPause,
                Command::ListenWake,
                Command::ListenStop,
                Command::ListenWake,
            ]
        );
    }

    #[test]
    fn a_refused_shortcut_leaves_the_others() {
        let keys = FakeKeys::refusing("Control+Shift+KeyP");
        let (sink, sent) = recording();
        start(|| Ok(&keys), &sink);
        assert_eq!(keys.keys(), ["Control+Space", "Control+Shift+KeyS"]);
        keys.press("Control+Shift+KeyS");
        assert_eq!(*sent.lock(), [Command::ListenStop]);
    }

    #[test]
    fn shortcuts_that_cannot_open_do_not_stop_the_start() {
        let (sink, sent) = recording();
        start(
            || -> anyhow::Result<&FakeKeys> { bail!("a Wayland session") },
            &sink,
        );
        assert!(sent.lock().is_empty());
    }

    #[tokio::test]
    async fn commands_reach_the_core_in_the_order_pressed() {
        // The first command is the slowest to handle: run each in a task of
        // its own and the second would overtake it.
        let (done, mut handled) = mpsc::unbounded_channel();
        let sink = in_order(PRESSES_KEPT, move |command| {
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
        let sink = in_order(1, move |command| {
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

    #[test]
    fn the_keys_are_valid_for_the_plugin() {
        use tauri_plugin_global_shortcut::{Code, Modifiers, Shortcut as Keys};

        let expected = [
            Keys::new(Some(Modifiers::CONTROL), Code::Space),
            Keys::new(Some(Modifiers::CONTROL | Modifiers::SHIFT), Code::KeyP),
            Keys::new(Some(Modifiers::CONTROL | Modifiers::SHIFT), Code::KeyS),
        ];
        for (shortcut, expected) in SHORTCUTS.iter().zip(expected) {
            assert_eq!(Keys::from_str(shortcut.keys).unwrap(), expected);
        }
    }
}
