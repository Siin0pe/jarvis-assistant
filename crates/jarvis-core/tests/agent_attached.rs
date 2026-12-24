//! The files attached to a request are opened before the model answers,
//! whatever the words of the request (ADR-0126).

#![expect(
    clippy::expect_used,
    clippy::panic,
    reason = "test support code outside #[test] functions"
)]

#[path = "support/fakes.rs"]
mod fakes;

use std::sync::Arc;

use fakes::{
    Behavior, FakeGate, FakeTools, MockChatModel, agent, calls, context, returns, run, says,
    status, tool_names,
};
use jarvis_protocol::{
    AttachedFiles, ChatMessage, EngineEvent, ToolContent, ToolOutcome, TurnContext, TurnStatus,
    UserInput,
};

const PHOTO: &str = r"C:\Users\me\Pictures\Photo.PNG";
const NOTES: &str = r"C:\Users\me\Documents\notes.txt";
const COURSE: &str = r"C:\Users\me\Documents\cours.pdf";

fn image(data: &str) -> ToolContent {
    ToolContent::Image {
        data: data.to_owned(),
        mime_type: "image/png".to_owned(),
    }
}

/// `request` sent with the files at `paths`, to a model that sees images.
fn with_files(request: &str, paths: &[&str]) -> TurnContext {
    let mut context = context(request, vec![]);
    let paths: Vec<_> = paths.iter().map(|&path| path.to_owned()).collect();
    context.turn.input = UserInput::Text {
        text: request.to_owned(),
        attachments: Some(AttachedFiles::try_from(paths).expect("valid paths")),
    };
    context.profile.mmproj = Some("mmproj.gguf".to_owned());
    context
}

/// « Fichiers » on: an image and a text, each opened by a tool of its own so
/// that one double answers each.
fn files() -> Arc<FakeTools> {
    FakeTools::new(&[
        (
            "jarvis.files",
            "files.look",
            Behavior::Returns(vec![image("PIXELS")]),
        ),
        ("jarvis.files", "files.read", returns("Acheter du pain.")),
        ("jarvis.system", "system.open_app", returns("Opened.")),
    ])
}

fn opening() -> FakeGate {
    FakeGate {
        opens: vec![("png", "files.look"), ("txt", "files.read")],
        ..FakeGate::default()
    }
}

/// The messages of the model's first request, after the system prompt.
fn first_request(model: &MockChatModel) -> Vec<ChatMessage> {
    let mut messages = model.requests().swap_remove(0).messages;
    messages.remove(0);
    messages
}

/// The text of the user's message `message`, and its images.
fn user(message: &ChatMessage) -> (String, Vec<ToolContent>) {
    let ChatMessage::User(parts) = message else {
        panic!("a user message: {message:?}");
    };
    let (texts, images): (Vec<_>, Vec<_>) = parts
        .iter()
        .cloned()
        .partition(|part| matches!(part, ToolContent::Text { .. }));
    let text = texts
        .iter()
        .filter_map(|part| match part {
            ToolContent::Text { text } => Some(text.as_str()),
            _ => None,
        })
        .collect();
    (text, images)
}

