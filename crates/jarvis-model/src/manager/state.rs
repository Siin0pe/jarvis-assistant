//! The state the manager shares with its supervision task.

use std::sync::Arc;

use jarvis_protocol::{ModelEndpoint, ModelHealth};
use parking_lot::Mutex;
use reqwest::Client;
use tokio::sync::watch;

use super::config::LlamaServerConfig;
use crate::process::Launcher;

/// State shared with the supervision task.
#[derive(Debug)]
pub(super) struct Inner {
    pub(super) config: LlamaServerConfig,
    pub(super) launcher: Arc<dyn Launcher>,
    pub(super) client: Client,
    pub(super) health: watch::Sender<ModelHealth>,
    pub(super) endpoint: Mutex<Option<ModelEndpoint>>,
}

impl Inner {
    /// Publishes a new state. The endpoint stays while the server is ready or
    /// degraded, and is dropped otherwise.
    pub(super) fn publish(&self, health: ModelHealth) {
        if !matches!(health, ModelHealth::Ready | ModelHealth::Degraded { .. }) {
            *self.endpoint.lock() = None;
        }
        // A `down` reason may end with llama-server's last error line, which
        // never goes to a log (ADR-0013): its cause was logged without it
        // where it happened. A `degraded` reason comes from the health check
        // and holds no output of llama-server.
        if let ModelHealth::Degraded { reason } = &health {
            tracing::info!(state = kind(&health), %reason, "model server state");
        } else {
            tracing::info!(state = kind(&health), "model server state");
        }
        self.health.send_replace(health);
    }

    /// The server answers: publishes its endpoint, then `ready`.
    pub(super) fn ready(&self, endpoint: ModelEndpoint) {
        *self.endpoint.lock() = Some(endpoint);
        self.publish(ModelHealth::Ready);
    }
}

/// The state's name, as serialized, without its fields.
fn kind(health: &ModelHealth) -> &'static str {
    match health {
        ModelHealth::Stopped => "stopped",
        ModelHealth::Downloading { .. } => "downloading",
        ModelHealth::Starting => "starting",
        ModelHealth::Ready => "ready",
        ModelHealth::Degraded { .. } => "degraded",
        ModelHealth::Down { .. } => "down",
    }
}
