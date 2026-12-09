//! `status` (spec §6.7): the core's state in one answer, so a HUD that
//! starts, reloads or falls behind the bus (`Lagged`) rebuilds its state
//! without waiting for the next events (JAR-138). And `notice.dismiss`, the
//! user closing one of the notices `status` lists.
//!
//! Each field is read from the part that owns it: the listening state, the
//! conversation, the running turn, the profile, the settings and the voice
//! output from the [`Orchestrator`], and the model's health it relays; the
//! open cards from the gate ([`Cards`]); the states only events carry (the
//! voice's health, the theme, the update, the open notices, the
//! shortcuts) from the [`EventBus`], which keeps them as it publishes them.

use std::sync::Arc;

use jarvis_protocol::{Command, CommandOutcome, CoreStatus, VoiceMode};

use crate::events::EventBus;
use crate::orchestrator::{Cards, Orchestrator};

/// Answers `status` and `notice.dismiss`.
pub struct StatusBoard {
    bus: EventBus,
    orchestrator: Arc<Orchestrator>,
    cards: Arc<dyn Cards>,
    version: String,
}

impl std::fmt::Debug for StatusBoard {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("StatusBoard")
            .field("bus", &self.bus)
            .finish_non_exhaustive()
    }
}

impl StatusBoard {
    /// A board reading `orchestrator`, `cards` and the state `bus` keeps,
    /// and saying `version`, the version of Jarvis that runs (JAR-159).
    #[must_use]
    pub fn new(
        bus: EventBus,
        orchestrator: Arc<Orchestrator>,
        cards: Arc<dyn Cards>,
        version: String,
    ) -> Self {
        Self {
            bus,
            orchestrator,
            cards,
            version,
        }
    }

    /// Handles `status`, `notice.dismiss` and `popup.close`; gives any other command back,
    /// as [`Orchestrator::try_handle`] does.
    ///
    /// # Errors
    ///
    /// The command itself, when it is neither.
    pub fn try_handle(&self, command: Command) -> Result<CommandOutcome, Command> {
        match command {
            Command::Status => Ok(CommandOutcome::Status {
                core: Box::new(self.status()),
            }),
            Command::NoticeDismiss { id } => {
                self.bus.dismiss(id);
                Ok(CommandOutcome::Accepted)
            }
            Command::PopupClose { popup_id } => {
                self.bus.close_popup(popup_id);
                Ok(CommandOutcome::Accepted)
            }
            other => Err(other),
        }
    }

    /// The core's state now.
    #[must_use]
    pub fn status(&self) -> CoreStatus {
        let current = self.bus.current();
        CoreStatus {
            listen: self.orchestrator.listen_state(),
            // The mode the voice chain runs in between push-to-talk
            // presses (`voice.ptt`): wake word and voice activity.
            voice_mode: VoiceMode::Listen,
            voice_output: self.orchestrator.voice_output(),
            session_id: self.orchestrator.session_id(),
            active_turn: self.orchestrator.active_turn(),
            pending_requests: self.cards.pending(),
            profile: self.orchestrator.active_profile(),
            model: self.orchestrator.model_health(),
            theme: current.theme,
            voice: current.voice,
            update: current.update,
            onboarding: current.onboarding,
            version: self.version.clone(),
            notices: current.notices.into(),
            speaking: current.speaking,
            models: current.models,
            settings: self.orchestrator.settings(),
            shortcuts: current.shortcuts,
        }
    }
}
