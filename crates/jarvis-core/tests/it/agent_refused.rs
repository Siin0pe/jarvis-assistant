//! After a step that was refused, an answer that says it was done is never
//! shown nor said: seen in the running app, « Le rappel a été annulé avec
//! succès. » right after a « non » (JAR-484). After the user's « non » to the
//! whole card, the model is not asked again: it also told of a breakdown,
//! « une erreur système », for the user's own choice (JAR-500).

use crate::support::fakes;

use std::sync::Arc;

use fakes::{FakeGate, FakeTools, agent, calls, context, returns, run, says};
use jarvis_protocol::{EngineEvent, Lang};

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
    (said(&events), model.requests().len())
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
async fn after_a_non_to_the_whole_card_the_model_is_not_asked_again() {
    let unread = vec![says(&["Le rappel est annulé."])];
    let (said, asked) = after_a_refusal(user_says_no(), unread).await;
    assert_eq!((said.as_str(), asked), (LEFT, 2));
}

#[tokio::test]
async fn the_non_is_acknowledged_in_the_turn_s_language() {
    let model = fakes::model(vec![calls(&[("reminders.cancel", "{}")])]);
    let tools = FakeTools::new(&[("jarvis.reminders", "reminders.cancel", returns("cancelled"))]);
    let mut turn = context("Cancel my reminder.", vec![]);
    turn.turn.lang = Lang::En;

    let events = run(&agent(&model, &tools, &Arc::new(user_says_no())), turn).await;

    assert_eq!(said(&events), "Okay, I won't do it.");
    assert_eq!(model.requests().len(), 1);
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
async fn no_tool_is_run_after_a_non() {
    let model = fakes::model(vec![
        calls(&[("reminders.cancel", "{}")]),
        calls(&[("reminders.list", "{}")]),
        says(&["C'est fait."]),
    ]);
    let tools = FakeTools::new(&[
        ("jarvis.reminders", "reminders.list", returns("- r1")),
        ("jarvis.reminders", "reminders.cancel", returns("cancelled")),
    ]);
    let context = context("Annule mon rappel.", vec![]);

    let events = run(&agent(&model, &tools, &Arc::new(user_says_no())), context).await;

    assert_eq!(said(&events), LEFT);
    assert_eq!(tools.called(), Vec::<String>::new());
}
