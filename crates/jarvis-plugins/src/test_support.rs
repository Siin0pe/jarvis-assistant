//! What the tests of a plugin server build and read: a request, and the text
//! of its completed answer. Behind `test-support`, so a plugin's tests share
//! one copy (JAR-299).

use rmcp::model::{CallToolRequestParams, CallToolResponse, CallToolResult, ContentBlock};
use serde_json::Value;

/// A call of `name` with `arguments` as its JSON object.
#[must_use]
pub fn request(name: &'static str, arguments: Option<Value>) -> CallToolRequestParams {
    let mut request = CallToolRequestParams::new(name);
    request.arguments = arguments.and_then(|value| value.as_object().cloned());
    request
}

/// The result of a call that completed, as the server's tests read it.
///
/// # Panics
///
/// The response is not a completed tool result.
#[must_use]
pub fn complete(response: CallToolResponse) -> CallToolResult {
    match response {
        CallToolResponse::Complete(result) => result,
        other => panic!("not a completed tool result: {other:?}"),
    }
}

/// The first text block of `result`.
///
/// # Panics
///
/// The result has no text block first.
#[must_use]
pub fn text_of(result: &CallToolResult) -> &str {
    match result.content.first() {
        Some(ContentBlock::Text(text)) => &text.text,
        other => panic!("no text in {other:?}"),
    }
}
