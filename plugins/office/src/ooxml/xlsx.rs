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

use std::path::PathBuf;

use tokio_util::sync::CancellationToken;

use jarvis_ooxml::package::Package;

use self::book::Book;
use crate::error::OfficeError;
use crate::excel::{CellContent, CellValue, CellWrite};

pub(crate) use self::read::read;

/// The file at `path`, canonical, when it is an Excel workbook by its name.
///
/// # Errors
///
/// [`OfficeError::Path`] when the path cannot be resolved, and
/// [`OfficeError::Invalid`] when it is not a `.xlsx` or `.xlsm` file.
fn workbook_path(path: &str) -> Result<PathBuf, OfficeError> {
    let canonical = std::fs::canonicalize(path).map_err(|source| OfficeError::Path {
        path: path.to_owned(),
        source,
    })?;
    let known = canonical
        .extension()
        .and_then(std::ffi::OsStr::to_str)
        .is_some_and(|extension| {
            extension.eq_ignore_ascii_case("xlsx") || extension.eq_ignore_ascii_case("xlsm")
        });
    if !known || !canonical.is_file() {
        return Err(OfficeError::Invalid(format!(
            "{path:?} is not a .xlsx or .xlsm file"
        )));
    }
    Ok(canonical)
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
    let path = workbook_path(path)?;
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
