//! The mocks behave like the real components on the points others rely on.

#![cfg(feature = "mock")]

use std::time::Duration;

use futures::StreamExt;
use jarvis_protocol::mock::{
    MOCK_NOTICES_KEPT, MockEngine, MockModelServer, MockSessionStore, MockVoiceLink,
};
use jarvis_protocol::{
    CoreSettings, HistoryQuery, Lang, Localized, NoticeLevel, PageSize, PluginNotice,
    PluginNoticeMessage, SessionHead, SessionStore, VoiceLevels,
};
use jarvis_protocol::{
    Engine, EngineEvent, ListenState, McpServerSpec, ModelHealth, ModelProfile, ModelProfileId,
    ModelServer, PluginEngineSpec, PluginId, ProfileOrigin, SessionId, Turn, TurnContext, TurnId,
    TurnStatus, UserInput, VoiceEvent, VoiceLink,
};
use tokio_util::sync::CancellationToken;

fn profile() -> ModelProfile {
    ModelProfile {
        name: ModelProfileId::new("standard"),
        origin: ProfileOrigin::Manual,
        base_url: jarvis_protocol::LOCAL_MODEL_SERVER.into(),
        model: "Qwen3.8-27B-Q3_K_M.gguf".into(),
        mmproj: Some("mmproj-Qwen3.8-27B.gguf".into()),
        ctx_size: jarvis_protocol::CATALOGUE_CONTEXT,
        local: true,
    }
}

fn context() -> TurnContext {
    TurnContext {
        history: Vec::new(),
        turn: turn(),
        profile: profile(),
        extra_context: vec![],
        now_ms: jarvis_protocol::Timestamp::new(1_796_302_800_000),
        time_zone: "Europe/Paris".into(),
        os: "windows".into(),
        folders: std::sync::Arc::default(),
        thinking: false,
        tool_search: true,
        action: None,
    }
}

fn turn() -> Turn {
    Turn {
        id: TurnId::new("t1"),
        session_id: SessionId::new("s1"),
        input: UserInput::Text {
            attachments: None,
            text: "bonjour".into(),
        },
        output: String::new(),
        status: TurnStatus::Running,
        lang: Lang::Fr,
        tool_calls: vec![],
        tool_results: vec![],
        latency: None,
        started_at_ms: jarvis_protocol::Timestamp::new(0),
        ended_at_ms: None,
    }
}

#[tokio::test]
async fn engine_streams_then_ends_with_done() {
    let engine = MockEngine::answering("bonjour à toi", Duration::from_millis(1));
    let events: Vec<_> = engine
        .run_turn(context(), CancellationToken::new())
        .collect()
        .await;
    assert_eq!(events.len(), 4);
    assert_eq!(events[0], EngineEvent::TextDelta("bonjour ".into()));
    assert_eq!(
        events[3],
        EngineEvent::Done {
            status: TurnStatus::Done,
            error: None,
            usage: None,
        }
    );
}

#[tokio::test]
async fn engine_stops_when_cancelled() {
    let engine = MockEngine::answering("un deux trois quatre cinq", Duration::from_millis(50));
    let cancel = CancellationToken::new();
    let mut stream = engine.run_turn(context(), cancel.clone());
    assert!(matches!(
        stream.next().await,
        Some(EngineEvent::TextDelta(_))
    ));
    cancel.cancel();
    assert_eq!(
        stream.next().await,
        Some(EngineEvent::Done {
            status: TurnStatus::Interrupted,
            error: None,
            usage: None,
        })
    );
    assert_eq!(stream.next().await, None);
}

#[tokio::test]
async fn engine_registers_and_unregisters_plugins() {
    let engine = MockEngine::answering("ok", Duration::ZERO);
    let spec = |plugin: &str| PluginEngineSpec {
        plugin_id: PluginId::new(plugin),
        servers: vec![McpServerSpec {
            name: "main".into(),
            prepare_cards: false,
            home_read: None,
            command: "plugin.exe".into(),
            args: vec![],
            env: vec![("JARVIS_SETTING_REGION".into(), "fr".into())],
            accounts: None,
        }],
        skills: Vec::new(),
        tools: vec![],
    };
    engine.register(spec("jarvis.files")).await.unwrap();
    engine.register(spec("jarvis.mail")).await.unwrap();
    engine.register(spec("jarvis.mail")).await.unwrap();
    engine.unregister(&PluginId::new("jarvis.files")).await;
    assert_eq!(engine.plugins(), vec![spec("jarvis.mail")]);
}

