//! A typed request, the shortest way to write `turn.submit`.

use super::Command;

impl Command {
    /// `turn.submit` with `text` and no file.
    #[must_use]
    pub fn typed(text: String) -> Self {
        Self::TurnSubmit {
            text,
            attachments: None,
        }
    }
}
