//! The global shortcuts: by default Ctrl+Space wakes Jarvis (EF-01),
//! Ctrl+Shift+P pauses the conversation (EF-26), Ctrl+Shift+S ends it
//! (EF-27), with the application in the background. Their keys
//! are settings, changed while Jarvis runs.
//!
//! The shell decides nothing about listening (ADR-0247): a press sends its
//! `listen.*` command to the core, which owns every listening state.
//! Registering goes through [`GlobalKeys`], so a test without a screen
//! checks it with a fake; `tauri-plugin-global-shortcut` implements it in
//! the application.
//!
//! A shortcut that cannot be had never stops the start: it stays off, the
//! settings show why (`shortcuts.state`, `shortcut.list`), and a notice
//! says it when its keys are refused or invalid (ADR-0234, a degraded
//! function says so).

use std::sync::Arc;

use async_trait::async_trait;
use jarvis_core::{Delivery, EventBus, ShortcutKeys};
use jarvis_protocol::{
    Catalogues, Command, CommandError, CommandOutcome, Event, NoticeLevel, SettingsStore,
    ShortcutAction, ShortcutStatus, Shortcuts,
};
use parking_lot::Mutex;

mod bindings;
#[cfg(test)]
mod fake;
mod keys;
#[cfg(target_os = "linux")]
mod linux;
mod notice;
// Named, not `not(linux)`: see docs/rules/code.md, « A per-system seam ».
#[cfg(any(windows, target_os = "macos"))]
mod other;
mod plugin;
mod ports;
mod queue;
mod system;

use bindings::Bindings;
pub(crate) use plugin::PluginKeys;
pub(crate) use ports::{CommandSink, GlobalKeys, KeysChanged};
pub(crate) use queue::to_core;

/// Who asks for new keys.
#[derive(Debug, Clone, Copy)]
enum Asker {
    /// The user, on the settings screen (`shortcut.set`).
    User,
    /// The model (`settings.set`).
    Model,
}

/// The global shortcuts while Jarvis runs: registered at start from the
/// settings, and given new keys by `shortcut.set`. The application keeps it
/// in Tauri's state, for the HUD's commands.
pub struct ShortcutService {
    bindings: Mutex<Bindings>,
    store: Arc<dyn SettingsStore>,
    /// Told the keys accepted, for the core's settings.
    changed: KeysChanged,
    bus: EventBus,
    /// The shell's catalogues for its notices.
    catalogues: Arc<Catalogues>,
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
        catalogues: Arc<Catalogues>,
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
            catalogues,
            changing: Mutex::new(()),
        });
        let lang = service.bus.language();
        for status in &statuses {
            match notice::not_working(&service.catalogues, lang, status) {
                Ok(Some(text)) => {
                    service
                        .bus
                        .notify(NoticeLevel::Warning, text, Delivery::Shown);
                }
                Ok(None) => {}
                Err(err) => {
                    tracing::error!(error = %err, "a shortcut notice cannot be written");
                }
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
        self.set_as(Asker::User, action, keys).await
    }

    async fn set_as(
        self: &Arc<Self>,
        asker: Asker,
        action: ShortcutAction,
        keys: String,
    ) -> CommandOutcome {
        let service = Arc::clone(self);
        let refused = keys.clone();
        match tauri::async_runtime::spawn_blocking(move || service.set_now(asker, action, &keys))
            .await
        {
            Ok(outcome) => outcome,
            Err(err) => {
                tracing::error!(error = %err, "shortcut change failed");
                CommandOutcome::Rejected {
                    error: CommandError::ShortcutRefused { keys: refused },
                }
            }
        }
    }

    fn set_now(&self, asker: Asker, action: ShortcutAction, keys: &str) -> CommandOutcome {
        let _one_at_a_time = self.changing.lock();
        // Checked, then asked of the system out of the lock: the plugin
        // waits for the main thread, which may need `list` meanwhile.
        let planned = {
            let bindings = self.bindings.lock();
            match asker {
                Asker::User => Ok(()),
                Asker::Model => bindings.spare_stop(action, keys),
            }
            .and_then(|()| bindings.plan(action, keys))
        };
        let change = match planned.and_then(|change| change.run().map(|()| change)) {
            Ok(change) => change,
            Err(error) => {
                // The code only: the keys may come from what the model read,
                // and the outcome gives them back to the user.
                tracing::info!(
                    action = action.as_str(),
                    code = error.code(),
                    "shortcut keys refused"
                );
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
        // A copy: the listener takes its own, the keys are recorded after.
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
            let lang = self.bus.language();
            match notice::not_recorded(&self.catalogues, lang, keys) {
                Ok(text) => {
                    self.bus.notify(NoticeLevel::Warning, text, Delivery::Shown);
                }
                Err(err) => {
                    tracing::error!(error = %err, "a shortcut notice cannot be written");
                }
            }
        }
    }
}

/// The model's `settings.set` changes the keys as `shortcut.set` does,
/// but never gives another shortcut the stop shortcut's keys, even while
/// they are off.
#[async_trait]
impl ShortcutKeys for ShortcutService {
    async fn set_keys(
        self: Arc<Self>,
        action: ShortcutAction,
        keys: String,
    ) -> Result<(), CommandError> {
        match self.set_as(Asker::Model, action, keys).await {
            CommandOutcome::Rejected { error } => Err(error),
            _ => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests;
