//! « Appliquer » in the settings' model page, after the first-launch journey:
//! a profile whose model is not installed is adopted, the installer follows
//! the profile (`JourneyHost::follow_profile`, ADR-0072 point 5), downloads
//! its model, and the server starts on it (ADR-0071). The only path from the
//! settings button to the download that no test covered.

#![expect(
    clippy::unwrap_used,
    reason = "test support code outside #[test] functions"
)]

use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use jarvis_core::{
    EventBus, JourneyHost, JourneySelection, LanguageGate, ModelInstaller, ModelReady,
    ProfileManager, Profiles, SelectedModels,
};
use jarvis_protocol::mock::{MockModelServer, MockProfileStore};
use jarvis_protocol::{
    Event, InstallOutcome, InstallPhase, InstallProgress, Lang, ModelItemStatus, ModelPart,
    ModelProfile, ModelProfileId, ModelStore, ModelStoreError, NeededModel, ProfileOrigin,
};
use parking_lot::Mutex;
use tokio_util::sync::CancellationToken;

/// The models of two profiles; the 8 GB one is installed. Installing marks
/// a model installed, as the real store does.
struct Store(Mutex<Vec<NeededModel>>, Option<&'static str>);

#[async_trait]
impl ModelStore for Store {
    async fn needed(&self) -> Result<Vec<NeededModel>, ModelStoreError> {
        Ok(self.0.lock().clone())
    }

    async fn install(
        &self,
        model_id: &str,
        _progress: &(dyn Fn(InstallProgress) + Send + Sync),
        cancel: CancellationToken,
    ) -> Result<InstallOutcome, ModelStoreError> {
        // A download that lasts until it is stopped.
        if self.1 == Some(model_id) {
            cancel.cancelled().await;
            return Ok(InstallOutcome::Stopped);
        }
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

    fn downloads_allowed(&self) -> bool {
        true
    }
}

struct Setup {
    bus: EventBus,
    server: Arc<MockModelServer>,
    profiles: Arc<ProfileManager>,
    installer: Arc<ModelInstaller>,
}

fn setup() -> Setup {
    setup_holding(None)
}

fn setup_holding(held: Option<&'static str>) -> Setup {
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
    let models = Arc::new(Store(
        Mutex::new(vec![
            language("qwen-9b-q4", true),
            language("qwen-9b-q8", false),
        ]),
        held,
    ));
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
            models,
            Arc::new(JourneySelection::new(
                Arc::clone(&profiles),
                Arc::clone(&gate),
            )),
        )),
    ));
    installer.on_ready(Arc::clone(&profiles) as Arc<dyn ModelReady>);
    JourneyHost::new(Arc::clone(&profiles), Arc::clone(&installer)).follow_profile(&bus, gate);
    Setup {
        bus,
        server,
        profiles,
        installer,
    }
}

#[tokio::test]
async fn choosing_a_profile_whose_model_is_missing_downloads_it_and_starts_it() {
    let s = setup();
    s.installer.start().await;

    // « Appliquer » on the 12 GB card.
    Profiles::select(s.profiles.as_ref(), &ModelProfileId::new("12gb"))
        .await
        .unwrap();

    tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            let state = s.installer.state();
            let downloaded = state
                .items
                .iter()
                .any(|item| item.model_id == "qwen-9b-q8" && item.status == ModelItemStatus::Ready);
            if downloaded && s.server.starts().iter().any(|name| name.as_str() == "12gb") {
                return;
            }
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    })
    .await
    .expect("the 12 GB model was not downloaded and started");
    assert_eq!(s.profiles.active().name.as_str(), "12gb");
}

#[tokio::test]
async fn choosing_a_missing_profile_publishes_the_recheck_and_download_events_in_order() {
    let s = setup();
    s.installer.start().await;

    // Wait for the initial check (`8gb` installed) to settle before switching.
    tokio::time::timeout(Duration::from_secs(5), async {
        while s.installer.state().phase != InstallPhase::Ready {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    })
    .await
    .expect("the initial install check did not finish");

    let mut events = s.bus.subscribe();
    Profiles::select(s.profiles.as_ref(), &ModelProfileId::new("12gb"))
        .await
        .unwrap();

    // The HUD relies on this exact sequence: `profile.changed` first (so the
    // old list is still in `models.state`), then `checking` with the list
    // cleared, then `running` listing the new model, then `ready`.
    let mut seen = Vec::new();
    tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            let envelope = events.recv().await.expect("the event bus closed");
            let done = matches!(
                &envelope.event,
                Event::ModelsState { install }
                    if install.phase == InstallPhase::Ready
                        && install.items.iter().any(|item| {
                            item.model_id == "qwen-9b-q8" && item.status == ModelItemStatus::Ready
                        })
            );
            seen.push(envelope.event);
            if done {
                return;
            }
        }
    })
    .await
    .expect("the recheck and download events did not arrive");

    let changed_at = seen
        .iter()
        .position(|event| {
            matches!(event, Event::ProfileChanged { profile } if profile.as_str() == "12gb")
        })
        .expect("profile.changed was not published");
    let checking_at = seen
        .iter()
        .position(|event| {
            matches!(
                event,
                Event::ModelsState { install }
                    if install.phase == InstallPhase::Checking && install.items.is_empty()
            )
        })
        .expect("models.state checking with cleared list was not published");
    let downloading_at = seen
        .iter()
        .position(|event| {
            matches!(
                event,
                Event::ModelsState { install }
                    if install.phase == InstallPhase::Running
                        && install.items.iter().any(|item| {
                            item.model_id == "qwen-9b-q8"
                                && item.status == ModelItemStatus::Downloading
                        })
            )
        })
        .expect("models.state downloading the new model was not published");
    let ready_at = seen.len() - 1;

    assert!(
        changed_at < checking_at,
        "checking came before profile.changed"
    );
    assert!(
        checking_at < downloading_at,
        "downloading came before checking"
    );
    assert!(downloading_at < ready_at, "ready came before downloading");
}

#[tokio::test]
async fn going_back_to_an_installed_profile_during_a_download_lists_it_at_once() {
    let s = setup_holding(Some("qwen-9b-q8"));
    s.installer.start().await;

    Profiles::select(s.profiles.as_ref(), &ModelProfileId::new("12gb"))
        .await
        .unwrap();
    tokio::time::timeout(Duration::from_secs(5), async {
        while !s.installer.state().items.iter().any(|item| {
            item.model_id == "qwen-9b-q8" && item.status == ModelItemStatus::Downloading
        }) {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    })
    .await
    .expect("the 12 GB download did not start");

    Profiles::select(s.profiles.as_ref(), &ModelProfileId::new("8gb"))
        .await
        .unwrap();

    tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            let state = s.installer.state();
            if state.phase == InstallPhase::Ready
                && state.items.iter().any(|item| item.model_id == "qwen-9b-q4")
            {
                return;
            }
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    })
    .await
    .expect("the 8 GB model was not listed while the 12 GB one downloaded");
}
