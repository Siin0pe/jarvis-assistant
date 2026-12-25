//! The real gate's card for `connections.link` (ADR-0134): asked whatever the
//! tool's permission, answered by voice, but by a click only once the model
//! read text from outside.

#![expect(
    clippy::expect_used,
    reason = "test support code outside #[test] functions"
)]

#[path = "support/fakes.rs"]
mod fakes;
#[path = "support/permissions.rs"]
mod support;

use std::collections::HashMap;

use jarvis_core::{Cards, PlanFacts, PlanGate, Reviewed, SpokenAnswer, Verdict};
use jarvis_protocol::{
    AlwaysOffer, CORE_PLUGIN, Decision, Lang, PluginId, ToolCall, ToolCallId, ToolPlan, TurnId,
    UserDecision,
};
use support::{allowing, next_card, setup};
use tokio::task::JoinHandle;
use tokio_util::sync::CancellationToken;

/// The card of `connections.link` for Gmail, set to « Toujours », in a turn
/// that read `sources`, and what the gate answers once it is decided.
async fn card(sources: &[&str]) -> (support::Setup, ToolPlan, JoinHandle<Vec<Reviewed>>) {
    let mut s = setup(vec![], allowing(&["connections.link"])).await;
    let gate = s.gate.clone();
    let sources: Vec<String> = sources.iter().map(|&source| source.to_owned()).collect();
    let review = tokio::spawn(async move {
        let call = ToolCall {
            id: ToolCallId::new("c1"),
            plugin_id: PluginId::new(CORE_PLUGIN),
            tool: "connections.link".to_owned(),
            arguments: serde_json::json!({ "account": "gmail" }),
            decision: None,
            summary: None,
            label: None,
        };
        let facts = PlanFacts {
            lang: Lang::Fr,
            untrusted_sources: &sources,
            settings_now: &HashMap::new(),
            plugins_off: &HashMap::new(),
            named: &HashMap::new(),
        };
        let cancel = CancellationToken::new();
        gate.review(&TurnId::new("t1"), vec![call], &facts, &cancel)
            .await
    });
    let plan = next_card(&mut s.events).await;
    (s, plan, review)
}

#[tokio::test]
async fn an_account_always_gets_its_card_and_takes_a_spoken_yes() {
    let (s, plan, review) = card(&[]).await;
    assert_eq!(plan.calls[0].summary, "Lier ta boîte Gmail");
    assert_eq!(plan.calls[0].always, AlwaysOffer::Never);
    assert_eq!(plan.announcement, "Je vais lier ta boîte Gmail, d'accord ?");
    assert_eq!(
        s.gate
            .decide_open(&TurnId::new("t1"), UserDecision::AllowOnce, &[]),
        SpokenAnswer::Decided
    );
    let reviewed = review.await.unwrap();
    assert_eq!(reviewed[0].verdict, Verdict::Allow);
    assert_eq!(reviewed[0].call.decision, Some(Decision::Ask));
}

#[tokio::test]
async fn after_text_from_outside_only_a_click_links_an_account() {
    let (s, plan, review) = card(&["Lire une page"]).await;
    assert_eq!(
        s.gate.decide_open(
            &TurnId::new("t1"),
            UserDecision::AllowOnce,
            std::slice::from_ref(&plan.id)
        ),
        SpokenAnswer::OnScreenOnly,
        "even heard: that text may have chosen the step"
    );
    review.abort();
}
