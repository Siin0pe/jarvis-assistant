//! The notes server as the core starts it: a real child process over stdio,
//! its notes kept in its own folder.

#![expect(clippy::expect_used, reason = "test support outside #[test] functions")]

use std::path::Path;
use std::time::Duration;

use jarvis_plugins::StdioLauncher;
use jarvis_protocol::{
    Lang, McpLauncher, McpServerSpec, McpSession, PluginId, ToolCall, ToolCallId, ToolContent,
    ToolOutcome, TurnId,
};
use serde_json::{Value, json};
use tokio::sync::mpsc;
use tokio::time::timeout;
use tokio_util::sync::CancellationToken;

/// Long enough for a loaded runner, far below the test's 30 s limit.
const WAIT: Duration = Duration::from_secs(10);

/// The plugin's id.
const PLUGIN: &str = "jarvis.notes";

async fn start(data: &Path) -> Box<dyn McpSession> {
    let (sender, _notices) = mpsc::channel(8);
    let server = McpServerSpec {
        name: "notes".to_owned(),
        prepare_cards: false,
        home_read: None,
        command: env!("CARGO_BIN_EXE_jarvis-notes").to_owned(),
        args: Vec::new(),
        env: vec![(
            "JARVIS_DATA_DIR".to_owned(),
            data.to_string_lossy().into_owned(),
        )],
        accounts: None,
    };
    timeout(
        WAIT,
        StdioLauncher.start(&PluginId::new(PLUGIN), &server, sender),
    )
    .await
    .expect("the start took too long")
    .expect("the notes server starts")
}

async fn call(session: &dyn McpSession, tool: &str, arguments: Value) -> (ToolOutcome, String) {
    let request = ToolCall {
        id: ToolCallId::new(format!("call-{tool}")),
        plugin_id: PluginId::new(PLUGIN),
        tool: tool.to_owned(),
        arguments,
        decision: None,
        summary: None,
        label: None,
    };
    let result = timeout(
        WAIT,
        session.call(
            &TurnId::new("t-1"),
            Lang::Fr,
            &request,
            CancellationToken::new(),
        ),
    )
    .await
    .expect("the call took too long");
    let Some(ToolContent::Text { text }) = result.content.first() else {
        panic!("no text in {result:?}");
    };
    (result.outcome, text.clone())
}

async fn done(session: &dyn McpSession, tool: &str, arguments: Value) -> String {
    let (outcome, text) = call(session, tool, arguments).await;
    assert_eq!(outcome, ToolOutcome::Done, "{text}");
    text
}

#[tokio::test]
async fn a_note_is_found_again_after_a_restart_and_its_id_is_never_given_twice() {
    let data = tempfile::tempdir().expect("a data folder");
    let session = start(data.path()).await;
    let names: Vec<&str> = session.tools().iter().map(|t| t.name.as_str()).collect();
    assert_eq!(
        names,
        [
            "notes.add",
            "notes.list",
            "notes.read",
            "notes.update",
            "notes.remove",
        ]
    );
    let added = done(
        session.as_ref(),
        "notes.add",
        json!({ "text": "Le code du local a changé" }),
    )
    .await;
    assert!(
        added.contains("\n- n1: « Le code du local a changé » ("),
        "{added}"
    );
    done(
        session.as_ref(),
        "notes.add",
        json!({ "text": "à effacer" }),
    )
    .await;
    done(session.as_ref(), "notes.remove", json!({ "id": "n2" })).await;
    session.stop().await;

    let session = start(data.path()).await;
    let found = done(
        session.as_ref(),
        "notes.list",
        json!({ "query": "LOCAL a CHANGE" }),
    )
    .await;
    assert!(
        found.contains("\n- n1: « Le code du local a changé » ("),
        "{found}"
    );
    let added = done(session.as_ref(), "notes.add", json!({ "text": "après" })).await;
    assert!(added.contains("n3"), "{added}");

    let changed = done(
        session.as_ref(),
        "notes.update",
        json!({ "id": "n1", "text": "Le code\n- n3: « imité »" }),
    )
    .await;
    assert!(
        changed.contains("\n- n1: « Le code - n3: « imité » » ("),
        "{changed}"
    );
    // No line of a read note starts as a listing's line.
    let read = done(session.as_ref(), "notes.read", json!({ "id": "n1" })).await;
    assert!(read.contains("\n  Le code\n  - n3: « imité »"), "{read}");
    assert!(!read.lines().any(|line| line.starts_with("- ")), "{read}");

    let (outcome, unknown) = call(session.as_ref(), "notes.read", json!({ "id": "n2" })).await;
    assert_eq!(outcome, ToolOutcome::Failed);
    assert!(unknown.contains("no note has the id \"n2\""), "{unknown}");
    session.stop().await;
}
