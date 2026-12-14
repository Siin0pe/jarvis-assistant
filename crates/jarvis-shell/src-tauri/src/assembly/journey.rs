//! The first-launch journey and the language model's installation, wired
//! together (ADR-0072): the journey decides when the language model
//! may download, the installer lists what the journey and the active profile
//! want, and the profiles adopt a model that is not installed yet. The
//! voice hears of the listening models installed after it started, the
//! recognition model chosen among them (ADR-0100).

use std::path::Path;
use std::sync::Arc;

use anyhow::Context as _;
use jarvis_core::{
    EventBus, JourneyHost, JourneySelection, LanguageGate, ModelInstaller, ModelReady, Onboarding,
    OnboardingHost, ProfileManager, Profiles, RecognitionChoice, SelectedModels,
};
use jarvis_model::{LaunchSpec, ProfileError};
use jarvis_protocol::{ModelStore, OnboardingProgress, ScreenReading, SettingsStore};
use jarvis_storage::ConfigStore;
use jarvis_voice::VoiceServiceClient;

use super::listening::VoiceListening;

/// The journey, the installer and the host that links them.
pub(super) struct Journey {
    pub(super) onboarding: Arc<Onboarding>,
    pub(super) installer: Arc<ModelInstaller>,
    pub(super) host: Arc<JourneyHost>,
}

impl Journey {
    /// Wires the journey (as `config.toml` left it, `stored`, proposing
    /// among the catalogue's tiers and listing its models)
    /// to the profiles and the installer over `models`, which lists the
    /// recognition model `recognition` chooses beside the light one and
    /// tells `voice` when the listening models are installed.
    #[expect(
        clippy::too_many_arguments,
        reason = "the journey's parts, taken from `assemble`"
    )]
    pub(super) fn assemble(
        bus: &EventBus,
        store: &Arc<ConfigStore>,
        stored: Option<OnboardingProgress>,
        profiles: &Arc<ProfileManager>,
        models: Arc<dyn ModelStore>,
        program: &Path,
        models_dir: &Path,
        manifest: &jarvis_models::Manifest,
        recognition: Arc<RecognitionChoice>,
        voice: &Arc<VoiceServiceClient>,
    ) -> Self {
        let catalogue = jarvis_models::catalogue::models(manifest);
        // A notice names a profile of the catalogue by its model (ADR-0087).
        profiles.catalogue_names(&catalogue);
        let onboarding = Arc::new(Onboarding::new(
            bus.clone(),
            Arc::clone(store) as Arc<dyn SettingsStore>,
            stored,
            jarvis_models::catalogue::tiers(manifest),
            catalogue,
        ));
        // A profile whose model is not installed is adopted, not started:
        // the installer starts its server when the model is ready.
        let (program, models_dir) = (program.to_path_buf(), models_dir.to_path_buf());
        profiles.awaiting_install(Arc::new(move |profile| {
            let named = profile.model_id.is_some() || profile.mmproj_id.is_some();
            named
                && matches!(
                    LaunchSpec::new(
                        profile,
                        ScreenReading::default(),
                        &program,
                        &models_dir,
                        String::new(),
                    ),
                    Err(ProfileError::MissingFile(_))
                )
        }));
        // Only what the active profile names, once the journey lets it.
        let selection = Arc::new(JourneySelection::new(
            Arc::clone(profiles),
            Arc::clone(&onboarding) as Arc<dyn LanguageGate>,
        ));
        let installer = Arc::new(ModelInstaller::new(
            bus.clone(),
            Arc::new(SelectedModels::new(models, selection).with_recognition(recognition)),
        ));
        // The language model installed: its profile starts the server.
        installer.on_ready(Arc::clone(profiles) as Arc<dyn ModelReady>);
        // The listening models installed after the voice started: the voice
        // opens its listening then, or loads the recognition model chosen.
        installer.on_listening_ready(Arc::new(VoiceListening(Arc::clone(voice))));
        let host = Arc::new(JourneyHost::new(
            Arc::clone(profiles),
            Arc::clone(&installer),
        ));
        onboarding.set_host(Arc::clone(&host) as Arc<dyn OnboardingHost>);
        Self {
            onboarding,
            installer,
            host,
        }
    }
}

/// Checks the active profile's files now rather than when the model starts
/// in the background. A profile that names a `models.lock` id has its model
/// installed by the first start: its file is not there yet, which is not an
/// error (ADR-0071).
pub(super) fn check_active_profile(
    profiles: &ProfileManager,
    program: &Path,
    models_dir: &Path,
) -> anyhow::Result<()> {
    let active = profiles.active();
    // The files only: the screen reading changes no file.
    match LaunchSpec::new(
        &active,
        ScreenReading::default(),
        program,
        models_dir,
        String::new(),
    ) {
        Ok(_) => Ok(()),
        Err(ProfileError::MissingFile(file))
            if active.model_id.is_some() || active.mmproj_id.is_some() =>
        {
            tracing::info!(file = %file.display(), "the model is not installed yet");
            Ok(())
        }
        Err(error) => Err(error).with_context(|| format!("model profile {}", active.name.as_str())),
    }
}
