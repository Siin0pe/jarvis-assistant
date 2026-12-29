//! An image attached to a request is seen once, and the model chooses between
//! it and the screen (ADR-0126).

#![expect(
    clippy::expect_used,
    reason = "test support code outside #[test] functions"
)]

use crate::support::{attached, fakes};

use std::sync::Arc;

use attached::{NOTES, PHOTO, files, image, opening, said, user, with_files};
use fakes::{Answer, MockChatModel, agent, calls, run, says, status};
use jarvis_protocol::{ChatMessage, TurnStatus};

const OTHER: &str = r"C:\Users\me\Pictures\Autre.png";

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

/// The call that opens the attached image again.
fn again() -> Answer {
    let path = format!(r#"{{"path":{}}}"#, serde_json::json!(PHOTO));
    calls(&[("files.look", &path)])
}

#[tokio::test]
async fn an_attached_image_is_not_opened_again() {
    let model = fakes::model(vec![again(), says(&["Un chat dort."])]);
    let (tools, gate) = (files(), Arc::new(opening()));
    let events = run(
        &agent(&model, &tools, &gate),
        with_files("Tu vois quoi stp", &[PHOTO]),
    )
    .await;
    assert_eq!(said(&events), "Un chat dort.");
    assert_eq!(tools.called(), ["files.look"]);
    let answers = tool_answers(&model);
    assert!(answers[0].contains("you already see"), "{answers:?}");
    // The tools stay the same: another list makes the server read the whole
    // conversation again.
    let sent = model.requests();
    assert_eq!(sent[0].tools, sent[1].tools);
}

/// No list of words decides it: the model does, in any language.
#[tokio::test]
async fn the_model_may_look_at_the_screen_beside_an_attached_file() {
    for (request, file) in [
        ("Compare cette image avec mon écran", PHOTO),
        ("Ist das dasselbe wie auf meinem Bildschirm?", PHOTO),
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

/// Given the screen alone after the request, a small model described the
/// screen: the attached image comes last.
#[tokio::test]
async fn an_attached_image_follows_the_one_a_tool_gives() {
    let model = fakes::model(vec![calls(&[("screen.look", "{}")]), says(&["Un chat."])]);
    run(
        &agent(&model, &files(), &Arc::new(opening())),
        with_files("Tu vois quoi stp", &[PHOTO]),
    )
    .await;
    let last = model.requests().pop().expect("a request").messages;
    let (text, images) = user(last.last().expect("the images"));
    assert!(text.contains("the user attached none of these"), "{text}");
    assert_eq!(images, [image("SCREEN"), image("PIXELS")]);
    // The request still holds its own.
    assert_eq!(user(&last[2]).1, [image("PIXELS")]);
}

/// Two looks: only the newest is followed by the attached image, or the first
/// would leave the request for a second copy.
#[tokio::test]
async fn an_attached_image_is_given_again_once_after_two_looks() {
    let look = || calls(&[("screen.look", "{}")]);
    let model = fakes::model(vec![look(), look(), says(&["Un chat."])]);
    let mut context = with_files("Compare avec mon écran", &[PHOTO]);
    context.profile.ctx_size = 16_384;
    run(&agent(&model, &files(), &Arc::new(opening())), context).await;
    let last = model.requests().pop().expect("a request").messages;
    let given: Vec<_> = last
        .iter()
        .filter(|message| matches!(message, ChatMessage::User(_)))
        .map(|message| user(message).1)
        .collect();
    assert_eq!(
        given,
        [
            vec![image("PIXELS")],
            vec![image("SCREEN")],
            vec![image("SCREEN"), image("PIXELS")]
        ]
    );
}

/// The third look too: the oldest capture leaves the request, never the
/// attached image or the newest capture.
#[tokio::test]
async fn an_attached_image_still_comes_last_after_many_looks() {
    let look = |n: u8| calls(&[("screen.look", &format!(r#"{{"screen":{n}}}"#))]);
    let model = fakes::model(vec![
        look(1),
        look(2),
        look(3),
        look(4),
        says(&["Un chat."]),
    ]);
    let mut context = with_files("Tu vois quoi stp", &[PHOTO]);
    context.profile.ctx_size = 16_384;
    run(&agent(&model, &files(), &Arc::new(opening())), context).await;
    let last = model.requests().pop().expect("a request").messages;
    let (_, images) = user(last.last().expect("the images"));
    assert_eq!(images, [image("SCREEN"), image("PIXELS")]);
    assert_eq!(user(&last[2]).1, [image("PIXELS")]);
}

/// The same look four times ends the turn: its last request, which asks for
/// words, still comes after the attached image.
#[tokio::test]
async fn a_turn_ended_for_repeated_looks_still_ends_on_the_attached_image() {
    let look = || calls(&[("screen.look", "{}")]);
    let model = fakes::model(vec![look(), look(), look(), look(), says(&["Un chat."])]);
    let mut context = with_files("Tu vois quoi stp", &[PHOTO]);
    context.profile.ctx_size = 16_384;
    run(&agent(&model, &files(), &Arc::new(opening())), context).await;
    let last = model.requests().pop().expect("a request");
    assert_eq!(last.tools, []);
    let [.., given, asked] = last.messages.as_slice() else {
        panic!("{last:?}");
    };
    assert!(user(asked).0.contains("same tool call"));
    assert_eq!(user(given).1, [image("SCREEN"), image("PIXELS")]);
}

/// Four images fit in this context: the two attached, given twice, would push the screen out.
#[tokio::test]
async fn the_image_the_model_asked_for_never_leaves_for_the_attached_ones() {
    let model = fakes::model(vec![
        calls(&[("screen.look", "{}")]),
        says(&["Deux chats."]),
    ]);
    let mut context = with_files("Compare les deux avec mon écran", &[PHOTO, OTHER]);
    context.profile.ctx_size = 16_384;
    run(&agent(&model, &files(), &Arc::new(opening())), context).await;
    let last = model.requests().pop().expect("a request").messages;
    let (_, images) = user(last.last().expect("the images"));
    assert_eq!(images, [image("SCREEN")]);
    assert_eq!(user(&last[2]).1.len(), 2);
}

/// The model asked twice for the image it had.
#[tokio::test]
async fn a_model_that_insists_answers_without_tools_from_the_image() {
    let model = fakes::model(vec![again(), again(), says(&["Un chat dort."])]);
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
    let (_, images) = user(&last.messages[2]);
    assert_eq!(images, [image("PIXELS")]);
}

/// A held call is answered before the message that holds the images of the
/// calls that ran: a tool's answer after it would belong to no call.
#[tokio::test]
async fn every_call_of_an_answer_is_answered_before_the_images() {
    let path = format!(r#"{{"path":{}}}"#, serde_json::json!(PHOTO));
    let model = fakes::model(vec![
        calls(&[
            ("files.look", r#"{"path":"other.png"}"#),
            ("files.look", &path),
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

/// A useful step between two held calls: the model does not insist.
#[tokio::test]
async fn a_model_that_acts_in_between_keeps_its_tools() {
    let model = fakes::model(vec![
        again(),
        calls(&[("system.open_app", r#"{"name":"Spotify"}"#)]),
        again(),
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
