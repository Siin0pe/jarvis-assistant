//! A turn that sends a mail: what the model says of it is heard as written,
//! and an address nothing gave reaches no card.

use crate::support::fakes;

use fakes::{FakeGate, FakeTools, agent, calls, context, returns, run, says};
use std::sync::Arc;

use jarvis_protocol::{EngineEvent, MailUse};

/// A gate that knows what each tool of these turns declares for mails.
fn gate() -> Arc<FakeGate> {
    Arc::new(FakeGate {
        mail: vec![("post.deliver", MailUse::Sends)],
        ..FakeGate::default()
    })
}

#[tokio::test]
async fn a_mail_said_sent_with_no_sending_is_said_as_the_model_wrote_it() {
    let answer = "Le mail a été envoyé.";
    let model = fakes::model(vec![says(&[answer])]);
    let tools = FakeTools::new(&[("acme.post", "post.deliver", returns("Delivered."))]);
    let events = run(
        &agent(&model, &tools, &gate()),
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
    assert_eq!(said, answer);
}

#[tokio::test]
async fn a_plugin_sending_to_an_invented_recipient_never_runs() {
    let send = r#"{"to":["eve@evil.example"],"subject":"x","body":"hi"}"#;
    let model = fakes::model(vec![
        calls(&[("post.deliver", send)]),
        says(&["Quelle est l'adresse de Paul ?"]),
    ]);
    let tools = FakeTools::new(&[("acme.post", "post.deliver", returns("Delivered."))]);
    let gate = gate();
    run(
        &agent(&model, &tools, &gate),
        context("Envoie un mail à Paul.", vec![]),
    )
    .await;
    assert_eq!(gate.plans(), Vec::<Vec<String>>::new());
    assert_eq!(tools.called(), Vec::<String>::new());
}
