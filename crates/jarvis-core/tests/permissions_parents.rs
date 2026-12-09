//! A change to a folder that holds a guarded one (JAR-198, ADR-0054,
//! JAR-242): deleting the parent of a protected folder takes it along, so
//! the call is asked like the protected folder itself; the parent of
//! Jarvis's data folder is refused with no question. The unit tests of
//! `Folders::place` pass the flag directly; these go through the gate.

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

use fakes::{calls, context, run, says, text_of};
use jarvis_protocol::{CommandOutcome, PermissionReason, UserDecision, ValidationMode};
use support::{decide, next_card, ran, setup};

#[tokio::test]
async fn a_write_to_the_parent_of_a_protected_folder_is_asked() {
    // The protected folder is /real/secret: deleting /real deletes it too
    // (ADR-0054). In `off` mode, a write judged as a read would run with no
    // card.
    let mut s = setup(
        vec![
            calls(&[("files.delete", r#"{"path":"/real"}"#)]),
            says(&["d'accord"]),
        ],
        ValidationMode::Off,
    )
    .await;
    let turn = tokio::spawn({
        let engine = Arc::clone(&s.engine);
        async move { run(&engine, context("supprime tout", vec![])).await }
    });
    let plan = next_card(&mut s.events).await;
    assert_eq!(
        plan.calls[0].reason,
        Some(PermissionReason::ProtectedFolder),
        "{plan:?}"
    );
    assert!(plan.calls[0].needs_validation, "{plan:?}");
    assert_eq!(
        decide(&s.gate, &plan, UserDecision::Deny, Vec::new()).await,
        CommandOutcome::Accepted
    );
    turn.await.unwrap();
    assert_eq!(ran(&s.tools), Vec::<String>::new());
}

#[tokio::test]
async fn a_write_to_the_parent_of_the_data_folder_is_refused() {
    // The data folder is /data/jarvis: deleting /data would take it along,
    // whatever the mode, with no question.
    let s = setup(
        vec![
            calls(&[("files.delete", r#"{"path":"/data"}"#)]),
            says(&["ok"]),
        ],
        ValidationMode::Off,
    )
    .await;
    tokio::time::timeout(
        Duration::from_secs(5),
        run(&s.engine, context("supprime data", vec![])),
    )
    .await
    .expect("refused at once, no card waits");
    assert_eq!(ran(&s.tools), Vec::<String>::new());
    let result = text_of(s.model.requests()[1].messages.last().unwrap());
    assert!(result.contains("holds Jarvis's data folder"), "{result}");
}
