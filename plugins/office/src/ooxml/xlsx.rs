//! An Excel file read and changed as `OOXML`, without Office.
//!
//! `calamine` reads the values. A change goes through the tree of
//! `jarvis-ooxml` instead of a spreadsheet library: only the sheet, the
//! workbook's own part and the calculation chain are touched, and every chart,
//! rule and sparkline stays as it was (ADR-0119).

mod book;
mod cell;
mod read;

#[cfg(test)]
mod tests;

use tokio_util::sync::CancellationToken;

use jarvis_ooxml::package::Package;

use self::book::Book;
use super::path::office_file;
use crate::error::OfficeError;
use crate::excel::{Area, CellContent, CellValue, CellWrite, Sheet};

/// A workbook, without or with macros.
const EXTENSIONS: [&str; 2] = ["xlsx", "xlsm"];

/// Every sheet's summary, or the cells of one range, of a closed workbook.
///
/// # Errors
///
/// [`OfficeError::Path`] when the path cannot be resolved,
/// [`OfficeError::Invalid`] when it is not an Excel file or the range is too
/// large, [`OfficeError::NoSheet`], and [`OfficeError::Document`] or
/// [`OfficeError::Io`] when the file cannot be read.
pub(crate) fn read(
    path: &str,
    sheet: Option<&str>,
    range: Option<Area>,
) -> Result<Vec<Sheet>, OfficeError> {
    read::read(office_file(path, &EXTENSIONS)?, sheet, range)
}

/// Sets one cell of a closed workbook, keeping its formatting.
///
/// # Errors
///
/// Those of [`read()`], [`OfficeError::NoSheet`], [`OfficeError::Invalid`] for
/// a cell whose change would break the workbook or a value Excel cannot hold,
/// [`OfficeError::Cancelled`] when the call is cancelled before the file is
/// written, and [`OfficeError::Io`] when the file cannot be replaced.
pub(crate) fn write(
    path: &str,
    write: &CellWrite,
    cancel: &CancellationToken,
) -> Result<String, OfficeError> {
    let path = office_file(path, &EXTENSIONS)?;
    let mut book = Book::open(Package::new(path))?;
    let part = book.sheet_part(&write.sheet)?;
    let mut sheet = book.load(&part)?;
    let root = sheet
        .root_mut()
        .filter(|root| root.name == "worksheet")
        .ok_or_else(|| book.unreadable(format!("{part} is not a sheet this plugin can change")))?;
    cell::check(root, write.cell)?;
    book.check_tables(&part, write.cell)?;
    cell::set(root, write.cell, &write.content)?;
    cell::forget_results(root);
    book.recalculate_when_opened()?;
    if cancel.is_cancelled() {
        return Err(OfficeError::Cancelled);
    }
    book.save(&part, &sheet)?;
    let written = match &write.content {
        CellContent::Value(CellValue::Number(number)) => format!("the number {number}"),
        CellContent::Value(CellValue::Text(text)) => format!("the text {text:?}"),
        CellContent::Formula(formula) => format!("the formula {formula:?}"),
    };
    Ok(format!(
        "Wrote {written} to {}!{} in the file. Its formulas are computed again when a \
         spreadsheet opens it: until then, give no result that depends on this cell.",
        write.sheet, write.cell
    ))
}
