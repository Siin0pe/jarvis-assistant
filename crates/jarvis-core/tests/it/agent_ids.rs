//! An identifier the model passes must come from a tool result of the turn
//! (ADR-0112): a reminder cancelled by an id the model made up never
//! reaches the plugin, and the model is told to list first.

use crate::support::fakes;

use std::sync::Arc;

use fakes::{
    FakeGate, FakeTools, agent, calls, context, returns, returns_named, run, says, status,
};
use jarvis_protocol::{ChatMessage, EngineEvent, TurnStatus};

const ID: &str = "01a274e3-32bc-7260-923e-694e162af318";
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

async fn cancel_after_listing(list: fakes::Behavior) -> (Vec<EngineEvent>, Arc<FakeGate>) {
    let model = fakes::model(vec![
        calls(&[("reminders.list", "{}")]),
        calls(&[("reminders.cancel", CANCEL_LISTED)]),
        says(&["C'est annulé."]),
    ]);
    let tools = FakeTools::new(&[
        ("jarvis.reminders", "reminders.list", list),
        ("jarvis.reminders", "reminders.cancel", returns("cancelled")),
    ]);
    let gate = gate();
    let events = run(
        &agent(&model, &tools, &gate),
        context("annule mon rendez-vous", vec![]),
    )
    .await;
    assert_eq!(status(&events).0, TurnStatus::Done);
    (events, gate)
}

#[tokio::test]
async fn a_text_line_alone_does_not_name_the_next_card() {
    let (_, gate) = cancel_after_listing(returns(LISTED)).await;
    let named = gate.named.lock();
    assert_eq!(named.len(), 2);
    assert!(named[1].is_empty(), "{:?}", named[1]);
}

#[tokio::test]
async fn the_typed_names_of_a_result_name_the_next_card_and_leave_the_event() {
    let (events, gate) = cancel_after_listing(returns_named(LISTED, &[(ID, "Nom typé")])).await;
    let named = gate.named.lock();
    assert_eq!(
        named[1].values().next().map(String::as_str),
        Some("Nom typé")
    );
    drop(named);
    let results: Vec<_> = events
        .iter()
        .filter_map(|event| match event {
            EngineEvent::ToolResult { result, .. } => Some(result),
            _ => None,
        })
        .collect();
    assert_eq!(results.len(), 2);
    for result in results {
        assert!(result.names.is_empty());
        let wire = serde_json::to_value(result).unwrap();
        assert!(!wire.as_object().unwrap().contains_key("names"), "{wire}");
        assert!(!wire.to_string().contains("Nom typé"), "{wire}");
    }
}

#[tokio::test]
async fn a_listing_of_another_plugin_does_not_name_the_card() {
    let model = fakes::model(vec![
        calls(&[("reminders.list", "{}")]),
        calls(&[("reminders.cancel", CANCEL_LISTED)]),
        says(&["C'est annulé."]),
    ]);
    let tools = FakeTools::new(&[
        (
            "jarvis.notes",
            "reminders.list",
            returns_named(LISTED, &[(ID, "Rendez-vous")]),
        ),
        ("jarvis.reminders", "reminders.cancel", returns("cancelled")),
    ]);
    let gate = gate();
    let events = run(
        &agent(&model, &tools, &gate),
        context("annule mon rendez-vous", vec![]),
    )
    .await;
    assert_eq!(status(&events).0, TurnStatus::Done);
    assert!(gate.named.lock()[1].is_empty());
}
