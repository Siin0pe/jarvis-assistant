//! After the user's « non » to a card, the model reads the refusal as the
//! refused call's result and goes on with the turn: the refused action never
//! runs, and the model can finish the rest of the request.

use crate::support::fakes;

use std::sync::Arc;

use fakes::{FakeGate, FakeTools, agent, calls, context, returns, run, says, text_of};
use jarvis_protocol::{ChatMessage, EngineEvent, Lang};

/// A gate where the user refuses to cancel.
fn user_says_no() -> FakeGate {
    FakeGate {
        refuse: vec!["reminders.cancel".to_owned()],
        ..FakeGate::default()
    }
}

/// What the turn says when the model lists, asks to cancel, is refused by
/// `gate`, then answers with `answers`; and the requests the model read.
async fn after_a_refusal(
    gate: FakeGate,
    answers: Vec<fakes::Answer>,
) -> (String, Vec<Vec<ChatMessage>>) {
    let mut script = vec![
        calls(&[("reminders.list", "{}")]),
        calls(&[("reminders.cancel", r#"{"id":"r1"}"#)]),
    ];
    script.extend(answers);
    let model = fakes::model(script);
    let tools = FakeTools::new(&[
        ("jarvis.reminders", "reminders.list", returns("- r1")),
        ("jarvis.reminders", "reminders.cancel", returns("cancelled")),
    ]);
    let gate = Arc::new(gate);
    let events = run(
        &agent(&model, &tools, &gate),
        context("Annule mon rappel.", vec![]),
    )
    .await;
    let requests = model
        .requests()
        .into_iter()
        .map(|request| request.messages)
        .collect();
    (said(&events), requests)
}

/// What the turn said.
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
async fn after_a_non_to_the_whole_card_the_model_reads_it_and_answers() {
    let answers = vec![says(&["Je ne l'annule pas."])];
    let (said, requests) = after_a_refusal(user_says_no(), answers).await;
    assert_eq!(said, "Je ne l'annule pas.");
    assert_eq!(requests.len(), 3);
    let refused = text_of(requests[2].last().expect("the refusal result"));
    assert!(
        refused.starts_with("Error: refused: the user refused"),
        "{refused}"
    );
    assert!(!said.contains("D'accord, je ne le fais pas."));
}

#[tokio::test]
async fn the_refusal_is_not_acknowledged_with_a_fixed_phrase() {
    let model = fakes::model(vec![
        calls(&[("reminders.cancel", "{}")]),
        says(&["I won't cancel it."]),
    ]);
    let tools = FakeTools::new(&[("jarvis.reminders", "reminders.cancel", returns("cancelled"))]);
    let mut turn = context("Cancel my reminder.", vec![]);
    turn.turn.lang = Lang::En;

    let events = run(&agent(&model, &tools, &Arc::new(user_says_no())), turn).await;

    assert_eq!(said(&events), "I won't cancel it.");
    assert_eq!(model.requests().len(), 2);
}

#[tokio::test]
async fn a_plan_partly_run_goes_on_after_a_non() {
    let model = fakes::model(vec![
        calls(&[("reminders.list", "{}"), ("reminders.cancel", "{}")]),
        says(&["Voici ton rappel : Pain."]),
    ]);
    let tools = FakeTools::new(&[
        ("jarvis.reminders", "reminders.list", returns("- r1")),
        ("jarvis.reminders", "reminders.cancel", returns("cancelled")),
    ]);
    let context = context("Liste et annule mon rappel.", vec![]);

    let events = run(&agent(&model, &tools, &Arc::new(user_says_no())), context).await;

    assert_eq!(said(&events), "Voici ton rappel : Pain.");
    assert_eq!(model.requests().len(), 2);
}

#[tokio::test]
async fn a_refused_action_never_runs_when_asked_again() {
    let model = fakes::model(vec![
        calls(&[("reminders.cancel", "{}")]),
        calls(&[("reminders.cancel", "{}")]),
        says(&["Je ne l'annule pas."]),
    ]);
    let tools = FakeTools::new(&[("jarvis.reminders", "reminders.cancel", returns("cancelled"))]);

    let events = run(
        &agent(&model, &tools, &Arc::new(user_says_no())),
        context("Annule mon rappel.", vec![]),
    )
    .await;

    assert_eq!(said(&events), "Je ne l'annule pas.");
    assert_eq!(tools.called(), Vec::<String>::new());
    assert_eq!(model.requests().len(), 3);
}

#[tokio::test]
async fn the_model_finishes_the_rest_of_the_request_after_a_non() {
    let model = fakes::model(vec![
        calls(&[("reminders.cancel", "{}")]),
        calls(&[("reminders.list", "{}")]),
        says(&["Je ne l'annule pas ; voici le rappel : Pain."]),
    ]);
    let tools = FakeTools::new(&[
        ("jarvis.reminders", "reminders.list", returns("- r1: Pain")),
        ("jarvis.reminders", "reminders.cancel", returns("cancelled")),
    ]);

    let events = run(
        &agent(&model, &tools, &Arc::new(user_says_no())),
        context("Annule mon rappel et dis-moi lequel c'était.", vec![]),
    )
    .await;

    assert_eq!(
        said(&events),
        "Je ne l'annule pas ; voici le rappel : Pain."
    );
    assert_eq!(tools.called(), ["reminders.list"]);
    assert_eq!(model.requests().len(), 3);
}