#[tokio::test]
async fn voice_link_records_and_emits() {
    let voice = MockVoiceLink::default();
    let mut events = voice.take_events().unwrap();
    assert!(voice.take_events().is_none(), "single consumer");
    voice
        .speak("Bonjour.".into(), TurnId::new("t1"), Lang::Fr)
        .await
        .unwrap();
    voice.stop().await;
    voice.set_listen_state(ListenState::Active).await;
    voice.emit(VoiceEvent::BargeIn);
    assert_eq!(
        voice.spoken(),
        vec![(TurnId::new("t1"), "Bonjour.".to_owned(), Lang::Fr)]
    );
    assert_eq!(voice.stops(), 1);
    assert_eq!(voice.listen_state(), ListenState::Active);
    assert_eq!(events.recv().await.unwrap(), VoiceEvent::BargeIn);
    let settings = CoreSettings::default();
    voice.configure(&settings).await.unwrap();
    assert_eq!(voice.settings(), Some(settings));
    assert_eq!(voice.input_devices().await.len(), 1);
    voice.report_levels(true).await;
    assert!(voice.levels_reported());
    let levels = voice.levels();
    voice.set_levels(VoiceLevels {
        input: 10,
        output: 0,
    });
    voice.set_levels(VoiceLevels {
        input: 60,
        output: 0,
    });
    // Only the latest value is kept: nothing queues up.
    assert_eq!(levels.borrow().input, 60);
}

#[tokio::test]
async fn plugin_notices_reach_the_core_once() {
    let engine = MockEngine::answering("ok", Duration::from_millis(1));
    let mut notices = engine.take_notices().unwrap();
    assert!(engine.take_notices().is_none(), "single consumer");
    let notice = PluginNotice {
        level: NoticeLevel::Info,
        text: Localized::en_fr("New mail from Paul", "Nouveau mail de Paul"),
        spoken: true,
        actions: vec![],
        tag: Some("mail-42".into()),
    };
    let message = PluginNoticeMessage::Show(notice);
    engine.notify(PluginId::new("jarvis.mail"), message.clone());
    assert_eq!(
        notices.recv().await.unwrap(),
        (PluginId::new("jarvis.mail"), message)
    );
}

#[test]
fn plugin_notices_past_the_queue_are_dropped() {
    // A plugin that sends without end cannot grow the core's memory: the
    // queue holds its notices until the core reads them, then drops more.
    let engine = MockEngine::answering("ok", Duration::from_millis(1));
    let _notices = engine.take_notices().unwrap();
    let message = PluginNoticeMessage::Show(PluginNotice {
        level: NoticeLevel::Info,
        text: Localized::en_fr("New mail", "Nouveau mail"),
        spoken: false,
        actions: vec![],
        tag: None,
    });
    let plugin = PluginId::new("jarvis.mail");
    for _ in 0..MOCK_NOTICES_KEPT {
        assert!(engine.notify(plugin.clone(), message.clone()));
    }
    assert!(!engine.notify(plugin, message), "a notice past the queue");
}

#[tokio::test]
async fn model_server_start_failure_reports_down() {
    let server = MockModelServer::default();
    assert!(server.start(&profile()).await.is_ok());
    assert_eq!(server.health().await, ModelHealth::Ready);
    server.fail_start(Some("port busy".into()));
    assert!(server.start(&profile()).await.is_err());
    assert!(matches!(server.health().await, ModelHealth::Down { .. }));
    assert_eq!(server.endpoint().await, None);
}

#[tokio::test]
async fn model_server_publishes_changes_and_endpoint() {
    let server = MockModelServer::default();
    let mut updates = server.health_updates();
    assert_eq!(server.endpoint().await, None);

    server.start(&profile()).await.unwrap();
    updates.changed().await.unwrap();
    assert_eq!(*updates.borrow_and_update(), ModelHealth::Ready);
    let endpoint = server.endpoint().await.unwrap();
    assert_eq!(endpoint.base_url, profile().base_url);

    server.stop().await.unwrap();
    updates.changed().await.unwrap();
    assert_eq!(*updates.borrow_and_update(), ModelHealth::Stopped);
    assert_eq!(server.endpoint().await, None);
}

