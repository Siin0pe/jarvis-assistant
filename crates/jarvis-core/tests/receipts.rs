//! The receipt of an action (ADR-0132): made by the core from what ran and
//! how it ended, whatever the model says of it. The reminders' own manifest,
//! the real gate, and a scripted model.

#![expect(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "test support code outside #[test] functions"
)]

#[path = "support/fakes.rs"]
mod fakes;
#[path = "support/permissions.rs"]
mod gates;

use ToolOutcome::{Done, Failed, Refused};
use fakes::{Answer, Behavior, FakeTools, calls, context, fails, returns, says};
use gates::{DATA, MODELS, Paths, Saved, decide, next_card, settings};
use jarvis_core::{AgentLoop, EventBus, OwnFolders, PermissionGate};
use jarvis_protocol::{
    Engine as _, EngineEvent, Lang, PluginEngineSpec, PluginManifest, ToolOutcome, UserDecision,
};
use std::sync::Arc;

const LISTED: &str = "- r1: « appeler le garage » (once)";

/// The receipts of a turn that plays `answers` with the reminders' tools,
/// `behaviors` in place of their server; `decision` answers the card.
async fn receipts(
    behaviors: &[(&str, Behavior)],
    answers: Vec<Answer>,
    decision: Option<UserDecision>,
) -> Vec<(ToolOutcome, Option<String>)> {
    let manifest = PluginManifest::from_toml(include_str!(
        "../../../plugins/reminders/jarvis-plugin.toml"
    ))
    .expect("the reminders' manifest");
    let plugin = manifest.plugin.id.clone();
    let bus = EventBus::new();
    let mut seen = bus.subscribe();
    let own = OwnFolders {
        data: DATA,
        models: MODELS,
        installation: &[],
    };
    let saved = Arc::new(Saved::default());
    let gate = PermissionGate::new(bus, Arc::new(Paths), saved, own, settings(), Lang::Fr).unwrap();
    let tools: Vec<_> = behaviors
        .iter()
        .map(|(name, behavior)| (plugin.as_str(), *name, behavior.clone()))
        .collect();
    let engine = AgentLoop::new(
        fakes::model(answers),
        FakeTools::new(&tools),
        Arc::new(gate.clone()),
    );
    engine
        .register(PluginEngineSpec {
            plugin_id: plugin.clone(),
            servers: Vec::new(),
            skills: Vec::new(),
            tools: manifest.engine.expect("an engine").tools,
        })
        .await
        .unwrap();
    let turn = fakes::run(&engine, context("mes rappels", vec![]));
    let answer = async {
        if let Some(decision) = decision {
            let card = next_card(&mut seen).await;
            decide(&gate, &card, decision, Vec::new()).await;
        }
    };
    let (events, ()) = tokio::join!(turn, answer);
    events
        .into_iter()
        .filter_map(|event| match event {
            EngineEvent::ToolResult { result, .. } => Some((result.outcome, result.receipt)),
            _ => None,
        })
        .collect()
}

fn said(outcome: ToolOutcome, receipt: &str) -> (ToolOutcome, Option<String>) {
    (outcome, Some(receipt.to_owned()))
}

/// Lists the reminders, then cancels the one listed.
fn cancels() -> Vec<Answer> {
    vec![
        calls(&[("reminders.list", "{}")]),
        calls(&[("reminders.cancel", r#"{"id":"r1"}"#)]),
        says(&["D'accord."]),
    ]
}

#[tokio::test]
async fn an_answer_that_ran_nothing_has_no_receipt_whatever_it_claims() {
    let claims = || says(&["J'ai annulé ton rappel."]);
    let made = receipts(
        &[("reminders.cancel", returns("ok"))],
        vec![claims(), claims()],
        None,
    )
    .await;
    assert_eq!(made, []);
}

#[tokio::test]
async fn a_reminder_created_has_its_receipt() {
    let made = receipts(
        &[("reminders.create", returns("created"))],
        vec![
            calls(&[("reminders.create", r#"{"text":"appeler le garage"}"#)]),
            // Wrong: the receipt does not follow it.
            says(&["Je n'ai rien fait."]),
        ],
        None,
    )
    .await;
    assert_eq!(made, [said(Done, "Rappel créé : « appeler le garage »")]);
}

#[tokio::test]
async fn a_reminder_cancelled_is_named_and_the_listing_before_it_has_no_receipt() {
    let made = receipts(
        &[
            ("reminders.list", returns(LISTED)),
            ("reminders.cancel", returns("cancelled")),
        ],
        cancels(),
        Some(UserDecision::AllowOnce),
    )
    .await;
    assert_eq!(
        made,
        [
            (Done, None),
            said(Done, "Rappel annulé : « appeler le garage »")
        ]
    );
}

#[tokio::test]
async fn an_action_the_user_refuses_says_the_step_that_was_not_done() {
    let made = receipts(
        &[
            ("reminders.list", returns(LISTED)),
            ("reminders.cancel", returns("cancelled")),
        ],
        cancels(),
        Some(UserDecision::Deny),
    )
    .await;
    assert_eq!(
        made[1],
        said(Refused, "Annuler un rappel : « appeler le garage »")
    );
}

#[tokio::test]
async fn of_two_actions_each_has_its_own_receipt_and_the_failed_one_says_so() {
    let made = receipts(
        &[
            ("reminders.list", returns(LISTED)),
            ("reminders.create", returns("created")),
            ("reminders.update", fails("the file cannot be written")),
        ],
        vec![
            calls(&[("reminders.list", "{}")]),
            calls(&[
                ("reminders.create", r#"{"text":"pain"}"#),
                ("reminders.update", r#"{"id":"r1","text":"garage à 9 h"}"#),
            ]),
            says(&["C'est fait."]),
        ],
        None,
    )
    .await;
    assert_eq!(
        made[1..],
        [
            said(Done, "Rappel créé : « pain »"),
            said(Failed, "Modifier un rappel : « appeler le garage »"),
        ]
    );
}
