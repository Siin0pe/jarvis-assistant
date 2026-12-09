//! Where the selected text of the focused application is read and replaced.

use std::fmt;

use tokio_util::sync::CancellationToken;

use crate::error::WritingError;

/// One system's way of reaching the selection of the application that has the
/// focus. Tests implement it over a fake, so no test needs a real window.
pub trait Selection: fmt::Debug + Send + Sync {
    /// The text selected in the application that has the focus, as the system
    /// reports it. Empty when nothing is selected.
    ///
    /// # Errors
    ///
    /// [`WritingError::Unavailable`] on a system without a selection backend,
    /// [`WritingError::Clipboard`] when the system refuses the clipboard, and
    /// [`WritingError::Cancelled`] when `cancel` fires before a side effect.
    fn read(&self, cancel: &CancellationToken) -> Result<String, WritingError>;

    /// Reads the selection, refuses it when it is no longer `expected`, then
    /// replaces it with `text`.
    ///
    /// # Errors
    ///
    /// The errors of [`Selection::read`], [`WritingError::NoSelection`] when
    /// nothing is selected, [`WritingError::SelectionChanged`] when the
    /// selection is another text, and [`WritingError::Clipboard`] when the
    /// system refuses the replacement.
    fn replace(
        &self,
        expected: &str,
        text: &str,
        cancel: &CancellationToken,
    ) -> Result<(), WritingError>;
}
