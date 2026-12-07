//! [`OrchestratorConfig`]: the settings the orchestrator starts with.

use jarvis_protocol::CoreSettings;

/// The orchestrator's settings, from `config.toml` and the system. The
/// model profile comes from [`Profiles`](crate::Profiles).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OrchestratorConfig {
    /// The settings of `config.toml`, as read at start. The orchestrator
    /// keeps them while Jarvis runs: `settings.get` reads them,
    /// `settings.update` and `voice.output` change them (JAR-149). Among
    /// them, the language of the answers to typed requests (EF-03), the
    /// thinking mode (§6.2), whether the answers are spoken (EF-14), and the
    /// listening timers (JAR-107).
    pub settings: CoreSettings,
    /// The system's IANA time zone, for example `Europe/Paris`.
    pub time_zone: String,
    /// The system Jarvis runs on (`windows`, `linux`, `macos`), given by
    /// the application: the model suggests paths and commands for it.
    pub os: String,
}
