//! The mock model server: its behaviour is set by the test.

use async_trait::async_trait;
use parking_lot::Mutex;
use tokio::sync::watch;

use crate::ids::ModelProfileId;
use crate::model::{ModelHealth, ModelProfile};
use crate::traits::{LaunchSettings, ModelEndpoint, ModelError, ModelServer};

/// A model server whose behaviour is set by the test.
///
/// Once started, its endpoint is the profile's `baseUrl`, without a key.
#[derive(Debug)]
pub struct MockModelServer {
    health: watch::Sender<ModelHealth>,
    endpoint: Mutex<Option<ModelEndpoint>>,
    fail_start: Mutex<Option<String>>,
    failing_profiles: Mutex<Vec<ModelProfileId>>,
    starts: Mutex<Vec<ModelProfileId>>,
    launch: Mutex<LaunchSettings>,
    launched: Mutex<Vec<LaunchSettings>>,
}

impl Default for MockModelServer {
    fn default() -> Self {
        Self {
            health: watch::Sender::new(ModelHealth::Stopped),
            endpoint: Mutex::default(),
            fail_start: Mutex::default(),
            failing_profiles: Mutex::default(),
            starts: Mutex::default(),
            launch: Mutex::default(),
            launched: Mutex::default(),
        }
    }
}

impl MockModelServer {
    /// Forces the reported health (slow, degraded, down…) and notifies the
    /// receivers of [`ModelServer::health_updates`].
    pub fn set_health(&self, health: ModelHealth) {
        self.health.send_replace(health);
    }

    /// Makes the next `start` calls fail with `reason`; `None` restores them.
    pub fn fail_start(&self, reason: Option<String>) {
        *self.fail_start.lock() = reason;
    }

    /// Makes every `start` on `profile` fail, the others succeed.
    pub fn fail_profile(&self, profile: ModelProfileId) {
        self.failing_profiles.lock().push(profile);
    }

    /// The profiles `start` was called with, in order.
    #[must_use]
    pub fn starts(&self) -> Vec<ModelProfileId> {
        self.starts.lock().clone()
    }

    /// The settings the next start launches with.
    #[must_use]
    pub fn launch_settings(&self) -> LaunchSettings {
        *self.launch.lock()
    }

    /// The settings each start launched with, in order.
    #[must_use]
    pub fn launched(&self) -> Vec<LaunchSettings> {
        self.launched.lock().clone()
    }
}

#[async_trait]
impl ModelServer for MockModelServer {
    async fn start(&self, profile: &ModelProfile) -> Result<(), ModelError> {
        self.starts.lock().push(profile.name.clone());
        let settings = self.launch_settings();
        self.launched.lock().push(settings);
        let failure = self.fail_start.lock().clone().or_else(|| {
            self.failing_profiles
                .lock()
                .contains(&profile.name)
                .then(|| format!("{} cannot start", profile.name))
        });
        if let Some(reason) = failure {
            *self.endpoint.lock() = None;
            self.set_health(ModelHealth::Down {
                reason: reason.clone(),
            });
            return Err(ModelError::Start(reason));
        }
        *self.endpoint.lock() = Some(ModelEndpoint {
            base_url: profile.base_url.clone(),
            api_key: None,
        });
        self.set_health(ModelHealth::Ready);
        Ok(())
    }

    async fn stop(&self) -> Result<(), ModelError> {
        *self.endpoint.lock() = None;
        self.set_health(ModelHealth::Stopped);
        Ok(())
    }

    async fn health(&self) -> ModelHealth {
        self.health.borrow().clone()
    }

    fn health_updates(&self) -> watch::Receiver<ModelHealth> {
        self.health.subscribe()
    }

    async fn endpoint(&self) -> Option<ModelEndpoint> {
        self.endpoint.lock().clone()
    }

    fn restart_silent(&self, silent: &ModelEndpoint) {
        let mut endpoint = self.endpoint.lock();
        if endpoint.take_if(|served| served == silent).is_some() {
            self.set_health(ModelHealth::Starting);
        }
    }

    fn launch_with(&self, settings: LaunchSettings) {
        *self.launch.lock() = settings;
    }

    fn launched_with_other_settings(&self) -> bool {
        let wanted = self.launch_settings();
        self.launched
            .lock()
            .last()
            .is_some_and(|launched| *launched != wanted)
    }
}
