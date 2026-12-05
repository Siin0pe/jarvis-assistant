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
use tokio::sync::mpsc;

#[cfg(target_os = "linux")]
mod linux;
mod plugin;

#[cfg(target_os = "linux")]
use linux as system;

/// Windows and macOS give global shortcuts to every session.
#[cfg(not(target_os = "linux"))]
mod system {
    /// Never: the shortcuts are always there.
    pub(super) fn unavailable() -> Option<&'static str> {
        None
    }
}

pub(crate) use plugin::PluginKeys;

/// One shortcut: its keys, in the syntax of `global-hotkey`, and the
/// command a press sends.
#[derive(Debug, Clone, PartialEq, Eq)]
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

/// Whether this session can have global shortcuts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Support {
    /// They can be registered.
    Available,
    /// They cannot; the reason is logged.
    Unavailable(&'static str),
}

impl Support {
    /// The support of the running session, from the system: a Wayland
    /// session has none.
    pub(crate) fn of_session() -> Self {
        system::unavailable().map_or(Self::Available, Self::Unavailable)
    }
}

/// What [`start`] did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Started {
    /// The session has no global shortcut: nothing was tried.
    Unavailable,
    /// The system's shortcuts could not be opened.
    Failed,
    /// This many shortcuts of [`SHORTCUTS`] were registered; the others
    /// were refused, each logged.
    Registered(usize),
}

/// Registers [`SHORTCUTS`] when `support` allows it, opening the system's
/// shortcuts with `open` only then; each press sends its command to
/// `sink`. Nothing here fails the start: a refusal is logged.
pub(crate) fn start<K: GlobalKeys>(
    support: Support,
    open: impl FnOnce() -> anyhow::Result<K>,
    sink: &CommandSink,
) -> Started {
    if let Support::Unavailable(reason) = support {
        tracing::warn!(
            reason,
            "global shortcuts off: use the wake word or the HUD instead"
        );
        return Started::Unavailable;
    }
    let keys = match open() {
        Ok(keys) => keys,
        Err(err) => {
            tracing::warn!(error = %format!("{err:#}"), "global shortcuts off");
            return Started::Failed;
        }
    };
    let mut registered = 0;
    for shortcut in SHORTCUTS {
        let sink = Arc::clone(sink);
        let command = shortcut.command.clone();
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
    Started::Registered(registered)
}

/// A sink that hands each command to `orchestrator`, in order (see
/// [`in_order`]).
pub(crate) fn to_core(orchestrator: Arc<Orchestrator>) -> CommandSink {
    in_order(move |command| {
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
/// `listen.stop` overtake the `listen.wake` pressed just before it.
fn in_order<F, Fut>(handle: F) -> CommandSink
where
    F: Fn(Command) -> Fut + Send + 'static,
    Fut: Future<Output = ()> + Send,
{
    let (queue, mut commands) = mpsc::unbounded_channel();
    tauri::async_runtime::spawn(async move {
        while let Some(command) = commands.recv().await {
            handle(command).await;
        }
    });
    Arc::new(move |command| {
        if let Err(lost) = queue.send(command) {
            tracing::debug!(command = ?lost.0, "shortcut command after the end of Jarvis");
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
        let started = start(Support::Available, || Ok(&keys), &sink);
        assert_eq!(started, Started::Registered(3));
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
        let started = start(Support::Available, || Ok(&keys), &sink);
        assert_eq!(started, Started::Registered(2));
        assert_eq!(keys.keys(), ["Control+Space", "Control+Shift+KeyS"]);
        keys.press("Control+Shift+KeyS");
        assert_eq!(*sent.lock(), [Command::ListenStop]);
    }

    #[test]
    fn an_unavailable_session_tries_nothing() {
        let (sink, _) = recording();
        let started = start(
            Support::Unavailable("no shortcuts here"),
            || -> anyhow::Result<&FakeKeys> { panic!("the system's shortcuts were opened") },
            &sink,
        );
        assert_eq!(started, Started::Unavailable);
    }

    #[test]
    fn shortcuts_that_cannot_open_do_not_stop_the_start() {
        let (sink, _) = recording();
        let started = start(
            Support::Available,
            || -> anyhow::Result<&FakeKeys> { bail!("no display") },
            &sink,
        );
        assert_eq!(started, Started::Failed);
    }

    #[tokio::test]
    async fn commands_reach_the_core_in_the_order_pressed() {
        // The first command is the slowest to handle: run each in a task of
        // its own and the second would overtake it.
        let (done, mut handled) = mpsc::unbounded_channel();
        let sink = in_order(move |command| {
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
