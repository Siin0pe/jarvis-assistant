//! The model server of the context size tests, which records the size of
//! each launch.

use std::sync::Arc;

use async_trait::async_trait;
use jarvis_protocol::{
    LaunchSettings, ModelEndpoint, ModelError, ModelHealth, ModelProfile, ModelServer,
};
use parking_lot::Mutex;
use tokio::sync::watch;

/// The small context.
pub(crate) const K32: u32 = 32_768;

/// How a launch of [`Card`] ends.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Launch {
    Ready,
    /// Every size above 32k fails.
    OnlySmall,
    Never,
    Cancelled,
}

/// A model server that records the context of each launch.
#[derive(Debug)]
pub(crate) struct Card {
    pub(crate) launches: Mutex<Vec<(String, u32)>>,
    pub(crate) how: Mutex<Launch>,
    pub(crate) health: watch::Sender<ModelHealth>,
    /// Closed, a launch waits.
    pub(crate) open: watch::Sender<bool>,
}

impl Card {
    pub(crate) fn new(how: Launch) -> Arc<Self> {
        Arc::new(Self {
            launches: Mutex::default(),
            how: Mutex::new(how),
            health: watch::Sender::new(ModelHealth::Stopped),
            open: watch::Sender::new(true),
        })
    }

    pub(crate) fn sizes(&self) -> Vec<u32> {
        self.launches.lock().iter().map(|(_, size)| *size).collect()
    }
}

#[async_trait]
impl ModelServer for Card {
    async fn start(&self, profile: &ModelProfile) -> Result<(), ModelError> {
        self.launches
            .lock()
            .push((profile.name.as_str().to_owned(), profile.ctx_size));
        self.health.send_replace(ModelHealth::Starting);
        let mut open = self.open.subscribe();
        open.wait_for(|open| *open).await.unwrap();
        let outcome = match *self.how.lock() {
            Launch::Ready => Ok(()),
            Launch::OnlySmall if profile.ctx_size <= K32 => Ok(()),
            Launch::OnlySmall | Launch::Never => Err(ModelError::Start("no room".to_owned())),
            Launch::Cancelled => Err(ModelError::Cancelled),
        };
        self.health.send_replace(match outcome {
            Ok(()) => ModelHealth::Ready,
            Err(_) => ModelHealth::Down {
                reason: "no room".to_owned(),
            },
        });
        outcome
    }

    async fn stop(&self) -> Result<(), ModelError> {
        self.health.send_replace(ModelHealth::Stopped);
        Ok(())
    }

    async fn health(&self) -> ModelHealth {
        self.health.borrow().clone()
    }

    fn health_updates(&self) -> watch::Receiver<ModelHealth> {
        self.health.subscribe()
    }

    async fn endpoint(&self) -> Option<ModelEndpoint> {
        None
    }

    fn restart_silent(&self, _silent: &ModelEndpoint) {}

    fn launch_with(&self, _settings: LaunchSettings) {}

    fn launched_with_other_settings(&self) -> bool {
        false
    }
}
