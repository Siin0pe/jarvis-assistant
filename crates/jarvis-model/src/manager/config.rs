//! Where llama-server and the models are, and the supervision's delays and
//! limits.

use std::path::PathBuf;
use std::time::Duration;

use crate::launch::ServerRole;

/// Delays and limits of the supervision.
///
/// [`Timings::default`] holds the values decided for Jarvis (ADR-0242);
/// tests shorten them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Timings {
    /// Longest wait for `/health` to answer after a launch: 120 s. The spec's
    /// target is a cold start under 60 s on its reference machine (§6.3);
    /// the margin covers slower machines, and the HUD shows `starting`
    /// meanwhile.
    pub start_timeout: Duration,
    /// Longest wait for llama-server to list its devices before a launch:
    /// 10 s. Past it, the launch leaves the card to llama-server.
    pub device_listing: Duration,
    /// Delay between two `/health` checks while the model loads: 500 ms.
    pub start_poll: Duration,
    /// Delay between two `/health` checks once ready: 10 s.
    pub health_interval: Duration,
    /// Failed checks in a row before a running server is killed and
    /// restarted: 3.
    pub max_health_failures: u32,
    /// Restarts after a crash before giving up with `down`: 3, as for plugins
    /// (spec §6.4).
    pub max_restarts: u32,
    /// Time without trouble after which the restart count starts again: 10 min.
    pub stable_after: Duration,
}

impl Default for Timings {
    fn default() -> Self {
        Self {
            start_timeout: Duration::from_secs(120),
            device_listing: Duration::from_secs(10),
            start_poll: Duration::from_millis(500),
            health_interval: Duration::from_secs(10),
            max_health_failures: 3,
            max_restarts: 3,
            stable_after: Duration::from_mins(10),
        }
    }
}

/// Where llama-server and the model files are.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LlamaServerConfig {
    /// The `llama-server` executable, shipped as a Tauri sidecar (spec §6.8).
    pub binary: PathBuf,
    /// The models folder, `<data>/models/`.
    pub models_dir: PathBuf,
    /// What the server is for.
    pub role: ServerRole,
    /// Delays and limits.
    pub timings: Timings,
}

impl LlamaServerConfig {
    /// A configuration with the default [`Timings`].
    pub fn new(binary: impl Into<PathBuf>, models_dir: impl Into<PathBuf>) -> Self {
        Self {
            binary: binary.into(),
            models_dir: models_dir.into(),
            role: ServerRole::Chat,
            timings: Timings::default(),
        }
    }

    /// The same, for a server of `role`.
    #[must_use]
    pub fn with_role(mut self, role: ServerRole) -> Self {
        self.role = role;
        self
    }
}

#[cfg(test)]
mod tests {
    use super::{Duration, LlamaServerConfig, PathBuf, Timings};

    /// The values the specification and ADR-0242 decided; see AGENTS.md.
    #[test]
    fn the_default_timings_are_the_decided_ones() {
        let timings = Timings::default();
        assert_eq!(timings.start_timeout, Duration::from_secs(120));
        assert_eq!(timings.device_listing, Duration::from_secs(10));
        assert_eq!(timings.start_poll, Duration::from_millis(500));
        assert_eq!(timings.health_interval, Duration::from_secs(10));
        assert_eq!(timings.max_health_failures, 3);
        assert_eq!(timings.max_restarts, 3);
        assert_eq!(timings.stable_after, Duration::from_mins(10));
    }

    #[test]
    fn a_configuration_takes_the_default_timings() {
        let config = LlamaServerConfig::new("llama-server.exe", "models");
        assert_eq!(config.timings, Timings::default());
        assert_eq!(config.binary, PathBuf::from("llama-server.exe"));
        assert_eq!(config.models_dir, PathBuf::from("models"));
    }
}
