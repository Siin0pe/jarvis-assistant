//! [`OrchestratorConfig`]: the settings the orchestrator starts with.

use jarvis_protocol::Lang;

/// The orchestrator's settings, from `config.toml` and the system. The
/// model profile comes from [`Profiles`](crate::Profiles).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OrchestratorConfig {
    /// Language of the answers to typed requests (EF-03).
    pub language: Lang,
    /// Thinking mode of the model (spec §6.2, off by default).
    pub thinking: bool,
    /// The system's IANA time zone, for example `Europe/Paris`.
    pub time_zone: String,
    /// Whether the answers are spoken (EF-14).
    pub voice_output: bool,
}
