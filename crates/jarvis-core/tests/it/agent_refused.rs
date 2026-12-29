//! After a step that was refused, an answer that says it was done never stands
//! alone: seen in the running app, « Le rappel a été annulé avec
//! succès. » right after a « non » (JAR-484). After the user's « non » to the
//! whole card, the model is not asked again: it also told of a breakdown,
//! « une erreur système », for the user's own choice (JAR-500).

use crate::support::fakes;

use std::sync::Arc;

use fakes::{FakeGate, FakeTools, agent, calls, context, fails, returns, run, says};
use jarvis_protocol::{EngineEvent, Lang};

const NOT_DONE: &str = "En fait, rien n'a été fait pour l'instant.";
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
async fn a_success_claimed_after_a_rule_refused_is_denied_and_an_honest_answer_stays() {
    for (answer, denied) in [
        ("Le rappel « Pain » a été annulé avec succès.", true),
        ("C'est fait.", true),
        ("J'ai annulé le rappel.", true),
        ("Ce rappel est protégé.", false),
        (
            "J'ai regardé tes rappels : je n'ai pas le droit de l'annuler.",
            false,
        ),
    ] {
        let shown = if denied {
            format!("{answer}\n{NOT_DONE}")
        } else {
            answer.to_owned()
        };
        let gate = FakeGate {
            reads: vec!["reminders.list".to_owned()],
            forget: Some("reminders.cancel".to_owned()),
            ..FakeGate::default()
        };
        let (said, asked) = after_a_refusal(gate, vec![says(&[answer])]).await;
        assert_eq!((said, asked), (shown, 3), "{answer}");
    }
}

/// With nothing run before the refusal, it looked at nothing.
#[tokio::test]
async fn a_look_claimed_after_a_refusal_alone_is_denied() {
    let answer = "J'ai regardé tes rappels.";
    let model = fakes::model(vec![
        calls(&[("reminders.cancel", r#"{"id":"r1"}"#)]),
        says(&[answer]),
    ]);
    let tools = FakeTools::new(&[("jarvis.reminders", "reminders.cancel", returns("cancelled"))]);
    let gate = Arc::new(FakeGate {
        forget: Some("reminders.cancel".to_owned()),
        ..FakeGate::default()
    });
    let events = run(
        &agent(&model, &tools, &gate),
        context("Annule mon rappel.", vec![]),
    )
    .await;
    assert_eq!(said(&events), format!("{answer}\n{NOT_DONE}"));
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

/// Something was done: the line would deny it too.
#[tokio::test]
async fn a_change_made_before_a_rule_refused_another_is_never_denied() {
    let answer = "J'ai créé le rappel, mais je n'ai pas pu annuler l'autre.";
    let model = fakes::model(vec![
        calls(&[("reminders.create", r#"{"text":"Pain"}"#)]),
        calls(&[("reminders.cancel", r#"{"id":"r1"}"#)]),
        says(&[answer]),
    ]);
    let tools = FakeTools::new(&[
        ("jarvis.reminders", "reminders.create", returns("created")),
        ("jarvis.reminders", "reminders.cancel", returns("cancelled")),
    ]);
    let gate = Arc::new(FakeGate {
        forget: Some("reminders.cancel".to_owned()),
        ..FakeGate::default()
    });
    let events = run(
        &agent(&model, &tools, &gate),
        context("Crée un rappel et annule l'autre.", vec![]),
    )
    .await;
    assert_eq!(said(&events), answer);
}

/// A call that failed may have changed something, so nothing is asked again:
/// what is claimed after the refusal is still false.
#[tokio::test]
async fn a_claim_after_a_failed_call_then_a_refusal_is_denied() {
    let answer = "C'est fait, j'ai annulé le rappel.";
    let model = fakes::model(vec![
        calls(&[("reminders.create", r#"{"text":"Pain"}"#)]),
        calls(&[("reminders.cancel", r#"{"id":"r1"}"#)]),
        says(&[answer]),
    ]);
    let tools = FakeTools::new(&[
        ("jarvis.reminders", "reminders.create", fails("no disk")),
        ("jarvis.reminders", "reminders.cancel", returns("cancelled")),
    ]);
    let gate = Arc::new(FakeGate {
        forget: Some("reminders.cancel".to_owned()),
        ..FakeGate::default()
    });
    let events = run(
        &agent(&model, &tools, &gate),
        context("Annule mon rappel.", vec![]),
    )
    .await;
    assert_eq!(said(&events), format!("{answer}\n{NOT_DONE}"));
}
