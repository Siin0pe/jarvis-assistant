//! A profile chosen before its model is installed (ADR-0072): the
//! first-launch journey records the choice at once, without starting a
//! server that has no file to load, and the default profile chosen without
//! a change is written once. Asleep (the journey open), no choice starts a
//! server before the start of Jarvis. With the protocol's mock server and
//! store.

#![expect(
    clippy::unwrap_used,
    reason = "test support code outside #[test] functions"
)]

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use jarvis_core::{EventBus, ModelReady, ProfileManager, Profiles};
use jarvis_protocol::mock::{MockModelServer, MockProfileStore};
use jarvis_protocol::{Lang, ModelHealth, ModelPart, ModelProfile, ModelProfileId, ProfileKind};

fn profile(name: &str) -> ModelProfile {
    ModelProfile {
        name: ModelProfileId::new(name),
        kind: ProfileKind::Light,
        base_url: jarvis_protocol::LOCAL_MODEL_SERVER.into(),
        model: format!("{name}.gguf"),
        mmproj: None,
        model_id: Some(format!("fake-{name}")),
        mmproj_id: None,
        model_path: None,
        ctx_size: jarvis_protocol::CATALOGUE_CONTEXT,
        local: true,
    }
}

struct Setup {
    manager: ProfileManager,
    server: Arc<MockModelServer>,
    store: Arc<MockProfileStore>,
}

/// `4gb` and `8gb`, none chosen in the file, the installed state read from
/// `installed`.
fn setup(active: Option<&str>, installed: Arc<AtomicBool>) -> Setup {
    let server = Arc::new(MockModelServer::default());
    let store = Arc::new(MockProfileStore::new(
        vec![profile("8gb"), profile("4gb")],
        active.map(ModelProfileId::new),
    ));
    let manager = ProfileManager::new(
        server.clone(),
        store.clone(),
        store.saved(),
        EventBus::new(),
        Lang::En,
    )
    .unwrap();
    manager.awaiting_install(Arc::new(move |_| !installed.load(Ordering::SeqCst)));
    Setup {
        manager,
        server,
        store,
    }
}

#[tokio::test]
async fn a_profile_whose_model_is_not_installed_is_adopted_and_written_without_a_start() {
    let s = setup(None, Arc::new(AtomicBool::new(false)));
    assert!(!s.manager.chosen());

    s.manager.select(&ModelProfileId::new("4gb")).await.unwrap();

    assert_eq!(s.store.active(), Some(ModelProfileId::new("4gb")));
    assert!(s.manager.chosen());
    assert_eq!(s.manager.active().name.as_str(), "4gb");
    assert_eq!(
        s.server.starts(),
        Vec::<ModelProfileId>::new(),
        "a server started with no file"
    );
}

#[tokio::test]
async fn the_default_profile_chosen_without_a_change_is_written_once() {
    let s = setup(None, Arc::new(AtomicBool::new(false)));

    s.manager.select(&ModelProfileId::new("8gb")).await.unwrap();

    assert_eq!(s.store.active(), Some(ModelProfileId::new("8gb")));
    assert!(s.manager.chosen());
    assert_eq!(s.server.starts(), Vec::<ModelProfileId>::new());
}

#[tokio::test]
async fn the_seeded_catalogue_is_not_a_choice_and_the_preselected_profile_is_written() {
    // A first start seeds the catalogue with `8gb` active without writing
    // `activeProfile`; the journey sends `profile.select` for it even when
    // the user changed nothing (ADR-0072 point 2), and it must be recorded.
    let s = setup(Some("8gb"), Arc::new(AtomicBool::new(false)));
    s.manager.forget_choice();
    assert!(!s.manager.chosen());

    s.manager.select(&ModelProfileId::new("8gb")).await.unwrap();

    assert_eq!(s.store.active(), Some(ModelProfileId::new("8gb")));
    assert!(s.manager.chosen());
    assert_eq!(s.server.starts(), Vec::<ModelProfileId>::new());
}

