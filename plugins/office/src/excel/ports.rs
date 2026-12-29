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

/// The most digits a value may hold and still be written as a number: Excel
/// keeps 15 significant digits and zeroes the rest.
const MAX_NUMBER_DIGITS: usize = 15;

/// A value the model gives: a plain number when it reads as one, text
/// otherwise.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum CellValue {
    /// A finite number, written as a number.
    Number(f64),
    /// Text, written as text.
    Text(String),
}

impl CellValue {
    /// Reads a value: a plain number without a leading zero or `+` and at most
    /// 15 digits stays a number; anything else stays text.
    #[must_use]
    pub(crate) fn parse(text: String) -> Self {
        if is_plain_number(&text)
            && let Ok(number) = text.parse::<f64>()
            && number.is_finite()
        {
            Self::Number(number)
        } else {
            Self::Text(text)
        }
    }
}

/// Whether `text` is a plain decimal number without a leading zero or `+`,
/// and at most [`MAX_NUMBER_DIGITS`] digits.
fn is_plain_number(text: &str) -> bool {
    let body = text.strip_prefix('-').unwrap_or(text);
    let (whole, fraction) = match body.split_once('.') {
        Some((whole, fraction)) => {
            if fraction.is_empty() || !fraction.bytes().all(|byte| byte.is_ascii_digit()) {
                return false;
            }
            (whole, fraction)
        }
        None => (body, ""),
    };
    if whole.is_empty() || !whole.bytes().all(|byte| byte.is_ascii_digit()) {
        return false;
    }
    if whole.len() > 1 && whole.starts_with('0') {
        return false;
    }
    whole.len() + fraction.len() <= MAX_NUMBER_DIGITS
}

/// Prepares `text` for Excel's `Value2` property so Excel keeps it as text
/// without changing the cell's number format: any non-empty text starts with
/// an apostrophe prefix, which Excel consumes as its literal-text marker.
#[must_use]
pub(crate) fn com_text(text: &str) -> String {
    if text.is_empty() {
        String::new()
    } else {
        format!("'{text}")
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
    use super::{CellValue, com_text};

    #[test]
    fn a_value_that_reads_as_a_number_is_a_number() {
        assert_eq!(CellValue::parse("0".to_owned()), CellValue::Number(0.0));
        assert_eq!(CellValue::parse("42".to_owned()), CellValue::Number(42.0));
        assert_eq!(CellValue::parse("-1.5".to_owned()), CellValue::Number(-1.5));
        assert_eq!(CellValue::parse("0.5".to_owned()), CellValue::Number(0.5));
        assert_eq!(CellValue::parse("-0.5".to_owned()), CellValue::Number(-0.5));
        assert_eq!(
            CellValue::parse("123456789012345".to_owned()),
            CellValue::Number(123_456_789_012_345.0)
        );
        assert_eq!(
            CellValue::parse("1234567890.12345".to_owned()),
            CellValue::Number(1_234_567_890.123_45)
        );
    }

    #[test]
    fn leading_zeros_plus_signs_and_long_numbers_stay_text() {
        for text in [
            "007",
            "0612",
            "00",
            "-07",
            "00.5",
            "+33",
            "+1",
            "+0.5",
            "1234567890123456",
            "1234567890.123456",
            "-1234567890123456",
        ] {
            assert_eq!(
                CellValue::parse(text.to_owned()),
                CellValue::Text(text.to_owned()),
                "{text}"
            );
        }
    }

    #[test]
    fn anything_else_is_text() {
        assert_eq!(
            CellValue::parse("bonjour".to_owned()),
            CellValue::Text("bonjour".to_owned())
        );
        for text in ["NaN", "inf", " 42", "42 ", "", "-", ".5", "1.", "1e5"] {
            assert_eq!(
                CellValue::parse(text.to_owned()),
                CellValue::Text(text.to_owned()),
                "{text}"
            );
        }
    }

    #[test]
    fn com_text_prefixes_non_empty_text_with_an_apostrophe() {
        assert_eq!(com_text("bonjour"), "'bonjour");
        assert_eq!(com_text("0612"), "'0612");
        assert_eq!(com_text("+33"), "'+33");
        assert_eq!(com_text("'quoted"), "''quoted");
        assert_eq!(com_text(""), "");
    }
}
