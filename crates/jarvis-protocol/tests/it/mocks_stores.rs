//! The stores behind the `mock` feature behave as their real counterparts on
//! the points the core's tests rely on.

#![cfg(feature = "mock")]

use jarvis_protocol::mock::{MockMemoryStore, MockModelStore, MockProfileStore, MockSettingsStore};
use jarvis_protocol::{
    CoreSettings, InstallOutcome, InstallProgress, MemoryId, MemoryItem, MemoryKind, MemoryStore,
    ModelPart, ModelProfileId, ModelStore, NeededModel, PageSize, ProfileStore, SettingsStore,
    ShortcutAction, Theme,
};
use tokio_util::sync::CancellationToken;

#[test]
fn the_profile_store_records_the_active_profile_and_can_fail() {
    let store = MockProfileStore::new(Vec::new(), None);
    store.save_active(&ModelProfileId::new("light")).unwrap();
    assert_eq!(store.active(), Some(ModelProfileId::new("light")));
    store.fail_save(true);
    assert!(store.save_active(&ModelProfileId::new("standard")).is_err());
    assert_eq!(
        store.active(),
        Some(ModelProfileId::new("light")),
        "a refused record changes nothing"
    );
}

#[test]
fn the_settings_store_records_each_setting() {
    let store = MockSettingsStore::new(true);
    assert!(store.voice_output());
    store.save_voice_output(false).unwrap();
    store
        .save_shortcut(ShortcutAction::Pause, "Alt+KeyP")
        .unwrap();
    let settings = CoreSettings {
        revision: 3,
        voice_output: false,
        ..CoreSettings::default()
    };
    store.save_settings(&settings).unwrap();
    let theme = Theme {
        plugin_id: Some(jarvis_protocol::PluginId::new("jarvis.websearch")),
        appearance: jarvis_protocol::Appearance::Light,
    };
    store.save_theme(&theme).unwrap();
    store.save_autostart_asked().unwrap();
    assert!(!store.voice_output());
    assert_eq!(
        store.shortcut(ShortcutAction::Pause).as_deref(),
        Some("Alt+KeyP")
    );
    assert_eq!(store.settings(), Some(settings));
    assert_eq!(store.theme(), Some(theme));
    assert!(store.autostart_asked());
    assert_eq!(store.saves(), 5);
}

#[test]
fn the_settings_store_refuses_a_record_when_told() {
    let store = MockSettingsStore::new(true);
    store.fail_save(true);
    assert!(store.save_voice_output(false).is_err());
    assert!(store.voice_output(), "a refused record changes nothing");
    assert_eq!(store.saves(), 0);
}

#[test]
fn the_memory_store_keeps_one_item_per_content() {
    let store = MockMemoryStore::new();
    let item = |id: &str, at: u64| MemoryItem {
        id: MemoryId::new(id),
        kind: MemoryKind::Request,
        content: "mets la musique".into(),
        task: None,
        source_session: None,
        created_at_ms: jarvis_protocol::Timestamp::new(at),
    };
    store.remember(&[item("m1", 10)]).unwrap();
    store.remember(&[item("m2", 20)]).unwrap();
    assert_eq!(store.items().len(), 1);
    assert_eq!(
        store.items()[0].created_at_ms,
        jarvis_protocol::Timestamp::new(20),
        "the kept item takes the new date"
    );
}