#[tokio::test]
async fn an_attached_image_is_in_the_request_whatever_its_words() {
    // The second one is about something else: the model opens an application
    // first, and the image is there all the same.
    for (request, answers) in [
        (
            "Qu'est-ce que tu vois sur cette pièce jointe ?",
            vec![says(&["Un chat."])],
        ),
        (
            "Ouvre Spotify",
            vec![
                calls(&[("system.open_app", r#"{"name":"Spotify"}"#)]),
                says(&["Spotify est ouvert."]),
            ],
        ),
    ] {
        let (model, tools) = (fakes::model(answers), files());
        let gate = Arc::new(opening());
        let events = run(&agent(&model, &tools, &gate), with_files(request, &[PHOTO])).await;
        assert_eq!(status(&events).0, TurnStatus::Done, "{request}");

        let messages = first_request(&model);
        let [only] = messages.as_slice() else {
            panic!("the image needs no message of its own: {messages:?}");
        };
        let (text, images) = user(only);
        assert!(text.starts_with(request), "{text}");
        assert!(text.contains("You see these images"), "{text}");
        assert!(!text.contains("Only their paths"), "{text}");
        assert_eq!(images, [image("PIXELS")]);
        // The gate judged the read, and the turn shows it.
        assert_eq!(gate.plans()[0], ["files.look"]);
        assert!(events.iter().any(|event| matches!(
            event,
            EngineEvent::ToolUse(call) if call.tool == "files.look"
        )));
    }
}

#[tokio::test]
async fn what_an_attached_text_holds_is_the_result_of_a_call_never_the_users_words() {
    let (model, tools) = (fakes::model(vec![says(&["Du pain."])]), files());
    let gate = Arc::new(opening());
    run(
        &agent(&model, &tools, &gate),
        with_files("Résume", &[NOTES, PHOTO, COURSE]),
    )
    .await;

    let messages = first_request(&model);
    let [
        request,
        ChatMessage::Assistant { tool_calls, .. },
        ChatMessage::Tool { call_id, text },
    ] = messages.as_slice()
    else {
        panic!("the request, then one call and its result: {messages:?}");
    };
    let [call] = tool_calls.as_slice() else {
        panic!("the image's call is not told again: {tool_calls:?}");
    };
    assert_eq!((call.name.as_str(), &call.id), ("files.read", call_id));
    assert!(call.arguments.contains("notes.txt"), "{}", call.arguments);
    assert_eq!(text, "Acheter du pain.");

    // Each file is under what became of it; nothing opens a PDF here.
    let (note, images) = user(request);
    assert_eq!(images, [image("PIXELS")]);
    assert!(!note.contains("Acheter"), "{note}");
    let at = |piece: &str| {
        note.find(piece)
            .unwrap_or_else(|| panic!("{piece}: {note}"))
    };
    let order = [
        "You see these images",
        "Photo.PNG",
        "just opened",
        "notes.txt",
        "only the paths are here",
        "cours.pdf",
    ]
    .map(at);
    assert!(order.is_sorted(), "{note}");
}

#[tokio::test]
async fn a_file_the_user_refuses_to_open_is_told_as_refused() {
    let (model, tools) = (fakes::model(vec![says(&["Un chat dort."])]), files());
    let gate = Arc::new(FakeGate {
        refuse: vec!["files.look".to_owned()],
        ..opening()
    });
    let events = run(
        &agent(&model, &tools, &gate),
        with_files("Décris", &[PHOTO]),
    )
    .await;
    assert_eq!(tools.called(), [] as [&str; 0]);
    // As for a call of the model's own (JAR-500).
    assert_eq!(said(&events), "D'accord, je ne le fais pas.");
    let refused = events.iter().any(|event| {
        matches!(event, EngineEvent::ToolResult { result, .. }
            if result.outcome == ToolOutcome::Refused)
    });
    assert!(refused, "{events:?}");
    let messages = first_request(&model);
    let (note, images) = user(&messages[0]);
    assert_eq!(images, []);
    assert!(note.contains("or why it could not be opened"), "{note}");
    assert!(
        matches!(&messages[2], ChatMessage::Tool { text, .. } if text.contains("the user refused")),
        "{messages:?}"
    );
}

#[tokio::test]
async fn a_file_nothing_opens_stays_a_path_for_the_model() {
    let mut blind = with_files("Décris", &[PHOTO]);
    // The server refuses a request with an image when it has no projector.
    blind.profile.mmproj = None;
    let mut off = opening();
    off.never = vec!["files.look".to_owned()];
    for (gate, context) in [
        (FakeGate::default(), with_files("Décris", &[PHOTO])),
        (off, with_files("Décris", &[PHOTO])),
        (opening(), blind),
    ] {
        let (model, tools) = (fakes::model(vec![says(&["Voilà."])]), files());
        run(&agent(&model, &tools, &Arc::new(gate)), context).await;
        assert_eq!(tools.called(), [] as [&str; 0]);
        let messages = first_request(&model);
        let (note, images) = user(&messages[0]);
        assert_eq!((messages.len(), images.len()), (1, 0));
        assert!(note.contains("Only their paths are here"), "{note}");
    }
}

/// Everything the turn shows and says, in order.
fn said(events: &[EngineEvent]) -> String {
    events
        .iter()
        .filter_map(|event| match event {
            EngineEvent::TextDelta(text) => Some(text.as_str()),
            _ => None,
        })
        .collect()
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

/// The core opened the file, not the model: what it says it does, with no
/// call, is asked again as in any request.
#[tokio::test]
async fn an_action_claimed_beside_an_attached_file_is_still_asked_again() {
    let (said, asked) = answered(
        opening(),
        "Déplace cette photo dans Documents",
        &["Je déplace la photo.", "Dans quel dossier ?"],
    )
    .await;
    assert_eq!((said.as_str(), asked), ("Dans quel dossier ?", 2));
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

/// A figure asked for may be in the file: it is not taken for one the model
/// gives from memory (JAR-507), as it is when nothing could be opened.
#[tokio::test]
async fn a_figure_read_in_an_attached_file_is_told() {
    let request = "Quel est le prix du bitcoin ?";
    let answer = "Le bitcoin est à 47 558 dollars.";
    let live = |opens| FakeGate {
        live: vec!["system.open_app".to_owned()],
        opens,
        ..FakeGate::default()
    };
    let (said, _) = answered(live(opening().opens), request, &[answer]).await;
    assert_eq!(said, answer);
    let (said, _) = answered(live(Vec::new()), request, &[answer]).await;
    assert!(!said.contains("47 558"), "{said}");
}

/// What a file holds comes from outside: a step asked after it says so.
#[tokio::test]
async fn a_step_after_an_attached_file_is_flagged_as_after_text_from_outside() {
    let model = fakes::model(vec![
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

/// The tools too many to be sent wait for the model to load them; the core
/// needs no such step.
#[tokio::test]
async fn a_tool_that_waits_to_be_loaded_still_opens_the_file() {
    let (model, tools) = (fakes::model(vec![says(&["Un chat."])]), files());
    for (tool, _) in tools.tools.lock().iter_mut() {
        if tool.plugin_id.as_str() == "jarvis.files" {
            tool.spec.description = "Reads. ".repeat(6_000);
        }
    }
    run(
        &agent(&model, &tools, &Arc::new(opening())),
        with_files("Décris", &[PHOTO]),
    )
    .await;
    let sent = model.requests().swap_remove(0);
    assert!(!tool_names(&sent).contains(&"files.look"));
    assert_eq!(user(&sent.messages[1]).1, [image("PIXELS")]);
}
