//! A mail written from a template: the model fills it with the templates
//! plugin, reads the filled mail, then sends it with the mail connection's
//! tool, which the gate reviews as a plan of its own.

#![expect(
    clippy::expect_used,
    reason = "test support code outside #[test] functions"
)]

#[path = "support/fakes.rs"]
mod fakes;

use fakes::{FakeGate, FakeTools, agent, calls, context, returns, run, says, status};
use jarvis_protocol::{ChatMessage, TurnStatus};
use serde_json::json;

/// What `mail_templates.fill` answers once every field has a value.
const FILLED: &str = "Template « Relance devis » filled; nothing is sent.\n\
Subject: Devis 42\nText:\nBonjour Paul,\nle devis 42 attend ta réponse.\n\n\
To send it, call the send tool of the user's mail connection (Gmail or Outlook) \
with exactly this subject and this text, to the recipient the user named; the user \
approves the mail on its card.";

/// The fill, then the send of what it gave, then the answer.
fn fill_then_send() -> std::sync::Arc<jarvis_protocol::mock::MockChatModel> {
    fakes::model(vec![
        calls(&[(
            "mail_templates.fill",
            r#"{"name":"relance devis","fields":{"prénom":"Paul","numéro":"42"}}"#,
        )]),
        calls(&[(
            "send_email",
            r#"{"to":"paul@example.com","subject":"Devis 42","body":"Bonjour Paul,\nle devis 42 attend ta réponse."}"#,
        )]),
        says(&["C'est envoyé à Paul."]),
    ])
}

/// The templates plugin and a Gmail connection, both fakes.
fn tools() -> std::sync::Arc<FakeTools> {
    FakeTools::new(&[
        (
            "jarvis.mail_templates",
            "mail_templates.fill",
            returns(FILLED),
        ),
        ("mcp:gmail", "send_email", returns("Message sent.")),
    ])
}

#[tokio::test]
async fn a_filled_template_is_sent_by_the_connection_after_its_own_review() {
    let model = fill_then_send();
    let tools = tools();
    let gate = FakeGate::allowing();
    let events = run(
        &agent(&model, &tools, &gate),
        context(
            "envoie la relance devis 42 à Paul, paul@example.com",
            vec![],
        ),
    )
    .await;

    assert_eq!(status(&events).0, TurnStatus::Done);
    assert_eq!(tools.called(), ["mail_templates.fill", "send_email"]);
    // The send is a plan of its own: the user sees the filled mail on its
    // card, never the fill and the send at once.
    assert_eq!(
        gate.plans(),
        [vec!["mail_templates.fill"], vec!["send_email"]]
    );
    // The model wrote the send from the fill's result, which it had read.
    let second = &model.requests()[1];
    assert!(
        second.messages.iter().any(|message| matches!(
            message,
            ChatMessage::Tool { text, .. } if text == FILLED
        )),
        "{:?}",
        second.messages
    );
    let sent = tools.calls.lock()[1].arguments.clone();
    assert_eq!(
        sent,
        json!({
            "to": "paul@example.com",
            "subject": "Devis 42",
            "body": "Bonjour Paul,\nle devis 42 attend ta réponse."
        })
    );
}

#[tokio::test]
async fn a_send_the_user_refuses_never_runs_and_the_fill_stays_harmless() {
    let model = fill_then_send();
    let tools = tools();
    let gate = std::sync::Arc::new(FakeGate {
        refuse: vec!["send_email".to_owned()],
        ..FakeGate::default()
    });
    let events = run(
        &agent(&model, &tools, &gate),
        context("envoie la relance devis 42 à Paul", vec![]),
    )
    .await;

    assert_eq!(status(&events).0, TurnStatus::Done);
    assert_eq!(tools.called(), ["mail_templates.fill"]);
}
