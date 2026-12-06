//! The global shortcuts: by default Ctrl+Space wakes Jarvis (EF-01),
//! Ctrl+Shift+P pauses the conversation (EF-26), Ctrl+Shift+S ends it
//! (EF-27), with the application in the background (JAR-108). Their keys
//! are settings, changed while Jarvis runs (JAR-109).
//!
//! The shell decides nothing about listening (ADR-0005): a press sends its
//! `listen.*` command to the core, which owns every listening state.
//! Registering goes through [`GlobalKeys`], so a test without a screen
//! checks it with a fake; `tauri-plugin-global-shortcut` implements it in
//! the application.
//!
//! A shortcut that cannot be had never stops the start: it stays off, the
//! settings show why (`shortcuts.state`, `shortcut.list`), and a notice
//! says it when its keys are refused or invalid (ADR-0014, a degraded
//! function says so).

use std::sync::Arc;

use jarvis_core::{Delivery, EventBus};
use jarvis_protocol::{
    Command, CommandError, CommandOutcome, Event, Lang, NoticeLevel, SettingsStore, ShortcutAction,
    ShortcutStatus, Shortcuts,
};
use parking_lot::Mutex;

mod bindings;
#[cfg(test)]
mod fake;
mod keys;
#[cfg(target_os = "linux")]
mod linux;
mod notice;
mod plugin;
mod queue;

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

use bindings::Bindings;
pub(crate) use keys::Keys;
pub(crate) use plugin::PluginKeys;
pub(crate) use queue::to_core;

/// Runs on each press of a shortcut.
pub(crate) type OnPress = Box<dyn Fn() + Send + Sync>;

/// Receives the command of a pressed shortcut.
pub(crate) type CommandSink = Arc<dyn Fn(Command) + Send + Sync>;

/// The system's global shortcuts.
pub(crate) trait GlobalKeys: Send + Sync {
    /// Registers `keys`, system-wide; `on_press` runs at each press, not at
    /// the release.
    ///
    /// # Errors
    ///
    /// When the system refuses them: another application holds them, or
    /// they are registered already.
    fn register(&self, keys: Keys, on_press: OnPress) -> anyhow::Result<()>;

    /// Lets `keys` go.
    ///
    /// # Errors
    ///
    /// When the system cannot release them.
    fn unregister(&self, keys: Keys) -> anyhow::Result<()>;
}

/// The global shortcuts while Jarvis runs: registered at start from the
/// settings, and given new keys by `shortcut.set`. The application keeps it
/// in Tauri's state, for the HUD's commands (JAR-17).
pub struct ShortcutService {
    bindings: Mutex<Bindings>,
    store: Arc<dyn SettingsStore>,
    bus: EventBus,
    /// Language of the notices: the answers' language at start.
    lang: Lang,
    /// Held through a whole `shortcut.set`: one change at a time, so each
    /// one plans on the keys the last one left, and their states and records
    /// come out in order. Only a change waits for it, on a blocking thread:
    /// `bindings` is never held while the system works.
    changing: Mutex<()>,
}

impl std::fmt::Debug for ShortcutService {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ShortcutService")
            .field("bindings", &self.bindings)
            .finish_non_exhaustive()
    }
}

