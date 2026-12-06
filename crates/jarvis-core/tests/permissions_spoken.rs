//! A spoken « oui » or « non » answers the real gate's card (JAR-114,
//! ADR-0010): only the card of the turn that waits on it, and the calls run
//! exactly as the card showed them.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "test support code outside #[test] functions"
)]

#[path = "support/fakes.rs"]
mod fakes;
#[path = "support/permissions.rs"]
mod support;

use std::sync::Arc;

use fakes::{calls, context, run, says, text_of};
use jarvis_core::Cards;
use jarvis_protocol::{TurnId, UserDecision, ValidationMode};
use support::{next_card, ran, setup};

/// Runs « supprime a.txt » until its card opens, answers it by voice with
/// `decision`, and returns what ran.
async fn answered(decision: UserDecision) -> (Vec<String>, support::Setup) {
    let mut s = setup(
        vec![
            calls(&[("files.delete", r#"{"path":"/link/a.txt"}"#)]),
            says(&["fait"]),
        ],
        ValidationMode::Sensitive,
    )
    .await;
    let request = context("supprime a.txt", vec![]);
    let turn_id = request.turn.id.clone();
    let turn = tokio::spawn({
        let engine = Arc::clone(&s.engine);
        async move { run(&engine, request).await }
    });
    next_card(&mut s.events).await;
    // Another turn's « oui » answers nothing.
    assert!(
        !s.gate
            .decide_open(&TurnId::new("t0"), UserDecision::AllowOnce)
    );
    assert!(s.gate.decide_open(&turn_id, decision));
    turn.await.unwrap();
    // The card is closed: a second answer finds none.
    assert!(!s.gate.decide_open(&turn_id, decision));
    (ran(&s.tools), s)
}

#[tokio::test]
async fn oui_runs_the_calls_the_card_showed() {
    let (ran, _s) = answered(UserDecision::AllowOnce).await;
    // What was validated is what ran: the canonical path.
    assert_eq!(ran, ["/real/a.txt"]);
}

#[tokio::test]
async fn non_runs_nothing() {
    let (ran, s) = answered(UserDecision::Deny).await;
    assert_eq!(ran, Vec::<String>::new());
    let result = text_of(s.model.requests()[1].messages.last().unwrap());
    assert!(result.contains("the user refused"), "{result}");
}
