//! The HUD's commands (JAR-138): one Tauri command, `command`, takes a
//! [`Command`] and gives the service that owns it, in this order:
//! [`Jarvis`] (`status`, the orchestrator's, then the permission gate's),
//! then the [`ShortcutService`]. A command that no service handles yet is
//! refused with [`CommandError::Unavailable`], never answered with a
//! pretended success.
//!
//! The command is parsed by Tauri into the protocol's [`Command`], which
//! refuses unknown fields (ADR-0007): a message that does not parse never
//! reaches a service, and the HUD's call fails with Tauri's error.

use std::sync::Arc;

use async_trait::async_trait;
use jarvis_protocol::{Command, CommandError, CommandOutcome};
use tauri::{AppHandle, Manager, Runtime};

use crate::{Jarvis, ShortcutService};

/// A service that handles some commands and gives the others back.
#[async_trait]
pub(crate) trait Handler: Send + Sync {
    /// Handles `command` if it is this service's.
    ///
    /// # Errors
    ///
    /// The command itself, when it is not this service's.
    async fn try_handle(&self, command: Command) -> Result<CommandOutcome, Command>;
}

#[async_trait]
impl Handler for Jarvis {
    async fn try_handle(&self, command: Command) -> Result<CommandOutcome, Command> {
        self.handle(command).await
    }
}

#[async_trait]
impl Handler for Arc<ShortcutService> {
    async fn try_handle(&self, command: Command) -> Result<CommandOutcome, Command> {
        ShortcutService::try_handle(self, command).await
    }
}

/// Gives `command` to each of `services` in turn, until one handles it.
pub(crate) async fn route(services: &[&dyn Handler], command: Command) -> CommandOutcome {
    let mut command = command;
    for service in services {
        match service.try_handle(command).await {
            Ok(outcome) => return outcome,
            Err(given_back) => command = given_back,
        }
    }
    tracing::debug!(
        command = command.name(),
        "no service handles this command yet"
    );
    CommandOutcome::Rejected {
        error: CommandError::Unavailable {
            command: command.name().to_owned(),
        },
    }
}

/// The HUD's one entry for commands (`invoke("command", { command })`).
/// Takes the application, not borrowed state, so that it answers the
/// outcome itself, a refusal included. Both services are in Tauri's state
/// before a window can send anything (`run`); one missing would only leave
/// its commands `unavailable`.
#[tauri::command]
pub(crate) async fn command<R: Runtime>(app: AppHandle<R>, command: Command) -> CommandOutcome {
    let jarvis = app.try_state::<Arc<Jarvis>>();
    let shortcuts = app.try_state::<Arc<ShortcutService>>();
    let mut services: Vec<&dyn Handler> = Vec::with_capacity(2);
    if let Some(jarvis) = &jarvis {
        services.push(jarvis.inner().as_ref());
    }
    if let Some(shortcuts) = &shortcuts {
        services.push(shortcuts.inner());
    }
    route(&services, command).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use jarvis_core::EventBus;
    use jarvis_protocol::mock::MockSettingsStore;
    use jarvis_protocol::{Lang, ShortcutAction, ShortcutState, Shortcuts};
    use parking_lot::Mutex;

    use crate::shortcuts;

    /// Handles the commands it is given, records every command it sees.
    struct Stub {
        handles: fn(&Command) -> bool,
        seen: Mutex<Vec<Command>>,
    }

    impl Stub {
        fn new(handles: fn(&Command) -> bool) -> Self {
            Self {
                handles,
                seen: Mutex::new(Vec::new()),
            }
        }
    }

    #[async_trait]
    impl Handler for Stub {
        async fn try_handle(&self, command: Command) -> Result<CommandOutcome, Command> {
            self.seen.lock().push(command.clone());
            if (self.handles)(&command) {
                Ok(CommandOutcome::Accepted)
            } else {
                Err(command)
            }
        }
    }

    /// Shortcuts in a session that has none (a Wayland session): they
    /// answer `shortcut.list` all the same.
    fn shortcuts() -> Arc<ShortcutService> {
        ShortcutService::start(
            || -> anyhow::Result<shortcuts::PluginKeys<tauri::Wry>> {
                anyhow::bail!("a Wayland session")
            },
            &Shortcuts::default(),
            Lang::Fr,
            Arc::new(|_| {}),
            Arc::new(MockSettingsStore::new(true)),
            EventBus::new(),
        )
    }

    #[tokio::test]
    async fn the_first_service_that_handles_a_command_answers_it() {
        let core = Stub::new(|command| matches!(command, Command::ProfileList));
        let other = Stub::new(|_| true);
        let outcome = route(&[&core, &other], Command::ProfileList).await;
        assert_eq!(outcome, CommandOutcome::Accepted);
        assert!(
            other.seen.lock().is_empty(),
            "never given a handled command"
        );
    }

    #[tokio::test]
    async fn the_core_comes_before_the_shortcuts() {
        let core = Stub::new(|_| true);
        let shortcuts = shortcuts();
        let outcome = route(&[&core, &shortcuts], Command::ShortcutList).await;
        assert_eq!(outcome, CommandOutcome::Accepted);
    }

    #[tokio::test]
    async fn a_shortcut_command_reaches_the_shortcut_service() {
        let core = Stub::new(|_| false);
        let shortcuts = shortcuts();
        let outcome = route(&[&core, &shortcuts], Command::ShortcutList).await;
        let CommandOutcome::Shortcuts { shortcuts: listed } = outcome else {
            panic!("{outcome:?}");
        };
        assert_eq!(listed.len(), ShortcutAction::ALL.len());
        assert!(
            listed
                .iter()
                .all(|status| status.state == ShortcutState::Unavailable)
        );
        assert_eq!(*core.seen.lock(), [Command::ShortcutList]);
    }

    #[tokio::test]
    async fn a_command_no_service_handles_is_refused_by_name() {
        let core = Stub::new(|_| false);
        let shortcuts = shortcuts();
        let outcome = route(&[&core, &shortcuts], Command::MemoryList).await;
        assert_eq!(
            outcome,
            CommandOutcome::Rejected {
                error: CommandError::Unavailable {
                    command: "memory.list".into()
                }
            }
        );
    }
}
