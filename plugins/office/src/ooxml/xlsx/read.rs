//! A closed workbook's sheets and cells, read by `calamine`.

use std::fs::File;
use std::io::BufReader;
use std::path::PathBuf;

use calamine::{Data, Range, Reader as _, SheetType, Xlsx};

use jarvis_ooxml::package::Package;
use jarvis_ooxml::sheet::cell_text;

use super::book::Book;
use crate::error::OfficeError;
use crate::excel::{Area, Cell, Position, Sheet};

/// Every sheet's summary, or the cells of one range.
///
/// # Errors
///
/// [`OfficeError::Invalid`] when the range is too large, [`OfficeError::NoSheet`], and [`OfficeError::Document`] or
/// [`OfficeError::Io`] when the file cannot be read.
pub(super) fn read(
    path: PathBuf,
    sheet: Option<&str>,
    range: Option<Area>,
) -> Result<Vec<Sheet>, OfficeError> {
    if let Some(range) = range {
        range.check_size()?;
    }
    let package = Package::new(path);
    // `calamine` decompresses a part whatever its size.
    package.check_xml_parts()?;
    let file = File::open(package.path()).map_err(|source| OfficeError::Io {
        path: package.path().to_string_lossy().into_owned(),
        source,
    })?;
    let book = Book::open(package)?;
    let refused = |error: calamine::XlsxError| book.unreadable(error.to_string());
    let mut workbook = Xlsx::new(BufReader::new(file)).map_err(refused)?;
    let wanted = sheet.map(str::to_lowercase);
    let names: Vec<String> = workbook
        .sheets_metadata()
        .iter()
        .filter(|sheet| sheet.typ == SheetType::WorkSheet)
        .map(|sheet| sheet.name.clone())
        .filter(|name| {
            wanted
                .as_ref()
                .is_none_or(|wanted| name.to_lowercase() == *wanted)
        })
        .collect();
    if let (Some(sheet), true) = (sheet, names.is_empty()) {
        return Err(OfficeError::NoSheet(sheet.to_owned()));
    }
    let old_results = book.awaits_calculation();
    names
        .into_iter()
        .map(|name| {
            let values = workbook.worksheet_range(&name).map_err(refused)?;
            let cells = match range {
                Some(range) if old_results => {
                    let formulas = workbook.worksheet_formula(&name).map_err(refused)?;
                    Some(cells(&values, Some(&formulas), range))
                }
                Some(range) => Some(cells(&values, None, range)),
                None => None,
            };
            Ok(summary(name, &values, cells))
        })
        .collect()
}

/// One sheet as the tool answers it.
fn summary(name: String, values: &Range<Data>, cells: Option<Vec<Cell>>) -> Sheet {
    let used = values.start().zip(values.end()).map(|(first, last)| Area {
        first: position(first),
        last: position(last),
    });
    let count = |size: Option<u32>| size.and_then(|size| i32::try_from(size).ok()).unwrap_or(0);
    Sheet {
        name,
        used_range: used.map_or_else(|| "empty".to_owned(), |used| used.to_string()),
        rows: count(used.map(|used| used.rows())),
        columns: count(used.map(|used| used.columns())),
        cells,
    }
}

/// `calamine` counts from zero, row first.
fn position((row, column): (u32, u32)) -> Position {
    Position {
        row: row + 1,
        column: column + 1,
    }
}

/// The cells of `range` that hold something. With `formulas`, a computed cell
/// answers its formula: the result beside it may be from before a change, and
/// an old total must never pass for the new one.
fn cells(values: &Range<Data>, formulas: Option<&Range<String>>, range: Area) -> Vec<Cell> {
    let mut found = Vec::new();
    for row in range.first.row..=range.last.row {
        for column in range.first.column..=range.last.column {
            let at = (row - 1, column - 1);
            let formula = formulas
                .and_then(|formulas| formulas.get_value(at))
                .filter(|formula| !formula.is_empty());
            let text = match (formula, values.get_value(at)) {
                (Some(formula), _) => format!("={formula} (not computed yet)"),
                (None, Some(value)) => cell_text(value),
                (None, None) => continue,
            };
            if !text.is_empty() {
                found.push(Cell {
                    address: Position { row, column }.to_string(),
                    text,
                });
            }
        }
    }
    found
}
