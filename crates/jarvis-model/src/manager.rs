//! [`LlamaServerManager`]: starts, watches and stops llama-server.

use std::sync::Arc;

use async_trait::async_trait;
use jarvis_protocol::{
    ModelEndpoint, ModelError, ModelHealth, ModelProfile, ModelServer, ScreenReading,
};
use parking_lot::Mutex;
use reqwest::Client;
use tokio::sync::{oneshot, watch};
use tokio::task::JoinHandle;
use tokio_util::sync::{CancellationToken, DropGuard};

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
/// After a crash or a server that stops answering, it restarts the same
/// profile up to [`Timings::max_restarts`] times, then reports
/// [`ModelHealth::Down`]; the core turns that into a notice. Every launch
/// uses a new random API key.
#[derive(Debug)]
pub struct LlamaServerManager {
    inner: Arc<Inner>,
    supervisor: tokio::sync::Mutex<Slot>,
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
                endpoint: Mutex::new(None),
                reading: Mutex::new(ScreenReading::default()),
            }),
            supervisor: tokio::sync::Mutex::new(Slot::default()),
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
                return Err(ModelError::Start("cancelled".to_owned()));
            }
            slot.generation += 1;
            self.inner.publish(ModelHealth::Starting);
            let cancel = CancellationToken::new();
            let task = tokio::spawn(supervise::run(
                Arc::clone(&self.inner),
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
        self.inner.endpoint.lock().clone()
    }

    fn read_screens(&self, reading: ScreenReading) {
        *self.inner.reading.lock() = reading;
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
