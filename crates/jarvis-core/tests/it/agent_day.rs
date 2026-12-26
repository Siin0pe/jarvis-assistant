//! The day of a reminder and the unit of a delay come from the user (JAR-526):
//! « demain » written by the model for a request that gave an hour alone, or
//! « dix heures » for « un minuteur de dix », never reaches the plugin.

use crate::support::fakes;

use std::sync::Arc;

use fakes::{FakeGate, FakeTools, agent, calls, context, returns, run, says, status};
use jarvis_protocol::{ChatMessage, TurnStatus};

#[tokio::test]
async fn a_day_the_user_never_said_is_written_again() {
    let model = fakes::model(vec![
        calls(&[(
            "reminders.create",
            r#"{"daySaid":"demain","timeSaid":"à quinze heures","text":"le chien","at":"2026-12-25T15:00"}"#,
        )]),
        calls(&[(
            "reminders.create",
            r#"{"daySaid":"","timeSaid":"à quinze heures","text":"le chien","at":"2026-12-24T15:00"}"#,
        )]),
        says(&["C'est noté pour quinze heures."]),
    ]);
    let tools = FakeTools::new(&[("jarvis.reminders", "reminders.create", returns("created"))]);
    let events = run(
        &agent(&model, &tools, &Arc::new(FakeGate::default())),
        context("rappelle-moi à quinze heures de sortir le chien", vec![]),
    )
    .await;

    assert_eq!(status(&events).0, TurnStatus::Done);
    assert_eq!(tools.called(), ["reminders.create"], "run once");
    let requests = model.requests();
    let told = requests[1]
        .messages
        .iter()
        .find_map(|message| match message {
            ChatMessage::Tool { text, .. } => Some(text.as_str()),
            _ => None,
        });
    let told = told.unwrap_or_default();
    assert!(told.contains("daySaid"), "{told}");
    assert!(!told.contains("demain"), "{told}");
}

#[tokio::test]
async fn a_unit_the_user_never_said_is_asked_for() {
    let model = fakes::model(vec![
        calls(&[(
            "reminders.create",
            r#"{"daySaid":"","timeSaid":"dans dix heures","text":"Minuteur","at":"2026-12-24T16:22"}"#,
        )]),
        says(&["Dix minutes ou dix heures ?"]),
    ]);
    let tools = FakeTools::new(&[("jarvis.reminders", "reminders.create", returns("created"))]);
    let events = run(
        &agent(&model, &tools, &Arc::new(FakeGate::default())),
        context("mets un minuteur de dix", vec![]),
    )
    .await;

    assert_eq!(status(&events).0, TurnStatus::Done);
    assert!(tools.called().is_empty(), "nothing is created");
    let requests = model.requests();
    let told = requests[1]
        .messages
        .iter()
        .find_map(|message| match message {
            ChatMessage::Tool { text, .. } => Some(text.as_str()),
            _ => None,
        });
    let told = told.unwrap_or_default();
    assert!(told.contains("minutes or hours"), "{told}");
}

/// « Une dizaine de minutes » rang after twenty.
#[tokio::test]
async fn a_number_the_user_never_said_is_written_again() {
    let model = fakes::model(vec![
        calls(&[(
            "reminders.create",
            r#"{"daySaid":"","timeSaid":"vingt minutes","text":"Minuteur","at":"2026-12-24T13:27"}"#,
        )]),
        calls(&[(
            "reminders.create",
            r#"{"daySaid":"","timeSaid":"une dizaine de minutes","text":"Minuteur","at":"2026-12-24T13:27"}"#,
        )]),
        says(&["C'est parti pour une dizaine de minutes."]),
    ]);
    let tools = FakeTools::new(&[("jarvis.reminders", "reminders.create", returns("created"))]);
    let events = run(
        &agent(&model, &tools, &Arc::new(FakeGate::default())),
        context("mets un minuteur d'une dizaine de minutes stp", vec![]),
    )
    .await;

    assert_eq!(status(&events).0, TurnStatus::Done);
    assert_eq!(tools.called(), ["reminders.create"], "run once");
    let requests = model.requests();
    let told = requests[1]
        .messages
        .iter()
        .find_map(|message| match message {
            ChatMessage::Tool { text, .. } => Some(text.as_str()),
            _ => None,
        });
    let told = told.unwrap_or_default();
    assert!(told.contains("never said the number"), "{told}");
}
