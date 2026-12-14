//! `listen.pause` and `turn.stop`, the core tools the model calls when the
//! user asks it in their own words to pause or to stop talking: each ends
//! the turn without asking the model again. A pause ends with the direct
//! command's phrase unless the model already said something; a stop ends
//! the turn interrupted, with nothing more said. The requests are phrases
//! of the beta.

#![expect(
    clippy::expect_used,
    reason = "test support code outside #[test] functions"
)]

#[path = "support/fakes.rs"]
mod fakes;

use fakes::{Answer, FakeGate, FakeTools, agent, calls, context, finished, run, status, text};
use jarvis_protocol::{EngineEvent, FinishReason, RequestedToolCall, TurnStatus};

/// The answer's text, as the turn streams it.
fn answer_text(events: &[EngineEvent]) -> String {
    events
        .iter()
        .filter_map(|event| match event {
            EngineEvent::TextDelta(text) => Some(text.as_str()),
            _ => None,
        })
        .collect()
}

/// The tools the turn ran, in order.
fn used(events: &[EngineEvent]) -> Vec<String> {
    events
        .iter()
        .filter_map(|event| match event {
            EngineEvent::ToolUse(call) => Some(call.tool.clone()),
            _ => None,
        })
        .collect()
}

/// The model says `said`, then calls `tool` in the same answer.
fn says_then_calls(said: &str, tool: &str) -> Answer {
    let mut events = text(&[said]);
    events.push(finished(
        FinishReason::ToolCalls,
        vec![RequestedToolCall {
            id: "m0".to_owned(),
            name: tool.to_owned(),
            arguments: "{}".to_owned(),
        }],
    ));
    Answer::Events(events)
}

#[tokio::test]
async fn pause_said_with_more_words_pauses_and_ends_with_the_pause_phrase() {
    let model = fakes::model(vec![calls(&[("listen.pause", "{}")])]);
    let tools = FakeTools::new(&[]);
    let events = run(
        &agent(&model, &tools, &FakeGate::allowing()),
        context("Pause, s'il te plaît.", vec![]),
    )
    .await;

    assert_eq!(used(&events), ["listen.pause"]);
    assert_eq!(answer_text(&events), "Je me mets en pause.");
    assert_eq!(status(&events), (TurnStatus::Done, None));
    assert_eq!(model.requests().len(), 1, "the model is not asked again");
}

#[tokio::test]
async fn a_pause_the_model_already_worded_adds_no_phrase() {
    let model = fakes::model(vec![says_then_calls("D'accord.", "listen.pause")]);
    let tools = FakeTools::new(&[]);
    let events = run(
        &agent(&model, &tools, &FakeGate::allowing()),
        context("Mets-toi en pause, Jarvis.", vec![]),
    )
    .await;

    assert_eq!(answer_text(&events), "D'accord.");
    assert_eq!(status(&events), (TurnStatus::Done, None));
    assert_eq!(model.requests().len(), 1);
}

#[tokio::test]
async fn stop_talking_ends_the_turn_interrupted_with_nothing_more_said() {
    let model = fakes::model(vec![calls(&[("turn.stop", "{}")])]);
    let tools = FakeTools::new(&[]);
    let events = run(
        &agent(&model, &tools, &FakeGate::allowing()),
        context("Stop, arrête de parler s'il te plaît.", vec![]),
    )
    .await;

    assert_eq!(used(&events), ["turn.stop"]);
    assert_eq!(answer_text(&events), "");
    assert_eq!(status(&events), (TurnStatus::Interrupted, None));
    assert_eq!(model.requests().len(), 1, "the model is not asked again");
}

#[tokio::test]
async fn a_pause_after_a_tool_says_its_phrase_when_the_words_before_it_are_not_said() {
    // Text between two tool calls is not said: the pause still is.
    let model = fakes::model(vec![
        calls(&[("ui.show", r#"{"view":"orb"}"#)]),
        says_then_calls("D'accord", "listen.pause"),
    ]);
    let tools = FakeTools::new(&[]);
    let events = run(
        &agent(&model, &tools, &FakeGate::allowing()),
        context("Mets l'orbe et pause-toi.", vec![]),
    )
    .await;

    assert_eq!(used(&events), ["ui.show", "listen.pause"]);
    assert_eq!(answer_text(&events), "Je me mets en pause.");
    assert_eq!(status(&events), (TurnStatus::Done, None));
    assert_eq!(model.requests().len(), 2);
}
