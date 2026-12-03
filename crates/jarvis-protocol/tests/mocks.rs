//! The mocks behave like the real components on the points others rely on.

#![cfg(feature = "mock")]

use std::time::Duration;

use futures::StreamExt;
use jarvis_protocol::mock::{MockEngine, MockModelServer, MockVoiceLink};
use jarvis_protocol::{
    Engine, EngineEvent, ListenState, McpServerSpec, ModelHealth, ModelProfile, ModelProfileId,
    ModelServer, PluginEngineSpec, PluginId, ProfileKind, Session, SessionId, Turn, TurnContext,
    TurnId, TurnStatus, UserInput, VoiceEvent, VoiceLink,
};
use tokio_util::sync::CancellationToken;

fn profile() -> ModelProfile {
    ModelProfile {
        name: ModelProfileId::new("standard"),
        kind: ProfileKind::Standard,
        base_url: "http://127.0.0.1:8080".into(),
        model: "Qwen3.8-27B-Q3_K_M.gguf".into(),
        mmproj: Some("mmproj-Qwen3.8-27B.gguf".into()),
        ctx_size: 32_768,
        local: true,
    }
}

fn context() -> TurnContext {
    let (session, turn) = session_and_turn();
    TurnContext {
        session,
        turn,
        profile: profile(),
        extra_context: vec![],
    }
}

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
            command: "plugin.exe".into(),
            args: vec![],
            env: vec![("JARVIS_SETTING_REGION".into(), "fr".into())],
        }],
        skills_dir: None,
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
        .speak("Bonjour.".into(), TurnId::new("t1"))
        .await
        .unwrap();
    voice.stop().await;
    voice.set_listen_state(ListenState::Active).await;
    voice.emit(VoiceEvent::BargeIn);
    assert_eq!(
        voice.spoken(),
        vec![(TurnId::new("t1"), "Bonjour.".to_owned())]
    );
    assert_eq!(voice.stops(), 1);
    assert_eq!(voice.listen_state(), ListenState::Active);
    assert_eq!(events.recv().await.unwrap(), VoiceEvent::BargeIn);
}

#[tokio::test]
async fn model_server_start_failure_reports_down() {
    let server = MockModelServer::default();
    assert!(server.start(&profile()).await.is_ok());
    assert_eq!(server.health().await, ModelHealth::Ready);
    server.fail_start(Some("port busy".into()));
    assert!(server.start(&profile()).await.is_err());
    assert!(matches!(server.health().await, ModelHealth::Down { .. }));
}
