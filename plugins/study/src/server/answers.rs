//! What a call gives the model.

use std::fmt::Write as _;

use jarvis_protocol::{Awaits, MCP_META_AWAITS};
use rmcp::model::{CallToolResponse, CallToolResult, ContentBlock, ErrorData, MetaObject};

use crate::StudyError;
use crate::course::Course;
use crate::document::Format;

/// What a cancelled call answers to the client that stopped reading it.
const CANCELLED: &str = "the call was cancelled";

/// The course as the model reads it: a header, then a marker and the text of
/// each page or slide.
pub(super) fn course_text(source: &str, course: &Course) -> String {
    let kind = course.kind.name();
    let noun = course.kind.page_noun();
    let mut text = if course.pages.len() < course.total {
        format!(
            "Course: {source} ({kind}, first {} of {} {noun})",
            course.pages.len(),
            course.total
        )
    } else {
        format!("Course: {source} ({kind}, {} {noun})", course.total)
    };
    if course.pages.is_empty() {
        text.push_str("\nNo page could be read from the course.");
        return text;
    }
    for page in &course.pages {
        // Writing to a `String` cannot fail.
        write!(text, "\n\n[{} {}]\n", course.kind.page_label(), page.number).ok();
        if page.text.trim().is_empty() {
            text.push_str("(no extractable text)");
        } else {
            text.push_str(&page.text);
        }
    }
    if course.truncated {
        text.push_str("\n\n[The course text was cut at the tool's size limit.]");
    }
    text
}

/// A document written, as the model is told of it.
#[derive(Debug)]
pub(super) struct Written {
    /// What was written: « the revision sheet ».
    pub(super) what: &'static str,
    /// Its title.
    pub(super) title: String,
    /// Its format.
    pub(super) format: Format,
    /// Whether it opened, when it was to open.
    pub(super) opened: Option<std::io::Result<()>>,
    /// Its file.
    pub(super) path: String,
    /// The correction's file, for exercises.
    pub(super) correction: Option<String>,
}

/// What a written document gives the model: where it is, whether it opened,
/// and how to tell the user.
pub(super) fn written(done: &Written) -> String {
    let mut text = format!(
        "Wrote {} {:?} as {} to {}",
        done.what,
        done.title,
        done.format.label(),
        done.path
    );
    if let Some(correction) = &done.correction {
        write!(text, " and their correction to {correction}").ok();
    }
    match &done.opened {
        Some(Ok(())) => text.push_str(", and opened it."),
        Some(Err(error)) => {
            write!(text, ". It could not be opened: {error}.").ok();
        }
        None => text.push('.'),
    }
    text.push_str(" Tell the user in one short sentence, without reading the document aloud.");
    text
}

/// What a quiz or a card call's outcome gives the model.
pub(super) fn text_response(result: Result<String, StudyError>) -> CallToolResponse {
    match result {
        Ok(text) => CallToolResult::success(vec![ContentBlock::text(text)]).into(),
        Err(error) => tool_error(&error),
    }
}

/// [`text_response`], telling the core the answer the quiz waits for.
pub(super) fn quiz_response(
    result: Result<String, StudyError>,
    awaits: Option<Awaits>,
) -> CallToolResponse {
    let text = match result {
        Ok(text) => text,
        Err(error) => return tool_error(&error),
    };
    let mut response = CallToolResult::success(vec![ContentBlock::text(text)]);
    if let Some(Ok(awaits)) = awaits.map(serde_json::to_value) {
        let mut meta = serde_json::Map::with_capacity(1);
        meta.insert(MCP_META_AWAITS.to_owned(), awaits);
        response.meta = Some(MetaObject(meta));
    }
    response.into()
}

/// What a failure the model can read gives.
pub(super) fn tool_error(error: &StudyError) -> CallToolResponse {
    CallToolResult::error(vec![ContentBlock::text(error.to_string())]).into()
}

/// What a cancelled call answers to the client that stopped reading it.
pub(super) fn cancelled() -> ErrorData {
    ErrorData::internal_error(CANCELLED, None)
}

/// What a blocking task that panicked answers.
#[expect(
    clippy::needless_pass_by_value,
    reason = "passed as a `map_err` function"
)]
pub(super) fn task_failed(error: tokio::task::JoinError) -> ErrorData {
    ErrorData::internal_error(format!("the study task failed: {error}"), None)
}
