//! A Google account can exist without a Gmail mailbox: the sign-in succeeds,
//! then Gmail refuses every call.

use rmcp::model::{CallToolResult, ContentBlock};

/// Google's MCP server documents no code or field for this error, only these
/// words.
const GOOGLE_SAYS: &str = "Gmail is not enabled for this Google Account";

/// What the model reads instead.
pub(crate) const NO_MAILBOX: &str =
    "The linked Google account has no Gmail mailbox: nothing was read, sent or changed.";

/// `result`, said as a fact when Google refused it for want of a mailbox. A
/// call that succeeded may quote the same words, in a mail.
pub(crate) fn explained(result: CallToolResult) -> CallToolResult {
    let refused = result.is_error.unwrap_or(false)
        && result.content.iter().any(|block| {
            block
                .as_text()
                .is_some_and(|said| said.text.contains(GOOGLE_SAYS))
        });
    if refused {
        CallToolResult::error(vec![ContentBlock::text(NO_MAILBOX)])
    } else {
        result
    }
}
