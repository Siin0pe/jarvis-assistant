//! What the orchestrator needs from the rest of the core, as traits: the
//! orchestrator depends on them, their owners implement them.

use std::sync::Arc;

use async_trait::async_trait;
use jarvis_protocol::{
    CommandError, Engine, ModelProfile, ModelProfileId, PermissionRequest, SettingsStore, TurnId,
    UserDecision, VoiceLink,
};

use crate::clock::Clock;
use crate::memory::Memory;
use crate::sessions::SessionManager;

/// What an [`Orchestrator`](crate::Orchestrator) drives, given by the
/// application (`Jarvis::assemble`, ADR-0022).
pub struct OrchestratorPorts {
    /// Runs the turns: the agent loop.
    pub engine: Arc<dyn Engine>,
    /// Speaks the answers and reports what it hears.
    pub voice: Arc<dyn VoiceLink>,
    /// The model profiles.
    pub profiles: Arc<dyn Profiles>,
    /// The validation cards, answered by a spoken « oui » or « non ».
    pub cards: Arc<dyn Cards>,
    /// Where the settings its commands change are recorded.
    pub settings: Arc<dyn SettingsStore>,
    /// Where the conversations are recorded and read back (EF-15).
    pub sessions: Arc<SessionManager>,
    /// The long-term memory (EF-29): keeps a closed conversation's
    /// requests, and answers `memory.*`. The agent loop recalls from the
    /// same one.
    pub memory: Arc<Memory>,
    /// The wall clock.
    pub clock: Arc<dyn Clock>,
}

impl std::fmt::Debug for OrchestratorPorts {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("OrchestratorPorts")
            .field("sessions", &self.sessions)
            .field("clock", &self.clock)
            .finish_non_exhaustive()
    }
}

/// The model profiles (EF-12), owned by the
/// [`ProfileManager`](crate::ProfileManager) (JAR-43):
/// `Orchestrator → ProfileManager → ModelServer` in the design. The
/// orchestrator reads the active profile at each turn and passes
/// `profile.list` and `profile.select` on.
#[async_trait]
pub trait Profiles: Send + Sync {
    /// The profile the next turn runs on.
    fn active(&self) -> ModelProfile;

    /// Every profile of `config.toml`.
    fn all(&self) -> Vec<ModelProfile>;

    /// Registers the GGUF file at `path` as the profile
    /// [`CUSTOM_PROFILE`](jarvis_protocol::CUSTOM_PROFILE) (`profile.add`,
    /// JAR-265): checked to be a GGUF model, recorded under `customModel`,
    /// and added to the list. The file stays where it is; `select` then
    /// chooses it.
    ///
    /// # Errors
    ///
    /// [`CommandError::NotAGguf`] when the first bytes are not `GGUF`, and
    /// [`CommandError::InvalidArgument`] when the path is not an absolute
    /// readable file or the record failed.
    async fn add(&self, path: &str) -> Result<ModelProfile, CommandError>;

    /// Switches to `profile`. The orchestrator has checked the name, then
    /// interrupted the running turn. Returns once the switch is accepted:
    /// `profile.changed` or a notice follows on the bus. The active profile
    /// starts its server again when it is `down`, and changes nothing
    /// otherwise (JAR-202).
    ///
    /// # Errors
    ///
    /// [`CommandError::UnknownProfile`] when no profile has that name, and
    /// [`CommandError::InvalidArgument`] while another switch runs.
    async fn select(&self, profile: &ModelProfileId) -> Result<(), CommandError>;

    /// Whether a switch is under way: it says itself how it ends, so a
    /// `down` it goes through is not announced (JAR-202).
    fn switching(&self) -> bool {
        false
    }
}

/// The validation cards (ADR-0010), owned by the
/// [`PermissionGate`](crate::PermissionGate): a spoken « oui » or « non »
/// answers the card the running turn waits on (JAR-114).
pub trait Cards: Send + Sync {
    /// Answers the open card of `turn_id` with `decision`, for every call it
    /// shows: the calls run exactly as the card showed them, none rejected.
    fn decide_open(&self, turn_id: &TurnId, decision: UserDecision) -> SpokenAnswer;
    /// The cards waiting for an answer, as announced (`status`).
    fn pending(&self) -> Vec<PermissionRequest>;
}

/// What a spoken answer did to a card ([`Cards::decide_open`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SpokenAnswer {
    /// The card is answered and closed.
    Decided,
    /// The turn waits on no card.
    NoCard,
    /// A « oui » to a card that names untrusted sources (ADR-0030): only the
    /// card on screen shows them, so it is answered there; the card stays
    /// open. A « non » is always taken.
    OnScreenOnly,
}
