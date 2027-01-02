//! [`LlamaServerManager`]: starts, watches and stops llama-server.

use std::sync::Arc;

use async_trait::async_trait;
use jarvis_protocol::{
    LaunchSettings, Mib, ModelEndpoint, ModelError, ModelHealth, ModelProfile, ModelServer,
};
use parking_lot::Mutex;
use reqwest::Client;
use tokio::sync::{OnceCell, oneshot, watch};
use tokio::task::JoinHandle;
use tokio_util::sync::{CancellationToken, DropGuard};

use crate::devices::{Device, DeviceMemory, Placement};
use crate::process::{Launcher, SystemLauncher};

mod config;
mod startup;
mod state;
mod supervise;

pub use config::{LlamaServerConfig, Timings};
use state::Inner;

/// Starts llama-server for a profile, watches it, restarts it after a crash
/// and stops it ([`ModelServer`]).
///
/// After a crash, a server that stops answering or one silent on a request
/// ([`ModelServer::restart_silent`]), it restarts the same
/// profile up to [`Timings::max_restarts`] times, then reports
/// [`ModelHealth::Down`]; the core turns that into a notice. A silence takes
/// as long as [`Timings::stable_after`] to show, so silences alone do not
/// reach `down`. Every launch uses a new random API key.
#[derive(Debug)]
pub struct LlamaServerManager {
    inner: Arc<Inner>,
    supervisor: tokio::sync::Mutex<Slot>,
}

/// A server that answers, for the telemetry
/// ([`LlamaServerManager::running`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunningServer {
    /// Its process, for the system.
    pub process_id: Option<u32>,
    /// What it was told to compute on; `None` when that was left to it.
    pub placement: Option<Placement>,
    /// The memory of its card; `None` on the processor, on a card that
    /// shares the machine's memory, or when it is not known.
    pub dedicated: Option<Mib>,
    /// The name of its card, as the card's driver reports it; `None` on the
    /// processor, or when it is not known.
    pub card: Option<String>,
}

/// What the manager holds of the running server. The lock is never held while
/// a process is killed or the model loads.
#[derive(Debug, Default)]
struct Slot {
    supervisor: Option<Supervisor>,
    /// Bumped by every install and every `stop`, so a `start` that released
    /// the lock to stop the previous server can tell that a `stop` or another
    /// `start` took its place meanwhile.
    generation: u64,
    /// Jarvis is closing: nothing starts any more.
    closed: bool,
}

impl LlamaServerManager {
    /// A manager that starts the real llama-server.
    ///
    /// # Errors
    ///
    /// [`ModelError::Start`] when the HTTP client cannot be built.
    pub fn new(config: LlamaServerConfig) -> Result<Self, ModelError> {
        Self::with_launcher(config, Arc::new(SystemLauncher))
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
                serving: Mutex::new(None),
                launch: Mutex::new(LaunchSettings::default()),
                launched: Mutex::new(None),
                devices: OnceCell::new(),
            }),
            supervisor: tokio::sync::Mutex::new(Slot::default()),
        })
    }

    /// Stops the server for good, at the end of Jarvis: a later start is
    /// [`Cancelled`](ModelError::Cancelled). A restart owed to a setting is
    /// asked when the stop cancels the load it waited for, and would
    /// otherwise leave a llama-server behind the stop.
    ///
    /// # Errors
    ///
    /// Those of [`ModelServer::stop`].
    pub async fn close(&self) -> Result<(), ModelError> {
        self.supervisor.lock().await.closed = true;
        self.stop().await
    }

    /// The card [`GraphicsChoice::Automatic`] runs the model on, asked of
    /// llama-server once; `None` when the machine has no dedicated card it
    /// can compute on, or when it did not list its devices.
    ///
    /// [`GraphicsChoice::Automatic`]: jarvis_protocol::GraphicsChoice::Automatic
    pub async fn best_device(&self) -> Option<Device> {
        self.inner.devices().await?.best().cloned()
    }

    /// The server that answers now, and what it computes on: what the
    /// telemetry measures. Asks nothing of the system.
    #[must_use]
    pub fn running(&self) -> Option<RunningServer> {
        let (process_id, placement) = {
            let serving = self.inner.serving.lock();
            let serving = serving.as_ref()?;
            (serving.process_id, serving.placement)
        };
        let device = match placement {
            Some(Placement::Card(id)) => {
                self.inner.devices.get().and_then(|devices| devices.get(id))
            }
            Some(Placement::Processor) | None => None,
        };
        Some(RunningServer {
            process_id,
            placement,
            dedicated: device
                .filter(|device| device.memory == DeviceMemory::Dedicated)
                .map(|device| device.total),
            card: device.map(|device| device.name.clone()),
        })
    }
}