impl ShortcutService {
    /// Registers `shortcuts` on the system's shortcuts, opened by `open`;
    /// each press sends its command to `sink`. Changed keys are recorded in
    /// `store`, and the state of the shortcuts published on `bus`.
    ///
    /// Nothing here fails the start: shortcuts that cannot open (a Wayland
    /// session) or keys that are refused stay off, and say so.
    pub(crate) fn start<K: GlobalKeys + 'static>(
        open: impl FnOnce() -> anyhow::Result<K>,
        shortcuts: &Shortcuts,
        lang: Lang,
        sink: CommandSink,
        store: Arc<dyn SettingsStore>,
        bus: EventBus,
    ) -> Arc<Self> {
        let keys = match open() {
            Ok(keys) => Some(Arc::new(keys) as Arc<dyn GlobalKeys>),
            Err(err) => {
                tracing::warn!(
                    error = %format!("{err:#}"),
                    "global shortcuts off: use the wake word or the HUD instead"
                );
                None
            }
        };
        let bindings = Bindings::register(keys, shortcuts, sink);
        let statuses = bindings.statuses();
        let service = Arc::new(Self {
            bindings: Mutex::new(bindings),
            store,
            bus,
            lang,
            changing: Mutex::new(()),
        });
        for status in &statuses {
            if let Some(text) = notice::not_working(lang, status.action, &status.keys, status.state)
            {
                service
                    .bus
                    .notify(NoticeLevel::Warning, text, Delivery::Shown);
            }
        }
        tracing::info!(shortcuts = ?statuses, "global shortcuts");
        service.bus.publish(
            None,
            Event::ShortcutsState {
                shortcuts: statuses,
            },
        );
        service
    }

    /// Handles `command` if it is about the shortcuts (`shortcut.list`,
    /// `shortcut.set`); otherwise gives it back, as
    /// [`Orchestrator::try_handle`](jarvis_core::Orchestrator::try_handle)
    /// does.
    ///
    /// # Errors
    ///
    /// The command itself, when it is not about the shortcuts.
    pub async fn try_handle(self: &Arc<Self>, command: Command) -> Result<CommandOutcome, Command> {
        match command {
            Command::ShortcutList => Ok(CommandOutcome::Shortcuts {
                shortcuts: self.list(),
            }),
            Command::ShortcutSet { action, keys } => Ok(self.set(action, keys).await),
            other => Err(other),
        }
    }

    /// Each shortcut: its keys and whether it works.
    pub fn list(&self) -> Vec<ShortcutStatus> {
        self.bindings.lock().statuses()
    }

    /// Gives `action` new keys at once (`shortcut.set`), then records them
    /// in `config.toml`. Refused keys leave the old ones active. Accepted
    /// keys stand whatever happens to the file: a failed record is logged
    /// and shown as a notice.
    ///
    /// Runs on a blocking thread: the plugin waits for the main thread, and
    /// the record writes a file.
    pub async fn set(self: &Arc<Self>, action: ShortcutAction, keys: String) -> CommandOutcome {
        let service = Arc::clone(self);
        let refused = keys.clone();
        match tauri::async_runtime::spawn_blocking(move || service.set_now(action, &keys)).await {
            Ok(outcome) => outcome,
            Err(err) => {
                tracing::error!(error = %err, "shortcut change failed");
                CommandOutcome::Rejected {
                    error: CommandError::ShortcutRefused { keys: refused },
                }
            }
        }
    }

    fn set_now(&self, action: ShortcutAction, keys: &str) -> CommandOutcome {
        let _one_at_a_time = self.changing.lock();
        // Checked, then asked of the system out of the lock: the plugin
        // waits for the main thread, which may need `list` meanwhile.
        let planned = self.bindings.lock().plan(action, keys);
        let change = match planned.and_then(|change| change.run().map(|()| change)) {
            Ok(change) => change,
            Err(error) => {
                tracing::info!(action = action.as_str(), %error, "shortcut keys refused");
                return CommandOutcome::Rejected { error };
            }
        };
        let statuses = {
            let mut bindings = self.bindings.lock();
            bindings.apply(change);
            bindings.statuses()
        };
        tracing::info!(
            action = action.as_str(),
            keys = keys.trim(),
            "shortcut keys changed"
        );
        self.bus.publish(
            None,
            Event::ShortcutsState {
                shortcuts: statuses,
            },
        );
        self.record(action);
        CommandOutcome::Accepted
    }

    /// Records the keys of `action` in use, under `changing`: the file never
    /// ends on older keys.
    fn record(&self, action: ShortcutAction) {
        let keys = self.bindings.lock().text(action).to_owned();
        if let Err(err) = self.store.save_shortcut(action, &keys) {
            tracing::error!(action = action.as_str(), error = %err, "cannot record the shortcut keys");
            self.bus.notify(
                NoticeLevel::Warning,
                notice::not_recorded(self.lang, &keys),
                Delivery::Shown,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use anyhow::bail;
    use jarvis_protocol::{EventEnvelope, Notice, ShortcutState, mock::MockSettingsStore};
    use tokio::sync::broadcast;

    use super::fake::{FakeKeys, recording};
    use super::*;

    struct Started {
        keys: Arc<FakeKeys>,
        service: Arc<ShortcutService>,
        store: Arc<MockSettingsStore>,
        sent: Arc<Mutex<Vec<Command>>>,
        events: broadcast::Receiver<EventEnvelope>,
    }

    fn start_with(keys: Arc<FakeKeys>, shortcuts: &Shortcuts) -> Started {
        let (sink, sent) = recording();
        let store = Arc::new(MockSettingsStore::new(true));
        let bus = EventBus::new();
        let events = bus.subscribe();
        let opened = Arc::clone(&keys);
        let service = ShortcutService::start(
            move || Ok(SharedKeys(opened)),
            shortcuts,
            Lang::Fr,
            sink,
            Arc::clone(&store) as Arc<dyn SettingsStore>,
            bus,
        );
        Started {
            keys,
            service,
            store,
            sent,
            events,
        }
    }

    /// The fake, opened as the plugin is: owned by the service.
    struct SharedKeys(Arc<FakeKeys>);

    impl GlobalKeys for SharedKeys {
        fn register(&self, keys: Keys, on_press: OnPress) -> anyhow::Result<()> {
            self.0.register(keys, on_press)
        }

        fn unregister(&self, keys: Keys) -> anyhow::Result<()> {
            self.0.unregister(keys)
        }
    }

    fn drain(events: &mut broadcast::Receiver<EventEnvelope>) -> Vec<Event> {
        std::iter::from_fn(|| events.try_recv().ok().map(|envelope| envelope.event)).collect()
    }

    fn notices(events: &[Event]) -> Vec<Notice> {
        events
            .iter()
            .filter_map(|event| match event {
                Event::Notice { notice } => Some(notice.clone()),
                _ => None,
            })
            .collect()
    }

    fn state_event(events: &[Event]) -> Vec<ShortcutStatus> {
        let mut states = events.iter().filter_map(|event| match event {
            Event::ShortcutsState { shortcuts } => Some(shortcuts.clone()),
            _ => None,
        });
        let state = states.next().expect("no shortcuts.state");
        assert!(states.next().is_none(), "two shortcuts.state");
        state
    }

    #[test]
    fn the_start_publishes_the_state_and_tells_a_conflict() {
        let mut started = start_with(FakeKeys::refusing("Control+Space"), &Shortcuts::default());
        let events = drain(&mut started.events);
        let shortcuts = state_event(&events);
        assert_eq!(shortcuts, started.service.list());
        assert_eq!(shortcuts[0].state, ShortcutState::Refused);
        assert_eq!(shortcuts[1].state, ShortcutState::Active);

        let notices = notices(&events);
        assert_eq!(notices.len(), 1, "{notices:?}");
        assert_eq!(notices[0].level, NoticeLevel::Warning);
        assert!(!notices[0].spoken);
        assert!(
            notices[0].text.contains("Control+Space"),
            "{}",
            notices[0].text
        );
    }

    #[test]
    fn invalid_keys_in_the_settings_do_not_stop_the_start() {
        let shortcuts = Shortcuts {
            stop: "Control+Banana".into(),
            ..Shortcuts::default()
        };
        let mut started = start_with(FakeKeys::new(), &shortcuts);
        let events = drain(&mut started.events);
        assert_eq!(state_event(&events)[2].state, ShortcutState::Invalid);
        assert!(notices(&events)[0].text.contains("pas valable"));
        started.keys.press("Control+Space");
        assert_eq!(*started.sent.lock(), [Command::ListenWake]);
    }

    #[test]
    fn shortcuts_that_cannot_open_do_not_stop_the_start() {
        let (sink, sent) = recording();
        let bus = EventBus::new();
        let mut events = bus.subscribe();
        let service = ShortcutService::start(
            || -> anyhow::Result<SharedKeys> { bail!("a Wayland session") },
            &Shortcuts::default(),
            Lang::Fr,
            sink,
            Arc::new(MockSettingsStore::new(true)),
            bus,
        );
        let events = drain(&mut events);
        assert!(
            state_event(&events)
                .iter()
                .all(|status| status.state == ShortcutState::Unavailable)
        );
        // Logged and shown in the settings, not a notice at each start.
        assert_eq!(notices(&events), []);
        assert!(sent.lock().is_empty());
        assert_eq!(service.list().len(), 3);
    }

    #[tokio::test]
    async fn a_change_applies_at_once_and_is_recorded() {
        let mut started = start_with(FakeKeys::new(), &Shortcuts::default());
        drain(&mut started.events);
        let outcome = started
            .service
            .try_handle(Command::ShortcutSet {
                action: ShortcutAction::Wake,
                keys: "Alt+Shift+KeyJ".into(),
            })
            .await
            .unwrap();
        assert_eq!(outcome, CommandOutcome::Accepted);

        started.keys.press("Alt+Shift+KeyJ");
        assert_eq!(*started.sent.lock(), [Command::ListenWake]);
        assert_eq!(
            started.store.shortcut(ShortcutAction::Wake).as_deref(),
            Some("Alt+Shift+KeyJ")
        );
        let events = drain(&mut started.events);
        assert_eq!(state_event(&events)[0].keys, "Alt+Shift+KeyJ");
        assert_eq!(
            started.service.try_handle(Command::ShortcutList).await,
            Ok(CommandOutcome::Shortcuts {
                shortcuts: started.service.list()
            })
        );
    }

    #[tokio::test]
    async fn a_conflict_is_refused_and_nothing_is_recorded() {
        let mut started = start_with(FakeKeys::refusing("Alt+Shift+KeyJ"), &Shortcuts::default());
        drain(&mut started.events);
        for (keys, error) in [
            (
                "Alt+Shift+KeyJ",
                CommandError::ShortcutRefused {
                    keys: "Alt+Shift+KeyJ".into(),
                },
            ),
            (
                "Control+Banana",
                CommandError::ShortcutInvalid {
                    keys: "Control+Banana".into(),
                },
            ),
        ] {
            let outcome = started.service.set(ShortcutAction::Wake, keys.into()).await;
            assert_eq!(outcome, CommandOutcome::Rejected { error });
        }
        assert_eq!(started.store.saves(), 0);
        assert_eq!(drain(&mut started.events), []);
        // The old keys still work.
        started.keys.press("Control+Space");
        assert_eq!(*started.sent.lock(), [Command::ListenWake]);
    }

    #[tokio::test]
    async fn a_failed_record_keeps_the_change_and_says_so() {
        let mut started = start_with(FakeKeys::new(), &Shortcuts::default());
        drain(&mut started.events);
        started.store.fail_save(true);
        let outcome = started
            .service
            .set(ShortcutAction::Stop, "Alt+KeyS".into())
            .await;
        assert_eq!(outcome, CommandOutcome::Accepted);
        started.keys.press("Alt+KeyS");
        assert_eq!(*started.sent.lock(), [Command::ListenStop]);
        let notices = notices(&drain(&mut started.events));
        assert_eq!(notices.len(), 1);
        assert!(notices[0].text.contains("Alt+KeyS"));
    }

    #[test]
    fn the_state_is_read_while_the_system_registers() {
        // The plugin blocks until the main thread registers the keys: the
        // main thread may read the state meanwhile, and must not wait.
        let started = start_with(FakeKeys::new(), &Shortcuts::default());
        let (has_started, release) = started.keys.hold_next_register();
        let service = Arc::clone(&started.service);
        let change = std::thread::spawn(move || service.set_now(ShortcutAction::Wake, "Alt+KeyJ"));
        has_started
            .recv_timeout(std::time::Duration::from_secs(5))
            .expect("the registration never started");

        let service = Arc::clone(&started.service);
        let (listed, list) = std::sync::mpsc::channel();
        std::thread::spawn(move || listed.send(service.list()).unwrap());
        let during = list
            .recv_timeout(std::time::Duration::from_secs(5))
            .expect("list waited for the registration");
        // Not applied yet.
        assert_eq!(during[0].keys, "Control+Space");

        drop(release);
        assert_eq!(change.join().unwrap(), CommandOutcome::Accepted);
        assert_eq!(started.service.list()[0].keys, "Alt+KeyJ");
    }

    #[tokio::test]
    async fn other_commands_are_given_back() {
        let started = start_with(FakeKeys::new(), &Shortcuts::default());
        assert_eq!(
            started.service.try_handle(Command::ListenWake).await,
            Err(Command::ListenWake)
        );
    }
}
