//! A request about an attached image is answered from that image, never from
//! the screen (ADR-0126).

#![expect(
    clippy::expect_used,
    clippy::panic,
    reason = "test support code outside #[test] functions"
)]

#[path = "support/attached.rs"]
mod attached;
#[path = "support/fakes.rs"]
mod fakes;

use std::sync::Arc;

use attached::{NOTES, PHOTO, files, image, opening, said, user, with_files};
use fakes::{FakeGate, FakeTools, MockChatModel, agent, calls, run, says, status};
use jarvis_protocol::{ChatMessage, TurnStatus};

/// What the tools answered to the model, in order.
fn tool_answers(model: &MockChatModel) -> Vec<String> {
    let last = model.requests().pop().expect("a request");
    let answers = last
        .messages
        .into_iter()
        .filter_map(|message| match message {
            ChatMessage::Tool { text, .. } => Some(text),
            _ => None,
        });
    answers.collect()
}

/// Given the image, the model still looked at the screen and described it.
#[tokio::test]
async fn a_question_about_an_attached_image_never_shows_the_screen() {
    let look = || calls(&[("screen.look", r#"{"screen":1}"#)]);
    for request in [
        "Tu vois quoi sur cette image décris la moi",
        "Décris cette capture d'écran",
    ] {
        let model = fakes::model(vec![look(), says(&["Un chat dort."])]);
        let (tools, gate) = (files(), Arc::new(opening()));
        let events = run(&agent(&model, &tools, &gate), with_files(request, &[PHOTO])).await;
        assert_eq!(said(&events), "Un chat dort.", "{request}");
        assert_eq!(tools.called(), ["files.look"], "{request}");
        let answers = tool_answers(&model);
        assert!(answers[0].contains("you already see it"), "{answers:?}");
        // The tools stay the same: another list makes the server read the
        // whole conversation again.
        let sent = model.requests();
        assert_eq!(sent[0].tools, sent[1].tools);
    }
}

#[tokio::test]
async fn an_image_that_could_not_be_opened_is_not_replaced_by_the_screen() {
    let model = fakes::model(vec![
        calls(&[("screen.look", "{}")]),
        says(&["Active « Fichiers »."]),
    ]);
    let (tools, gate) = (files(), Arc::new(opening()));
    ask_a_blind_model(&model, &tools, &gate).await;
    assert_eq!(tools.called(), [] as [&str; 0]);
    let answers = tool_answers(&model);
    assert!(answers[0].contains("could not be opened"), "{answers:?}");
}

/// The same photo, for a model with no projector: nothing opens it.
async fn ask_a_blind_model(
    model: &Arc<MockChatModel>,
    tools: &Arc<FakeTools>,
    gate: &Arc<FakeGate>,
) {
    let mut blind = with_files("Décris cette image", &[PHOTO]);
    blind.profile.mmproj = None;
    run(&agent(model, tools, gate), blind).await;
}

#[tokio::test]
async fn the_screen_is_looked_at_when_the_request_names_it_or_holds_no_image() {
    for (request, file) in [
        ("Compare cette image avec mon écran", PHOTO),
        ("Compare the picture with the screen", PHOTO),
        ("Qu'est-ce que je regarde ?", NOTES),
    ] {
        let model = fakes::model(vec![calls(&[("screen.look", "{}")]), says(&["Voilà."])]);
        let tools = files();
        run(
            &agent(&model, &tools, &Arc::new(opening())),
            with_files(request, &[file]),
        )
        .await;
        assert!(
            tools.called().contains(&"screen.look".to_owned()),
            "{request}"
        );
    }
}

/// The model opened again the image it had, then looked three times.
#[tokio::test]
async fn a_model_that_insists_answers_without_tools_from_the_image() {
    let again = format!(r#"{{"path":{}}}"#, serde_json::json!(PHOTO));
    let model = fakes::model(vec![
        calls(&[("files.look", &again)]),
        calls(&[("screen.look", "{}")]),
        says(&["Un chat dort."]),
    ]);
    let (tools, gate) = (files(), Arc::new(opening()));
    let events = run(
        &agent(&model, &tools, &gate),
        with_files("Sur cette image tu vois quoi", &[PHOTO]),
    )
    .await;
    assert_eq!(tools.called(), ["files.look"]);
    assert_eq!(said(&events), "Un chat dort.");
    assert_eq!(status(&events).0, TurnStatus::Done);
    let last = model.requests().pop().expect("a request");
    assert_eq!(last.tools, []);
    let (_, images) = user(&last.messages[1]);
    assert_eq!(images, [image("PIXELS")]);
}

/// What the model says after « non » is never shown, held calls or not.
#[tokio::test]
async fn a_refused_image_stays_refused_when_the_model_insists() {
    let look = || calls(&[("screen.look", "{}")]);
    let model = fakes::model(vec![look(), look(), says(&["Un chat dort."])]);
    let gate = Arc::new(FakeGate {
        refuse: vec!["files.look".to_owned()],
        ..opening()
    });
    let events = run(
        &agent(&model, &files(), &gate),
        with_files("Décris", &[PHOTO]),
    )
    .await;
    assert_eq!(said(&events), "D'accord, je ne le fais pas.");
}

/// A held call is answered before the message that holds the images of the
/// calls that ran: a tool's answer after it would belong to no call.
#[tokio::test]
async fn every_call_of_an_answer_is_answered_before_the_images() {
    let model = fakes::model(vec![
        calls(&[
            ("files.look", r#"{"path":"other.png"}"#),
            ("screen.look", "{}"),
        ]),
        says(&["Deux chats."]),
    ]);
    run(
        &agent(&model, &files(), &Arc::new(opening())),
        with_files("Compare avec other.png", &[PHOTO]),
    )
    .await;
    let last = model.requests().pop().expect("a request").messages;
    let tail = &last[last.len() - 3..];
    assert!(
        matches!(
            tail,
            [
                ChatMessage::Tool { .. },
                ChatMessage::Tool { .. },
                ChatMessage::User(_)
            ]
        ),
        "{tail:?}"
    );
}

/// A kind nothing shows is an image all the same.
#[tokio::test]
async fn an_image_of_a_kind_nothing_opens_is_not_replaced_by_the_screen() {
    let model = fakes::model(vec![
        calls(&[("screen.look", "{}")]),
        says(&["Je ne peux pas l'ouvrir."]),
        says(&["Je ne peux pas l'ouvrir."]),
    ]);
    let tools = files();
    run(
        &agent(&model, &tools, &Arc::new(opening())),
        with_files("Décris cette image", &["/home/me/photo.HEIC"]),
    )
    .await;
    assert_eq!(tools.called(), [] as [&str; 0]);
    let answers = tool_answers(&model);
    assert!(answers[0].contains("Read its file"), "{answers:?}");
}

/// A useful step between two held calls: the model does not insist.
#[tokio::test]
async fn a_model_that_acts_in_between_keeps_its_tools() {
    let look = || calls(&[("screen.look", "{}")]);
    let model = fakes::model(vec![
        look(),
        calls(&[("system.open_app", r#"{"name":"Spotify"}"#)]),
        look(),
        says(&["C'est ouvert."]),
    ]);
    run(
        &agent(&model, &files(), &Arc::new(opening())),
        with_files("Ouvre l'application de cette affiche", &[PHOTO]),
    )
    .await;
    let last = model.requests().pop().expect("a request");
    assert_ne!(last.tools, []);
}
