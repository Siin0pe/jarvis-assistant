//! The language model installed at first start (ADR-0071): when it
//! goes from downloading to ready, the profile that names it starts the
//! model server again; one that was already installed, another profile's
//! model, a voice or a half-installed pair of model and projector start
//! nothing. With fakes: a store that installs at once, the protocol's mock
//! server.

#![expect(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "test support code outside #[test] functions"
)]

use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use jarvis_core::{EventBus, ModelInstaller, ModelReady, ProfileManager, SelectedModels};
use jarvis_protocol::mock::{MockModelServer, MockProfileStore};
use jarvis_protocol::{
    InstallOutcome, InstallPhase, InstallProgress, Lang, ModelPart, ModelProfile, ModelProfileId,
    ModelStore, ModelStoreError, NeededModel, ProfileOrigin,
};
use tokio_util::sync::CancellationToken;

/// A store that installs each model as soon as it is asked.
struct InstantStore(Vec<NeededModel>);

#[async_trait]
impl ModelStore for InstantStore {
    async fn needed(&self) -> Result<Vec<NeededModel>, ModelStoreError> {
        Ok(self.0.clone())
    }

    async fn install(
        &self,
        _model_id: &str,
        _progress: &(dyn Fn(InstallProgress) + Send + Sync),
        _cancel: CancellationToken,
    ) -> Result<InstallOutcome, ModelStoreError> {
        Ok(InstallOutcome::Installed)
    }
}

fn needed(id: &str, part: ModelPart, installed: bool) -> NeededModel {
    NeededModel {
        model_id: id.to_owned(),
        part,
        lang: None,
        size: jarvis_protocol::Bytes::new(1_000),
        installed,
    }
}

/// A profile whose model and projector are the installer's `model_id` and
/// `mmproj_id`.
fn profile(name: &str, model_id: Option<&str>, mmproj_id: Option<&str>) -> ModelProfile {
    let origin = match model_id {
        Some(model_id) => ProfileOrigin::Catalogue {
            model_id: model_id.to_owned(),
            mmproj_id: mmproj_id.map(str::to_owned),
        },
        None => ProfileOrigin::Manual,
    };
    ModelProfile {
        name: ModelProfileId::new(name),
        origin,
        base_url: jarvis_protocol::LOCAL_MODEL_SERVER.into(),
        model: "model.gguf".into(),
        mmproj: mmproj_id.map(|_| "mmproj.gguf".to_owned()),
        ctx_size: jarvis_protocol::CATALOGUE_CONTEXT,
        local: true,
    }
}

struct Setup {
    installer: ModelInstaller,
    server: Arc<MockModelServer>,
}

/// An installer of `models`, whose hook is the manager of `profiles`, the
/// first being active.
fn setup(profiles: Vec<ModelProfile>, models: Vec<NeededModel>) -> Setup {
    let server = Arc::new(MockModelServer::default());
    let store = Arc::new(MockProfileStore::new(profiles, None));
    let bus = EventBus::new();
    let manager = Arc::new(
        ProfileManager::new(
            server.clone(),
            store.clone(),
            store.saved(),
            bus.clone(),
            Lang::Fr,
        )
        .unwrap(),
    );
    let installer = ModelInstaller::new(bus, Arc::new(InstantStore(models)));
    installer.on_ready(manager as Arc<dyn ModelReady>);
    Setup { installer, server }
}

