//! No `COM` Word on this system: every tool says so instead of guessing.

use tokio_util::sync::CancellationToken;

use super::ports::Word;
use crate::document::{OpenDocument, Selector};
use crate::edit::EditPlan;
use crate::error::OfficeError;

/// The implementation of [`Word`] on Linux and macOS.
#[derive(Debug)]
pub(crate) struct SystemWord;

impl Word for SystemWord {
    fn list_open(&self) -> Result<Vec<OpenDocument>, OfficeError> {
        Err(OfficeError::Unavailable(std::env::consts::OS))
    }

    fn read(&self, _selector: &Selector) -> Result<String, OfficeError> {
        Err(OfficeError::Unavailable(std::env::consts::OS))
    }

    fn edit(
        &self,
        _selector: &Selector,
        _plan: &EditPlan,
        _cancel: &CancellationToken,
    ) -> Result<Vec<String>, OfficeError> {
        Err(OfficeError::Unavailable(std::env::consts::OS))
    }
}
