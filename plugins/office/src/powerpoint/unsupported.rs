//! No `COM` `PowerPoint` on this system: every tool says so instead of
//! guessing.

use tokio_util::sync::CancellationToken;

use super::ports::{PowerPoint, PresentationEdit, Slide};
use crate::document::{OpenDocument, Selector};
use crate::error::OfficeError;

/// The implementation of [`PowerPoint`] on Linux and macOS.
#[derive(Debug)]
pub(crate) struct SystemPowerPoint;

impl PowerPoint for SystemPowerPoint {
    fn list_open(&self) -> Result<Vec<OpenDocument>, OfficeError> {
        Err(OfficeError::Unavailable(std::env::consts::OS))
    }

    fn read(&self, _selector: &Selector, _slide: Option<i32>) -> Result<Vec<Slide>, OfficeError> {
        Err(OfficeError::Unavailable(std::env::consts::OS))
    }

    fn edit(
        &self,
        _selector: &Selector,
        _edit: &PresentationEdit,
        _cancel: &CancellationToken,
    ) -> Result<String, OfficeError> {
        Err(OfficeError::Unavailable(std::env::consts::OS))
    }
}
