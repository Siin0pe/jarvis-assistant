//! A text too long for the request, a model that reads it in parts and what it
//! was given of it (ADR-0179).

use std::sync::Arc;

use jarvis_protocol::{ChatMessage, ChatRequest, ToolContent};

use super::fakes::{self, Answer, FakeTools, MockChatModel, returns, says};

pub(crate) const MOVED: &str = "La réunion de l'équipe est déplacée au jeudi 14 janvier à 15 h 30.";

/// A text of `lines` lines, about 70 bytes each, no two alike, with [`MOVED`]
/// in the middle.
pub(crate) fn minutes(lines: usize) -> String {
    (0..lines)
        .map(|n| {
            if n == lines / 2 {
                format!("{MOVED}\n")
            } else {
                format!("Point {n} : le groupe a relu le dossier et n'a rien à y ajouter.\n")
            }
        })
        .collect()
}

pub(crate) fn reader(text: &str) -> Arc<FakeTools> {
    FakeTools::new(&[("jarvis.files", "files.read", returns(text))])
}

/// The parts of the file the model was given, in order, without what comes
/// before each.
pub(crate) fn parts(model: &MockChatModel) -> Vec<String> {
    let part = |request: &ChatRequest| {
        let [ChatMessage::System(_), ChatMessage::User(parts)] = request.messages.as_slice() else {
            return None;
        };
        let [ToolContent::Text { text }] = parts.as_slice() else {
            return None;
        };
        let (_, part) = text.split_once(" of the file:\n")?;
        assert!(request.tools.is_empty(), "a part is read with no tool");
        Some(part.to_owned())
    };
    model.requests().iter().filter_map(part).collect()
}

/// The last tool result of the model's last request.
pub(crate) fn told(model: &MockChatModel) -> String {
    let last = model.requests().pop().expect("a request");
    let result = last
        .messages
        .into_iter()
        .rev()
        .find_map(|message| match message {
            ChatMessage::Tool { text, .. } => Some(text),
            _ => None,
        });
    result.expect("a tool result")
}

/// What the model says of a part that holds nothing for the request.
pub(crate) const ABOUT: &str = "ABOUT: Des points divers de la réunion.";

/// The model asked which lines the request names, and it names none.
pub(crate) fn no_line() -> Answer {
    says(&["NONE"])
}

/// A model that calls `open`, then gives `answers` once it said that the
/// request names no line.
pub(crate) fn reading(open: Answer, answers: Vec<Answer>) -> Arc<MockChatModel> {
    fakes::model([vec![open, no_line()], answers].concat())
}

/// `count` parts, [`MOVED`] in the middle one.
pub(crate) fn found_in(count: usize) -> Vec<Answer> {
    (0..count)
        .map(|n| {
            if n == count / 2 {
                says(&[ABOUT, "\n", MOVED])
            } else {
                says(&[ABOUT])
            }
        })
        .collect()
}
