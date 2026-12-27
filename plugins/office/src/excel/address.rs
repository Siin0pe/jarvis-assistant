//! Excel's `A1` references, checked before an argument reaches the workbook.

use std::fmt;

use crate::error::OfficeError;

/// Excel's last row and last column (`XFD1048576`).
const MAX_ROW: u32 = 1_048_576;
const MAX_COLUMN: u32 = 16_384;

/// The most cells one read visits, in a file as in Excel itself.
pub(crate) const MAX_CELLS: u64 = 5_000;

/// One cell's place in Excel's grid, 1-based; ordered by row, then column.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Position {
    pub(crate) row: u32,
    pub(crate) column: u32,
}

impl Position {
    /// Reads an `A1` address; `None` outside Excel's grid.
    #[must_use]
    pub(crate) fn parse(text: &str) -> Option<Self> {
        let text = text.trim_prefix('$');
        let column_end = text.find(|character: char| !character.is_ascii_alphabetic())?;
        let (letters, rest) = text.split_at(column_end);
        if letters.is_empty() || letters.len() > 3 {
            return None;
        }
        let row = rest.trim_prefix('$');
        if row.is_empty() || !row.bytes().all(|byte| byte.is_ascii_digit()) {
            return None;
        }
        let mut column = 0_u32;
        for byte in letters.bytes() {
            let digit = u32::from(byte.to_ascii_uppercase() - b'A' + 1);
            column = column.checked_mul(26)?.checked_add(digit)?;
        }
        let row: u32 = row.parse().ok()?;
        ((1..=MAX_ROW).contains(&row) && (1..=MAX_COLUMN).contains(&column))
            .then_some(Self { row, column })
    }
}

impl fmt::Display for Position {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let column = i32::try_from(self.column).map_or_else(|_| String::new(), column_name);
        write!(f, "{column}{}", self.row)
    }
}

/// A rectangle of cells, its corners in any order when it is read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Area {
    pub(crate) first: Position,
    pub(crate) last: Position,
}

impl Area {
    /// Reads `A1` or `A1:B2`; `None` outside Excel's grid.
    #[must_use]
    pub(crate) fn parse(text: &str) -> Option<Self> {
        let (one, other) = text.split_once(':').unwrap_or((text, text));
        let (one, other) = (Position::parse(one)?, Position::parse(other)?);
        Some(Self {
            first: Position {
                row: one.row.min(other.row),
                column: one.column.min(other.column),
            },
            last: Position {
                row: one.row.max(other.row),
                column: one.column.max(other.column),
            },
        })
    }

    #[must_use]
    pub(crate) fn contains(&self, at: Position) -> bool {
        (self.first.row..=self.last.row).contains(&at.row)
            && (self.first.column..=self.last.column).contains(&at.column)
    }

    #[must_use]
    pub(crate) fn rows(&self) -> u32 {
        self.last.row - self.first.row + 1
    }

    #[must_use]
    pub(crate) fn columns(&self) -> u32 {
        self.last.column - self.first.column + 1
    }

    /// Refuses an area of more than [`MAX_CELLS`].
    ///
    /// # Errors
    ///
    /// [`OfficeError::Invalid`], which asks for a smaller range.
    pub(crate) fn check_size(&self) -> Result<(), OfficeError> {
        if u64::from(self.rows()) * u64::from(self.columns()) > MAX_CELLS {
            return Err(OfficeError::Invalid(format!(
                "the range holds more than {MAX_CELLS} cells: read a smaller one"
            )));
        }
        Ok(())
    }
}

impl fmt::Display for Area {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.first == self.last {
            write!(f, "{}", self.first)
        } else {
            write!(f, "{}:{}", self.first, self.last)
        }
    }
}

/// Checks that `text` is one cell address, for example `A1` or `$B$2`.
///
/// # Errors
///
/// [`OfficeError::Invalid`] when it is not an `A1` reference inside Excel's
/// grid.
pub(crate) fn check_cell(text: &str) -> Result<Position, OfficeError> {
    Position::parse(text).ok_or_else(|| {
        OfficeError::Invalid(format!("{text:?} is not an Excel cell address like A1"))
    })
}

/// Checks that `text` is one cell address or a range of two, `A1` or
/// `A1:B2`.
///
/// # Errors
///
/// [`OfficeError::Invalid`] when either side is not an `A1` reference inside
/// Excel's grid.
pub(crate) fn check_range(text: &str) -> Result<Area, OfficeError> {
    Area::parse(text).ok_or_else(|| {
        OfficeError::Invalid(format!("{text:?} is not an Excel range like A1 or A1:B2"))
    })
}

/// A column's letters, 1-based: 1 is `A`, 27 is `AA`.
#[must_use]
pub(crate) fn column_name(mut column: i32) -> String {
    let mut name = String::new();
    while column > 0 {
        let remainder = (column - 1) % 26;
        let letter = u8::try_from(remainder).map_or(b'A', |offset| b'A' + offset);
        name.insert(0, char::from(letter));
        column = (column - 1) / 26;
    }
    name
}

#[cfg(test)]
mod tests {
    use super::{Area, Position, check_cell, check_range, column_name};

    #[test]
    fn a_cell_inside_the_grid_is_accepted() {
        for address in ["A1", "b2", "$C$3", "XFD1048576"] {
            assert!(check_cell(address).is_ok(), "{address}");
        }
    }

    #[test]
    fn what_is_not_one_cell_is_refused() {
        for address in ["", "A", "1", "A0", "A1B", "XFE1", "A1048577", "A1:B2", "$"] {
            assert!(check_cell(address).is_err(), "{address}");
        }
    }

    #[test]
    fn a_range_is_two_cells() {
        assert!(check_range("A1:B2").is_ok());
        assert!(check_range("$A$1").is_ok());
        assert!(check_range("A1:B2:C3").is_err());
        assert!(check_range("A1:").is_err());
    }

    #[test]
    fn an_area_reads_its_corners_in_any_order_and_writes_them_back() {
        let area = Area::parse("$C$4:a2").expect("a range");
        assert_eq!(area.to_string(), "A2:C4");
        assert_eq!((area.rows(), area.columns()), (3, 3));
        assert!(area.contains(Position::parse("B3").expect("a cell")));
        assert!(!area.contains(Position::parse("D3").expect("a cell")));
        assert_eq!(Area::parse("B2").expect("a cell").to_string(), "B2");
    }

    #[test]
    fn an_area_past_the_most_a_read_visits_is_refused() {
        assert!(
            Area::parse("A1:A5000")
                .expect("a range")
                .check_size()
                .is_ok()
        );
        assert!(
            Area::parse("A1:A5001")
                .expect("a range")
                .check_size()
                .is_err()
        );
        let whole = Area::parse("A1:XFD1048576").expect("the grid");
        assert!(whole.check_size().is_err());
    }

    #[test]
    fn a_columns_name_follows_its_number() {
        assert_eq!(column_name(1), "A");
        assert_eq!(column_name(26), "Z");
        assert_eq!(column_name(27), "AA");
        assert_eq!(column_name(52), "AZ");
        assert_eq!(column_name(16_384), "XFD");
        assert_eq!(column_name(0), "");
    }
}
