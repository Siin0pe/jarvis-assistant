//! No `COM` Excel on this system: every tool says so instead of guessing.

use tokio_util::sync::CancellationToken;

use super::ports::{CellWrite, Excel, Sheet};
use crate::document::{OpenDocument, Selector};
use crate::error::OfficeError;

/// The implementation of [`Excel`] on Linux and macOS.
#[derive(Debug)]
pub(crate) struct SystemExcel;

impl Excel for SystemExcel {
    fn list_open(&self) -> Result<Vec<OpenDocument>, OfficeError> {
        Err(OfficeError::Unavailable(std::env::consts::OS))
    }

    fn read(
        &self,
        _selector: &Selector,
        _sheet: Option<&str>,
        _range: Option<&str>,
    ) -> Result<Vec<Sheet>, OfficeError> {
        Err(OfficeError::Unavailable(std::env::consts::OS))
    }

    fn write(
        &self,
        _selector: &Selector,
        _write: &CellWrite,
        _cancel: &CancellationToken,
    ) -> Result<String, OfficeError> {
        Err(OfficeError::Unavailable(std::env::consts::OS))
    }
}
