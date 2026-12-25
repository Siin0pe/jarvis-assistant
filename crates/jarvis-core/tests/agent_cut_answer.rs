//! An answer the length limit cuts: it is said incomplete, and none of its
//! tool calls runs.

#![expect(
    clippy::expect_used,
    reason = "test support code outside #[test] functions"
)]

#[path = "support/fakes.rs"]
mod fakes;

use fakes::{Answer, FakeGate, FakeTools, agent, calls, context, returns, run, status};
use jarvis_protocol::{EngineEvent, FinishReason, Lang, RequestedToolCall, TurnStatus};

/// The text of the answer, as it is shown and spoken.
fn said(events: &[EngineEvent]) -> String {
    events
        .iter()
        .filter_map(|event| match event {
            EngineEvent::TextDelta(text) => Some(text.as_str()),
            _ => None,
        })
        .collect()
}

#[tokio::test]
async fn an_answer_cut_by_the_length_limit_is_said_incomplete() {
    let mut answer = fakes::text(&["Le rendez-vous est à"]);
    answer.push(fakes::finished(FinishReason::Length, Vec::new()));
    let model = fakes::model(vec![Answer::Events(answer)]);
    let events = run(
        &agent(&model, &FakeTools::new(&[]), &FakeGate::allowing()),
        context("quand est le rendez-vous ?", vec![]),
    )
    .await;

    // The text received stays, then the turn says it was cut.
    let said = said(&events);
    assert!(said.contains("Le rendez-vous est à"), "{said}");
    assert!(
        said.contains("\nJe m'arrête là, c'était trop long."),
        "{said}"
    );
    assert_eq!(status(&events).0, TurnStatus::Done);
}

#[tokio::test]
async fn an_answer_cut_by_the_length_limit_is_said_in_the_turns_language() {
    let mut answer = fakes::text(&["The meeting is at"]);
    answer.push(fakes::finished(FinishReason::Length, Vec::new()));
    let model = fakes::model(vec![Answer::Events(answer)]);
    let mut turn = context("when is the meeting?", vec![]);
    turn.turn.lang = Lang::En;
    let events = run(
        &agent(&model, &FakeTools::new(&[]), &FakeGate::allowing()),
        turn,
    )
    .await;

    let said = said(&events);
    assert!(
        said.contains("\nI'll stop there, it was too long."),
        "{said}"
    );
    assert!(!said.contains("incomplète"), "{said}");
}

#[tokio::test]
async fn an_answer_cut_by_the_length_limit_runs_no_tool_call() {
    // Cut JSON can still parse: this one would delete the wrong path.
    let requested = vec![RequestedToolCall {
        id: "m0".into(),
        name: "files.delete".into(),
        arguments: r#"{"path":"C:\\brou"}"#.into(),
    }];
    let mut answer = fakes::text(&["Je supprime"]);
    answer.push(fakes::finished(FinishReason::Length, requested));
    let model = fakes::model(vec![Answer::Events(answer)]);
    let tools = FakeTools::new(&[("jarvis.files", "files.delete", returns("deleted"))]);
    let gate = FakeGate::allowing();
    let events = run(&agent(&model, &tools, &gate), context("supprime", vec![])).await;

    assert_eq!(tools.called(), Vec::<String>::new());
    assert_eq!(gate.plans(), Vec::<Vec<String>>::new());
    // Nothing is asked again: the answer cannot be completed.
    assert_eq!(model.requests().len(), 1);
    assert_eq!(status(&events).0, TurnStatus::Done);
}

#[tokio::test]
async fn a_wrap_up_answer_cut_by_the_length_limit_is_said_incomplete() {
    let mut answers: Vec<Answer> = (0..12).map(|_| calls(&[("files.search", "{}")])).collect();
    let mut last = fakes::text(&["J'ai cherché"]);
    last.push(fakes::finished(FinishReason::Length, Vec::new()));
    answers.push(Answer::Events(last));
    let model = fakes::model(answers);
    let tools = FakeTools::new(&[("jarvis.files", "files.search", returns("ok"))]);
    let events = run(
        &agent(&model, &tools, &FakeGate::allowing()),
        context("x", vec![]),
    )
    .await;

    let said = said(&events);
    assert!(
        said.contains("\nJe m'arrête là, c'était trop long."),
        "{said}"
    );
    assert_eq!(tools.called().len(), 12);
    assert_eq!(status(&events).0, TurnStatus::Done);
}
