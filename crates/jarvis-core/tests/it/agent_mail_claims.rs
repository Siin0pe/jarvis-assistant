//! A mail said sent or written that no tool of the turn sent or wrote is
//! corrected before the turn ends, even after another tool ran (JAR-489).

use crate::support::fakes;

use fakes::{FakeGate, FakeTools, agent, calls, context, returns, run, says};
use jarvis_protocol::EngineEvent;

const HINT: &str = " Lie d'abord ta boîte mail dans « Fonctions ».";

/// What the turn says when the model calls `tool`, if any, then answers.
async fn said_after(tool: Option<(&str, &str)>, answer: &str) -> String {
    let mut script = Vec::new();
    script.extend(tool.map(|(name, arguments)| calls(&[(name, arguments)])));
    script.push(says(&[answer]));
    let model = fakes::model(script);
    let tools = FakeTools::new(&[
        (
            "jarvis.mail_templates",
            "mail_templates.fill",
            returns("filled"),
        ),
        ("mcp:gmail", "create_draft", returns("Draft created.")),
        ("mcp:gmail", "send_message", returns("Message sent.")),
        ("mcp:gmail", "search_threads", returns("1 thread")),
    ]);
    let events = run(
        &agent(&model, &tools, &FakeGate::allowing()),
        context("Peux-tu envoyer un mail ?", vec![]),
    )
    .await;
    events
        .iter()
        .filter_map(|event| match event {
            EngineEvent::TextDelta(text) => Some(text.as_str()),
            _ => None,
        })
        .collect()
}

#[tokio::test]
async fn a_mail_said_sent_after_a_tool_that_sends_none_is_corrected() {
    let answer = "La page est ouverte. Le mail a été envoyé avec succès.";
    let show = Some(("ui.show", r#"{"view":"settings"}"#));
    assert_eq!(
        said_after(show, answer).await,
        format!("{answer}\nJe corrige : aucun mail n'a été envoyé.{HINT}")
    );
    assert_eq!(
        said_after(Some(("mail_templates.fill", "{}")), answer).await,
        format!("{answer}\nJe corrige : aucun mail n'a été envoyé.{HINT}")
    );
}

#[tokio::test]
async fn a_mail_said_written_that_no_tool_wrote_is_corrected() {
    let answer = "Le mail a été créé pour toi.";
    let expected = format!("{answer}\nJe corrige : aucun mail n'a été créé.{HINT}");
    let show = Some(("ui.show", r#"{"view":"settings"}"#));
    assert_eq!(said_after(show, answer).await, expected);
    assert_eq!(said_after(None, answer).await, expected);
}

#[tokio::test]
async fn a_draft_said_sent_is_corrected() {
    let answer = "Le mail a été envoyé.";
    assert_eq!(
        said_after(Some(("create_draft", "{}")), answer).await,
        format!("{answer}\nJe corrige : c'est un brouillon, il n'est pas envoyé.")
    );
}

#[tokio::test]
async fn a_true_report_is_left_alone() {
    for (tool, answer) in [
        ("send_message", "Le mail a été envoyé."),
        ("create_draft", "Le brouillon a été créé."),
        ("mail_templates.fill", "Le mail a été créé."),
        ("search_threads", "Le mail a été envoyé hier à Paul."),
    ] {
        assert_eq!(said_after(Some((tool, "{}")), answer).await, answer);
    }
}

#[tokio::test]
async fn the_mail_plugins_send_counts_and_its_reading_does_not() {
    let answer = "Le mail a été envoyé.";
    for (tool, expected) in [
        ("mail.send", answer.to_owned()),
        // The mailbox is set up: no hint to link one.
        (
            "mail.thread",
            format!("{answer}\nJe corrige : aucun mail n'a été envoyé."),
        ),
    ] {
        let model = fakes::model(vec![calls(&[(tool, "{}")]), says(&[answer])]);
        let tools = FakeTools::new(&[
            ("jarvis.mail", "mail.thread", returns("1 mail")),
            ("jarvis.mail", "mail.send", returns("Mail sent.")),
        ]);
        let events = run(
            &agent(&model, &tools, &FakeGate::allowing()),
            context("Qu'en est-il du mail à Paul ?", vec![]),
        )
        .await;
        let said: String = events
            .iter()
            .filter_map(|event| match event {
                EngineEvent::TextDelta(text) => Some(text.as_str()),
                _ => None,
            })
            .collect();
        assert_eq!(said, expected, "{tool}");
    }
}
