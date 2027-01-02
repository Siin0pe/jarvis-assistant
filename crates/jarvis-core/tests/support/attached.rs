//! A request with files, for the tests of what the core does with them
//! (ADR-0240).

use std::sync::Arc;

use jarvis_protocol::{
    AttachedFiles, ChatMessage, EngineEvent, ToolContent, TurnContext, UserInput,
};

use serde_json::json;

use super::fakes::{Answer, Behavior, FakeGate, FakeTools, calls, context, returns};

pub(crate) const PHOTO: &str = r"C:\Users\me\Pictures\Photo.PNG";
pub(crate) const NOTES: &str = r"C:\Users\me\Documents\notes.txt";

pub(crate) fn image(data: &str) -> ToolContent {
    ToolContent::Image {
        data: data.to_owned(),
        mime_type: "image/png".to_owned(),
    }
}

/// `request` sent with the files at `paths`, to a model that sees images.
pub(crate) fn with_files(request: &str, paths: &[&str]) -> TurnContext {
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
pub(crate) fn files() -> Arc<FakeTools> {
    FakeTools::new(&[
        (
            "jarvis.files",
            "files.look",
            Behavior::Returns(vec![image("PIXELS")]),
        ),
        ("jarvis.files", "files.read", returns("Acheter du pain.")),
        ("jarvis.system", "system.open_app", returns("Opened.")),
        (
            "jarvis.screen",
            "screen.look",
            Behavior::Returns(vec![image("SCREEN")]),
        ),
    ])
}

pub(crate) fn opening() -> FakeGate {
    FakeGate {
        opens: vec![("png", "files.look"), ("txt", "files.read")],
        // As the manifests say: a tool that opens a file only reads.
        reads: vec!["files.look".to_owned(), "files.read".to_owned()],
        ..FakeGate::default()
    }
}

/// The model calls each tool on its path, in one answer.
pub(crate) fn opens(files: &[(&str, &str)]) -> Answer {
    let arguments: Vec<_> = files
        .iter()
        .map(|&(tool, path)| (tool, json!({ "path": path }).to_string()))
        .collect();
    let asked: Vec<_> = arguments
        .iter()
        .map(|(tool, arguments)| (*tool, arguments.as_str()))
        .collect();
    calls(&asked)
}

/// The text of the user's message `message`, and its images.
pub(crate) fn user(message: &ChatMessage) -> (String, Vec<ToolContent>) {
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

/// Everything the turn shows and says, in order.
pub(crate) fn said(events: &[EngineEvent]) -> String {
    events
        .iter()
        .filter_map(|event| match event {
            EngineEvent::TextDelta(text) => Some(text.as_str()),
            _ => None,
        })
        .collect()
}