#[tokio::test]
async fn a_profile_read_from_the_file_is_already_chosen() {
    let s = setup(Some("4gb"), Arc::new(AtomicBool::new(false)));
    assert!(s.manager.chosen());
}

#[tokio::test]
async fn a_failed_record_refuses_the_choice_and_leaves_it_unchosen() {
    let s = setup(None, Arc::new(AtomicBool::new(false)));
    s.store.fail_save(true);

    let refused = s.manager.select(&ModelProfileId::new("4gb")).await;

    assert!(refused.is_err());
    assert!(!s.manager.chosen());
    assert_eq!(s.manager.active().name.as_str(), "8gb");
}

#[tokio::test]
async fn a_profile_whose_model_is_installed_still_switches_by_starting_its_server() {
    let s = setup(Some("8gb"), Arc::new(AtomicBool::new(true)));

    s.manager.select(&ModelProfileId::new("4gb")).await.unwrap();
    tokio::time::timeout(std::time::Duration::from_secs(5), async {
        while s.store.active() != Some(ModelProfileId::new("4gb")) {
            tokio::time::sleep(std::time::Duration::from_millis(5)).await;
        }
    })
    .await
    .expect("the switch did not end");

    assert_eq!(s.server.starts(), [ModelProfileId::new("4gb")]);
}

#[tokio::test]
async fn choosing_the_default_profile_records_it_and_still_restarts_a_server_that_is_down() {
    let s = setup(None, Arc::new(AtomicBool::new(true)));
    s.server.set_health(ModelHealth::Down {
        reason: "gave up".into(),
    });

    s.manager.select(&ModelProfileId::new("8gb")).await.unwrap();
    tokio::time::timeout(std::time::Duration::from_secs(5), async {
        while s.server.starts().is_empty() {
            tokio::time::sleep(std::time::Duration::from_millis(5)).await;
        }
    })
    .await
    .expect("the server was not restarted");

    assert_eq!(s.store.active(), Some(ModelProfileId::new("8gb")));
    assert_eq!(s.server.starts(), [ModelProfileId::new("8gb")]);
}

#[tokio::test]
async fn choosing_a_down_profile_whose_model_is_not_installed_restarts_nothing() {
    // The installer starts it once its file is there: a restart now would
    // fail on the missing file and tell a failure that is none.
    let s = setup(None, Arc::new(AtomicBool::new(false)));
    s.server.set_health(ModelHealth::Down {
        reason: "model file is missing".into(),
    });

    s.manager.select(&ModelProfileId::new("8gb")).await.unwrap();
    // A restart would run on its own task: it is given the time to.
    tokio::time::sleep(std::time::Duration::from_millis(50)).await;

    assert_eq!(s.store.active(), Some(ModelProfileId::new("8gb")));
    assert_eq!(s.server.starts(), Vec::<ModelProfileId>::new());
}

#[tokio::test]
async fn asleep_nothing_starts_the_server_before_the_start_of_jarvis() {
    let s = setup(None, Arc::new(AtomicBool::new(true)));
    s.manager.sleep();
    s.server.set_health(ModelHealth::Down {
        reason: "gave up".into(),
    });

    s.manager.select(&ModelProfileId::new("8gb")).await.unwrap();
    s.manager.select(&ModelProfileId::new("4gb")).await.unwrap();
    s.manager
        .ready("fake-4gb", ModelPart::Language, &["fake-4gb".to_owned()]);
    // A restart would run on its own task: it is given the time to.
    tokio::time::sleep(std::time::Duration::from_millis(50)).await;

    assert_eq!(s.store.active(), Some(ModelProfileId::new("4gb")));
    assert_eq!(s.server.starts(), Vec::<ModelProfileId>::new());

    s.manager.start().await.unwrap();
    assert_eq!(s.server.starts(), [ModelProfileId::new("4gb")]);
}