/// Runs the installation to its end.
async fn installed(installer: &ModelInstaller) {
    installer.start().await;
    tokio::time::timeout(Duration::from_secs(5), async {
        while installer.state().phase != InstallPhase::Ready {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    })
    .await
    .expect("the installation did not end");
}

/// The profiles the server started, once `count` starts were seen, or
/// whatever there is after a wait that no start comes in.
async fn starts(server: &MockModelServer, count: usize) -> Vec<String> {
    tokio::time::timeout(Duration::from_secs(2), async {
        while server.starts().len() < count {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    })
    .await
    .ok();
    // Let a start that should not be there show.
    tokio::time::sleep(Duration::from_millis(100)).await;
    server
        .starts()
        .iter()
        .map(|name| name.as_str().to_owned())
        .collect()
}

#[tokio::test]
async fn the_server_starts_when_the_language_model_goes_from_downloading_to_ready() {
    let s = setup(
        vec![profile("standard", Some("fake-language"), None)],
        vec![needed("fake-language", ModelPart::Language, false)],
    );

    installed(&s.installer).await;

    assert_eq!(starts(&s.server, 1).await, ["standard"]);
}

#[tokio::test]
async fn a_language_model_found_installed_at_start_restarts_nothing() {
    let s = setup(
        vec![profile("standard", Some("fake-language"), None)],
        vec![needed("fake-language", ModelPart::Language, true)],
    );

    installed(&s.installer).await;

    assert_eq!(starts(&s.server, 1).await, Vec::<String>::new());
}

#[tokio::test]
async fn the_model_of_another_profile_or_a_voice_restarts_nothing() {
    let s = setup(
        vec![
            profile("standard", Some("fake-language"), None),
            profile("light", Some("fake-light"), None),
        ],
        vec![
            needed("fake-light", ModelPart::Language, false),
            needed("fake-voice", ModelPart::Voice, false),
        ],
    );

    installed(&s.installer).await;

    assert_eq!(starts(&s.server, 1).await, Vec::<String>::new());
}

#[tokio::test]
async fn a_profile_with_no_id_reads_what_was_put_by_hand_and_restarts_nothing() {
    let s = setup(
        vec![profile("standard", None, None)],
        vec![needed("fake-language", ModelPart::Language, false)],
    );

    installed(&s.installer).await;

    assert_eq!(starts(&s.server, 1).await, Vec::<String>::new());
}

#[tokio::test]
async fn a_model_and_its_projector_start_the_server_once_both_are_ready() {
    // The model is installed first: the server waits for the projector the
    // profile also names, which it would fail without.
    let s = setup(
        vec![profile(
            "standard",
            Some("fake-language"),
            Some("fake-vision"),
        )],
        vec![
            needed("fake-language", ModelPart::Language, false),
            needed("fake-vision", ModelPart::Vision, false),
        ],
    );

    installed(&s.installer).await;

    assert_eq!(starts(&s.server, 1).await, ["standard"]);
}

#[tokio::test]
async fn a_pair_in_the_other_order_starts_the_server_once_too() {
    let s = setup(
        vec![profile(
            "standard",
            Some("fake-language"),
            Some("fake-vision"),
        )],
        vec![
            needed("fake-vision", ModelPart::Vision, false),
            needed("fake-language", ModelPart::Language, false),
        ],
    );

    installed(&s.installer).await;

    assert_eq!(starts(&s.server, 1).await, ["standard"]);
}

#[tokio::test]
async fn only_the_models_of_the_selected_profile_are_listed() {
    let store = Arc::new(InstantStore(vec![
        needed("fake-language-4gb", ModelPart::Language, false),
        needed("fake-language-8gb", ModelPart::Language, false),
        needed("fake-vision-8gb", ModelPart::Vision, false),
        needed("fake-vision-4gb", ModelPart::Vision, false),
        needed("fake-voice", ModelPart::Voice, false),
        needed("fake-listening", ModelPart::Listening, false),
    ]));
    let chosen = profile("8gb", Some("fake-language-8gb"), Some("fake-vision-8gb"));

    let listed = SelectedModels::new(store.clone(), Arc::new(chosen))
        .needed()
        .await
        .unwrap();

    let ids: Vec<_> = listed.iter().map(|model| model.model_id.as_str()).collect();
    assert_eq!(
        ids,
        [
            "fake-language-8gb",
            "fake-vision-8gb",
            "fake-voice",
            "fake-listening"
        ]
    );
}

#[tokio::test]
async fn a_profile_with_no_id_lists_no_language_model() {
    let store = Arc::new(InstantStore(vec![
        needed("fake-language-8gb", ModelPart::Language, false),
        needed("fake-voice", ModelPart::Voice, false),
    ]));

    let listed = SelectedModels::new(store, Arc::new(profile("by-hand", None, None)))
        .needed()
        .await
        .unwrap();

    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].model_id, "fake-voice");
}

/// A selection the test turns on, as the journey does by leaving its model
/// step.
struct Switch(std::sync::atomic::AtomicBool, ModelProfile);

impl jarvis_core::LanguageSelection for Switch {
    fn wanted(&self) -> std::collections::HashSet<String> {
        if self.0.load(std::sync::atomic::Ordering::SeqCst) {
            jarvis_core::LanguageSelection::wanted(&self.1)
        } else {
            std::collections::HashSet::new()
        }
    }
}

/// A selection that lets nothing download, as before the journey's folder
/// step is left (ADR-0129).
struct Closed;

impl jarvis_core::LanguageSelection for Closed {
    fn wanted(&self) -> std::collections::HashSet<String> {
        std::collections::HashSet::new()
    }

    fn downloads_allowed(&self) -> bool {
        false
    }
}

#[tokio::test]
async fn no_model_is_listed_before_the_folder_step_is_left() {
    let store = Arc::new(InstantStore(vec![
        needed("fake-language", ModelPart::Language, false),
        needed("fake-voice", ModelPart::Voice, false),
        needed("fake-listening", ModelPart::Listening, false),
    ]));

    let listed = SelectedModels::new(store, Arc::new(Closed))
        .needed()
        .await
        .unwrap();

    assert!(listed.is_empty(), "{listed:?}");
}

#[tokio::test]
async fn the_language_model_waits_for_the_selection_then_installs_and_starts_the_server() {
    let chosen = profile("standard", Some("fake-language"), None);
    let switch = Arc::new(Switch(
        std::sync::atomic::AtomicBool::new(false),
        chosen.clone(),
    ));
    let server = Arc::new(MockModelServer::default());
    let store = Arc::new(MockProfileStore::new(vec![chosen], None));
    let manager = Arc::new(
        ProfileManager::new(
            server.clone(),
            store.clone(),
            store.saved(),
            EventBus::new(),
            Lang::Fr,
        )
        .unwrap(),
    );
    let all = Arc::new(InstantStore(vec![
        needed("fake-voice", ModelPart::Voice, false),
        needed("fake-language", ModelPart::Language, false),
    ]));
    let installer = ModelInstaller::new(
        EventBus::new(),
        Arc::new(SelectedModels::new(all, switch.clone())),
    );
    installer.on_ready(manager as Arc<dyn ModelReady>);

    // Not wanted yet: only the voice installs, the run ends ready.
    installed(&installer).await;
    assert_eq!(installer.state().items.len(), 1);
    assert_eq!(starts(&server, 1).await, Vec::<String>::new());

    // The journey leaves its model step: the installer reads again.
    switch.0.store(true, std::sync::atomic::Ordering::SeqCst);
    installer.recheck().await;
    tokio::time::timeout(Duration::from_secs(5), async {
        while installer.state().items.len() < 2 || installer.state().phase != InstallPhase::Ready {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    })
    .await
    .expect("the language model was not installed");
    assert_eq!(starts(&server, 1).await, ["standard"]);
}
