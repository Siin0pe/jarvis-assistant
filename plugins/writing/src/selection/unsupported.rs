//! No selection backend on this system: every tool says so instead of
//! guessing.

use tokio_util::sync::CancellationToken;

use super::ports::{Selection, Window};
use crate::error::WritingError;

/// The implementation of [`Selection`] on Linux and macOS.
#[derive(Debug, Default)]
pub struct SystemSelection;

impl SystemSelection {
    /// The backend of this system.
    #[must_use]
    pub const fn new() -> Self {
        Self
    }
}

impl Selection for SystemSelection {
    fn read(&self, _cancel: &CancellationToken) -> Result<String, WritingError> {
        Err(WritingError::Unavailable(std::env::consts::OS))
    }

    fn replace(
        &self,
        _expected: &str,
        _text: &str,
        _cancel: &CancellationToken,
    ) -> Result<(), WritingError> {
        Err(WritingError::Unavailable(std::env::consts::OS))
    }

    fn focused(&self) -> Option<Window> {
        None
    }

    fn focus(&self, _window: Window, _cancel: &CancellationToken) -> Result<(), WritingError> {
        Err(WritingError::Unavailable(std::env::consts::OS))
    }
}
