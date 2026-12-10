//! What the journey needs of the rest of the core: whether a model profile
//! was chosen, whether the models are installed, and a way to start the
//! language model's download once the journey lets it (JAR-261).

use std::collections::HashSet;
use std::sync::Arc;

use jarvis_protocol::{Event, InstallPhase};

use crate::events::EventBus;
use crate::model_install::ModelInstaller;
use crate::orchestrator::Profiles;
use crate::profiles::ProfileManager;
use crate::selected_models::LanguageSelection;

/// The machine the journey judges steps by; a test gives a fake.
pub trait OnboardingHost: Send + Sync {
    /// The active profile is written in `config.toml`.
    fn profile_chosen(&self) -> bool;
    /// Every model of the installation is ready.
    fn models_ready(&self) -> bool;
    /// The language model has just become wanted: install it. Called inside
    /// the async runtime; returns at once.
    fn language_model_wanted(&self);
}

/// Whether the journey lets the language model through: what the selection
/// and the profile watcher ask, without knowing the journey itself.
pub trait LanguageGate: std::fmt::Debug + Send + Sync {
    /// The language model and its projector are wanted now.
    fn language_model_wanted(&self) -> bool;
}

/// The host of the application: the profiles and the installer.
#[derive(Debug, Clone)]
pub struct JourneyHost {
    profiles: Arc<ProfileManager>,
    installer: Arc<ModelInstaller>,
}

impl JourneyHost {
    /// A host over `profiles` and `installer`.
    #[must_use]
    pub fn new(profiles: Arc<ProfileManager>, installer: Arc<ModelInstaller>) -> Self {
        Self {
            profiles,
            installer,
        }
    }

    /// Installs what the new active profile names whenever the profile
    /// changes while the language model is wanted: the installer follows
    /// the profile (ADR-0072 point 5). Runs until the bus closes; spawned
    /// inside the async runtime.
    pub fn follow_profile(&self, bus: &EventBus, journey: Arc<dyn LanguageGate>) {
        let installer = Arc::clone(&self.installer);
        let mut events = bus.subscribe();
        tokio::spawn(async move {
            loop {
                match events.recv().await {
                    Ok(envelope) => {
                        if matches!(envelope.event, Event::ProfileChanged { .. })
                            && journey.language_model_wanted()
                        {
                            installer.recheck().await;
                        }
                    }
                    Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => {}
                    Err(tokio::sync::broadcast::error::RecvError::Closed) => return,
                }
            }
        });
    }
}

impl OnboardingHost for JourneyHost {
    fn profile_chosen(&self) -> bool {
        self.profiles.chosen()
    }

    fn models_ready(&self) -> bool {
        self.installer.state().phase == InstallPhase::Ready
    }

    fn language_model_wanted(&self) {
        let installer = Arc::clone(&self.installer);
        tokio::spawn(async move { installer.recheck().await });
    }
}

/// The language models the active profile names, once the journey wants
/// them: what the installer's store lists.
#[derive(Debug)]
pub struct JourneySelection {
    profiles: Arc<ProfileManager>,
    journey: Arc<dyn LanguageGate>,
}

impl JourneySelection {
    /// The selection of `profiles`' active profile, gated by `journey`.
    #[must_use]
    pub fn new(profiles: Arc<ProfileManager>, journey: Arc<dyn LanguageGate>) -> Self {
        Self { profiles, journey }
    }
}

impl LanguageSelection for JourneySelection {
    fn wanted(&self) -> HashSet<String> {
        if self.journey.language_model_wanted() {
            self.profiles.active().wanted()
        } else {
            HashSet::new()
        }
    }
}
