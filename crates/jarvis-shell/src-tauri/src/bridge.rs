//! The HUD's Tauri commands: `command` for its commands to the core, and
//! `subscribe` and `feed_ack` for the core's events ([`Feeds`]).
//!
//! The HUD's commands: one Tauri command, `command`, takes a
//! [`Command`] and gives the service that owns it, in this order:
//! [`Jarvis`] (`status`, the orchestrator's, the permission gate's),
//! then the [`ShortcutService`], the start with the computer
//! (`autostart`), Jarvis's folders (`folder.open`) and the computer's screens
//! (`display.screens`). `hud.visibility`
//! goes first through the shell's [`HudPresence`], which records it under
//! the label of the window that sent it; the core hears whether any window
//! is seen from [`crate::presence::tell_core`]. The orb's window sends
//! only what `hud_windows::may_send` allows (its visibility, a notice, a
//! card, its menu's items); any other from it is refused as `unavailable`. A
//! command that no service handles yet is
//! refused with [`CommandError::Unavailable`], never answered with a
//! pretended success.
//!
//! The command is parsed by Tauri into the protocol's [`Command`]: a message
//! that does not parse never reaches a service, and the HUD's call fails
//! with Tauri's error. Unknown fields are refused (ADR-0007), except on the
//! commands that carry no data (`status`, `listen.stop`…), where serde
//! ignores them: such a command has no argument to smuggle anything in.

use std::sync::Arc;

use async_trait::async_trait;
use jarvis_protocol::{Command, CommandError, CommandOutcome, Feed};
use tauri::ipc::Channel;
use tauri::{AppHandle, Manager, Runtime, Window};

use crate::autostart::AutostartService;
use crate::feed::{CoreState, FeedSink, Feeds, SinkClosed, Snapshots};
use crate::folders::FolderService;
use crate::hud_windows;
use crate::hud_windows::display::ScreenService;
use crate::presence::FromWindow;
use crate::restart;
use crate::routing::{Handler, try_route};
use crate::{HudPresence, Jarvis, ShortcutService};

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

/// The services the HUD's commands reach, built once the shortcuts are
/// registered and kept in Tauri's state.
pub(crate) struct Bridge {
    pub(crate) jarvis: Arc<Jarvis>,
    pub(crate) shortcuts: Arc<ShortcutService>,
    pub(crate) presence: Arc<HudPresence>,
    pub(crate) autostart: Arc<AutostartService>,
    pub(crate) folders: Arc<FolderService>,
    pub(crate) screens: Arc<ScreenService>,
}

/// Gives `command` to each of `services` in turn; one that none handles is
/// refused as `unavailable`, never answered with a pretended success.
pub(crate) async fn route(services: &[&dyn Handler], command: Command) -> CommandOutcome {
    match try_route(services, command).await {
        Ok(outcome) => outcome,
        Err(command) => {
            tracing::debug!(command = command.name(), "no service handles this command");
            CommandOutcome::Rejected {
                error: CommandError::Unavailable {
                    command: command.name().to_owned(),
                },
            }
        }
    }
}

/// The HUD's one entry for commands (`invoke("command", { command })`).
/// Takes the application, not borrowed state, so that it answers the
/// outcome itself, a refusal included; and the window that sent it, which
/// `hud.visibility` is about.
#[tauri::command]
pub(crate) async fn command<R: Runtime>(
    app: AppHandle<R>,
    window: Window<R>,
    command: Command,
) -> CommandOutcome {
    let Some(bridge) = app.try_state::<Bridge>() else {
        // `run` manages it in `setup`, before a window can send anything.
        tracing::error!(command = command.name(), "the bridge is not set up");
        return route(&[], command).await;
    };
    if !hud_windows::may_send(window.label(), &command) {
        tracing::warn!(
            command = command.name(),
            window = window.label(),
            "a command this window may not send"
        );
        return route(&[], command).await;
    }
    let presence = FromWindow {
        label: window.label(),
        presence: &bridge.presence,
    };
    // A page reports when its window changed: look at the windows too, on
    // the main thread, where they answer without this task waiting.
    if matches!(command, Command::HudVisibility { .. }) {
        let windows = app.clone();
        if let Err(err) = app.run_on_main_thread(move || hud_windows::refresh(&windows)) {
            tracing::debug!(error = %err, "the windows cannot be looked at: the application ends");
        }
    }
    let name = command.name();
    let changes_models_folder = matches!(&command, Command::OnboardingModelsFolder { .. });
    let outcome = route(
        &[
            &presence,
            bridge.jarvis.as_ref(),
            &bridge.shortcuts,
            &bridge.autostart,
            &bridge.folders,
            &bridge.screens,
        ],
        command,
    )
    .await;
    if let CommandOutcome::Rejected { error } = &outcome {
        log_refusal(name, error);
    }
    // A new models folder applies at the next start: leave cleanly once the
    // answer is built, and `run` relaunches after the core has stopped.
    if changes_models_folder && matches!(&outcome, CommandOutcome::Onboarding { .. }) {
        restart::request();
        app.exit(0);
    }
    outcome
}

