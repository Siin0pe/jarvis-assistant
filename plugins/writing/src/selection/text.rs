//! What every selection backend decides the same way: line endings, an empty
//! selection, and a selection that changed since it was read.

use tokio_util::sync::CancellationToken;

use super::ports::Selection;
use crate::error::WritingError;

/// The text selected in the application that has the focus, or
/// [`WritingError::NoSelection`] when nothing is selected. Line endings are
/// read as `\n`, as the answer is written.
pub(crate) fn selected(
    selection: &dyn Selection,
    cancel: &CancellationToken,
) -> Result<String, WritingError> {
    let text = normalize(&selection.read(cancel)?);
    if text.trim().is_empty() {
        return Err(WritingError::NoSelection);
    }
    Ok(text)
}

/// Refuses a replacement when the selection is no longer `expected`. The
/// platform that replaces reads it, and the fake of the tests.
#[cfg(any(windows, test))]
pub(crate) fn checked(current: &str, expected: &str) -> Result<(), WritingError> {
    if normalize(current) == normalize(expected) {
        Ok(())
    } else {
        Err(WritingError::SelectionChanged)
    }
}

/// One text with `\n` line endings, whatever the system reports.
#[must_use]
pub(crate) fn normalize(text: &str) -> String {
    text.replace("\r\n", "\n").replace('\r', "\n")
}
