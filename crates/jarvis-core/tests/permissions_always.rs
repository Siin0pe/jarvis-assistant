//! « Toujours »: set on a tool, it runs with no card; on a card, it sets the
//! tool to « Toujours » (ADR-0084), only where the card offers it: after
//! text from outside the card offers none, and « always » sent anyway
//! counts once, as the published decision says (ADR-0030).

#![expect(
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
use jarvis_protocol::{AlwaysOffer, Decision, Event, UserDecision};
use support::{allowing, decide, next_card, ran, settings, setup, setup_with, whole};

#[tokio::test]
async fn always_on_a_card_that_does_not_offer_it_counts_once() {
    let mut s = setup(
        vec![
            calls(&[("files.read", r#"{"path":"/real/notes.txt"}"#)]),
            calls(&[("files.delete", r#"{"path":"/real/a.txt"}"#)]),
            says(&["fait"]),
        ],
        settings(),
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
    assert_eq!(request.plan.untrusted_sources, ["Lire un fichier"]);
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

#[tokio::test]
async fn a_confirmed_tool_set_to_always_runs_with_no_card() {
    // « Toujours » on a tool that asks by default, read from
    // `permissions.toml` before the plugins: the user's choice holds.
    let s = setup_with(
        vec![
            calls(&[("files.delete", r#"{"path":"/real/a.txt"}"#)]),
            says(&["c'est fait"]),
        ],
        allowing(&["files.delete"]),
    )
    .await;
    tokio::time::timeout(
        Duration::from_secs(5),
        run(&s.engine, context("supprime a.txt", vec![])),
    )
    .await
    .expect("no card waits");
    assert_eq!(ran(&s.tools), ["/real/a.txt"]);
}

#[tokio::test]
async fn always_on_a_card_sets_the_tool_to_always() {
    let mut s = setup(
        vec![
            calls(&[("files.delete", r#"{"path":"/real/a.txt"}"#)]),
            says(&["c'est fait"]),
            calls(&[("files.delete", r#"{"path":"/real/b.txt"}"#)]),
            says(&["c'est fait"]),
        ],
        settings(),
    )
    .await;
    let turn = tokio::spawn({
        let engine = Arc::clone(&s.engine);
        async move { run(&engine, context("supprime a.txt", vec![])).await }
    });
    let plan = next_card(&mut s.events).await;
    assert_eq!(plan.calls[0].always, AlwaysOffer::Tool);
    decide(&s.gate, &plan, UserDecision::AlwaysAllow, Vec::new()).await;
    turn.await.unwrap();
    assert_eq!(
        s.saved.0.lock().last().map(|saved| saved.rules.clone()),
        Some(vec![whole("files.delete", Decision::Allow)])
    );
    // Another file: no card.
    tokio::time::timeout(
        Duration::from_secs(5),
        run(&s.engine, context("supprime b.txt", vec![])),
    )
    .await
    .expect("no card waits");
    assert_eq!(ran(&s.tools), ["/real/a.txt", "/real/b.txt"]);
}

#[tokio::test]
async fn always_on_two_calls_of_one_tool_records_one_rule() {
    let mut s = setup(
        vec![
            calls(&[
                ("files.delete", r#"{"path":"/real/a.txt"}"#),
                ("files.delete", r#"{"path":"/real/b.txt"}"#),
            ]),
            says(&["c'est fait"]),
        ],
        settings(),
    )
    .await;
    let turn = tokio::spawn({
        let engine = Arc::clone(&s.engine);
        async move { run(&engine, context("supprime a.txt et b.txt", vec![])).await }
    });
    let plan = next_card(&mut s.events).await;
    decide(&s.gate, &plan, UserDecision::AlwaysAllow, Vec::new()).await;
    turn.await.unwrap();
    assert_eq!(
        s.saved.0.lock().last().map(|saved| saved.rules.clone()),
        Some(vec![whole("files.delete", Decision::Allow)])
    );
}
