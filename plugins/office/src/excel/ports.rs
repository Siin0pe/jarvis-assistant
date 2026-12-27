//! The seam between the Excel tools and a workbook.

use std::fmt;

use tokio_util::sync::CancellationToken;

use super::address::Position;
use crate::document::{OpenDocument, Selector};
use crate::error::OfficeError;

/// One cell that holds text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Cell {
    /// Its `A1` address, for example `B2`.
    pub(crate) address: String,
    /// Its displayed text.
    pub(crate) text: String,
}

/// One sheet, and the cells read from it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Sheet {
    /// Its name, as Excel shows it.
    pub(crate) name: String,
    /// Its used range, for example `A1:F42`.
    pub(crate) used_range: String,
    /// How many rows the used range has.
    pub(crate) rows: i32,
    /// How many columns the used range has.
    pub(crate) columns: i32,
    /// The cells read, when the call named a range; `None` for the sheet's
    /// summary alone.
    pub(crate) cells: Option<Vec<Cell>>,
}

/// A value the model gives: a number when it reads as one, text otherwise.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum CellValue {
    /// A finite number, written as a number.
    Number(f64),
    /// Text, written as text.
    Text(String),
}

impl CellValue {
    /// Reads a value: a finite number stays a number, anything else is text.
    #[must_use]
    pub(crate) fn parse(text: String) -> Self {
        match text.parse::<f64>() {
            Ok(number) if number.is_finite() => Self::Number(number),
            _ => Self::Text(text),
        }
    }
}

/// What one cell is set to.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum CellContent {
    /// A value, number or text.
    Value(CellValue),
    /// A formula, starting with `=`.
    Formula(String),
}

/// One cell to write.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct CellWrite {
    /// The sheet's name.
    pub(crate) sheet: String,
    /// The cell's place.
    pub(crate) cell: Position,
    /// What the cell is set to.
    pub(crate) content: CellContent,
}

/// The open workbooks a tool may read or change.
pub(crate) trait Excel: fmt::Debug + Send + Sync {
    /// The Excel workbooks that are open, in Excel's order.
    ///
    /// # Errors
    ///
    /// `OfficeError::Unavailable` on a system without `COM` Excel,
    /// `OfficeError::NotRunning` when Excel is not started, and
    /// `OfficeError::App` when Excel refuses the listing.
    fn list_open(&self) -> Result<Vec<OpenDocument>, OfficeError>;

    /// Every sheet's summary, or the cells of one range.
    ///
    /// `sheet` names the sheet to keep; `range` is an `A1` reference whose
    /// cells are read.
    ///
    /// # Errors
    ///
    /// `OfficeError::NoDocument` when nothing matches,
    /// `OfficeError::NoSheet` when the sheet does not exist, the errors of
    /// [`Excel::list_open`], and `OfficeError::App` when Excel refuses the
    /// read.
    fn read(
        &self,
        selector: &Selector,
        sheet: Option<&str>,
        range: Option<&str>,
    ) -> Result<Vec<Sheet>, OfficeError>;

    /// Sets one cell's value or formula, keeping the cell's formatting.
    ///
    /// # Errors
    ///
    /// `OfficeError::NoDocument` when nothing matches,
    /// `OfficeError::NoSheet` when the sheet does not exist, the errors of
    /// [`Excel::list_open`], `OfficeError::App` when Excel refuses the write,
    /// and `OfficeError::Cancelled` when the call is cancelled before the
    /// write.
    fn write(
        &self,
        selector: &Selector,
        write: &CellWrite,
        cancel: &CancellationToken,
    ) -> Result<String, OfficeError>;
}

#[cfg(test)]
mod tests {
    use super::CellValue;

    #[test]
    fn a_value_that_reads_as_a_number_is_a_number() {
        assert_eq!(CellValue::parse("42".to_owned()), CellValue::Number(42.0));
        assert_eq!(CellValue::parse("-1.5".to_owned()), CellValue::Number(-1.5));
        assert_eq!(CellValue::parse("007".to_owned()), CellValue::Number(7.0));
    }

    #[test]
    fn anything_else_is_text() {
        assert_eq!(
            CellValue::parse("bonjour".to_owned()),
            CellValue::Text("bonjour".to_owned())
        );
        for text in ["NaN", "inf", " 42", ""] {
            assert_eq!(
                CellValue::parse(text.to_owned()),
                CellValue::Text(text.to_owned()),
                "{text}"
            );
        }
    }
}