#[tokio::test]
async fn a_silent_model_server_loses_its_endpoint() {
    let server = MockModelServer::default();
    server.start(&profile()).await.unwrap();
    let endpoint = server.endpoint().await.unwrap();

    server.restart_silent(&endpoint);

    assert_eq!(server.endpoint().await, None);
    assert_eq!(server.health().await, ModelHealth::Starting);
}

#[test]
fn model_endpoint_debug_hides_the_key() {
    let endpoint = jarvis_protocol::ModelEndpoint {
        base_url: jarvis_protocol::LOCAL_MODEL_SERVER.into(),
        api_key: Some("secret-key".into()),
    };
    let shown = format!("{endpoint:?}");
    assert!(!shown.contains("secret-key"), "{shown}");
    assert!(shown.contains("<hidden>"), "{shown}");
}

#[tokio::test]
async fn chat_model_plays_its_answers_and_records_requests() {
    use jarvis_protocol::mock::{MockAnswer, MockChatModel};
    use jarvis_protocol::{ChatError, ChatEvent, ChatModel, ChatRequest};

    let model = MockChatModel::new(vec![
        MockAnswer::Events(vec![ChatEvent::Text("Bonjour".into())]),
        MockAnswer::Fail(ChatError::Unauthorized),
    ]);
    let request = ChatRequest {
        model: "standard".into(),
        messages: Vec::new(),
        tools: Vec::new(),
        thinking: jarvis_protocol::Thinking::Off,
        sampling: jarvis_protocol::Sampling::Server,
    };

    let mut answer = model.chat(&request).await.unwrap();
    assert_eq!(
        answer.next().await.unwrap(),
        Some(ChatEvent::Text("Bonjour".into()))
    );
    assert_eq!(answer.next().await.unwrap(), None);
    assert_eq!(
        model.chat(&request).await.err(),
        Some(ChatError::Unauthorized)
    );
    // Nothing scripted left: an error, never a panic.
    assert!(matches!(
        model.chat(&request).await.err(),
        Some(ChatError::Protocol(_))
    ));
    assert_eq!(model.requests().len(), 3);
}

fn head(id: &str, updated_at_ms: u64) -> SessionHead {
    SessionHead {
        id: SessionId::new(id),
        profile: ModelProfileId::new("standard"),
        created_at_ms: jarvis_protocol::Timestamp::new(0),
        updated_at_ms: jarvis_protocol::Timestamp::new(updated_at_ms),
    }
}

#[test]
fn session_store_never_moves_a_turn_to_another_session() {
    // As `jarvis-storage`'s upsert (`WHERE turns.session_id = …`).
    let store = MockSessionStore::new();
    store.save_turn(&head("s1", 1), &turn()).unwrap();
    store.save_turn(&head("s2", 2), &turn()).unwrap();
    let s1 = store.load_session(&SessionId::new("s1")).unwrap().unwrap();
    let s2 = store.load_session(&SessionId::new("s2")).unwrap().unwrap();
    assert_eq!((s1.turns.len(), s2.turns.len()), (1, 0));
}

#[test]
fn session_store_pages_after_its_cursor_even_once_that_session_moved() {
    let store = MockSessionStore::new();
    for (id, at) in [("a", 3), ("b", 2), ("c", 1)] {
        let mut turn = turn();
        turn.id = TurnId::new(id);
        store.save_turn(&head(id, at), &turn).unwrap();
    }
    let first = store
        .list_sessions(&HistoryQuery {
            limit: PageSize::new(1).unwrap(),
            ..HistoryQuery::default()
        })
        .unwrap();
    let cursor = first.next.unwrap();
    // The listed session gets newer activity: the next page still starts
    // after the cursor's pair, as SQL keyset paging does.
    let mut again = turn();
    again.id = TurnId::new("a");
    store.save_turn(&head("a", 9), &again).unwrap();
    let rest = store
        .list_sessions(&HistoryQuery {
            after: Some(&cursor),
            limit: PageSize::MAX,
            ..HistoryQuery::default()
        })
        .unwrap();
    let ids: Vec<_> = rest.sessions.iter().map(|s| s.id.as_str()).collect();
    assert_eq!(ids, ["b", "c"]);
    assert_eq!(rest.next, None);
}
