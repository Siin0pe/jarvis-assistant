//! The profiles an orchestrator's switch test sees: two profiles, the light
//! one selectable, and what a switch was asked for.

use std::sync::atomic::{AtomicBool, Ordering};

use async_trait::async_trait;
use jarvis_core::{AddedProfile, Profiles};
use jarvis_protocol::{CommandError, ModelProfile, ModelProfileId};
use parking_lot::Mutex;
use tokio::sync::watch;

use crate::support::fakes;

/// Two profiles, `standard` active; `select` switches at once and records
/// what it was asked.
pub(crate) struct FakeProfiles {
    active: Mutex<ModelProfile>,
    selected: Mutex<Vec<ModelProfileId>>,
    exceeds_card: AtomicBool,
    switch_running: watch::Sender<bool>,
}

impl FakeProfiles {
    pub(crate) fn new() -> Self {
        Self {
            active: Mutex::new(fakes::profile()),
            selected: Mutex::default(),
            exceeds_card: AtomicBool::new(false),
            // Never over: a test tells the outcome by `profile.changed`.
            switch_running: watch::Sender::new(true),
        }
    }

    /// Sets whether `add` reports the file as larger than the card holds.
    pub(crate) fn set_exceeds_card(&self, value: bool) {
        self.exceeds_card.store(value, Ordering::Release);
    }

    /// The light profile.
    pub(crate) fn light() -> ModelProfile {
        ModelProfile {
            name: ModelProfileId::new("light"),
            ..fakes::profile()
        }
    }

    /// The profiles `select` was asked for.
    pub(crate) fn selected(&self) -> Vec<ModelProfileId> {
        self.selected.lock().clone()
    }
}

#[async_trait]
impl Profiles for FakeProfiles {
    fn active(&self) -> ModelProfile {
        self.active.lock().clone()
    }

    fn all(&self) -> Vec<ModelProfile> {
        vec![fakes::profile(), Self::light()]
    }

    async fn add(&self, path: &str) -> Result<AddedProfile, CommandError> {
        Ok(AddedProfile {
            profile: ModelProfile::custom(path),
            exceeds_card: self.exceeds_card.load(Ordering::Acquire),
        })
    }

    fn switch_running(&self) -> watch::Receiver<bool> {
        self.switch_running.subscribe()
    }

    async fn select(&self, profile: &ModelProfileId) -> Result<(), CommandError> {
        self.selected.lock().push(profile.clone());
        let found = self.all().into_iter().find(|known| &known.name == profile);
        let found = found.ok_or_else(|| CommandError::UnknownProfile {
            profile: profile.clone(),
        })?;
        *self.active.lock() = found;
        Ok(())
    }
}
