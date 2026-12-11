//! What every selection backend decides the same way: line endings and an
//! empty selection.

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

/// One text with `\n` line endings, whatever the system reports.
#[must_use]
pub(crate) fn normalize(text: &str) -> String {
    text.replace("\r\n", "\n").replace('\r', "\n")
}
