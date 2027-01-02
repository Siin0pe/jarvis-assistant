//! The state the manager shares with its supervision task.

use std::sync::Arc;

use jarvis_protocol::{GraphicsChoice, LaunchSettings, ModelEndpoint, ModelHealth};
use parking_lot::Mutex;
use reqwest::Client;
use tokio::sync::{OnceCell, watch};
use tokio_util::sync::CancellationToken;

use super::config::LlamaServerConfig;
use crate::devices::{Devices, Placement};
use crate::process::Launcher;

/// A server that answers.
#[derive(Debug, Clone)]
pub(super) struct Serving {
    /// Where to send it requests.
    pub(super) endpoint: ModelEndpoint,
    /// Its process, for the system.
    pub(super) process_id: Option<u32>,
    /// What it was told to compute on; `None` when that was left to it.
    pub(super) placement: Option<Placement>,
    /// Cancelled once the server stayed silent on a request: this launch is
    /// to be restarted.
    pub(super) silent: CancellationToken,
}

/// State shared with the supervision task.
#[derive(Debug)]
pub(super) struct Inner {
    pub(super) config: LlamaServerConfig,
    pub(super) launcher: Arc<dyn Launcher>,
    pub(super) client: Client,
    pub(super) health: watch::Sender<ModelHealth>,
    /// The server that answers, while it does.
    pub(super) serving: Mutex<Option<Serving>>,
    /// What each launch reads of the user's settings.
    pub(super) launch: Mutex<LaunchSettings>,
    /// What the last launch read of them.
    pub(super) launched: Mutex<Option<LaunchSettings>>,
    /// The cards llama-server listed, once it did.
    pub(super) devices: OnceCell<Devices>,
}

impl Inner {
    /// Publishes a new state. The endpoint stays while the server is ready or
    /// degraded, and is dropped otherwise. `ready` and `degraded` are
    /// dropped once the endpoint is gone: a server withdrawn meanwhile is
    /// not served again.
    pub(super) fn publish(&self, health: ModelHealth) {
        let mut serving = self.serving.lock();
        if !matches!(health, ModelHealth::Ready | ModelHealth::Degraded { .. }) {
            *serving = None;
        } else if serving.is_none() {
            return;
        }
        self.send(health);
    }

    /// Logs and sends `health`. Called under the lock of `serving`, so the
    /// states follow the endpoint's changes in their order.
    fn send(&self, health: ModelHealth) {
        // A `down` reason may end with llama-server's last error line, which
        // never goes to a log (ADR-0242): its cause was logged without it
        // where it happened. A `degraded` reason comes from the health check
        // and holds no output of llama-server.
        if let ModelHealth::Degraded { reason } = &health {
            tracing::info!(role = ?self.config.role, state = health.kind(), %reason, "model server state");
        } else {
            tracing::info!(role = ?self.config.role, state = health.kind(), "model server state");
        }
        self.health.send_replace(health);
    }

    /// The server answers: publishes where, then `ready`.
    pub(super) fn ready(&self, serving: Serving) {
        *self.serving.lock() = Some(serving);
        self.publish(ModelHealth::Ready);
    }

    /// Takes the server at `endpoint` out of service, if it is still the one
    /// served, for the supervision task to restart it.
    pub(super) fn withdraw_silent(&self, endpoint: &ModelEndpoint) {
        let mut serving = self.serving.lock();
        let Some(withdrawn) = serving.take_if(|serving| serving.endpoint == *endpoint) else {
            return;
        };
        withdrawn.silent.cancel();
        self.send(ModelHealth::Starting);
    }

    /// The user's settings, read for a launch that starts now.
    pub(super) fn settings_to_launch(&self) -> LaunchSettings {
        let settings = *self.launch.lock();
        *self.launched.lock() = Some(settings);
        settings
    }

    /// The cards llama-server can compute on, asked once and kept: the
    /// journey and the first launch share one listing. `None` when it did
    /// not answer, and the next caller asks again: the launch then leaves
    /// the card to llama-server, as an older build would.
    pub(super) async fn devices(&self) -> Option<&Devices> {
        let listed = self
            .devices
            .get_or_try_init(|| async {
                let listing = tokio::time::timeout(
                    self.config.timings.device_listing,
                    self.launcher.list_devices(&self.config.binary),
                )
                .await
                .map_err(|_elapsed| "no answer in time".to_owned())?
                .map_err(|err| err.to_string())?;
                Devices::read(&listing).ok_or_else(|| "no device list in its output".to_owned())
            })
            .await;
        match listed {
            Ok(devices) => Some(devices),
            Err(reason) => {
                tracing::warn!(%reason, "llama-server did not list its devices");
                None
            }
        }
    }

    /// Has the cards listed for [`placement`](Self::placement), unless the
    /// processor is asked for: that needs no list, and a list that fails must
    /// not delay it.
    pub(super) async fn list_devices(&self) {
        let choice = self.launch.lock().graphics;
        if choice != GraphicsChoice::Processor {
            self.devices().await;
        }
    }

    /// What a launch with the user's `choice` computes on, from the cards
    /// listed; `None` leaves it to llama-server.
    pub(super) fn placement(&self, choice: GraphicsChoice) -> Option<Placement> {
        if choice == GraphicsChoice::Processor {
            return Some(Placement::Processor);
        }
        let placement = self.devices.get()?.place(choice);
        tracing::info!(
            ?choice,
            id = placement.map(tracing::field::display),
            "model device chosen"
        );
        placement
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::process::SystemLauncher;

    /// The supervision task may publish what it saw of a server just after a
    /// request withdrew it.
    #[test]
    fn a_withdrawn_server_is_not_published_as_serving_again() {
        let inner = Inner {
            config: LlamaServerConfig::new("llama-server", "models"),
            launcher: Arc::new(SystemLauncher),
            client: Client::new(),
            health: watch::Sender::new(ModelHealth::Stopped),
            serving: Mutex::new(None),
            launch: Mutex::new(LaunchSettings::default()),
            launched: Mutex::new(None),
            devices: OnceCell::new(),
        };
        let endpoint = ModelEndpoint {
            base_url: "http://127.0.0.1:1".to_owned(),
            api_key: None,
        };
        inner.ready(Serving {
            endpoint: endpoint.clone(),
            process_id: None,
            placement: None,
            silent: CancellationToken::new(),
        });

        inner.withdraw_silent(&endpoint);
        inner.publish(ModelHealth::Ready);
        inner.publish(ModelHealth::Degraded {
            reason: "no answer".to_owned(),
        });

        assert_eq!(*inner.health.borrow(), ModelHealth::Starting);
    }
}
