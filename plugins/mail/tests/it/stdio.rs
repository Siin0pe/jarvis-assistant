//! The mail server as the core starts it: a real child process over stdio.
//! Without an account its tools say what to set.

#![expect(clippy::expect_used, reason = "test support outside #[test] functions")]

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
const PLUGIN: &str = "jarvis.mail";

async fn start(settings: &[(&str, &str)]) -> Box<dyn McpSession> {
    let (sender, _notices) = mpsc::channel(8);
    let env = settings
        .iter()
        .map(|(key, value)| ((*key).to_owned(), (*value).to_owned()))
        .collect();
    let server = McpServerSpec {
        name: "mail".to_owned(),
        prepare_cards: false,
        home_read: None,
        command: env!("CARGO_BIN_EXE_jarvis-mail").to_owned(),
        args: Vec::new(),
        env,
        accounts: None,
    };
    timeout(
        WAIT,
        StdioLauncher.start(&PluginId::new(PLUGIN), &server, sender),
    )
    .await
    .expect("the start took too long")
    .expect("the mail server starts")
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
            &TurnId::new("t-29"),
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

#[tokio::test]
async fn without_an_account_every_tool_says_what_to_set() {
    let session = start(&[]).await;
    let names: Vec<&str> = session.tools().iter().map(|t| t.name.as_str()).collect();
    assert_eq!(names, ["mail.list", "mail.thread", "mail.send"]);

    for (tool, arguments) in [
        ("mail.list", json!({})),
        ("mail.thread", json!({ "uid": 1 })),
        (
            "mail.send",
            json!({
                "to": [{ "email": "paul@example.org" }],
                "subject": "Devis",
                "body": "Bonjour"
            }),
        ),
    ] {
        let (outcome, text) = call(session.as_ref(), tool, arguments).await;
        assert_eq!(outcome, ToolOutcome::Failed);
        assert!(text.contains("no mail account is set"), "{tool}: {text}");
    }
    session.stop().await;
}

#[tokio::test]
async fn an_unusable_setting_is_named_and_the_password_is_never_echoed() {
    let session = start(&[
        ("JARVIS_SETTING_ADDRESS", "ana@free.fr"),
        ("JARVIS_SETTING_PORT", "99999"),
        ("JARVIS_SETTING_PASSWORD", "marker-29-secret"),
    ])
    .await;
    let (outcome, text) = call(session.as_ref(), "mail.list", json!({})).await;
    assert_eq!(outcome, ToolOutcome::Failed);
    assert!(text.contains("the setting port is not usable"), "{text}");
    assert!(!text.contains("marker-29-secret"), "{text}");
    session.stop().await;
}
