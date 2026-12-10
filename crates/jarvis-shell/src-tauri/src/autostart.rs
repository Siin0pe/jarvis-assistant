//! Whether Jarvis starts with the computer (JAR-189, ADR-0050):
//! `autostart.get` and `autostart.set`, over the system's start entry
//! ([`LoginItem`]). The entry starts Jarvis with [`HIDDEN_ARG`], so it opens
//! no window.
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

mod ports;
mod system;

pub(crate) use ports::{HIDDEN_ARG, LoginItem};
pub(crate) use system::SystemLoginItem;

/// Whether `args`, the program's name left out, ask for a start with no
/// window.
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
    #[cfg(target_os = "linux")]
    let appimage = env.appimage;
    #[cfg(not(target_os = "linux"))]
    let appimage = {
        drop(env);
        None
    };
    match SystemLoginItem::open(appimage) {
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
mod tests {
    use jarvis_protocol::mock::MockSettingsStore;

    use super::*;

    /// The system's entries in memory, which can be broken.
    #[derive(Default)]
    struct FakeItem {
        enabled: Mutex<bool>,
        broken: Mutex<bool>,
        /// Takes a change and keeps its state, as an entry turned off
        /// elsewhere does.
        deaf: Mutex<bool>,
    }

    impl FakeItem {
        fn check(&self) -> anyhow::Result<()> {
            anyhow::ensure!(!*self.broken.lock(), "the registry is locked");
            Ok(())
        }
    }

    impl LoginItem for Arc<FakeItem> {
        fn is_enabled(&self) -> anyhow::Result<bool> {
            self.check()?;
            Ok(*self.enabled.lock())
        }

        fn set(&self, enabled: bool) -> anyhow::Result<()> {
            self.check()?;
            if *self.deaf.lock() {
                return Ok(());
            }
            *self.enabled.lock() = enabled;
            Ok(())
        }
    }

    struct Setup {
        item: Arc<FakeItem>,
        store: Arc<MockSettingsStore>,
        service: Arc<AutostartService>,
    }

    fn setup(asked: bool) -> Setup {
        let item = Arc::new(FakeItem::default());
        let store = Arc::new(MockSettingsStore::new(true));
        let service = AutostartService::new(
            Some(Box::new(Arc::clone(&item))),
            asked,
            Arc::clone(&store) as _,
        );
        Setup {
            item,
            store,
            service,
        }
    }

    async fn send(service: &Arc<AutostartService>, command: Command) -> CommandOutcome {
        service.try_handle(command).await.expect("handled")
    }

    fn state(enabled: bool, ask: bool) -> CommandOutcome {
        CommandOutcome::Autostart {
            autostart: Autostart { enabled, ask },
        }
    }

    #[test]
    fn only_the_hidden_argument_starts_with_no_window() {
        let args = |args: &[&str]| started_hidden(args.iter().map(OsString::from));
        assert!(args(&["--hidden"]));
        assert!(args(&["--verbose", "--hidden"]));
        assert!(!args(&[]));
        assert!(!args(&["--hidden=false"]));
        assert!(!args(&["hidden"]));
    }

    #[tokio::test]
    async fn a_first_launch_asks_and_changes_nothing() {
        let s = setup(false);
        assert_eq!(
            send(&s.service, Command::AutostartGet).await,
            state(false, true)
        );
        assert!(!*s.item.enabled.lock());
        assert!(!s.store.autostart_asked());
    }

    #[tokio::test]
    async fn a_yes_adds_the_entry_and_is_remembered() {
        let s = setup(false);
        let yes = Command::AutostartSet { enabled: true };
        assert_eq!(send(&s.service, yes).await, state(true, false));
        assert!(*s.item.enabled.lock());
        assert!(s.store.autostart_asked());
    }

    #[tokio::test]
    async fn a_refusal_is_remembered_and_not_asked_again() {
        let s = setup(false);
        let no = Command::AutostartSet { enabled: false };
        assert_eq!(send(&s.service, no).await, state(false, false));
        assert!(s.store.autostart_asked());
        assert_eq!(
            send(&s.service, Command::AutostartGet).await,
            state(false, false)
        );
        // The next start reads the answer back from the file.
        let next = setup(true);
        assert_eq!(
            send(&next.service, Command::AutostartGet).await,
            state(false, false)
        );
    }

    #[tokio::test]
    async fn the_state_is_read_from_the_system_not_from_the_answer() {
        let s = setup(false);
        send(&s.service, Command::AutostartSet { enabled: true }).await;
        // Removed elsewhere (Task Manager, the autostart folder).
        *s.item.enabled.lock() = false;
        assert_eq!(
            send(&s.service, Command::AutostartGet).await,
            state(false, false)
        );
    }

    #[tokio::test]
    async fn an_entry_already_there_is_not_asked_about() {
        let s = setup(false);
        *s.item.enabled.lock() = true;
        assert_eq!(
            send(&s.service, Command::AutostartGet).await,
            state(true, false)
        );
    }

    #[tokio::test]
    async fn an_unreadable_system_is_an_error_never_a_default() {
        let s = setup(false);
        *s.item.broken.lock() = true;
        let failed = rejected(CommandError::AutostartFailed);
        assert_eq!(send(&s.service, Command::AutostartGet).await, failed);
    }

    #[tokio::test]
    async fn a_yes_the_system_refuses_is_asked_again_a_no_is_not() {
        let s = setup(false);
        *s.item.broken.lock() = true;
        let failed = rejected(CommandError::AutostartFailed);
        let yes = Command::AutostartSet { enabled: true };
        assert_eq!(send(&s.service, yes).await, failed);
        assert!(!s.store.autostart_asked());
        let no = Command::AutostartSet { enabled: false };
        assert_eq!(send(&s.service, no).await, failed);
        assert!(s.store.autostart_asked());
    }

    #[tokio::test]
    async fn a_yes_that_leaves_the_entry_off_is_asked_again() {
        let s = setup(false);
        *s.item.deaf.lock() = true;
        let yes = Command::AutostartSet { enabled: true };
        assert_eq!(send(&s.service, yes).await, state(false, true));
        assert!(!s.store.autostart_asked());
    }

    #[tokio::test]
    async fn an_answer_the_file_cannot_keep_still_holds_while_jarvis_runs() {
        let s = setup(false);
        s.store.fail_save(true);
        let no = Command::AutostartSet { enabled: false };
        assert_eq!(send(&s.service, no).await, state(false, false));
    }

    #[tokio::test]
    async fn a_build_without_a_start_entry_says_so_and_asks_nothing() {
        let store = Arc::new(MockSettingsStore::new(true));
        let service = AutostartService::new(None, false, Arc::clone(&store) as _);
        let yes = Command::AutostartSet { enabled: true };
        assert_eq!(
            send(&service, yes).await,
            rejected(CommandError::Unavailable {
                command: "autostart.set".into()
            })
        );
        assert!(!store.autostart_asked());
        assert!(service.try_handle(Command::Status).await.is_err());
    }
}
