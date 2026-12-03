//! The mocks behave like the real components on the points others rely on.

#![cfg(feature = "mock")]

use std::time::Duration;

use futures::StreamExt;
use jarvis_protocol::mock::{MockEngine, MockModelServer, MockVoiceLink};
use jarvis_protocol::{
    Engine, EngineEvent, McpServerSpec, ModelHealth, ModelProfile, ModelProfileId, ModelServer,
    PluginId, ProfileKind, Session, SessionId, Turn, TurnId, TurnStatus, UserInput, VoiceEvent,
    VoiceLink,
};
use tokio_util::sync::CancellationToken;

fn session_and_turn() -> (Session, Turn) {
    let turn = Turn {
        id: TurnId::new("t1"),
        session_id: SessionId::new("s1"),
        input: UserInput::Text {
            text: "bonjour".into(),
        },
        output: String::new(),
        status: TurnStatus::Running,
        tool_calls: vec![],
        latency: None,
        started_at_ms: 0,
        ended_at_ms: None,
    };
    let session = Session {
        id: SessionId::new("s1"),
        turns: vec![turn.clone()],
        voice_enabled: true,
        profile: ModelProfileId::new("standard"),
        created_at_ms: 0,
        updated_at_ms: 0,
    };
    (session, turn)
}

#[tokio::test]
async fn engine_streams_then_ends_with_done() {
    let engine = MockEngine::answering("bonjour à toi", Duration::from_millis(1));
    let (session, turn) = session_and_turn();
    let events: Vec<_> = engine
        .run_turn(&session, &turn, CancellationToken::new())
        .collect()
        .await;
    assert_eq!(events.len(), 4);
    assert_eq!(events[0], EngineEvent::TextDelta("bonjour ".into()));
    assert_eq!(
        events[3],
        EngineEvent::Done {
            status: TurnStatus::Done,
            error: None
        }
    );
}

#[tokio::test]
async fn engine_stops_when_cancelled() {
    let engine = MockEngine::answering("un deux trois quatre cinq", Duration::from_millis(50));
    let (session, turn) = session_and_turn();
    let cancel = CancellationToken::new();
    let mut stream = engine.run_turn(&session, &turn, cancel.clone());
    assert!(matches!(
        stream.next().await,
        Some(EngineEvent::TextDelta(_))
    ));
    cancel.cancel();
    assert_eq!(
        stream.next().await,
        Some(EngineEvent::Done {
            status: TurnStatus::Interrupted,
            error: None
        })
    );
    assert_eq!(stream.next().await, None);
}

#[tokio::test]
async fn engine_registers_and_unregisters_plugins() {
    let engine = MockEngine::answering("ok", Duration::ZERO);
    let spec = |plugin: &str| McpServerSpec {
        plugin_id: PluginId::new(plugin),
        name: "main".into(),
        command: "plugin.exe".into(),
        args: vec![],
    };
    engine.register(spec("jarvis.files")).await.unwrap();
    engine.register(spec("jarvis.mail")).await.unwrap();
    engine.unregister(&PluginId::new("jarvis.files")).await;
    assert_eq!(engine.servers(), vec![spec("jarvis.mail")]);
}

#[tokio::test]
async fn voice_link_records_and_emits() {
    let voice = MockVoiceLink::default();
    let mut events = voice.subscribe();
    voice
        .speak("Bonjour.".into(), TurnId::new("t1"))
        .await
        .unwrap();
    voice.stop().await;
    voice.emit(VoiceEvent::BargeIn);
    assert_eq!(
        voice.spoken(),
        vec![(TurnId::new("t1"), "Bonjour.".to_owned())]
    );
    assert_eq!(voice.stops(), 1);
    assert_eq!(events.recv().await.unwrap(), VoiceEvent::BargeIn);
}

#[tokio::test]
async fn model_server_start_failure_reports_down() {
    let server = MockModelServer::default();
    let profile = ModelProfile {
        name: ModelProfileId::new("standard"),
        kind: ProfileKind::Standard,
        base_url: "http://127.0.0.1:8080".into(),
        model: "Qwen3.8-27B-Q3_K_M.gguf".into(),
        local: true,
    };
    assert!(server.start(&profile).await.is_ok());
    assert_eq!(server.health().await, ModelHealth::Ready);
    server.fail_start(Some("port busy".into()));
    assert!(server.start(&profile).await.is_err());
    assert!(matches!(server.health().await, ModelHealth::Down { .. }));
}
