//! The receipt of an action (ADR-0239): made by the core from what ran and
//! how it ended, whatever the model says of it. The reminders' own manifest,
//! the real gate, and a scripted model.

#![expect(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "test support code outside #[test] functions"
)]

use crate::support::fakes;
use crate::support::permissions as gates;

use ToolOutcome::{Done, Failed, Refused};
use fakes::{Answer, Behavior, FakeTools, calls, context, fails, returns, returns_named, says};
use gates::{DATA, MODELS, Paths, Saved, decide, next_card, settings};
use jarvis_core::{
    AgentLoop, EventBus, OwnFolders, PermissionGate, PlanFacts, PlanGate as _, Verdict,
};
use jarvis_protocol::{
    ChangedLines, Engine as _, EngineEvent, Lang, Localized, PluginEngineSpec, PluginManifest,
    Recorded, ToolCall, ToolCallId, ToolOutcome, TurnId, UserDecision,
};
use std::collections::HashMap;
use std::sync::Arc;
use tokio_util::sync::CancellationToken;

const LISTED: &str = "- r1: « appeler le garage » (once)";

/// The receipts of a turn that plays `answers` with the reminders' tools,
/// `behaviors` in place of their server; `decision` answers the card.
async fn receipts(
    behaviors: &[(&str, Behavior)],
    answers: Vec<Answer>,
    decision: Option<UserDecision>,
) -> Vec<(ToolOutcome, Option<String>)> {
    let events = events(behaviors, answers, decision, false).await;
    events
        .into_iter()
        .filter_map(|event| match event {
            EngineEvent::ToolResult { result, .. } => Some((result.outcome, result.receipt)),
            _ => None,
        })
        .collect()
}

