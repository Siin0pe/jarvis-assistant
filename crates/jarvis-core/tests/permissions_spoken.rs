//! A spoken « oui » or « non » answers the real gate's card (JAR-114,
//! ADR-0010): only the card of the turn that waits on it, and the calls run
//! exactly as the card showed them; a « oui » to a card that names
//! untrusted sources is taken on screen only (ADR-0030).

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
use jarvis_core::{Cards, SpokenAnswer};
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
    assert_eq!(
        s.gate
            .decide_open(&TurnId::new("t0"), UserDecision::AllowOnce),
        SpokenAnswer::NoCard
    );
    assert_eq!(
        s.gate.decide_open(&turn_id, decision),
        SpokenAnswer::Decided
    );
    turn.await.unwrap();
    // The card is closed: a second answer finds none.
    assert_eq!(s.gate.decide_open(&turn_id, decision), SpokenAnswer::NoCard);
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

#[tokio::test]
async fn oui_to_a_card_naming_untrusted_sources_is_taken_on_screen_only() {
    // The model reads a file (text from outside), then asks to delete
    // another: the card names the read (ADR-0030), which only the screen
    // shows.
    let mut s = setup(
        vec![
            calls(&[("files.read", r#"{"path":"/real/notes.txt"}"#)]),
            calls(&[("files.delete", r#"{"path":"/real/a.txt"}"#)]),
            says(&["d'accord"]),
        ],
        ValidationMode::Sensitive,
    )
    .await;
    let request = context("range mes notes", vec![]);
    let turn_id = request.turn.id.clone();
    let turn = tokio::spawn({
        let engine = Arc::clone(&s.engine);
        async move { run(&engine, request).await }
    });
    let plan = next_card(&mut s.events).await;
    assert_eq!(plan.untrusted_sources, ["files.read"]);
    assert_eq!(
        s.gate.decide_open(&turn_id, UserDecision::AllowOnce),
        SpokenAnswer::OnScreenOnly
    );
    // Still open: « non » is taken by voice.
    assert_eq!(
        s.gate.decide_open(&turn_id, UserDecision::Deny),
        SpokenAnswer::Decided
    );
    turn.await.unwrap();
    assert_eq!(ran(&s.tools), ["/real/notes.txt"]);
}

#[tokio::test]
async fn an_open_card_is_pending_until_answered() {
    // A HUD that reloads reads the open cards in `status`.
    let mut s = setup(
        vec![
            calls(&[("files.delete", r#"{"path":"/link/a.txt"}"#)]),
            says(&["fait"]),
        ],
        ValidationMode::Sensitive,
    )
    .await;
    assert!(s.gate.pending().is_empty());
    let request = context("supprime a.txt", vec![]);
    let turn_id = request.turn.id.clone();
    let turn = tokio::spawn({
        let engine = Arc::clone(&s.engine);
        async move { run(&engine, request).await }
    });
    let plan = next_card(&mut s.events).await;
    let pending = s.gate.pending();
    assert_eq!(pending.len(), 1);
    assert_eq!(pending[0].plan, plan);
    s.gate.decide_open(&turn_id, UserDecision::AllowOnce);
    turn.await.unwrap();
    assert!(s.gate.pending().is_empty());
}
