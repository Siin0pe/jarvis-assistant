//! Google Docs through the same gate and title lookup as Drive (ADR-0238).

use std::sync::Arc;
use std::sync::atomic::Ordering;

use jarvis_core::Verdict;
use jarvis_protocol::{CallRefusal, Decision, ObjectKind, UserDecision};
use serde_json::json;
use tokio_util::sync::CancellationToken;

use crate::permissions_drive_objects::session::{
    DriveSession, LookupMode, call, review_one, wired_gate,
};
use crate::support::permissions::{self, decide, next_card, whole, with_rules};

const DOCS_TOOLS: &[&str] = &["read_doc", "append_to_doc", "replace_in_doc"];
const CHANGES: &[&str] = &["append_to_doc", "replace_in_doc"];

fn docs(mode: LookupMode) -> DriveSession {
    DriveSession::new(DOCS_TOOLS, mode, CHANGES).read_by("read_doc", ObjectKind::Document)
}

#[tokio::test]
async fn an_unnamed_document_refuses_the_step_and_says_how_to_name_it() {
    let (gate, _reg, mut events, _saved) = wired_gate(
        permissions::settings(),
        docs(LookupMode::Unknown),
        "mcp:docs",
    )
    .await;
    let verdict = review_one(
        &gate,
        call(
            "mcp:docs",
            "c1",
            "append_to_doc",
            json!({ "documentId": "d1", "text": "Suite" }),
        ),
        &CancellationToken::new(),
    )
    .await;
    let Verdict::Refuse { reason } = verdict else {
        panic!("{verdict:?}");
    };
    assert!(
        reason.contains("a linked account that finds it by name"),
        "{reason}"
    );
    assert!(events.try_recv().is_err(), "no card published");
}

#[tokio::test]
async fn read_doc_set_to_never_makes_no_lookup_call_and_refuses_the_step() {
    let session = docs(LookupMode::Named("Compte rendu".to_owned()));
    let lookups = Arc::clone(&session.lookups);
    let (gate, _reg, mut events, _saved) = wired_gate(
        with_rules(vec![whole("read_doc", Decision::Deny)]),
        session,
        "mcp:docs",
    )
    .await;
    let verdict = review_one(
        &gate,
        call(
            "mcp:docs",
            "c1",
            "replace_in_doc",
            json!({ "documentId": "d1", "find": "a", "replace": "b" }),
        ),
        &CancellationToken::new(),
    )
    .await;
    assert!(matches!(verdict, Verdict::Refuse { .. }));
    assert_eq!(lookups.load(Ordering::SeqCst), 0);
    assert!(events.try_recv().is_err(), "no card published");
}

#[tokio::test]
async fn a_docs_change_set_to_always_is_still_refused_when_its_session_refuses_it() {
    let session = docs(LookupMode::Named("Compte rendu".to_owned()))
        .refusing(|_| Some(CallRefusal::Always("nothing was done".to_owned())));
    let lookups = Arc::clone(&session.lookups);
    let (gate, _reg, mut events, _saved) = wired_gate(
        with_rules(vec![whole("append_to_doc", Decision::Allow)]),
        session,
        "mcp:docs",
    )
    .await;
    let verdict = review_one(
        &gate,
        call(
            "mcp:docs",
            "c1",
            "append_to_doc",
            json!({ "documentId": "d1", "text": "Suite" }),
        ),
        &CancellationToken::new(),
    )
    .await;
    assert!(matches!(verdict, Verdict::Refuse { .. }), "{verdict:?}");
    assert_eq!(lookups.load(Ordering::SeqCst), 0);
    assert!(events.try_recv().is_err(), "no card published");
}

#[tokio::test]
async fn replacing_in_a_document_asks_even_when_set_to_always() {
    let session = docs(LookupMode::Named("Compte rendu".to_owned()));
    let (gate, _reg, mut events, _saved) = wired_gate(
        with_rules(vec![whole("replace_in_doc", Decision::Allow)]),
        session,
        "mcp:docs",
    )
    .await;
    let gate_task = gate.clone();
    let tool_call = call(
        "mcp:docs",
        "c1",
        "replace_in_doc",
        json!({ "documentId": "d1", "find": "a", "replace": "" }),
    );
    let review =
        tokio::spawn(
            async move { review_one(&gate_task, tool_call, &CancellationToken::new()).await },
        );
    let plan = next_card(&mut events).await;
    decide(&gate, &plan, UserDecision::AllowOnce, Vec::new()).await;
    assert_eq!(review.await.unwrap(), Verdict::Allow);
}
