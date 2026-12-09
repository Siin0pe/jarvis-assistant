//! The writing server over a fake selection: the tools, their refusals and
//! their cancellation, with no real window and no clipboard.

use std::sync::Arc;

use parking_lot::Mutex;
use serde_json::{Value, json};

use super::*;
use crate::selection::text::{checked, selected};

/// A selection that returns fixed text and records the replacements it is
/// given.
#[derive(Debug)]
struct FakeSelection {
    text: String,
    written: Arc<Mutex<Vec<String>>>,
}

impl FakeSelection {
    fn new(text: &str) -> (Self, Arc<Mutex<Vec<String>>>) {
        let written = Arc::new(Mutex::new(Vec::new()));
        (
            Self {
                text: text.to_owned(),
                written: Arc::clone(&written),
            },
            written,
        )
    }
}

impl Selection for FakeSelection {
    fn read(&self, cancel: &CancellationToken) -> Result<String, WritingError> {
        if cancel.is_cancelled() {
            return Err(WritingError::Cancelled);
        }
        Ok(self.text.clone())
    }

    fn replace(
        &self,
        expected: &str,
        text: &str,
        cancel: &CancellationToken,
    ) -> Result<(), WritingError> {
        let current = selected(self, cancel)?;
        checked(&current, expected)?;
        if cancel.is_cancelled() {
            return Err(WritingError::Cancelled);
        }
        self.written.lock().push(text.to_owned());
        Ok(())
    }
}

fn request(name: &'static str, arguments: Option<Value>) -> CallToolRequestParams {
    let mut request = CallToolRequestParams::new(name);
    request.arguments = arguments.and_then(|value| value.as_object().cloned());
    request
}

fn complete(response: CallToolResponse) -> CallToolResult {
    match response {
        CallToolResponse::Complete(result) => result,
        other => panic!("not a completed tool result: {other:?}"),
    }
}

fn text_of(result: &CallToolResult) -> &str {
    match result.content.first() {
        Some(ContentBlock::Text(text)) => &text.text,
        other => panic!("no text in {other:?}"),
    }
}

/// A server over the selection `text`, with the replacements it records.
fn server(text: &str) -> (WritingServer, Arc<Mutex<Vec<String>>>) {
    let (selection, written) = FakeSelection::new(text);
    (WritingServer::new(selection), written)
}

#[tokio::test]
async fn get_selection_returns_the_selected_text() {
    let (server, _written) = server("Bonjour");
    let response = server
        .dispatch(
            request("writing.get_selection", None),
            CancellationToken::new(),
        )
        .await
        .expect("a read answers");
    let result = complete(response);
    assert_eq!(result.is_error, Some(false), "{result:?}");
    assert_eq!(text_of(&result), "Bonjour");
}

#[tokio::test]
async fn get_selection_reads_line_endings_as_newlines() {
    let (server, _written) = server("un\r\ndeux\rtrois");
    let response = server
        .dispatch(
            request("writing.get_selection", None),
            CancellationToken::new(),
        )
        .await
        .expect("a read answers");
    assert_eq!(text_of(&complete(response)), "un\ndeux\ntrois");
}

#[tokio::test]
async fn an_empty_selection_is_a_tool_error() {
    let (server, _written) = server("  ");
    let response = server
        .dispatch(
            request("writing.get_selection", None),
            CancellationToken::new(),
        )
        .await
        .expect("the refusal is a tool result");
    let result = complete(response);
    assert_eq!(result.is_error, Some(true));
    assert!(
        text_of(&result).contains("no text is selected"),
        "{result:?}"
    );
}

#[tokio::test]
async fn replace_selection_rewrites_the_text_it_was_shown() {
    let (server, written) = server("Bonjour");
    let response = server
        .dispatch(
            request(
                "writing.replace_selection",
                Some(json!({ "original": "Bonjour", "text": "Salut" })),
            ),
            CancellationToken::new(),
        )
        .await
        .expect("a replacement answers");
    let result = complete(response);
    assert_eq!(result.is_error, Some(false), "{result:?}");
    assert_eq!(*written.lock(), vec!["Salut".to_owned()]);
}

