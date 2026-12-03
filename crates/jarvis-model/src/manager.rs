//! [`LlamaServerManager`]: starts, watches and stops llama-server.

use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use async_trait::async_trait;
use jarvis_protocol::{ModelEndpoint, ModelError, ModelHealth, ModelProfile, ModelServer};
use reqwest::Client;
use tokio::sync::{oneshot, watch};
use tokio::task::JoinHandle;
use tokio_util::sync::CancellationToken;

use crate::process::{Launcher, SystemLauncher};

mod startup;
mod supervise;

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

/// Starts llama-server for a profile, watches it, restarts it after a crash
/// and stops it ([`ModelServer`]).
///
/// After a crash or a server that stops answering, it restarts the same
/// profile up to [`Timings::max_restarts`] times, then reports
/// [`ModelHealth::Down`]; the core turns that into a notice. Every launch
/// uses a new random API key.
#[derive(Debug)]
pub struct LlamaServerManager {
    inner: Arc<Inner>,
    supervisor: tokio::sync::Mutex<Option<Supervisor>>,
}

impl LlamaServerManager {
    /// A manager that starts the real llama-server.
    ///
    /// # Errors
    ///
    /// [`ModelError::Start`] when the HTTP client cannot be built.
    pub fn new(config: LlamaServerConfig) -> Result<Self, ModelError> {
        Self::with_launcher(config, Arc::new(SystemLauncher::default()))
    }

    /// A manager that starts the server through `launcher`, for example a
    /// fake one in tests.
    ///
    /// # Errors
    ///
    /// [`ModelError::Start`] when the HTTP client cannot be built.
    pub fn with_launcher(
        config: LlamaServerConfig,
        launcher: Arc<dyn Launcher>,
    ) -> Result<Self, ModelError> {
        // 127.0.0.1 only: never through a system proxy.
        let client = Client::builder()
            .no_proxy()
            .build()
            .map_err(|err| ModelError::Start(format!("cannot build the http client: {err}")))?;
        Ok(Self {
            inner: Arc::new(Inner {
                config,
                launcher,
                client,
                health: watch::Sender::new(ModelHealth::Stopped),
                endpoint: Mutex::new(None),
            }),
            supervisor: tokio::sync::Mutex::new(None),
        })
    }
}

impl Drop for LlamaServerManager {
    fn drop(&mut self) {
        // The supervision task kills the process when it sees the token.
        if let Some(supervisor) = self.supervisor.get_mut() {
            supervisor.cancel.cancel();
        }
    }
}

#[async_trait]
impl ModelServer for LlamaServerManager {
    async fn start(&self, profile: &ModelProfile) -> Result<(), ModelError> {
        let (started, outcome) = oneshot::channel();
        {
            // Held only to swap the supervisor, never while loading, so that
            // `stop` or another `start` can cancel a slow start.
            let mut supervisor = self.supervisor.lock().await;
            if let Some(previous) = supervisor.take() {
                previous.stop().await?;
            }
            self.inner.publish(ModelHealth::Starting);
            let cancel = CancellationToken::new();
            let task = tokio::spawn(supervise::run(
                Arc::clone(&self.inner),
                profile.clone(),
                cancel.clone(),
                started,
            ));
            *supervisor = Some(Supervisor { cancel, task });
        }
        outcome
            .await
            .unwrap_or_else(|_| Err(ModelError::Start("stopped before being ready".to_owned())))
    }

    async fn stop(&self) -> Result<(), ModelError> {
        let previous = self.supervisor.lock().await.take();
        let result = match previous {
            Some(previous) => previous.stop().await,
            None => Ok(()),
        };
        self.inner.publish(ModelHealth::Stopped);
        result
    }

    async fn health(&self) -> ModelHealth {
        self.inner.health.borrow().clone()
    }

    fn health_updates(&self) -> watch::Receiver<ModelHealth> {
        self.inner.health.subscribe()
    }

    async fn endpoint(&self) -> Option<ModelEndpoint> {
        self.inner
            .endpoint
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

/// State shared with the supervision task.
#[derive(Debug)]
struct Inner {
    config: LlamaServerConfig,
    launcher: Arc<dyn Launcher>,
    client: Client,
    health: watch::Sender<ModelHealth>,
    endpoint: Mutex<Option<ModelEndpoint>>,
}

impl Inner {
    /// Publishes a new state. The endpoint stays while the server is ready or
    /// degraded, and is dropped otherwise.
    fn publish(&self, health: ModelHealth) {
        if !matches!(health, ModelHealth::Ready | ModelHealth::Degraded { .. }) {
            *self.endpoint.lock().unwrap_or_else(PoisonError::into_inner) = None;
        }
        tracing::info!(state = ?health, "model server state");
        self.health.send_replace(health);
    }

    /// The server answers: publishes its endpoint, then `ready`.
    fn ready(&self, endpoint: ModelEndpoint) {
        *self.endpoint.lock().unwrap_or_else(PoisonError::into_inner) = Some(endpoint);
        self.publish(ModelHealth::Ready);
    }
}

/// The supervision task of the running server.
#[derive(Debug)]
struct Supervisor {
    cancel: CancellationToken,
    task: JoinHandle<()>,
}

impl Supervisor {
    /// Stops the task, which kills the process, and waits for it.
    async fn stop(self) -> Result<(), ModelError> {
        self.cancel.cancel();
        self.task
            .await
            .map_err(|err| ModelError::Stop(format!("supervision task failed: {err}")))
    }
}
