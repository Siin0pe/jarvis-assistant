//! Whether Jarvis starts with the computer (ADR-0050):
//! `autostart.get` and `autostart.set`, over the system's start entry
//! ([`LoginItem`]). The entry starts Jarvis with [`HIDDEN_ARG`], so it opens
//! reduced to the orb.
//!
//! Whether Jarvis starts with the computer is read from the system at each
//! answer: the user may remove the entry or turn it off elsewhere (Task
//! Manager). `config.toml` only keeps that they answered the question, so a
//! refusal is not asked again.

use std::ffi::OsString;
use std::sync::Arc;

use async_trait::async_trait;
use jarvis_protocol::{Autostart, Command, CommandError, CommandOutcome, SettingsStore};
use parking_lot::Mutex;

use crate::routing::Handler;

#[cfg(target_os = "linux")]
#[path = "autostart/appimage/linux.rs"]
mod appimage;
#[cfg(target_os = "macos")]
#[path = "autostart/appimage/macos.rs"]
mod appimage;
#[cfg(windows)]
#[path = "autostart/appimage/windows.rs"]
mod appimage;
mod ports;
mod system;

pub(crate) use ports::{HIDDEN_ARG, LoginItem};
pub(crate) use system::SystemLoginItem;

/// Whether `args`, the program's name left out, ask for a start that
/// leaves the main window hidden.
pub(crate) fn started_hidden(args: impl IntoIterator<Item = OsString>) -> bool {
    args.into_iter().any(|arg| arg == HIDDEN_ARG)
}

/// The system's entry that starts Jarvis with the computer; `None` in a
/// development build, whose pages come from the dev server, or when the
/// entry cannot be prepared.
pub(crate) fn login_item(env: tauri::Env) -> Option<Box<dyn LoginItem>> {
    if tauri::is_dev() {
        return None;
    }
    match SystemLoginItem::open(appimage::of(env)) {
        Ok(item) => Some(Box::new(item)),
        Err(err) => {
            tracing::warn!(error = %format!("{err:#}"), "no start with the computer");
            None
        }
    }
}

/// The start with the computer while Jarvis runs.
pub(crate) struct AutostartService {
    /// `None` when this build gives no start entry (a development build).
    item: Option<Box<dyn LoginItem>>,
    store: Arc<dyn SettingsStore>,
    /// Whether the user answered. Held through a whole command, so a read
    /// never sees half a change; only blocking threads take it.
    asked: Mutex<bool>,
}

impl AutostartService {
    /// The service over `item`; `asked` as `config.toml` holds it, recorded
    /// in `store`.
    pub(crate) fn new(
        item: Option<Box<dyn LoginItem>>,
        asked: bool,
        store: Arc<dyn SettingsStore>,
    ) -> Arc<Self> {
        Arc::new(Self {
            item,
            store,
            asked: Mutex::new(asked),
        })
    }

    /// The system's state, and whether to ask the user.
    fn state(item: &dyn LoginItem, asked: bool) -> anyhow::Result<Autostart> {
        let enabled = item.is_enabled()?;
        Ok(Autostart {
            enabled,
            ask: !asked && !enabled,
        })
    }

    /// `autostart.get` (`change` is `None`) and `autostart.set`.
    fn answer(&self, item: &dyn LoginItem, change: Option<bool>) -> anyhow::Result<Autostart> {
        let mut asked = self.asked.lock();
        match change {
            None => {}
            // A refusal is the user's answer whatever the system then does.
            Some(false) => {
                self.remember(&mut asked);
                item.set(false)?;
            }
            // A yes the system did not take is asked again at the next start.
            Some(true) => {
                item.set(true)?;
                if item.is_enabled()? {
                    self.remember(&mut asked);
                }
            }
        }
        Self::state(item, *asked)
    }

    /// Notes that the user answered, in `config.toml` too. A file that
    /// cannot be written is logged: the answer holds until Jarvis ends.
    fn remember(&self, asked: &mut bool) {
        if *asked {
            return;
        }
        *asked = true;
        if let Err(err) = self.store.save_autostart_asked() {
            tracing::error!(error = %err, "cannot record the answer about the start with the computer");
        }
    }

    /// Runs [`answer`](Self::answer) on a blocking thread: the system's
    /// entries are files or the registry.
    async fn run(self: Arc<Self>, change: Option<bool>, command: &'static str) -> CommandOutcome {
        if self.item.is_none() {
            return rejected(CommandError::Unavailable {
                command: command.to_owned(),
            });
        }
        let answered = tauri::async_runtime::spawn_blocking(move || {
            self.item
                .as_deref()
                .map(|item| self.answer(item, change))
                .transpose()
        })
        .await;
        match answered {
            Ok(Ok(Some(autostart))) => {
                if change.is_some() {
                    tracing::info!(
                        enabled = autostart.enabled,
                        "start with the computer changed"
                    );
                }
                CommandOutcome::Autostart { autostart }
            }
            // `item` was there above and never leaves.
            Ok(Ok(None)) => rejected(CommandError::AutostartFailed),
            Ok(Err(err)) => {
                tracing::warn!(command, error = %format!("{err:#}"), "the system's start entry");
                rejected(CommandError::AutostartFailed)
            }
            Err(err) => {
                tracing::error!(command, error = %err, "the start entry's task failed");
                rejected(CommandError::AutostartFailed)
            }
        }
    }
}

fn rejected(error: CommandError) -> CommandOutcome {
    CommandOutcome::Rejected { error }
}

#[async_trait]
impl Handler for Arc<AutostartService> {
    async fn try_handle(&self, command: Command) -> Result<CommandOutcome, Command> {
        let name = command.name();
        let change = match command {
            Command::AutostartGet => None,
            Command::AutostartSet { enabled } => Some(enabled),
            other => return Err(other),
        };
        Ok(Arc::clone(self).run(change, name).await)
    }
}

#[cfg(test)]
mod tests;
