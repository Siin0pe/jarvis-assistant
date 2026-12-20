//! « Appliquer » in the settings' model page, after the first-launch journey:
//! a profile whose model is not installed is adopted, the installer follows
//! the profile (`JourneyHost::follow_profile`, ADR-0072 point 5), downloads
//! its model, and the server starts on it (ADR-0071). The only path from the
//! settings button to the download that no test covered.

use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use jarvis_core::{
    EventBus, JourneyHost, JourneySelection, LanguageGate, ModelInstaller, ModelReady,
    ProfileManager, Profiles, SelectedModels,
};
use jarvis_protocol::mock::{MockModelServer, MockProfileStore};
use jarvis_protocol::{
    InstallOutcome, InstallProgress, Lang, ModelItemStatus, ModelPart, ModelProfile,
    ModelProfileId, ModelStore, ModelStoreError, NeededModel, ProfileOrigin,
};
use parking_lot::Mutex;
use tokio_util::sync::CancellationToken;

/// The models of two profiles; the 8 GB one is installed. Installing marks
/// a model installed, as the real store does.
struct Store(Mutex<Vec<NeededModel>>);

#[async_trait]
impl ModelStore for Store {
    async fn needed(&self) -> Result<Vec<NeededModel>, ModelStoreError> {
        Ok(self.0.lock().clone())
    }

    async fn install(
        &self,
        model_id: &str,
        _progress: &(dyn Fn(InstallProgress) + Send + Sync),
        _cancel: CancellationToken,
    ) -> Result<InstallOutcome, ModelStoreError> {
        for model in self.0.lock().iter_mut() {
            if model.model_id == model_id {
                model.installed = true;
            }
        }
        Ok(InstallOutcome::Installed)
    }
}

fn language(id: &str, installed: bool) -> NeededModel {
    NeededModel {
        model_id: id.to_owned(),
        part: ModelPart::Language,
        lang: None,
        size: jarvis_protocol::Bytes::new(1_000),
        installed,
    }
}

fn profile(name: &str, model_id: &str) -> ModelProfile {
    ModelProfile {
        name: ModelProfileId::new(name),
        origin: ProfileOrigin::Catalogue {
            model_id: model_id.to_owned(),
            mmproj_id: None,
        },
        base_url: jarvis_protocol::LOCAL_MODEL_SERVER.into(),
        model: "model.gguf".into(),
        mmproj: None,
        ctx_size: jarvis_protocol::CATALOGUE_CONTEXT,
        local: true,
    }
}

/// The journey is done: the language model is always wanted.
#[derive(Debug)]
struct Done;

impl LanguageGate for Done {
    fn language_model_wanted(&self) -> bool {
        true
    }
}

#[tokio::test]
async fn choosing_a_profile_whose_model_is_missing_downloads_it_and_starts_it() {
    let bus = EventBus::new();
    let server = Arc::new(MockModelServer::default());
    let store = Arc::new(MockProfileStore::new(
        vec![profile("8gb", "qwen-9b-q4"), profile("12gb", "qwen-9b-q8")],
        None,
    ));
    let profiles = Arc::new(
        ProfileManager::new(
            server.clone(),
            store.clone(),
            store.saved(),
            bus.clone(),
            Lang::Fr,
        )
        .unwrap(),
    );
    let models = Arc::new(Store(Mutex::new(vec![
        language("qwen-9b-q4", true),
        language("qwen-9b-q8", false),
    ])));
    // As the shell wires it: a profile whose model is missing is adopted.
    let missing = Arc::clone(&models);
    profiles.awaiting_install(Arc::new(move |profile| {
        missing.0.lock().iter().any(|model| {
            profile
                .origin
                .catalogue_ids()
                .is_some_and(|(id, _)| id == model.model_id)
                && !model.installed
        })
    }));
    let gate: Arc<dyn LanguageGate> = Arc::new(Done);
    let installer = Arc::new(ModelInstaller::new(
        bus.clone(),
        Arc::new(SelectedModels::new(
            models.clone(),
            Arc::new(JourneySelection::new(
                Arc::clone(&profiles),
                Arc::clone(&gate),
            )),
        )),
    ));
    installer.on_ready(Arc::clone(&profiles) as Arc<dyn ModelReady>);
    JourneyHost::new(Arc::clone(&profiles), Arc::clone(&installer)).follow_profile(&bus, gate);
    installer.start().await;

    // « Appliquer » on the 12 GB card.
    Profiles::select(profiles.as_ref(), &ModelProfileId::new("12gb"))
        .await
        .unwrap();

    tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            let state = installer.state();
            let downloaded = state
                .items
                .iter()
                .any(|item| item.model_id == "qwen-9b-q8" && item.status == ModelItemStatus::Ready);
            if downloaded && server.starts().iter().any(|name| name.as_str() == "12gb") {
                return;
            }
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    })
    .await
    .expect("the 12 GB model was not downloaded and started");
    assert_eq!(profiles.active().name.as_str(), "12gb");
}
