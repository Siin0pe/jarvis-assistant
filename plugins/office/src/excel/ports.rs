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

/// The most digits a number may hold: Excel
/// keeps 15 significant digits and zeroes the rest.
const MAX_NUMBER_DIGITS: usize = 15;

/// A value to write, of the kind the model said.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum CellValue {
    /// A finite number, written as a number.
    Number(f64),
    /// Text, written as text.
    Text(String),
}

impl CellValue {
    /// The number `text` writes: digits, an optional `-`, and `.` or `,`
    /// before the decimals.
    ///
    /// # Errors
    ///
    /// [`OfficeError::Invalid`] when `text` is not written that way, starts
    /// with a zero a number would lose, or holds more than
    /// [`MAX_NUMBER_DIGITS`] digits.
    pub(crate) fn number(text: &str) -> Result<Self, OfficeError> {
        let not_a_number = || {
            OfficeError::Invalid(format!(
                "{text:?} is not a number: digits, an optional '-', and '.' or ',' before \
                 the decimals"
            ))
        };
        let body = text.strip_prefix('-').unwrap_or(text);
        let (whole, fraction) = match body.split_once(['.', ',']) {
            Some((whole, fraction)) if !fraction.is_empty() => (whole, fraction),
            Some(_) => return Err(not_a_number()),
            None => (body, ""),
        };
        let digits = |part: &str| part.bytes().all(|byte| byte.is_ascii_digit());
        if whole.is_empty() || !digits(whole) || !digits(fraction) {
            return Err(not_a_number());
        }
        if whole.len() > 1 && whole.starts_with('0') {
            return Err(OfficeError::Invalid(format!(
                "a number would lose the leading zero of {text:?}"
            )));
        }
        let count = whole.len() + fraction.len();
        if count > MAX_NUMBER_DIGITS {
            return Err(OfficeError::Invalid(format!(
                "Excel keeps {MAX_NUMBER_DIGITS} digits of a number, {text:?} has {count}"
            )));
        }
        let number = text
            .replace(',', ".")
            .parse()
            .map_err(|_unreadable| not_a_number())?;
        Ok(Self::Number(number))
    }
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
    fn a_number_takes_a_point_or_a_comma() {
        for (text, number) in [
            ("0", 0.0),
            ("42", 42.0),
            ("-1.5", -1.5),
            ("12,5", 12.5),
            ("-0,5", -0.5),
            ("123456789012345", 123_456_789_012_345.0),
            ("1234567890,12345", 1_234_567_890.123_45),
        ] {
            assert_eq!(
                CellValue::number(text).expect(text),
                CellValue::Number(number),
                "{text}"
            );
        }
    }

    #[test]
    fn a_number_of_more_than_15_digits_is_refused_with_its_reason() {
        for text in ["1234567890123456", "1234567890,123456", "-1234567890123456"] {
            let error = CellValue::number(text).expect_err(text).to_string();
            assert!(error.contains("Excel keeps 15 digits"), "{text}: {error}");
        }
    }

    #[test]
    fn a_leading_zero_is_not_a_number() {
        for text in ["007", "0612345678", "00", "-07", "00,5"] {
            let error = CellValue::number(text).expect_err(text).to_string();
            assert!(error.contains("leading zero"), "{text}: {error}");
        }
    }

    #[test]
    fn anything_else_is_not_a_number() {
        for text in [
            "bonjour", "+33", "06 12", "NaN", "inf", " 42", "42 ", "", "-", ".5", "1.", "1,",
            "1,000,5", "1e5",
        ] {
            let error = CellValue::number(text).expect_err(text).to_string();
            assert!(error.contains("is not a number"), "{text}: {error}");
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
