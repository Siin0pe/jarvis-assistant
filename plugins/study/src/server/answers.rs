//! What a call gives the model.

use std::fmt::Write as _;

use rmcp::model::{CallToolResponse, CallToolResult, ContentBlock, ErrorData};

use crate::StudyError;
use crate::course::Course;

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

/// What a quiz call's outcome gives the model.
pub(super) fn quiz_response(result: Result<String, StudyError>) -> CallToolResponse {
    match result {
        Ok(text) => CallToolResult::success(vec![ContentBlock::text(text)]).into(),
        Err(error) => tool_error(&error),
    }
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