#[tokio::test]
async fn replace_selection_compares_line_endings_as_newlines() {
    let (server, written) = server("un\r\ndeux");
    let response = server
        .dispatch(
            request(
                "writing.replace_selection",
                Some(json!({ "original": "un\ndeux", "text": "trois" })),
            ),
            CancellationToken::new(),
        )
        .await
        .expect("a replacement answers");
    assert_eq!(complete(response).is_error, Some(false));
    assert_eq!(*written.lock(), vec!["trois".to_owned()]);
}

#[tokio::test]
async fn a_selection_that_changed_is_refused_without_its_text() {
    let (server, written) = server("Autre");
    let response = server
        .dispatch(
            request(
                "writing.replace_selection",
                Some(json!({ "original": "Bonjour", "text": "Salut" })),
            ),
            CancellationToken::new(),
        )
        .await
        .expect("the refusal is a tool result");
    let result = complete(response);
    assert_eq!(result.is_error, Some(true));
    let text = text_of(&result);
    assert!(text.contains("changed"), "{text}");
    // The plugin never puts user content in an error or a log.
    assert!(!text.contains("Autre"), "{text}");
    assert!(!text.contains("Bonjour"), "{text}");
    assert!(!text.contains("Salut"), "{text}");
    assert!(written.lock().is_empty());
}

#[tokio::test]
async fn a_cancelled_call_touches_no_selection() {
    let (server, written) = server("Bonjour");
    let cancel = CancellationToken::new();
    cancel.cancel();
    let error = server
        .dispatch(
            request(
                "writing.replace_selection",
                Some(json!({ "original": "Bonjour", "text": "Salut" })),
            ),
            cancel,
        )
        .await
        .expect_err("the call is cancelled");
    assert!(error.message.contains(CANCELLED), "{error:?}");
    assert!(written.lock().is_empty());
}

#[tokio::test]
async fn an_unknown_tool_is_refused() {
    let (server, _written) = server("Bonjour");
    let error = server
        .dispatch(request("writing.cut", None), CancellationToken::new())
        .await
        .expect_err("an unknown tool is refused");
    assert!(
        error.message.contains("unknown tool writing.cut"),
        "{error:?}"
    );
}

#[tokio::test]
async fn an_unknown_field_is_an_invalid_params_error() {
    let (server, written) = server("Bonjour");
    let error = server
        .dispatch(
            request(
                "writing.replace_selection",
                Some(json!({
                    "original": "Bonjour",
                    "text": "Salut",
                    "path": "C:\\secret.txt"
                })),
            ),
            CancellationToken::new(),
        )
        .await
        .expect_err("the field is refused");
    assert!(error.message.contains("unknown field"), "{error:?}");
    assert!(written.lock().is_empty());
}

#[cfg(not(windows))]
#[tokio::test]
async fn the_tools_say_writing_is_unavailable_here() {
    let server = WritingServer::system();
    for (tool, arguments) in [
        ("writing.get_selection", None),
        (
            "writing.replace_selection",
            Some(json!({ "original": "a", "text": "b" })),
        ),
    ] {
        let response = server
            .dispatch(request(tool, arguments), CancellationToken::new())
            .await
            .expect("the refusal is a tool result");
        let result = complete(response);
        assert_eq!(result.is_error, Some(true), "{tool}");
        assert!(
            text_of(&result).contains("unavailable on this system"),
            "{tool}: {result:?}"
        );
    }
}

#[test]
fn the_tools_are_the_two_the_manifest_declares() {
    let tools = super::tools::tools();
    let names: Vec<&str> = tools.iter().map(|tool| tool.name.as_ref()).collect();
    assert_eq!(
        names,
        ["writing.get_selection", "writing.replace_selection"]
    );
    assert_eq!(tools[0].input_schema["additionalProperties"], json!(false));
    assert_eq!(tools[1].input_schema["additionalProperties"], json!(false));
    assert_eq!(
        tools[1].input_schema["required"],
        json!(["original", "text"])
    );
}
