//! Where llama-server and the models are, and the supervision's delays and
//! limits.

use std::path::PathBuf;
use std::time::Duration;

/// Delays and limits of the supervision.
///
/// [`Timings::default`] holds the values decided for Jarvis (ADR-0013);
/// tests shorten them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Timings {
    /// Longest wait for `/health` to answer after a launch: 120 s. The spec's
    /// target is a cold start under 60 s on its reference machine (§6.3);
    /// the margin covers slower machines, and the HUD shows `starting`
    /// meanwhile.
    pub start_timeout: Duration,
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
    /// Delays and limits.
    pub timings: Timings,
}

impl LlamaServerConfig {
    /// A configuration with the default [`Timings`].
    pub fn new(binary: impl Into<PathBuf>, models_dir: impl Into<PathBuf>) -> Self {
        Self {
            binary: binary.into(),
            models_dir: models_dir.into(),
            timings: Timings::default(),
        }
    }
}
