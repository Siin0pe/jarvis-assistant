//! The mail templates server as the core starts it: a real child process
//! over stdio, its templates kept in its own folder.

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
const PLUGIN: &str = "jarvis.mail_templates";

async fn start(data: &Path) -> Box<dyn McpSession> {
    let (sender, _notices) = mpsc::channel(8);
    let server = McpServerSpec {
        name: "mail_templates".to_owned(),
        prepare_cards: false,
        home_read: None,
        command: env!("CARGO_BIN_EXE_jarvis-mail-templates").to_owned(),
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
    .expect("the templates server starts")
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

#[tokio::test]
async fn a_template_is_kept_listed_filled_and_its_missing_fields_named() {
    let data = tempfile::tempdir().expect("a data folder");
    let session = start(data.path()).await;
    let names: Vec<&str> = session.tools().iter().map(|t| t.name.as_str()).collect();
    assert_eq!(
        names,
        [
            "mail_templates.list",
            "mail_templates.add",
            "mail_templates.update",
            "mail_templates.remove",
            "mail_templates.fill",
        ]
    );

    let (outcome, text) = call(
        session.as_ref(),
        "mail_templates.add",
        json!({
            "name": "Relance devis",
            "subject": "Devis {numéro}",
            "body": "Bonjour {prénom},\nle devis {numéro} attend ta réponse."
        }),
    )
    .await;
    assert_eq!(outcome, ToolOutcome::Done, "{text}");
    assert!(text.contains("the fields numéro, prénom"), "{text}");

    let (_, listed) = call(session.as_ref(), "mail_templates.list", json!({})).await;
    assert!(
        listed.contains("« Relance devis » · fields: numéro, prénom"),
        "{listed}"
    );

    // A field without a value: the result names it.
    let (outcome, missing) = call(
        session.as_ref(),
        "mail_templates.fill",
        json!({ "name": "relance devis", "fields": { "prénom": "Paul" } }),
    )
    .await;
    assert_eq!(outcome, ToolOutcome::Done, "{missing}");
    assert_eq!(
        serde_json::from_str::<Value>(&missing).expect("fields"),
        json!({ "template": "Relance devis", "sent": false, "missing": ["numéro"] })
    );

    let (outcome, filled) = call(
        session.as_ref(),
        "mail_templates.fill",
        json!({ "name": "Relance devis", "fields": { "prénom": "Paul", "numéro": "42" } }),
    )
    .await;
    assert_eq!(outcome, ToolOutcome::Done, "{filled}");
    assert_eq!(
        serde_json::from_str::<Value>(&filled).expect("fields"),
        json!({
            "template": "Relance devis",
            "sent": false,
            "subject": "Devis 42",
            "body": "Bonjour Paul,\nle devis 42 attend ta réponse.",
        })
    );
    assert!(
        filled.contains("send tool of the user's mail (mail.send"),
        "{filled}"
    );

    let (outcome, unknown) = call(
        session.as_ref(),
        "mail_templates.fill",
        json!({ "name": "Facture" }),
    )
    .await;
    assert_eq!(outcome, ToolOutcome::Failed);
    assert!(
        unknown.contains("the templates: Relance devis"),
        "{unknown}"
    );

    let file = data
        .path()
        .join("plugin-data")
        .join(PLUGIN)
        .join("mail-templates.json");
    let stored = std::fs::read_to_string(&file).expect("the plugin's file");
    assert!(stored.contains("Relance devis"), "{stored}");
    session.stop().await;

    // A new start reads the templates back, and a removal is kept.
    let session = start(data.path()).await;
    let (outcome, text) = call(
        session.as_ref(),
        "mail_templates.remove",
        json!({ "name": "Relance devis" }),
    )
    .await;
    assert_eq!(outcome, ToolOutcome::Done, "{text}");
    let (_, listed) = call(session.as_ref(), "mail_templates.list", json!({})).await;
    assert_eq!(listed, "The user has no mail template.");
    session.stop().await;
}

#[tokio::test]
async fn a_template_is_changed_in_its_place_and_renamed() {
    let data = tempfile::tempdir().expect("a data folder");
    let session = start(data.path()).await;
    for name in ["Relance devis", "Merci"] {
        let (outcome, text) = call(
            session.as_ref(),
            "mail_templates.add",
            json!({ "name": name, "subject": "Devis {numéro}", "body": "Bonjour {prénom}" }),
        )
        .await;
        assert_eq!(outcome, ToolOutcome::Done, "{text}");
    }

    // A change keeps the template's place, under its new name.
    let (outcome, text) = call(
        session.as_ref(),
        "mail_templates.update",
        json!({
            "name": "relance devis",
            "newName": "Relance",
            "subject": "Devis {numéro}",
            "body": "Bonjour {prénom}, et merci."
        }),
    )
    .await;
    assert_eq!(outcome, ToolOutcome::Done, "{text}");
    let (_, listed) = call(session.as_ref(), "mail_templates.list", json!({})).await;
    assert!(
        listed.contains("« Relance » · fields: numéro, prénom\n  Subject: Devis {numéro}\n  Text: Bonjour {prénom}, et merci."),
        "{listed}"
    );

    assert!(
        listed.find("« Relance »") < listed.find("« Merci »"),
        "{listed}"
    );

    // Another template's name is refused.
    let (outcome, taken) = call(
        session.as_ref(),
        "mail_templates.update",
        json!({ "name": "Merci", "newName": "relance", "body": "Merci" }),
    )
    .await;
    assert_eq!(outcome, ToolOutcome::Failed);
    assert!(taken.contains("already named"), "{taken}");
    session.stop().await;
}