#[async_trait]
impl ModelServer for LlamaServerManager {
    async fn start(&self, profile: &ModelProfile) -> Result<(), ModelError> {
        let (started, outcome) = oneshot::channel();
        let (previous, generation) = {
            // Held only to take the previous supervisor. Its stop runs
            // outside the lock, so that `stop` or another `start` can win
            // meanwhile instead of waiting for the kill.
            let mut slot = self.supervisor.lock().await;
            if slot.closed {
                return Err(ModelError::Cancelled);
            }
            (slot.supervisor.take(), slot.generation)
        };
        if let Some(previous) = previous
            && let Err(error) = previous.stop().await
        {
            // The old process may still run: never claim it stopped.
            self.inner.publish(ModelHealth::Down {
                reason: error.to_string(),
            });
            return Err(error);
        }
        {
            let mut slot = self.supervisor.lock().await;
            if slot.generation != generation {
                return Err(ModelError::Cancelled);
            }
            slot.generation += 1;
            self.inner.publish(ModelHealth::Starting);
            let cancel = CancellationToken::new();
            let task = tokio::spawn(supervise::run(
                Arc::clone(&self.inner),
                // A copy: the supervisor owns the profile it restarts.
                profile.clone(),
                cancel.clone(),
                started,
            ));
            slot.supervisor = Some(Supervisor {
                cancel: cancel.drop_guard(),
                task,
            });
        }
        outcome
            .await
            .map_err(|_closed| ModelError::Start("stopped before being ready".to_owned()))?
    }

    async fn stop(&self) -> Result<(), ModelError> {
        let previous = {
            // Never held while the process is killed: a kill can block.
            let mut slot = self.supervisor.lock().await;
            slot.generation += 1;
            slot.supervisor.take()
        };
        let result = match previous {
            Some(previous) => previous.stop().await,
            None => Ok(()),
        };
        match &result {
            Ok(()) => self.inner.publish(ModelHealth::Stopped),
            // The process may still hold its port and its memory: say so
            // instead of telling the HUD and the caller that it stopped.
            Err(error) => self.inner.publish(ModelHealth::Down {
                reason: error.to_string(),
            }),
        }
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
            .serving
            .lock()
            .as_ref()
            .map(|serving| serving.endpoint.clone())
    }

    fn restart_silent(&self, silent: &ModelEndpoint) {
        self.inner.withdraw_silent(silent);
    }

    fn launch_with(&self, settings: LaunchSettings) {
        *self.inner.launch.lock() = settings;
    }

    fn launched_with_other_settings(&self) -> bool {
        let wanted = *self.inner.launch.lock();
        self.inner
            .launched
            .lock()
            .is_some_and(|launched| launched != wanted)
    }
}

/// The supervision task of the running server. Dropped, as when the manager
/// is, its guard cancels the task, which kills the process.
#[derive(Debug)]
struct Supervisor {
    cancel: DropGuard,
    task: JoinHandle<Result<(), ModelError>>,
}

impl Supervisor {
    /// Stops the task, which kills the process, and waits for it. A kill that
    /// failed reaches the caller: the process may still be running.
    async fn stop(self) -> Result<(), ModelError> {
        self.cancel.disarm().cancel();
        match self.task.await {
            Ok(result) => result,
            Err(err) => Err(ModelError::Stop(format!("supervision task failed: {err}"))),
        }
    }
}
