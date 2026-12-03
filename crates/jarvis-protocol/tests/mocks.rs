//! The mocks behave like the real components on the points others rely on.

#![cfg(feature = "mock")]

use std::time::Duration;

use futures::StreamExt;
use jarvis_protocol::mock::{MockEngine, MockModelServer, MockVoiceLink};
use jarvis_protocol::{
    Engine, EngineEvent, ModelHealth, ModelProfile, ModelProfileId, ModelServer, SessionId, TurnId,
    TurnRequest, TurnStatus, UserInput, VoiceEvent, VoiceLink,
};
use tokio_util::sync::CancellationToken;

fn request() -> TurnRequest {
    TurnRequest {
        turn_id: TurnId::new("t1"),
        session_id: SessionId::new("s1"),
        input: UserInput::Text {
            text: "bonjour".into(),
        },
    }
}

#[tokio::test]
async fn engine_streams_then_ends_with_done() {
    let engine = MockEngine::answering("bonjour à toi", Duration::from_millis(1));
    let events: Vec<_> = engine
        .run_turn(request(), CancellationToken::new())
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
    let cancel = CancellationToken::new();
    let mut stream = engine.run_turn(request(), cancel.clone());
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
        id: ModelProfileId::new("standard"),
        label: "Standard".into(),
        model_path: "model.gguf".into(),
        mmproj_path: None,
        context_tokens: 32_768,
        extra_args: vec![],
    };
    assert!(server.start(&profile).await.is_ok());
    assert_eq!(server.health().await, ModelHealth::Ready);
    server.fail_start(Some("port busy".into()));
    assert!(server.start(&profile).await.is_err());
    assert!(matches!(server.health().await, ModelHealth::Down { .. }));
}
