//! [`OrchestratorConfig`]: the settings the orchestrator starts with.

use jarvis_protocol::Lang;

use crate::listen::ListenTimeouts;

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
    /// The system Jarvis runs on (`windows`, `linux`, `macos`), given by
    /// the application: the model suggests paths and commands for it.
    pub os: String,
    /// Whether the answers are spoken (EF-14): `voiceOutput` of
    /// `config.toml`, as the last `voice.output` left it.
    pub voice_output: bool,
    /// The listening timers (JAR-107): `idleTimeoutMs`, `followUpMs` and
    /// `autoPauseMs` of `config.toml`.
    pub listen: ListenTimeouts,
}
