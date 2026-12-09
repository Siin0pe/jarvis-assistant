//! Excel's `A1` references, checked before an argument reaches the workbook.

use crate::error::OfficeError;

/// Excel's last row and last column (`XFD1048576`).
const MAX_ROW: u32 = 1_048_576;
const MAX_COLUMN: u32 = 16_384;

/// Checks that `text` is one cell address, for example `A1` or `$B$2`.
///
/// # Errors
///
/// [`OfficeError::Invalid`] when it is not an `A1` reference inside Excel's
/// grid.
pub(crate) fn check_cell(text: &str) -> Result<(), OfficeError> {
    if cell_position(text).is_some() {
        Ok(())
    } else {
        Err(OfficeError::Invalid(format!(
            "{text:?} is not an Excel cell address like A1"
        )))
    }
}

/// Checks that `text` is one cell address or a range of two, `A1` or
/// `A1:B2`.
///
/// # Errors
///
/// [`OfficeError::Invalid`] when either side is not an `A1` reference inside
/// Excel's grid.
pub(crate) fn check_range(text: &str) -> Result<(), OfficeError> {
    match text.split_once(':') {
        Some((first, last)) => {
            check_cell(first)?;
            check_cell(last)
        }
        None => check_cell(text),
    }
}

/// One cell's row and column, both 1-based.
fn cell_position(text: &str) -> Option<(u32, u32)> {
    let text = text.strip_prefix('$').unwrap_or(text);
    let column_end = text.find(|character: char| !character.is_ascii_alphabetic())?;
    let (letters, rest) = text.split_at(column_end);
    if letters.is_empty() || letters.len() > 3 {
        return None;
    }
    let row = rest.strip_prefix('$').unwrap_or(rest);
    if row.is_empty() || !row.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    let mut column = 0_u32;
    for byte in letters.bytes() {
        let digit = u32::from(byte.to_ascii_uppercase() - b'A' + 1);
        column = column.checked_mul(26)?.checked_add(digit)?;
    }
    let row: u32 = row.parse().ok()?;
    if !(1..=MAX_ROW).contains(&row) || !(1..=MAX_COLUMN).contains(&column) {
        return None;
    }
    Some((row, column))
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
    use super::*;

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
    fn a_columns_name_follows_its_number() {
        assert_eq!(column_name(1), "A");
        assert_eq!(column_name(26), "Z");
        assert_eq!(column_name(27), "AA");
        assert_eq!(column_name(52), "AZ");
        assert_eq!(column_name(16_384), "XFD");
        assert_eq!(column_name(0), "");
    }
}
