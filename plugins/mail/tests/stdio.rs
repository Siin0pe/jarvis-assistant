//! The mail server as the core starts it: a real child process over stdio.
//! Without an account its mailbox tools say what to set, and its rules are
//! kept in its own folder.

#![expect(clippy::expect_used, reason = "test support outside #[test] functions")]

use std::time::Duration;

use jarvis_plugins::StdioLauncher;
use jarvis_protocol::{
    McpLauncher, McpServerSpec, McpSession, PluginId, ToolCall, ToolCallId, ToolContent,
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

async fn start(data: &std::path::Path, settings: &[(&str, &str)]) -> Box<dyn McpSession> {
    let (sender, _notices) = mpsc::channel(8);
    let mut env = vec![(
        "JARVIS_DATA_DIR".to_owned(),
        data.to_string_lossy().into_owned(),
    )];
    env.extend(
        settings
            .iter()
            .map(|(key, value)| ((*key).to_owned(), (*value).to_owned())),
    );
    let server = McpServerSpec {
        name: "mail".to_owned(),
        command: env!("CARGO_BIN_EXE_jarvis-mail").to_owned(),
        args: Vec::new(),
        env,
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
        session.call(&TurnId::new("t-29"), &request, CancellationToken::new()),
    )
    .await
    .expect("the call took too long");
    let Some(ToolContent::Text { text }) = result.content.first() else {
        panic!("no text in {result:?}");
    };
    (result.outcome, text.clone())
}

#[tokio::test]
async fn without_an_account_the_tools_say_what_to_set_and_rules_are_kept() {
    let data = tempfile::tempdir().expect("a data folder");
    let session = start(data.path(), &[]).await;
    let names: Vec<&str> = session.tools().iter().map(|t| t.name.as_str()).collect();
    assert_eq!(
        names,
        [
            "mail.folders",
            "mail.list",
            "mail.thread",
            "mail.rules",
            "mail.rule_add",
            "mail.rule_remove",
            "mail.sort",
            "mail.undo",
            "mail.templates",
            "mail.template_add",
            "mail.template_remove",
            "mail.draft",
            "mail.send",
        ]
    );

    let (outcome, text) = call(session.as_ref(), "mail.list", json!({})).await;
    assert_eq!(outcome, ToolOutcome::Failed);
    assert!(text.contains("no mail account is set"), "{text}");

    let (outcome, text) = call(
        session.as_ref(),
        "mail.rule_add",
        json!({ "text": "Les factures d'EDF vont dans Factures" }),
    )
    .await;
    assert_eq!(outcome, ToolOutcome::Done, "{text}");
    let (_, rules) = call(session.as_ref(), "mail.rules", json!({})).await;
    assert!(
        rules.contains("Les factures d'EDF vont dans Factures"),
        "{rules}"
    );
    let file = data
        .path()
        .join("plugin-data")
        .join(PLUGIN)
        .join("mail.json");
    let stored = std::fs::read_to_string(&file).expect("the plugin's file");
    assert!(stored.contains("Les factures d'EDF"), "{stored}");
    session.stop().await;
}

#[tokio::test]
async fn an_unusable_setting_is_named_and_the_password_is_never_echoed() {
    let data = tempfile::tempdir().expect("a data folder");
    let session = start(
        data.path(),
        &[
            ("JARVIS_SETTING_HOST", "imap.example"),
            ("JARVIS_SETTING_PORT", "99999"),
            ("JARVIS_SETTING_USERNAME", "ana"),
            ("JARVIS_SETTING_PASSWORD", "marker-29-secret"),
        ],
    )
    .await;
    let (outcome, text) = call(session.as_ref(), "mail.folders", json!({})).await;
    assert_eq!(outcome, ToolOutcome::Failed);
    assert!(text.contains("the setting port is not usable"), "{text}");
    assert!(!text.contains("marker-29-secret"), "{text}");
    session.stop().await;
}
