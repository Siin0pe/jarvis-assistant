//! What the orchestrator needs from the rest of the core, as traits: the
//! orchestrator depends on them, their owners implement them.

use std::sync::Arc;

use async_trait::async_trait;
use jarvis_protocol::{
    CommandError, Engine, ModelProfile, ModelProfileId, PermissionRequest, PlanId, SettingsStore,
    SpeechJudge, TurnId, UserDecision, VoiceLink,
};
use tokio::sync::watch;

use crate::StepVerb;
use crate::clock::Clock;
use crate::memory::Memory;
use crate::sessions::SessionManager;

/// The place between two answers, owned by the
/// [`Orchestrator`](crate::Orchestrator): what restarts the model server of
/// its own accord asks for it, so it never does under an answer.
#[async_trait]
pub trait BetweenAnswers: Send + Sync {
    /// Runs `restart` while no request is being started. Not run while an answer
    /// other than `ended`, the last one seen ending, is under way: an end is
    /// published before its task is over.
    async fn between_answers(&self, ended: Option<TurnId>, restart: Box<dyn FnOnce() + Send>);
}

/// What an [`Orchestrator`](crate::Orchestrator) drives, given by the
/// application (`Jarvis::assemble`, ADR-0022).
pub struct OrchestratorPorts {
    /// Runs the turns: the agent loop.
    pub engine: Arc<dyn Engine>,
    /// Judges a sentence heard while Jarvis thinks or speaks, in parallel
    /// with the turn.
    pub judge: Arc<dyn SpeechJudge>,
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

/// What [`Profiles::add`] recorded for a GGUF file the user brought.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AddedProfile {
    /// The profile added or replaced under
    /// [`CUSTOM_PROFILE`](jarvis_protocol::CUSTOM_PROFILE).
    pub profile: ModelProfile,
    /// The file is larger than the card holds (its video memory less what
    /// the model server leaves free): it may still run, slower.
    pub exceeds_card: bool,
}

/// The model profiles (EF-12), owned by the
/// [`ProfileManager`](crate::ProfileManager):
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
    /// [`CUSTOM_PROFILE`](jarvis_protocol::CUSTOM_PROFILE) (`profile.add`):
    /// checked to be a GGUF model, recorded under `customModel`,
    /// and added to the list. The file stays where it is; `select` then
    /// chooses it.
    ///
    /// # Errors
    ///
    /// [`CommandError::NotAGguf`] when the first bytes are not `GGUF`,
    /// [`CommandError::SplitGguf`] when it is one part of a split model, and
    /// [`CommandError::InvalidArgument`] when the path is not an absolute
    /// readable file or the record failed.
    async fn add(&self, path: &str) -> Result<AddedProfile, CommandError>;

    /// Switches to `profile`. The orchestrator has checked the name, then
    /// interrupted the running turn. Returns once the switch is accepted:
    /// `profile.changed` or a notice follows on the bus. The active profile
    /// starts its server again when it is `down`, and changes nothing
    /// otherwise. `custom` with another file brought since is not the active
    /// profile: it is a switch.
    ///
    /// # Errors
    ///
    /// [`CommandError::UnknownProfile`] when no profile has that name, and
    /// [`CommandError::InvalidArgument`] while another switch runs.
    async fn select(&self, profile: &ModelProfileId) -> Result<(), CommandError>;

    /// Whether a switch runs on after `select`: `false` once it ended,
    /// failed or not, and [`active`](Self::active) tells which profile runs.
    fn switch_running(&self) -> watch::Receiver<bool>;

    /// Whether a switch is under way: it says itself how it ends, so a
    /// `down` it goes through is not announced.
    fn switching(&self) -> bool {
        false
    }
}

/// The validation cards (ADR-0010), owned by the
/// [`PermissionGate`](crate::PermissionGate): a spoken « oui » or « non »
/// answers the card the running turn waits on.
pub trait Cards: Send + Sync {
    /// Answers the open card of `turn_id` with `decision`, for every call it
    /// shows: the calls run exactly as the card showed them, none rejected.
    /// `heard` are the plans of the turn whose announcement the voice took.
    fn decide_open(
        &self,
        turn_id: &TurnId,
        decision: UserDecision,
        heard: &[PlanId],
    ) -> SpokenAnswer;
    /// Answers « oui » to the open card of `turn_id`, as
    /// [`decide_open`](Self::decide_open), for words that name a step
    /// (« oui, supprime-le », « oui, annule »): only when all the card asks
    /// is what `verb` says (ADR-0157).
    fn confirm_step(&self, turn_id: &TurnId, verb: StepVerb, heard: &[PlanId]) -> SpokenAnswer;
    /// The cards waiting for an answer, as announced (`status`).
    fn pending(&self) -> Vec<PermissionRequest>;
    /// Drops any open card belonging to `turn_id` when the core closes that
    /// turn, so a late « oui » or click can never accept it (ADR-0165).
    fn close_turn(&self, turn_id: &TurnId);
}

/// What a spoken answer did to a card ([`Cards::decide_open`],
/// [`Cards::confirm_step`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SpokenAnswer {
    /// The card is answered and closed.
    Decided,
    /// The turn waits on no card.
    NoCard,
    /// The words name a step, and the turn waits on no card, or on one
    /// that asks something else ([`Cards::confirm_step`]): they answer
    /// nothing, a card stays open, and they are a request for the model.
    AnotherStep,
    /// A « oui » the card does not take by voice: the voice cannot say its
    /// announcement whole (ADR-0156), it adds a connection (ADR-0105), or it
    /// names untrusted sources (ADR-0030) and its step sends something out of
    /// the computer, is not said in one sentence, or is not heard (ADR-0106).
    /// It is answered on screen; the card stays open. A « non » is always
    /// taken.
    OnScreenOnly,
}
