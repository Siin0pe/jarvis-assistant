//! Where the selected text of the focused application is read and replaced.

use std::fmt;

use tokio_util::sync::CancellationToken;

use crate::error::WritingError;

/// A top-level window of the system, as the plugin keeps it between two
/// calls: the system's handle, held as a number, which no call dereferences.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Window(usize);

impl Window {
    /// The window of the system's handle `raw`.
    #[must_use]
    pub const fn new(raw: usize) -> Self {
        Self(raw)
    }

    /// The system's handle.
    #[must_use]
    pub const fn raw(self) -> usize {
        self.0
    }
}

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

    /// The window that has the focus; `None` when none has it, or on a
    /// system without a selection backend.
    fn focused(&self) -> Option<Window>;

    /// Gives the focus back to `window`: Jarvis's card takes it between the
    /// read of a selection and its replacement, and a paste goes to the
    /// window that has the focus.
    ///
    /// # Errors
    ///
    /// [`WritingError::FocusLost`] when the window is closed or the system
    /// keeps the focus elsewhere, [`WritingError::Unavailable`] on a system
    /// without a selection backend, and [`WritingError::Cancelled`] when
    /// `cancel` fires first.
    fn focus(&self, window: Window, cancel: &CancellationToken) -> Result<(), WritingError>;
}
