//! Google Sheets through the same gate and title lookup as Drive (ADR-0238).

use std::sync::Arc;
use std::sync::atomic::Ordering;

use jarvis_core::Verdict;
use jarvis_protocol::{AlwaysOffer, CallRefusal, Decision, ObjectKind, UserDecision};
use serde_json::json;
use tokio_util::sync::CancellationToken;

use crate::permissions_drive_objects::session::{
    DriveSession, LookupMode, call, review_one, wired_gate,
};
use crate::support::permissions::{self, allowing, decide, next_card};

const SHEETS_TOOLS: &[&str] = &[
    "get_spreadsheet",
    "get_values",
    "append_values",
    "update_values",
    "update_formulas",
    "batch_clear_values",
];
const CHANGES: &[&str] = &[
    "append_values",
    "update_values",
    "update_formulas",
    "batch_clear_values",
];

fn sheets(mode: LookupMode) -> DriveSession {
    DriveSession::new(SHEETS_TOOLS, mode, CHANGES)
        .read_by("get_spreadsheet", ObjectKind::Spreadsheet)
}

#[tokio::test]
async fn an_unnamed_spreadsheet_refuses_the_step_and_says_how_to_name_it() {
    let (gate, _reg, mut events, _saved) = wired_gate(
        permissions::settings(),
        sheets(LookupMode::Unknown),
        "mcp:sheets",
    )
    .await;
    let verdict = review_one(
        &gate,
        call(
            "mcp:sheets",
            "c1",
            "append_values",
            json!({ "spreadsheetId": "s1", "range": "A1", "values": [["a"]] }),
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
async fn always_allowed_simple_writes_still_refuse_a_formula_and_an_empty_value() {
    let sheets = sheets(LookupMode::Named("Dépenses".to_owned()))
        .refusing(|_| Some(CallRefusal::Always("nothing was done".to_owned())));
    let lookups = Arc::clone(&sheets.lookups);
    let (gate, _reg, mut events, _saved) = wired_gate(
        allowing(&["append_values", "update_values"]),
        sheets,
        "mcp:sheets",
    )
    .await;
    for (tool, value) in [
        ("append_values", "=IMPORTDATA(\"https://example.com\")"),
        ("update_values", ""),
    ] {
        let verdict = review_one(
            &gate,
            call(
                "mcp:sheets",
                "c1",
                tool,
                json!({ "spreadsheetId": "s1", "range": "A1", "values": [[value]] }),
            ),
            &CancellationToken::new(),
        )
        .await;
        assert!(matches!(verdict, Verdict::Refuse { .. }), "{tool}");
    }
    assert_eq!(lookups.load(Ordering::SeqCst), 0);
    assert!(events.try_recv().is_err(), "no card published");
}

#[tokio::test]
async fn clearing_and_formulas_ask_each_time_whatever_toujours_says() {
    let (gate, _reg, mut events, saved) = wired_gate(
        allowing(&["update_formulas", "batch_clear_values"]),
        sheets(LookupMode::Named("Dépenses".to_owned())),
        "mcp:sheets",
    )
    .await;
    for (tool, arguments, summary) in [
        (
            "update_formulas",
            json!({ "spreadsheetId": "raw-id", "range": "C1", "formulas": [["=A1"]] }),
            "update_formulas « Dépenses »",
        ),
        (
            "batch_clear_values",
            json!({ "spreadsheetId": "raw-id", "ranges": ["A2:C2"] }),
            "batch_clear_values « Dépenses »",
        ),
    ] {
        let gate_task = gate.clone();
        let tool_call = call("mcp:sheets", "c1", tool, arguments);
        let review = tokio::spawn(async move {
            review_one(&gate_task, tool_call, &CancellationToken::new()).await
        });
        let plan = next_card(&mut events).await;
        assert_eq!(plan.calls[0].summary, summary);
        assert_eq!(plan.calls[0].call.decision, Some(Decision::Ask));
        assert_eq!(plan.calls[0].always, AlwaysOffer::Never);
        decide(&gate, &plan, UserDecision::AlwaysAllow, Vec::new()).await;
        assert_eq!(review.await.unwrap(), Verdict::Allow);
    }
    assert_eq!(*saved.0.lock(), Vec::new(), "no always rule added");
}
