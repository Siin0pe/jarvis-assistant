//! Why a selection could not be read or replaced.

/// A refused or failed writing operation, as the model reads it. It never
/// holds the selected or the new text: the plugin does not log user content.
#[derive(Debug, thiserror::Error)]
pub enum WritingError {
    /// No UI Automation or clipboard on this system, or no text selected.
    #[error("unavailable on this system: {0}")]
    Unavailable(&'static str),
    /// The application has the focus but nothing is selected.
    #[error("no text is selected")]
    NoSelection,
    /// The selection is no longer the text the model was shown.
    #[error("the selected text changed since it was read")]
    SelectionChanged,
    /// The application where the text is selected cannot have the focus
    /// back: it is closed, or the system keeps the focus elsewhere. The paste
    /// would go to another window.
    #[error(
        "the application where the text is selected could not get the focus back: \
         ask the user to click in it, keep the text selected, then try again"
    )]
    FocusLost,
    /// The system refused the clipboard or the synthetic paste.
    #[error("the clipboard could not be used: {0}")]
    Clipboard(String),
    /// The call was cancelled before it started, or between two side effects.
    #[error("the call was cancelled")]
    Cancelled,
}
