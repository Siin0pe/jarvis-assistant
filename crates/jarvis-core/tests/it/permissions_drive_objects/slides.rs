//! Google Slides through the same gate and title lookup as Drive (ADR-0238).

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

const TOOLS: &[&str] = &[
    "read_presentation",
    "read_slide_page",
    "replace_in_slides",
    "add_slide",
];
const CHANGES: &[&str] = &["replace_in_slides", "add_slide"];

fn slides(mode: LookupMode) -> DriveSession {
    DriveSession::new(TOOLS, mode, CHANGES).read_by("read_presentation", ObjectKind::Presentation)
}

#[tokio::test]
async fn an_unnamed_presentation_refuses_each_change_and_says_how_to_name_it() {
    for (tool, arguments) in [
        (
            "replace_in_slides",
            json!({ "presentationId": "p1", "find": "a", "replace": "b" }),
        ),
        (
            "add_slide",
            json!({ "presentationId": "p1", "title": "a", "text": "b" }),
        ),
    ] {
        let (gate, _reg, mut events, _saved) = wired_gate(
            permissions::settings(),
            slides(LookupMode::Unknown),
            "mcp:slides",
        )
        .await;
        let verdict = review_one(
            &gate,
            call("mcp:slides", "c1", tool, arguments),
            &CancellationToken::new(),
        )
        .await;
        let Verdict::Refuse { reason } = verdict else {
            panic!("{tool}: {verdict:?}");
        };
        assert!(reason.contains("the presentation"), "{reason}");
        assert!(
            reason.contains("a linked account that finds it by name"),
            "{reason}"
        );
        assert!(events.try_recv().is_err(), "no card published");
    }
}

#[tokio::test]
async fn a_slide_its_session_refuses_is_refused_even_when_set_to_always() {
    let session = slides(LookupMode::Named("Bilan".to_owned()))
        .refusing(|_| Some(CallRefusal::Always("nothing was done".to_owned())));
    let lookups = Arc::clone(&session.lookups);
    let (gate, _reg, mut events, _saved) = wired_gate(
        with_rules(vec![whole("add_slide", Decision::Allow)]),
        session,
        "mcp:slides",
    )
    .await;
    let verdict = review_one(
        &gate,
        call(
            "mcp:slides",
            "c1",
            "add_slide",
            json!({ "presentationId": "p1", "title": "a", "text": "c" }),
        ),
        &CancellationToken::new(),
    )
    .await;
    assert!(matches!(verdict, Verdict::Refuse { .. }), "{verdict:?}");
    assert_eq!(lookups.load(Ordering::SeqCst), 0);
    assert!(events.try_recv().is_err(), "no card published");
}

#[tokio::test]
async fn replacing_asks_even_when_set_to_always_on_a_card_that_names_the_presentation() {
    let (gate, _reg, mut events, _saved) = wired_gate(
        with_rules(vec![whole("replace_in_slides", Decision::Allow)]),
        slides(LookupMode::Named("Bilan".to_owned())),
        "mcp:slides",
    )
    .await;
    let gate_task = gate.clone();
    let tool_call = call(
        "mcp:slides",
        "c1",
        "replace_in_slides",
        json!({ "presentationId": "raw-id", "find": "2025", "replace": "2026" }),
    );
    let review =
        tokio::spawn(
            async move { review_one(&gate_task, tool_call, &CancellationToken::new()).await },
        );
    let plan = next_card(&mut events).await;
    assert_eq!(plan.calls[0].summary, "replace_in_slides « Bilan »");
    assert_eq!(plan.calls[0].value.as_deref(), Some("détail"));
    assert!(!plan.announcement.contains("raw-id"));
    decide(&gate, &plan, UserDecision::AllowOnce, Vec::new()).await;
    assert_eq!(review.await.unwrap(), Verdict::Allow);
}
