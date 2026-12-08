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

use async_trait::async_trait;
use jarvis_core::{Delivery, EventBus, ShortcutKeys};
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
mod ports;
mod queue;
mod system;

use bindings::Bindings;
pub(crate) use plugin::PluginKeys;
pub(crate) use ports::{CommandSink, GlobalKeys, KeysChanged};
pub(crate) use queue::to_core;

/// The global shortcuts while Jarvis runs: registered at start from the
/// settings, and given new keys by `shortcut.set`. The application keeps it
/// in Tauri's state, for the HUD's commands (JAR-17).
pub struct ShortcutService {
    bindings: Mutex<Bindings>,
    store: Arc<dyn SettingsStore>,
    /// Told the keys accepted, for the core's settings.
    changed: KeysChanged,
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
    /// `store` and told to `changed`, and the state of the shortcuts
    /// published on `bus`.
    ///
    /// Nothing here fails the start: shortcuts that cannot open (a Wayland
    /// session) or keys that are refused stay off, and say so.
    pub(crate) fn start<K: GlobalKeys + 'static>(
        open: impl FnOnce() -> anyhow::Result<K>,
        shortcuts: &Shortcuts,
        lang: Lang,
        sink: CommandSink,
        store: Arc<dyn SettingsStore>,
        changed: KeysChanged,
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
            changed,
            bus,
            lang,
            changing: Mutex::new(()),
        });
        for status in &statuses {
            if let Some(text) = notice::not_working(lang, status) {
                service
                    .bus
                    .notify(NoticeLevel::Warning, text, Delivery::Shown);
            }
        }
        tracing::info!(shortcuts = ?statuses, "global shortcuts");
        service.publish(statuses);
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
        let keys = keys.trim();
        tracing::info!(action = action.as_str(), keys, "shortcut keys changed");
        self.publish(statuses);
        (self.changed)(action, keys.to_owned());
        self.record(action, keys);
        CommandOutcome::Accepted
    }

    fn publish(&self, shortcuts: Vec<ShortcutStatus>) {
        self.bus.publish(None, Event::ShortcutsState { shortcuts });
    }

    /// Records the keys of `action` in use, under `changing`: the file never
    /// ends on older keys.
    fn record(&self, action: ShortcutAction, keys: &str) {
        if let Err(err) = self.store.save_shortcut(action, keys) {
            tracing::error!(action = action.as_str(), error = %err, "cannot record the shortcut keys");
            self.bus.notify(
                NoticeLevel::Warning,
                notice::not_recorded(self.lang, keys),
                Delivery::Shown,
            );
        }
    }
}

/// The model's `settings.set` changes the keys as `shortcut.set` does
/// (JAR-192).
#[async_trait]
impl ShortcutKeys for ShortcutService {
    async fn set_keys(
        self: Arc<Self>,
        action: ShortcutAction,
        keys: String,
    ) -> Result<(), CommandError> {
        match self.set(action, keys).await {
            CommandOutcome::Rejected { error } => Err(error),
            _ => Ok(()),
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
        /// The keys told to the core's settings.
        told: Told,
        events: broadcast::Receiver<EventEnvelope>,
    }

    /// The keys told to the core's settings, in order.
    type Told = Arc<Mutex<Vec<(ShortcutAction, String)>>>;

    /// Records what the core's settings are told.
    fn telling() -> (KeysChanged, Told) {
        let told = Arc::new(Mutex::new(Vec::new()));
        let teller = Arc::clone(&told);
        (
            Arc::new(move |action, keys| teller.lock().push((action, keys))),
            told,
        )
    }

    fn start_with(keys: Arc<FakeKeys>, shortcuts: &Shortcuts) -> Started {
        let (sink, sent) = recording();
        let store = Arc::new(MockSettingsStore::new(true));
        let bus = EventBus::new();
        let events = bus.subscribe();
        let opened = Arc::clone(&keys);
        let (changed, told) = telling();
        let service = ShortcutService::start(
            move || Ok(opened),
            shortcuts,
            Lang::Fr,
            sink,
            Arc::clone(&store) as Arc<dyn SettingsStore>,
            changed,
            bus,
        );
        Started {
            keys,
            service,
            store,
            sent,
            told,
            events,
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
            || -> anyhow::Result<Arc<FakeKeys>> { bail!("a Wayland session") },
            &Shortcuts::default(),
            Lang::Fr,
            sink,
            Arc::new(MockSettingsStore::new(true)),
            telling().0,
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
        // The core's settings follow (JAR-149).
        assert_eq!(
            *started.told.lock(),
            [(ShortcutAction::Wake, "Alt+Shift+KeyJ".to_owned())]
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
        assert!(started.told.lock().is_empty(), "refused keys are not told");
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
