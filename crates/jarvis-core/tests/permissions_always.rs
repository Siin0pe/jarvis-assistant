//! « Toujours » only where the card offers it (JAR-147, ADR-0030): after
//! text from outside the card offers none, and « always » sent anyway
//! counts once, as the published decision says.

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
use std::time::Duration;

use fakes::{calls, context, run, says};
use jarvis_protocol::{AlwaysOffer, Event, UserDecision, ValidationMode};
use support::{decide, ran, setup};

#[tokio::test]
async fn always_on_a_card_that_does_not_offer_it_counts_once() {
    let mut s = setup(
        vec![
            calls(&[("files.read", r#"{"path":"/real/notes.txt"}"#)]),
            calls(&[("files.delete", r#"{"path":"/real/a.txt"}"#)]),
            says(&["fait"]),
        ],
        ValidationMode::Sensitive,
    )
    .await;
    let turn = tokio::spawn({
        let engine = Arc::clone(&s.engine);
        async move { run(&engine, context("range mes notes", vec![])).await }
    });
    let request = tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            if let Event::PermissionRequest { request } = s.events.recv().await.unwrap().event {
                return request;
            }
        }
    })
    .await
    .expect("no card");
    assert_eq!(request.plan.untrusted_sources, ["files.read"]);
    assert_eq!(request.always, AlwaysOffer::Never);

    decide(
        &s.gate,
        &request.plan,
        UserDecision::AlwaysAllow,
        Vec::new(),
    )
    .await;
    let decided = tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            if let Event::PermissionDecision { decision, .. } = s.events.recv().await.unwrap().event
            {
                return decision;
            }
        }
    })
    .await
    .expect("no decision");
    turn.await.unwrap();

    assert_eq!(decided, UserDecision::AllowOnce);
    assert_eq!(ran(&s.tools), ["/real/notes.txt", "/real/a.txt"]);
    // No rule recorded: the next deletion is asked again.
    assert!(s.saved.0.lock().is_empty());
}
