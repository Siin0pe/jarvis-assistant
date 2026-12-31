//! The answer is what the model wrote (ADR-0228): on screen, in the history,
//! by voice and in what the model reads back, a tool's name and an id
//! included.

use crate::support::fakes;
use crate::support::orchestrator as support;

use std::sync::Arc;

use fakes::{FakeTools, says, text_of};
use jarvis_protocol::{
    CORE_PLUGIN, EngineEvent, Event, Lang, PluginId, ToolCall, ToolCallId, TurnStatus,
};
use serde_json::json;
use support::{
    DrivenEngine, ask, done, eventually, setup, setup_engine_with_voice, spoken_turn, until_ended,
    wake,
};

const WRITTEN: &str = "Je passe par ui.show, brouillon r382028250040053540.";

#[tokio::test]
async fn the_answer_is_shown_kept_said_and_read_back_as_written() {
    let mut s = setup(
        vec![
            says(&["Je passe par ui.", "show, brouillon r382028250040053540."]),
            says(&["Oui."]),
        ],
        FakeTools::new(&[]),
        true,
    );
    let _listener = s.orchestrator.listen().unwrap();
    wake(&s.orchestrator, &mut s.events).await;
    let turn_id = spoken_turn(&mut s, "Montre le brouillon.", Lang::Fr).await;

    let turn = s.orchestrator.session().turns.pop().unwrap();
    assert_eq!(turn.output, WRITTEN);
    assert_eq!(s.voice.spoken(), [(turn_id, WRITTEN.to_owned(), Lang::Fr)]);

    let turn_id = s.orchestrator.submit(ask("Tu es sûr ?")).await.unwrap();
    until_ended(&mut s.events, &turn_id).await;
    let read_back = s.model.requests().pop().unwrap().messages;
    assert!(
        read_back.iter().any(|message| text_of(message) == WRITTEN),
        "{read_back:?}"
    );
}

#[tokio::test]
async fn a_stream_ending_without_done_keeps_the_text_as_written() {
    let engine = Arc::new(DrivenEngine::default());
    let (orchestrator, mut events, _voice) = setup_engine_with_voice(engine.clone(), true);
    let turn_id = orchestrator.submit(ask("aide-moi")).await.unwrap();
    engine.send(EngineEvent::TextDelta(WRITTEN.to_owned()));
    engine.hang_up();
    until_ended(&mut events, &turn_id).await;
    assert_eq!(orchestrator.session().turns[0].output, WRITTEN);
}

#[tokio::test]
async fn words_before_a_refused_call_are_said_without_waiting_for_more() {
    let engine = Arc::new(DrivenEngine::default());
    let (orchestrator, _events, voice) = setup_engine_with_voice(engine.clone(), true);
    orchestrator.submit(ask("aide-moi")).await.unwrap();
    engine.send(EngineEvent::TextDelta("Je regarde.".to_owned()));
    engine.send(EngineEvent::ToolRefused(ToolCall {
        id: ToolCallId::new("c1"),
        plugin_id: PluginId::new(CORE_PLUGIN),
        tool: "connections.link".to_owned(),
        arguments: json!({}),
        decision: None,
        summary: None,
        label: None,
    }));
    eventually(|| !voice.spoken().is_empty()).await;
}

#[tokio::test]
async fn an_empty_text_is_no_first_token() {
    let engine = Arc::new(DrivenEngine::default());
    let (orchestrator, mut events, _voice) = setup_engine_with_voice(engine.clone(), true);
    let turn_id = orchestrator.submit(ask("aide-moi")).await.unwrap();
    engine.send(EngineEvent::TextDelta(String::new()));
    engine.send(done(TurnStatus::Done));
    let seen = until_ended(&mut events, &turn_id).await;
    assert!(
        !seen
            .iter()
            .any(|e| matches!(e.event, Event::TurnDelta { .. })),
        "{seen:#?}"
    );
    let Event::TurnEnded { latency, .. } = &seen.last().unwrap().event else {
        panic!("{seen:#?}");
    };
    assert_eq!(latency.first_token_ms, None);
}
