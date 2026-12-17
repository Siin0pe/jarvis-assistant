//! An identifier the model passes must come from a tool result of the turn
//! (ADR-0112): a reminder cancelled by an id the model made up never
//! reaches the plugin, and the model is told to list first.

#![expect(
    clippy::expect_used,
    reason = "test support code outside #[test] functions"
)]

#[path = "support/fakes.rs"]
mod fakes;

use std::sync::Arc;

use fakes::{FakeGate, FakeTools, agent, calls, context, returns, run, says, status};
use jarvis_protocol::{ChatMessage, TurnStatus};

const LISTED: &str = "- 01a274e3-32bc-7260-923e-694e162af318: « Rendez-vous » (once)";
const CANCEL_LISTED: &str = r#"{"id":"01a274e3-32bc-7260-923e-694e162af318"}"#;

fn gate() -> Arc<FakeGate> {
    Arc::new(FakeGate {
        ids: vec!["reminders.cancel".to_owned()],
        ..FakeGate::default()
    })
}

#[tokio::test]
async fn an_id_made_up_never_reaches_the_plugin_and_a_listed_one_does() {
    let model = fakes::model(vec![
        calls(&[("reminders.cancel", r#"{"id":"r1"}"#)]),
        calls(&[("reminders.list", "{}")]),
        calls(&[("reminders.cancel", CANCEL_LISTED)]),
        says(&["C'est annulé."]),
    ]);
    let tools = FakeTools::new(&[
        ("jarvis.reminders", "reminders.list", returns(LISTED)),
        ("jarvis.reminders", "reminders.cancel", returns("cancelled")),
    ]);
    let events = run(
        &agent(&model, &tools, &gate()),
        context("annule mon rendez-vous", vec![]),
    )
    .await;

    assert_eq!(status(&events).0, TurnStatus::Done);
    assert_eq!(tools.called(), ["reminders.list", "reminders.cancel"]);
    // The model reads why its first call did not run.
    let told = model.requests()[1]
        .messages
        .iter()
        .find_map(|message| match message {
            ChatMessage::Tool { text, .. } => Some(text.clone()),
            _ => None,
        })
        .unwrap_or_default();
    assert!(told.contains("\"r1\""), "{told}");
    assert!(told.contains("lists them first"), "{told}");
}

#[tokio::test]
async fn an_id_from_an_earlier_turn_is_listed_again() {
    // Past turns reach the model as text: the id said there was not read
    // from a tool of this request.
    let model = fakes::model(vec![
        calls(&[("reminders.cancel", CANCEL_LISTED)]),
        calls(&[("reminders.list", "{}")]),
        calls(&[("reminders.cancel", CANCEL_LISTED)]),
        says(&["C'est annulé."]),
    ]);
    let tools = FakeTools::new(&[
        ("jarvis.reminders", "reminders.list", returns(LISTED)),
        ("jarvis.reminders", "reminders.cancel", returns("cancelled")),
    ]);
    let events = run(
        &agent(&model, &tools, &gate()),
        context("annule-le", vec![]),
    )
    .await;
    assert_eq!(status(&events).0, TurnStatus::Done);
    assert_eq!(tools.called(), ["reminders.list", "reminders.cancel"]);
}
