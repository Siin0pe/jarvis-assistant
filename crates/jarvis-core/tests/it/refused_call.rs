//! A refused tool call stays in its turn: the history and the
//! Activity panel reloaded from a snapshot walk `toolCalls`, so the call the
//! user answered « non » to must be there, marked refused by its result,
//! though it never started.

use crate::support::fakes;
use crate::support::orchestrator as support;
use crate::support::permissions as gates;
use crate::support::settings_tool as rig;

use fakes::{calls, says};
use gates::{asking, decide, next_card};
use jarvis_protocol::{CommandOutcome, Event, ToolOutcome, TurnId, UserDecision};
use rig::setup;
use support::{ask, until_ended};

#[tokio::test]
async fn the_same_action_asked_again_after_a_non_opens_a_new_card() {
    let mut s = setup(
        vec![
            calls(&[("web.fetch", "{}")]),
            calls(&[("web.fetch", "{}")]),
            says(&["Je ne le fais pas."]),
        ],
        asking(&["web.fetch"]),
        "",
    )
    .await;
    let turn: TurnId = s.orchestrator.submit(ask("lis cette page")).await.unwrap();
    let first = next_card(&mut s.events).await;
    assert_eq!(
        decide(&s.gate, &first, UserDecision::Deny, Vec::new()).await,
        CommandOutcome::Accepted
    );
    let second = next_card(&mut s.events).await;
    assert_ne!(second.id, first.id);
    assert_eq!(second.calls[0].call.tool, "web.fetch");
    assert_eq!(
        decide(&s.gate, &second, UserDecision::Deny, Vec::new()).await,
        CommandOutcome::Accepted
    );
    let seen = until_ended(&mut s.events, &turn).await;
    assert!(
        !seen
            .iter()
            .any(|envelope| matches!(envelope.event, Event::ToolCall { .. })),
        "{seen:?}"
    );
    assert_eq!(s.model.requests().len(), 3);
}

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