#[test]
fn the_memory_store_replaces_a_procedure_by_its_exact_task_and_recalls_newest_memories() {
    let store = MockMemoryStore::new();
    let procedure = |id: &str, task: &str, content: &str, at: u64| MemoryItem {
        id: MemoryId::new(id),
        kind: MemoryKind::Procedure,
        content: content.into(),
        task: Some(task.into()),
        source_session: None,
        created_at_ms: jarvis_protocol::Timestamp::new(at),
    };
    store
        .remember(&[
            procedure("p1", "fiche", "un plan", 1),
            procedure("p2", "Fiche", "un plan puis un exemple", 2),
            procedure("p3", "fiche", "un plan puis deux exemples", 3),
            procedure("p4", "resume", "un plan puis un exemple", 4),
        ])
        .unwrap();
    let items = store.items();
    assert_eq!(items.len(), 3);
    assert_eq!(
        items[0],
        procedure("p1", "fiche", "un plan puis deux exemples", 3)
    );
    assert_eq!(
        items[1],
        procedure("p2", "Fiche", "un plan puis un exemple", 2)
    );
    assert_eq!(
        items[2],
        procedure("p4", "resume", "un plan puis un exemple", 4)
    );

    let preference = MemoryItem {
        id: MemoryId::new("m1"),
        kind: MemoryKind::Preference,
        content: "sois bref".into(),
        task: None,
        source_session: None,
        created_at_ms: jarvis_protocol::Timestamp::new(5),
    };
    let request = MemoryItem {
        id: MemoryId::new("r1"),
        kind: MemoryKind::Request,
        content: "mets du jazz".into(),
        task: None,
        source_session: None,
        created_at_ms: jarvis_protocol::Timestamp::new(6),
    };
    store.remember(&[preference.clone(), request]).unwrap();
    assert_eq!(
        store.recall(3).unwrap(),
        [
            preference,
            procedure("p4", "resume", "un plan puis un exemple", 4),
            procedure("p1", "fiche", "un plan puis deux exemples", 3),
        ]
    );
    assert_eq!(store.recall(0).unwrap(), []);
    assert_eq!(store.recalls(), 2);
}

#[test]
fn the_memory_store_lists_newest_first_and_pages() {
    let store = MockMemoryStore::new();
    let item = |id: &str, at: u64| MemoryItem {
        id: MemoryId::new(id),
        kind: MemoryKind::Request,
        content: id.into(),
        task: None,
        source_session: None,
        created_at_ms: jarvis_protocol::Timestamp::new(at),
    };
    store
        .remember(&[item("a", 1), item("b", 2), item("c", 2)])
        .unwrap();
    let first = store.list(None, PageSize::new(2).unwrap()).unwrap();
    let ids: Vec<_> = first.items.iter().map(|item| item.id.as_str()).collect();
    assert_eq!(ids, ["b", "c"]);
    assert_eq!(first.total, 3);
    let after = first.next.unwrap();
    let second = store.list(Some(&after), PageSize::new(2).unwrap()).unwrap();
    let ids: Vec<_> = second.items.iter().map(|item| item.id.as_str()).collect();
    assert_eq!(ids, ["a"]);
    assert_eq!(second.next, None);
}

#[tokio::test]
async fn the_model_store_reports_the_bytes_of_a_model_it_installs() {
    let model = NeededModel {
        model_id: "silero-vad-v6".into(),
        part: ModelPart::Listening,
        lang: None,
        size: jarvis_protocol::Bytes::new(42),
        installed: false,
    };
    let store = MockModelStore::needing(vec![model]);
    let seen = parking_lot::Mutex::new(Vec::new());
    let outcome = store
        .install(
            "silero-vad-v6",
            &|progress| seen.lock().push(progress),
            CancellationToken::new(),
        )
        .await
        .unwrap();
    assert_eq!(outcome, InstallOutcome::Installed);
    assert_eq!(
        *seen.lock(),
        vec![InstallProgress {
            on_disk: jarvis_protocol::Bytes::new(42),
            received: jarvis_protocol::Bytes::new(42),
        }]
    );
}

#[tokio::test]
async fn the_model_store_refuses_a_model_it_does_not_know() {
    let store = MockModelStore::installed();
    assert_eq!(store.needed().await.unwrap(), Vec::new());
    let error = store
        .install("unknown", &|_progress| {}, CancellationToken::new())
        .await
        .unwrap_err();
    assert_eq!(error.reason, "unknown model unknown");
}