/// The events of the turn of `receipts`, every tool's output taken as text
/// from outside when `outside`.
async fn events(
    behaviors: &[(&str, Behavior)],
    answers: Vec<Answer>,
    decision: Option<UserDecision>,
    outside: bool,
) -> Vec<EngineEvent> {
    let manifest = PluginManifest::from_toml(include_str!(
        "../../../../plugins/reminders/jarvis-plugin.toml"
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
    let gate = PermissionGate::new(
        bus,
        Arc::new(Paths),
        saved,
        own,
        settings(),
        Arc::new(jarvis_protocol::mock::known_services()),
    )
    .unwrap();
    let tools: Vec<_> = behaviors
        .iter()
        .map(|(name, behavior)| (plugin.as_str(), *name, behavior.clone()))
        .collect();
    let engine = AgentLoop::new(
        fakes::model(answers),
        FakeTools::new(&tools),
        Arc::new(gate.clone()),
    );
    let mut policies = manifest.engine.expect("an engine").tools;
    for policy in &mut policies {
        policy.untrusted_output |= outside;
    }
    engine
        .register(PluginEngineSpec {
            plugin_id: plugin.clone(),
            servers: Vec::new(),
            skills: Vec::new(),
            tools: policies,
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
    let made = receipts(
        &[("reminders.cancel", returns("ok"))],
        vec![says(&["J'ai annulé ton rappel."])],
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

/// The model may copy a date wrong: its answer is said as written, and the
/// receipt shows the date the plugin recorded (ADR-0236).
#[tokio::test]
async fn the_receipt_shows_what_was_recorded_and_the_answer_stays_the_models() {
    const WRONG: &str = "C'est noté pour samedi.";
    let date = Recorded::Date(Localized::en_fr(
        "Friday, December 25",
        "vendredi 25 décembre",
    ));
    let lines = Recorded::Lines(ChangedLines {
        added: 1,
        removed: 4,
    });
    for (recorded, outside, receipt) in [
        (
            &date,
            false,
            "Rappel créé : « appeler le garage », vendredi 25 décembre",
        ),
        // Text from outside writes nothing in a receipt; numbers hold none.
        (&date, true, "Rappel créé : « appeler le garage »"),
        (
            &lines,
            true,
            "Rappel créé : « appeler le garage », lignes ajoutées : 1, enlevées : 4",
        ),
    ] {
        let events = events(
            &[("reminders.create", Behavior::Records(recorded.clone()))],
            vec![
                calls(&[("reminders.create", r#"{"text":"appeler le garage"}"#)]),
                says(&[WRONG]),
            ],
            None,
            outside,
        )
        .await;
        let mut answer = String::new();
        for event in events {
            match event {
                EngineEvent::TextDelta(text) => answer.push_str(&text),
                EngineEvent::ToolResult { result, .. } => {
                    assert_eq!(result.receipt.as_deref(), Some(receipt), "{outside}");
                    assert_eq!(result.recorded, None);
                }
                _ => {}
            }
        }
        assert_eq!(answer, WRONG, "{outside}");
    }
}

#[tokio::test]
async fn a_reminder_cancelled_is_named_and_the_listing_before_it_has_no_receipt() {
    let made = receipts(
        &[
            (
                "reminders.list",
                returns_named(LISTED, &[("r1", "appeler le garage")]),
            ),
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
            (
                "reminders.list",
                returns_named(LISTED, &[("r1", "appeler le garage")]),
            ),
            ("reminders.cancel", returns("cancelled")),
        ],
        cancels(),
        Some(UserDecision::Deny),
    )
    .await;
    assert_eq!(
        made,
        [
            (Done, None),
            said(Refused, "Annuler un rappel : « appeler le garage »")
        ]
    );
}

#[tokio::test]
async fn of_two_actions_each_has_its_own_receipt_and_the_failed_one_says_so() {
    let made = receipts(
        &[
            (
                "reminders.list",
                returns_named(LISTED, &[("r1", "appeler le garage")]),
            ),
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

#[tokio::test]
async fn reads_beside_actions_give_no_receipt_and_leave_them_theirs_in_order() {
    let made = receipts(
        &[
            (
                "reminders.list",
                returns_named(LISTED, &[("r1", "appeler le garage")]),
            ),
            ("reminders.create", returns("created")),
            ("reminders.update", fails("the file cannot be written")),
        ],
        vec![
            calls(&[("reminders.list", "{}")]),
            calls(&[
                ("reminders.list", r#"{"text":"garage"}"#),
                ("reminders.list", r#"{"text":"pain"}"#),
                ("reminders.create", r#"{"text":"pain"}"#),
                ("reminders.list", "{}"),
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
            (Done, None),
            (Done, None),
            said(Done, "Rappel créé : « pain »"),
            (Done, None),
            said(Failed, "Modifier un rappel : « appeler le garage »"),
        ]
    );
}

#[tokio::test]
async fn a_plugin_turned_off_while_its_card_is_open_still_says_what_was_not_done() {
    let manifest = PluginManifest::from_toml(include_str!(
        "../../../../plugins/reminders/jarvis-plugin.toml"
    ))
    .unwrap();
    let plugin = manifest.plugin.id.clone();
    let own = OwnFolders {
        data: DATA,
        models: MODELS,
        installation: &[],
    };
    let saved = Arc::new(Saved::default());
    let gate = PermissionGate::new(
        EventBus::new(),
        Arc::new(Paths),
        saved,
        own,
        settings(),
        Arc::new(jarvis_protocol::mock::known_services()),
    )
    .unwrap();
    gate.register(&plugin, manifest.engine.unwrap().tools);
    gate.unregister(&plugin);
    let call = |tool: &str| ToolCall {
        id: ToolCallId::new("c1"),
        plugin_id: plugin.clone(),
        tool: tool.to_owned(),
        arguments: serde_json::json!({ "id": "r1" }),
        decision: None,
        summary: None,
        label: None,
    };
    let receipt = |tool: &str| gate.receipt(&call(tool), Refused, None, Lang::Fr);
    assert_eq!(
        receipt("reminders.cancel").as_deref(),
        Some("Annuler un rappel")
    );
    assert_eq!(receipt("reminders.list"), None);
    // Its words are kept, not its right to run.
    let facts = PlanFacts {
        lang: Lang::Fr,
        untrusted_sources: &[],
        settings_now: &HashMap::new(),
        plugins_off: &HashMap::new(),
        named: &HashMap::new(),
        earlier_ids: &[],
        found: &[],
    };
    let plan = vec![call("reminders.list")];
    let cancel = CancellationToken::new();
    let reviewed = gate.review(&TurnId::new("t1"), plan, &facts, &cancel).await;
    assert!(matches!(reviewed[0].verdict, Verdict::Refuse { .. }));
}
