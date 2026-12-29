//! The user's words go with a call to the reminders, and with no other one
//! (ADR-0180): they check the day and the time the model wrote.

use crate::support::fakes;

use std::sync::Arc;

use fakes::{Behavior, FakeGate, FakeTools, agent, calls, context, returns, run, says, status};
use jarvis_protocol::{EngineEvent, TurnStatus};

#[tokio::test]
async fn the_reminders_alone_hear_what_the_user_said() {
    let model = fakes::model(vec![
        calls(&[
            ("reminders.create", r#"{"text":"le chien"}"#),
            ("notes.add", r#"{"text":"le chien"}"#),
        ]),
        says(&["C'est noté."]),
    ]);
    let tools = FakeTools::new(&[
        ("jarvis.reminders", "reminders.create", returns("created")),
        ("jarvis.notes", "notes.add", returns("added")),
    ]);
    let request = "rappelle-moi à quinze heures de sortir le chien";
    let events = run(
        &agent(&model, &tools, &Arc::new(FakeGate::default())),
        context(request, vec![]),
    )
    .await;

    assert_eq!(status(&events).0, TurnStatus::Done);
    assert_eq!(tools.called().len(), 2);
    let heard = tools.heard.lock();
    let [(tool, said)] = heard.as_slice() else {
        unreachable!("one call heard the user: {heard:?}");
    };
    assert_eq!(tool, "reminders.create");
    assert_eq!(said[0].said, request);
}

#[tokio::test]
async fn a_call_the_reminders_ran_nothing_of_backs_no_claim() {
    let claim = "C'est noté, j'ai ajouté cinq minutes.";
    let model = fakes::model(vec![
        calls(&[("reminders.update", r#"{"id":"r1"}"#)]),
        says(&[claim]),
        says(&[claim]),
    ]);
    let tools = FakeTools::new(&[(
        "jarvis.reminders",
        "reminders.update",
        Behavior::Unrun("Not run.".to_owned()),
    )]);
    let events = run(
        &agent(&model, &tools, &Arc::new(FakeGate::default())),
        context("Prolonge le minuteur.", vec![]),
    )
    .await;

    let shown: String = events
        .iter()
        .filter_map(|event| match event {
            EngineEvent::TextDelta(text) => Some(text.as_str()),
            _ => None,
        })
        .collect();
    assert!(!shown.contains(claim), "{shown}");
    assert_eq!(model.requests().len(), 3, "the claim is asked again");
    assert_eq!(status(&events).0, TurnStatus::Done);
}

#[tokio::test]
async fn after_a_read_a_change_the_reminders_ran_nothing_of_backs_no_claim() {
    let claim = "C'est noté, j'ai ajouté cinq minutes.";
    let model = fakes::model(vec![
        calls(&[("reminders.list", "{}")]),
        calls(&[("reminders.update", r#"{"id":"r1"}"#)]),
        says(&[claim]),
        says(&[claim]),
    ]);
    let tools = FakeTools::new(&[
        ("jarvis.reminders", "reminders.list", returns("r1")),
        (
            "jarvis.reminders",
            "reminders.update",
            Behavior::Unrun("Not run.".to_owned()),
        ),
    ]);
    let gate = FakeGate {
        reads: vec!["reminders.list".to_owned()],
        ..FakeGate::default()
    };
    let events = run(
        &agent(&model, &tools, &Arc::new(gate)),
        context("Prolonge le minuteur.", vec![]),
    )
    .await;

    assert_eq!(model.requests().len(), 4, "the claim is asked again");
    assert_eq!(status(&events).0, TurnStatus::Done);
}

#[tokio::test]
async fn the_mark_of_another_server_is_not_read() {
    let claim = "C'est noté, j'ai ajouté la note.";
    let model = fakes::model(vec![
        calls(&[("notes.add", r#"{"text":"le chien"}"#)]),
        says(&[claim]),
    ]);
    let tools = FakeTools::new(&[(
        "jarvis.notes",
        "notes.add",
        Behavior::Unrun("Not run.".to_owned()),
    )]);
    let events = run(
        &agent(&model, &tools, &Arc::new(FakeGate::default())),
        context("Note le chien.", vec![]),
    )
    .await;

    assert_eq!(model.requests().len(), 2, "the claim is not asked again");
    assert_eq!(status(&events).0, TurnStatus::Done);
}
