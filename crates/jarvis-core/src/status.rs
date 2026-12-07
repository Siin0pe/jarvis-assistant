//! `status` (spec §6.7): the core's state in one answer, so a HUD that
//! starts or reloads, or falls behind the bus (`Lagged`), rebuilds its
//! state without waiting for the next events (JAR-138).
//!
//! Each field is read from the part that owns it: the listening state, the
//! conversation, the running turn, the profile and the voice output from
//! the [`Orchestrator`]; the open cards from the gate ([`Cards`]). The
//! states only the bus carries (`model.health`, `voice.health`,
//! `theme.changed`, `update.state`, `notice` and `notice.closed`) are kept
//! here as they pass, by a task that follows the bus.

use std::sync::Arc;

use jarvis_protocol::{
    Command, CommandOutcome, CoreStatus, Event, EventEnvelope, ModelHealth, Notice, PluginId,
    UpdateState, VoiceHealth, VoiceMode,
};
use parking_lot::Mutex;
use tokio::sync::broadcast::{self, error::RecvError};
use tokio::task::JoinHandle;

use crate::events::{EVENTS_KEPT, EventBus};
use crate::orchestrator::{Cards, Orchestrator};

/// Answers `status`, from the parts of the core and the last states the bus
/// carried.
pub struct StatusBoard {
    orchestrator: Arc<Orchestrator>,
    cards: Arc<dyn Cards>,
    latest: Arc<Mutex<Latest>>,
    /// The bus, subscribed at creation so that no state published before
    /// [`follow`](Self::follow) is missed; taken by `follow`.
    feed: Mutex<Option<broadcast::Receiver<EventEnvelope>>>,
}

impl std::fmt::Debug for StatusBoard {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("StatusBoard")
            .field("latest", &self.latest)
            .finish_non_exhaustive()
    }
}

/// The last state of each part that reports only on the bus.
#[derive(Debug)]
struct Latest {
    model: ModelHealth,
    voice: Option<VoiceHealth>,
    theme: Option<PluginId>,
    update: UpdateState,
    /// Shown and not closed, oldest first; at most [`EVENTS_KEPT`], the
    /// oldest dropped past it: never more than the bus itself keeps.
    notices: Vec<Notice>,
}

impl Default for Latest {
    /// Before any event: the model server not started, the voice not
    /// reported, the Jarvis theme, no update downloaded (none is checked
    /// until the update manager exists, JAR-36), no notice.
    fn default() -> Self {
        Self {
            model: ModelHealth::Stopped,
            voice: None,
            theme: None,
            update: UpdateState::UpToDate {
                checked_at_ms: None,
            },
            notices: Vec::new(),
        }
    }
}

impl Latest {
    fn apply(&mut self, event: Event) {
        match event {
            Event::ModelHealth { health } => self.model = health,
            Event::VoiceHealth { health } => self.voice = Some(health),
            Event::ThemeChanged { plugin_id } => self.theme = plugin_id,
            Event::UpdateState { state } => self.update = state,
            Event::Notice { notice } => {
                if self.notices.len() == EVENTS_KEPT {
                    self.notices.remove(0);
                }
                self.notices.push(notice);
            }
            Event::NoticeClosed { id } => self.notices.retain(|notice| notice.id != id),
            _ => {}
        }
    }
}

impl StatusBoard {
    /// A board reading `orchestrator` and `cards`, subscribed to `bus` now:
    /// the states published before [`follow`](Self::follow) runs wait in
    /// the subscription.
    #[must_use]
    pub fn new(bus: &EventBus, orchestrator: Arc<Orchestrator>, cards: Arc<dyn Cards>) -> Self {
        Self {
            orchestrator,
            cards,
            latest: Arc::new(Mutex::new(Latest::default())),
            feed: Mutex::new(Some(bus.subscribe())),
        }
    }

    /// Starts keeping the states the bus carries, until the bus is dropped.
    /// Runs inside the async runtime; `None` when it already follows.
    pub fn follow(&self) -> Option<JoinHandle<()>> {
        let mut feed = self.feed.lock().take()?;
        let latest = Arc::clone(&self.latest);
        Some(tokio::spawn(async move {
            loop {
                match feed.recv().await {
                    Ok(envelope) => latest.lock().apply(envelope.event),
                    Err(RecvError::Lagged(missed)) => {
                        // A client reading `status` may then miss a state
                        // until its next event; it never sees a wrong one
                        // for long, each event carrying the whole state.
                        tracing::warn!(missed, "status fell behind the bus");
                    }
                    Err(RecvError::Closed) => return,
                }
            }
        }))
    }

    /// Handles `status`; gives any other command back, as
    /// [`Orchestrator::try_handle`] does.
    ///
    /// # Errors
    ///
    /// The command itself, when it is not `status`.
    pub fn try_handle(&self, command: Command) -> Result<CommandOutcome, Command> {
        match command {
            Command::Status => Ok(CommandOutcome::Status {
                core: self.status(),
            }),
            other => Err(other),
        }
    }

    /// The core's state now.
    #[must_use]
    pub fn status(&self) -> CoreStatus {
        let orchestrator = &self.orchestrator;
        let (model, voice, theme, update, notices) = {
            let latest = self.latest.lock();
            (
                latest.model.clone(),
                latest.voice.clone(),
                latest.theme.clone(),
                latest.update.clone(),
                latest.notices.clone(),
            )
        };
        CoreStatus {
            listen: orchestrator.listen_state(),
            // The only mode the voice chain runs until `voice.set_mode` is
            // built: wake word and voice activity.
            voice_mode: VoiceMode::Listen,
            voice_output: orchestrator.voice_output(),
            session_id: orchestrator.session_id(),
            active_turn: orchestrator.active_turn(),
            pending_requests: self.cards.pending(),
            profile: orchestrator.active_profile(),
            model,
            theme,
            voice,
            update,
            notices,
        }
    }
}
