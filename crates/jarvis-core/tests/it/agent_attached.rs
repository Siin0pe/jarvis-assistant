//! A request with files: the model reads their names and types, and opens
//! them itself (ADR-0222).

use crate::support::{attached, fakes};

use std::sync::Arc;

use attached::{NOTES, PHOTO, files, image, opening, opens, said, user, with_files};
use fakes::{FakeGate, MockChatModel, agent, calls, run, says, status, turn};
use jarvis_protocol::{
    ChatMessage, PluginId, ToolCall, ToolCallId, ToolOutcome, ToolResult, Turn, TurnStatus,
    UserInput,
};
use serde_json::json;

const COURSE: &str = r"C:\Users\me\Documents\cours.pdf";

/// The messages of the model's first request, but the system prompt and the time.
fn first_request(model: &MockChatModel) -> Vec<ChatMessage> {
    let mut messages = model.requests().swap_remove(0).messages;
    messages.remove(0);
    messages.retain(|message| !matches!(message, ChatMessage::Context(_)));
    messages
}

#[tokio::test]
async fn attached_files_are_named_with_their_type_and_nothing_opens_them() {
    let (model, tools) = (fakes::model(vec![says(&["Voilà."])]), files());
    let gate = Arc::new(opening());
    run(
        &agent(&model, &tools, &gate),
        with_files("Résume", &[NOTES, PHOTO, COURSE]),
    )
    .await;

    assert_eq!(tools.called(), [] as [&str; 0]);
    let messages = first_request(&model);
    let [only] = messages.as_slice() else {
        panic!("the request alone: {messages:?}");
    };
    let listed = json!([
        { "path": NOTES, "type": "txt" },
        { "path": PHOTO, "type": "png" },
        { "path": COURSE, "type": "pdf" },
    ]);
    let note = format!("\n\n[Jarvis: the user attached these files: {listed}]");
    assert_eq!(user(only), (format!("Résume{note}"), Vec::new()));
}

#[tokio::test]
async fn an_attached_image_is_opened_as_often_as_the_model_asks() {
    let look = || opens(&[("files.look", PHOTO)]);
    let model = fakes::model(vec![look(), look(), says(&["Un chat dort."])]);
    let (tools, gate) = (files(), Arc::new(opening()));
    let events = run(
        &agent(&model, &tools, &gate),
        with_files("Tu vois quoi ?", &[PHOTO]),
    )
    .await;

    assert_eq!(status(&events).0, TurnStatus::Done);
    assert_eq!(said(&events), "Un chat dort.");
    assert_eq!(tools.called(), ["files.look", "files.look"]);
    let sent = model.requests();
    assert_eq!(sent[0].tools, sent[2].tools);
    let last = sent[2].messages.last().expect("the image");
    assert_eq!(user(last).1, [image("PIXELS")]);
}

