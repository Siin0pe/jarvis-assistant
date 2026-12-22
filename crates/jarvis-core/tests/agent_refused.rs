//! After a step the user refused, an answer that says it was done is never
//! shown nor said: seen in the running app, « Le rappel a été annulé avec
//! succès. » right after a « non » (JAR-484).

#![expect(
    clippy::expect_used,
    reason = "test support code outside #[test] functions"
)]

#[path = "support/fakes.rs"]
mod fakes;

use std::sync::Arc;

use fakes::{FakeGate, FakeTools, agent, calls, context, returns, run, says};
use jarvis_protocol::EngineEvent;

const NOT_DONE: &str = "Je ne l'ai pas encore fait.";

/// What the turn says when the model lists, asks to cancel, is refused, then
/// answers with `answers`; and how many times the model was asked.
async fn after_a_refusal(answers: Vec<fakes::Answer>) -> (String, usize) {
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
    let gate = Arc::new(FakeGate {
        refuse: vec!["reminders.cancel".to_owned()],
        ..FakeGate::default()
    });
    let events = run(
        &agent(&model, &tools, &gate),
        context("Annule mon rappel.", vec![]),
    )
    .await;
    let said = events
        .iter()
        .filter_map(|event| match event {
            EngineEvent::TextDelta(text) => Some(text.as_str()),
            _ => None,
        })
        .collect();
    (said, model.requests().len())
}

#[tokio::test]
async fn a_success_claimed_after_a_refusal_is_replaced_and_not_asked_again() {
    for claim in [
        "Le rappel « Pain » a été annulé avec succès.",
        "C'est fait.",
        "J'ai annulé le rappel.",
    ] {
        let (said, asked) = after_a_refusal(vec![says(&[claim])]).await;
        assert_eq!(said, NOT_DONE, "{claim}");
        assert_eq!(asked, 3, "no second card for « {claim} »");
    }
}

#[tokio::test]
async fn an_honest_answer_after_a_refusal_stays() {
    let honest = "D'accord, le rappel reste.";
    assert_eq!(
        after_a_refusal(vec![says(&[honest])]).await,
        (honest.to_owned(), 3)
    );
}

#[tokio::test]
async fn a_tool_that_runs_after_the_refusal_backs_its_claim() {
    let (said, _) = after_a_refusal(vec![
        calls(&[("reminders.list", "{}")]),
        says(&["C'est fait."]),
    ])
    .await;
    assert_eq!(said, "C'est fait.");
}
