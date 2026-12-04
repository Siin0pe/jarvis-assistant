//! The log lines of a turn (ENF-10): every line written during a turn, by
//! the orchestrator, the agent loop or a tool, carries the turn's id, and
//! no line holds what the user said or what a tool read.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "test support code outside #[test] functions"
)]

#[path = "support/fakes.rs"]
mod fakes;
#[path = "support/logs.rs"]
mod logs;
#[path = "support/orchestrator.rs"]
mod support;

use fakes::{FakeTools, calls, returns, says};
use logs::{Captured, turn_id};
use support::{ask, setup, until_ended};

/// What a file holds, read by a tool: never logged.
const FILE_CONTENT: &str = "MARKER-file-content-7f3a";
/// What the user said: never logged.
const USER_TEXT: &str = "MARKER-user-text-c21e";

#[tokio::test]
async fn every_line_of_a_turn_carries_its_id() {
    let (captured, _guard) = Captured::start();
    let mut s = setup(
        vec![calls(&[("files.search", "{}")]), says(&["Trouvé."])],
        FakeTools::new(&[("jarvis.files", "files.search", returns("x.docx"))]),
        false,
    );
    let turn = s.orchestrator.submit(ask("cherche")).await;
    until_ended(&mut s.events, &turn).await;

    let lines = captured.lines();
    // The loop's own line and the tool's, both spawned by the engine.
    let loop_line = lines
        .iter()
        .find(|line| line["fields"]["message"] == "running a tool call")
        .unwrap_or_else(|| panic!("no line from the loop: {lines:?}"));
    let tool_line = lines
        .iter()
        .find(|line| line["fields"]["message"] == "the fake tool ran")
        .unwrap_or_else(|| panic!("no line from the tool: {lines:?}"));
    for line in [loop_line, tool_line] {
        assert_eq!(turn_id(line), Some(turn.as_str()), "{line}");
        assert_eq!(line["spans"][0]["name"], "turn", "{line}");
    }
    // And every line of jarvis-core: the turn's work runs in its span.
    for line in &lines {
        if line["target"].as_str().unwrap().starts_with("jarvis_core") {
            assert_eq!(turn_id(line), Some(turn.as_str()), "{line}");
        }
    }
}

#[tokio::test]
async fn no_line_holds_the_users_words_or_a_files_content() {
    let (captured, _guard) = Captured::start();
    let mut s = setup(
        vec![
            calls(&[("files.read", r#"{"path":"C:/notes.txt"}"#)]),
            says(&["Voilà le fichier."]),
        ],
        FakeTools::new(&[("jarvis.files", "files.read", returns(FILE_CONTENT))]),
        true,
    );
    let turn = s.orchestrator.submit(ask(USER_TEXT)).await;
    until_ended(&mut s.events, &turn).await;

    let text = captured.text();
    assert!(!text.is_empty(), "nothing was logged");
    assert!(!text.contains(FILE_CONTENT), "{text}");
    assert!(!text.contains(USER_TEXT), "{text}");
}
