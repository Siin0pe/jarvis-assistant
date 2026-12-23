//! What the journey needs of the rest of the core: whether a model profile
//! was chosen, whether the models are installed, and a way to start the
//! language model's download once the journey lets it.

use std::collections::HashSet;
use std::sync::Arc;

use jarvis_protocol::{
    Event, InstallPhase, ModelInstall, ModelItemStatus, ModelProfile, ModelProfileId,
};

use crate::events::EventBus;
use crate::model_install::ModelInstaller;
use crate::orchestrator::Profiles;
use crate::profiles::ProfileManager;
use crate::selected_models::LanguageSelection;

/// The machine the journey judges steps by; a test gives a fake.
pub trait OnboardingHost: Send + Sync {
    /// The active profile is written in `config.toml`: a choice of the user.
    fn profile_chosen(&self) -> bool;
    /// The active profile, for the space its download needs.
    fn active_profile(&self) -> Option<ModelProfileId>;
    /// Every model of the installation is ready.
    fn models_ready(&self) -> bool;
    /// The models wanted have just changed (the folder step was left, or the
    /// language model became wanted): check and install them. Called inside
    /// the async runtime; returns at once.
    fn models_wanted(&self);
}

/// Whether the journey lets the models through: what the selection and the
/// profile watcher ask, without knowing the journey itself.
pub trait LanguageGate: std::fmt::Debug + Send + Sync {
    /// The language model and its projector are wanted now.
    fn language_model_wanted(&self) -> bool;
    /// The listening and voice models may be listed and downloaded now: the
    /// folder step was left, or the journey is over.
    fn downloads_allowed(&self) -> bool;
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
                            installer.reselect().await;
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

    fn active_profile(&self) -> Option<ModelProfileId> {
        Some(self.profiles.active().name)
    }

    fn models_ready(&self) -> bool {
        profile_models_ready(&self.installer.state(), &self.profiles.active())
    }

    fn models_wanted(&self) {
        let installer = Arc::clone(&self.installer);
        tokio::spawn(async move { installer.recheck().await });
    }
}

/// Whether the active profile's models are installed and ready, not only
/// whether the installation's last run ended. The installer lists only the
/// models the journey wants: after the small models alone, its phase is
/// `ready` while the language model is not even listed yet.
fn profile_models_ready(install: &ModelInstall, profile: &ModelProfile) -> bool {
    let Some((model_id, mmproj_id)) = profile.origin.catalogue_ids() else {
        return install.phase == InstallPhase::Ready && !install.items.is_empty();
    };
    install.phase == InstallPhase::Ready
        && [Some(model_id), mmproj_id].into_iter().flatten().all(|id| {
            install
                .items
                .iter()
                .any(|item| item.model_id == id && item.status == ModelItemStatus::Ready)
        })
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

    fn downloads_allowed(&self) -> bool {
        self.journey.downloads_allowed()
    }
}

#[cfg(test)]
mod tests {
    use jarvis_protocol::{ModelItem, ModelPart, ModelProfileId, ProfileOrigin};

    use super::*;

    fn item(model_id: &str, status: ModelItemStatus) -> ModelItem {
        ModelItem {
            model_id: model_id.to_owned(),
            part: ModelPart::Language,
            lang: None,
            status,
            done_bytes: jarvis_protocol::Bytes::new(0),
            total_bytes: jarvis_protocol::Bytes::new(0),
        }
    }

    fn profile(model_id: Option<&str>, mmproj_id: Option<&str>) -> ModelProfile {
        let origin = match model_id {
            Some(model_id) => ProfileOrigin::Catalogue {
                model_id: model_id.to_owned(),
                mmproj_id: mmproj_id.map(str::to_owned),
            },
            None => ProfileOrigin::Manual,
        };
        ModelProfile {
            name: ModelProfileId::new("8gb"),
            origin,
            base_url: jarvis_protocol::LOCAL_MODEL_SERVER.into(),
            model: "model.gguf".into(),
            mmproj: None,
            ctx_size: jarvis_protocol::CATALOGUE_CONTEXT,
            local: true,
        }
    }

    #[test]
    fn a_ready_phase_without_the_profiles_language_model_is_not_ready() {
        // The small models alone: the run ended `ready`, the language model
        // was never listed.
        let install = ModelInstall::new(InstallPhase::Ready, vec![]);

        assert!(!profile_models_ready(
            &install,
            &profile(Some("qwen"), Some("v"))
        ));
    }

    #[test]
    fn the_profiles_language_model_and_its_projector_must_be_listed_and_ready() {
        let on_disk = |phase, items| ModelInstall::new(phase, items);
        let named = profile(Some("qwen"), Some("vision"));

        assert!(!profile_models_ready(
            &on_disk(
                InstallPhase::Running,
                vec![item("qwen", ModelItemStatus::Ready)]
            ),
            &named
        ));
        assert!(!profile_models_ready(
            &on_disk(
                InstallPhase::Ready,
                vec![
                    item("qwen", ModelItemStatus::Waiting),
                    item("vision", ModelItemStatus::Ready),
                ]
            ),
            &named
        ));
        assert!(profile_models_ready(
            &on_disk(
                InstallPhase::Ready,
                vec![
                    item("qwen", ModelItemStatus::Ready),
                    item("vision", ModelItemStatus::Ready),
                ]
            ),
            &named
        ));
    }

    #[test]
    fn a_profile_with_its_own_files_is_ready_once_the_run_ends_ready() {
        let own = profile(None, None);

        assert!(!profile_models_ready(
            &ModelInstall::new(InstallPhase::Ready, vec![]),
            &own
        ));
        assert!(profile_models_ready(
            &ModelInstall::new(
                InstallPhase::Ready,
                vec![item("voice", ModelItemStatus::Ready)]
            ),
            &own
        ));
        assert!(!profile_models_ready(
            &ModelInstall::new(InstallPhase::Running, vec![]),
            &own
        ));
    }
}
