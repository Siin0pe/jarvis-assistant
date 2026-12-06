//! What the orchestrator needs from the rest of the core, as traits: the
//! orchestrator depends on them, their owners implement them.

use std::fmt::Debug;
use std::sync::Arc;

use async_trait::async_trait;
use jarvis_protocol::{
    CommandError, Engine, ModelProfile, ModelProfileId, SettingsStore, VoiceLink,
};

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
    /// Where the settings its commands change are recorded.
    pub settings: Arc<dyn SettingsStore>,
    /// Where the conversations are recorded and read back (EF-15).
    pub sessions: Arc<SessionManager>,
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

    /// Switches to `profile`. The orchestrator has checked the name, then
    /// interrupted the running turn. Returns once the switch is accepted:
    /// `profile.changed` or a notice follows on the bus.
    ///
    /// # Errors
    ///
    /// [`CommandError::UnknownProfile`] when no profile has that name, and
    /// [`CommandError::InvalidArgument`] while another switch runs.
    async fn select(&self, profile: &ModelProfileId) -> Result<(), CommandError>;
}

/// The wall clock, for the session's and turns' times, the first word heard
/// (ENF-01) and the date in the system prompt. Given by the application, so
/// a test fixes the time.
pub trait Clock: Send + Sync + Debug {
    /// Now, in milliseconds since the Unix epoch.
    fn now_ms(&self) -> u64;
}
