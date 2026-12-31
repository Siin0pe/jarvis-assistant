//! An answer is never cut nor asked again for its words: it goes out as the
//! model wrote it, and the turn ends on the step that calls no tool.

use crate::support::fakes;

use std::sync::Arc;

use fakes::{FakeGate, FakeTools, agent, calls, context, returns, run, says, status};
use jarvis_protocol::{EngineEvent, Lang, Thinking, TurnStatus};

/// Everything the turn shows and says, in order.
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
async fn an_answer_with_no_call_is_said_as_written_after_one_request() {
    for (lang, answer) in [
        (Lang::Fr, "C'est fait."),
        (Lang::Fr, "Je vais mettre en pause l'écoute."),
        (Lang::Fr, "Je l'ai donc annulé."),
        (Lang::Fr, "Je ne peux pas déplacer ce fichier."),
        (Lang::Fr, "Je ne vois pas d'écran."),
        (Lang::En, "I've cancelled the reminder."),
    ] {
        let model = fakes::model(vec![says(&[answer])]);
        let mut turn = context("Annule ce rappel.", vec![]);
        turn.turn.lang = lang;
        let events = run(
            &agent(&model, &FakeTools::new(&[]), &FakeGate::allowing()),
            turn,
        )
        .await;

        assert_eq!(said(&events), answer);
        let thinking: Vec<Thinking> = model
            .requests()
            .iter()
            .map(|request| request.thinking)
            .collect();
        assert_eq!(thinking, [Thinking::Off], "{answer}");
        assert_eq!(status(&events).0, TurnStatus::Done);
    }
}

#[tokio::test]
async fn a_change_or_a_step_told_after_a_reading_is_not_asked_again() {
    for answer in [
        "Je t'ai annulé le rappel « Pain ». Il est supprimé.",
        "Je vois le rappel. Je vais essayer de l'annuler.",
    ] {
        let model = fakes::model(vec![calls(&[("reminders.list", "{}")]), says(&[answer])]);
        let tools = FakeTools::new(&[("jarvis.reminders", "reminders.list", returns("- r1"))]);
        let gate = Arc::new(FakeGate {
            reads: vec!["reminders.list".to_owned()],
            ..FakeGate::default()
        });
        let events = run(
            &agent(&model, &tools, &gate),
            context("Annule tous mes rappels.", vec![]),
        )
        .await;

        assert_eq!(
            (said(&events).as_str(), model.requests().len()),
            (answer, 2)
        );
    }
}