/// Logs a refusal the HUD shows in the user's words: its code, and the
/// core's reason where it gives one, never the values it carries (keys, a
/// path), which may hold what the user wrote.
fn log_refusal(command: &str, error: &CommandError) {
    // `tracing` records an `Option` field only when it is `Some`.
    tracing::info!(
        command,
        code = error.code(),
        reason = core_reason(error),
        "the core refused a command"
    );
}

/// The reason the core wrote for a refusal, when it wrote one.
fn core_reason(error: &CommandError) -> Option<&str> {
    match error {
        CommandError::InvalidArgument { reason }
        | CommandError::OnboardingRefused { reason, .. }
        | CommandError::VoiceUnavailable { reason } => Some(reason),
        _ => None,
    }
}

/// The HUD opens its event feed: the core's state, then the bus's events,
/// over `channel`. A window has one feed: subscribing again (a reload)
/// replaces it.
#[tauri::command]
pub(crate) async fn subscribe<R: Runtime>(
    app: AppHandle<R>,
    window: Window<R>,
    channel: Channel<Feed>,
) {
    let Some(feeds) = app.try_state::<Feeds>() else {
        // `builder` manages it before any window exists.
        tracing::error!("the event feed is not set up");
        return;
    };
    // The task is owned by `feeds`, under the window's label.
    drop(feeds.subscribe(window.label(), Arc::new(channel)));
}

/// The HUD applied the last message of its feed: the next one can go.
#[tauri::command]
pub(crate) async fn feed_ack<R: Runtime>(app: AppHandle<R>, window: Window<R>) {
    if let Some(feeds) = app.try_state::<Feeds>() {
        feeds.ack(window.label());
    }
}

impl FeedSink for Channel<Feed> {
    fn send(&self, feed: Feed) -> Result<(), SinkClosed> {
        Channel::send(self, feed).map_err(|err| {
            tracing::debug!(error = %err, "the HUD's channel is closed");
            SinkClosed
        })
    }
}

impl Snapshots for Jarvis {
    /// The open conversation with the bus's `seq` in one read, then
    /// `status`: an event after that `seq` sets again what it carries.
    fn snapshot(&self) -> CoreState {
        let (session, seq) = self.orchestrator().session_at();
        CoreState {
            seq,
            session: (!session.turns.is_empty()).then_some(session),
            status: self.status(),
        }
    }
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
            Arc::new(|_, _| {}),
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
        let outcome = route(&[&core, &shortcuts], Command::PluginList).await;
        assert_eq!(
            outcome,
            CommandOutcome::Rejected {
                error: CommandError::Unavailable {
                    command: "plugin.list".into()
                }
            }
        );
    }

    #[test]
    fn a_refusal_logs_the_cores_reason_but_never_the_users_values() {
        let invalid = CommandError::InvalidArgument {
            reason: "a model switch is already running".into(),
        };
        assert_eq!(
            core_reason(&invalid),
            Some("a model switch is already running")
        );
        let keys = CommandError::ShortcutInvalid {
            keys: "Control+A".into(),
        };
        assert_eq!(core_reason(&keys), None);
        let path = CommandError::NotAGguf {
            path: "C:/Users/me/model.bin".into(),
        };
        assert_eq!(core_reason(&path), None);
    }
}
