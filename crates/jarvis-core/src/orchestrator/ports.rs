//! What the orchestrator needs from the rest of the core, as traits: the
//! orchestrator depends on them, their owners implement them.

use async_trait::async_trait;
use jarvis_protocol::{CommandError, ModelProfile, ModelProfileId};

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
