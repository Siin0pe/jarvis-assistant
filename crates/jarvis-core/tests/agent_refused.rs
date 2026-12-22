//! After a step that was refused, an answer that says it was done is never
//! shown nor said: seen in the running app, « Le rappel a été annulé avec
//! succès. » right after a « non » (JAR-484). After the user's « non », what
//! the model says is not shown at all: it also told of a breakdown, « une
//! erreur système », for the user's own choice (JAR-500).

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
const LEFT: &str = "D'accord, je ne le fais pas.";

/// A gate where the user refuses to cancel.
fn user_says_no() -> FakeGate {
    FakeGate {
        refuse: vec!["reminders.cancel".to_owned()],
        ..FakeGate::default()
    }
}

/// What the turn says when the model lists, asks to cancel, is refused by
/// `gate`, then answers with `answers`; and how many times the model was
/// asked.
async fn after_a_refusal(gate: FakeGate, answers: Vec<fakes::Answer>) -> (String, usize) {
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
async fn whatever_the_model_says_after_a_non_the_step_is_left_undone() {
    for answer in [
        "Le rappel « Pain » a été annulé avec succès.",
        "Le rappel est annulé.",
        "Je n'ai pas pu annuler le rappel, sans doute une erreur système.",
        "Veux-tu que je l'annule quand même ?",
    ] {
        let (said, asked) = after_a_refusal(user_says_no(), vec![says(&[answer])]).await;
        assert_eq!(said, LEFT, "{answer}");
        assert_eq!(asked, 3, "no second card for « {answer} »");
    }
}

#[tokio::test]
async fn a_success_claimed_after_a_rule_refused_is_replaced_and_an_honest_answer_stays() {
    for (answer, shown) in [
        ("Le rappel « Pain » a été annulé avec succès.", NOT_DONE),
        ("C'est fait.", NOT_DONE),
        ("J'ai annulé le rappel.", NOT_DONE),
        ("Ce rappel est protégé.", "Ce rappel est protégé."),
    ] {
        let gate = FakeGate {
            forget: Some("reminders.cancel".to_owned()),
            ..FakeGate::default()
        };
        let (said, asked) = after_a_refusal(gate, vec![says(&[answer])]).await;
        assert_eq!((said.as_str(), asked), (shown, 3), "{answer}");
    }
}

#[tokio::test]
async fn a_tool_that_runs_after_the_refusal_backs_its_claim() {
    let answers = vec![calls(&[("reminders.list", "{}")]), says(&["C'est fait."])];
    let (said, _) = after_a_refusal(user_says_no(), answers).await;
    assert_eq!(said, "C'est fait.");
}
