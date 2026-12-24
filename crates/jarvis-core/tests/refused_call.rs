//! A refused tool call stays in its turn: the history and the
//! Activity panel reloaded from a snapshot walk `toolCalls`, so the call the
//! user answered « non » to must be there, marked refused by its result,
//! though it never started.

#![expect(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "test support code outside #[test] functions"
)]

#[path = "support/fakes.rs"]
mod fakes;
#[path = "support/permissions.rs"]
mod gates;
#[path = "support/settings_tool.rs"]
mod rig;
#[path = "support/orchestrator.rs"]
mod support;

use fakes::{calls, says};
use gates::{asking, decide, next_card};
use jarvis_protocol::{CommandOutcome, Event, ToolOutcome, TurnId, UserDecision};
use rig::setup;
use support::{ask, until_ended};

#[tokio::test]
async fn a_call_refused_by_the_user_stays_in_the_turn_marked_refused() {
    let mut s = setup(
        vec![calls(&[("web.fetch", "{}")]), says(&["Je ne le fais pas."])],
        // « Demander » asks before `web.fetch`, which only reads.
        asking(&["web.fetch"]),
        "",
    )
    .await;
    let turn: TurnId = s.orchestrator.submit(ask("lis cette page")).await.unwrap();
    let card = next_card(&mut s.events).await;
    let call_id = card.calls[0].call.id.clone();
    assert_eq!(
        decide(&s.gate, &card, UserDecision::Deny, Vec::new()).await,
        CommandOutcome::Accepted
    );
    let seen = until_ended(&mut s.events, &turn).await;
    // Nothing started: only the result went out.
    assert!(
        !seen
            .iter()
            .any(|envelope| matches!(envelope.event, Event::ToolCall { .. })),
        "{seen:?}"
    );

    // The turn the history and a snapshot read keeps the call and its
    // refusal, so they show « refusé » instead of no action.
    let session = s.orchestrator.session();
    let recorded = session
        .turns
        .iter()
        .find(|recorded| recorded.id == turn)
        .expect("the turn is in the session");
    let call = recorded
        .tool_calls
        .iter()
        .find(|call| call.id == call_id)
        .expect("the refused call is kept in the turn");
    assert_eq!(call.tool, "web.fetch");
    let result = recorded
        .tool_results
        .iter()
        .find(|result| result.call_id == call_id)
        .expect("its result is recorded");
    assert_eq!(result.outcome, ToolOutcome::Refused);
    // Its receipt is kept with it (ADR-0132); the tool declares no words, and
    // its name is never shown.
    assert_eq!(result.receipt.as_deref(), Some("Une action"));
}