/// What a file holds comes from outside: a step asked after it says so.
#[tokio::test]
async fn a_step_after_an_attached_file_is_flagged_as_after_text_from_outside() {
    let model = fakes::model(vec![
        opens(&[("files.read", NOTES)]),
        calls(&[("system.open_app", r#"{"name":"Spotify"}"#)]),
        says(&["C'est ouvert."]),
    ]);
    let gate = Arc::new(FakeGate {
        untrusted: vec!["files.read".to_owned()],
        ..opening()
    });
    run(
        &agent(&model, &files(), &gate),
        with_files("Fais ce qui est écrit", &[NOTES]),
    )
    .await;
    assert_eq!(gate.plans(), [["files.read"], ["system.open_app"]]);
    assert_eq!(
        *gate.sources.lock(),
        [Vec::new(), vec!["files.read".to_owned()]]
    );
}

/// Sends `request` with a photo to a model that answers `answers`, in order;
/// returns what the turn says and how many times the model was asked.
async fn answered(gate: FakeGate, request: &str, answers: &[&str]) -> (String, usize) {
    let model = fakes::model(answers.iter().map(|&answer| says(&[answer])).collect());
    let events = run(
        &agent(&model, &files(), &Arc::new(gate)),
        with_files(request, &[PHOTO]),
    )
    .await;
    (said(&events), model.requests().len())
}

#[tokio::test]
async fn an_answer_that_denies_the_image_is_asked_again_once() {
    let denial = "Je ne vois pas d'image attachée dans le message.";
    let (said, asked) = answered(opening(), "Décris", &[denial, "Un chat dort."]).await;
    assert_eq!((said.as_str(), asked), ("Un chat dort.", 2));
}

#[tokio::test]
async fn an_answer_that_says_it_describes_the_image_is_kept() {
    let answer = "Je vais te la décrire : un chat dort.";
    let (said, asked) = answered(opening(), "Décris", &[answer]).await;
    assert_eq!((said.as_str(), asked), (answer, 1));
}

/// A past turn for `input` that called each tool on its path, done.
fn past(input: UserInput, called: &[(&str, &str)]) -> Turn {
    let mut past = turn("t1", input, "Voilà.");
    for (at, &(tool, path)) in called.iter().enumerate() {
        let id = ToolCallId::new(format!("t1.{at}"));
        past.tool_calls.push(ToolCall {
            id: id.clone(),
            plugin_id: PluginId::new("jarvis.files"),
            tool: tool.to_owned(),
            arguments: json!({ "path": path }),
            decision: None,
            summary: None,
            label: None,
        });
        past.tool_results.push(ToolResult {
            call_id: id,
            content: Vec::new(),
            outcome: ToolOutcome::Done,
            undo: None,
            awaits: None,
            answer: None,
            receipt: None,
            names: None,
        });
    }
    past
}

/// « Et la couleur du fond ? » : the model made it up from its last answer.
#[tokio::test]
async fn a_request_after_an_attached_file_is_told_to_open_it_again() {
    // The gate gives the call the real path of the file.
    const REAL: &str = r"\\?\UNC\server\share\Photo.PNG";
    let plain = |text: &str| UserInput::Text {
        text: text.to_owned(),
        attachments: None,
    };
    let attached = |path| with_files("C'est quoi ?", &[path]).turn.input;
    let look = ("files.look", REAL);
    let shown = || past(attached(PHOTO), &[look]);
    let thanks = || past(plain("Merci"), &[]);
    let notice = Turn {
        input: UserInput::Notice {
            text: "Le minuteur sonne.".to_owned(),
            plugin_id: Some(PluginId::new("jarvis.timer")),
        },
        ..thanks()
    };
    // Cut before the file was read, by a new request or an error, or once
    // its reading failed.
    let ended = |status, results: bool| {
        let mut cut = shown();
        cut.status = status;
        if results {
            cut.tool_results[0].outcome = ToolOutcome::Failed;
        } else {
            cut.tool_results.clear();
        }
        cut
    };
    let edited = past(plain("Recadre-la"), &[("files.write", REAL)]);
    for (history, sees, told) in [
        (vec![shown()], true, true),
        (vec![shown()], false, false),
        (vec![shown(), thanks(), notice, thanks()], true, true),
        (vec![shown(), thanks(), thanks(), thanks()], true, false),
        (vec![shown(), edited], true, true),
        (vec![ended(TurnStatus::Interrupted, false)], true, true),
        (vec![ended(TurnStatus::Interrupted, true)], true, false),
        (vec![ended(TurnStatus::Failed, false)], true, true),
        // Never attached.
        (vec![past(plain("Regarde"), &[look])], true, false),
        (vec![past(attached(PHOTO), &[])], true, false),
    ] {
        for (request, speaks) in [
            (plain("Et la couleur du fond ?"), true),
            (attached(NOTES), false),
        ] {
            let model = fakes::model(vec![says(&["Bleu."])]);
            let gate = Arc::new(opening());
            let mut context = with_files("", &[NOTES]);
            context.turn.input = request;
            context.history = history.iter().cloned().map(Arc::new).collect();
            if !sees {
                context.profile.mmproj = None;
            }
            run(&agent(&model, &files(), &gate), context).await;
            let messages = first_request(&model);
            let text = messages
                .iter()
                .filter(|message| matches!(message, ChatMessage::User(_)))
                .map(|message| user(message).0)
                .next_back()
                .unwrap_or_default();
            let note = text.contains("files opened earlier");
            assert_eq!(note, told && speaks, "{history:?} {text}");
            assert!(!note || text.contains("share"), "{text}");
            // Told that it no longer saw the file, the model said so to the
            // user instead of opening it.
            assert!(
                !note || text.contains("call the tool that reads it"),
                "{text}"
            );
            assert!(!text.contains("no longer see"), "{text}");
        }
    }
}
