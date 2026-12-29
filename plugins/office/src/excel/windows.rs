//! Excel through `COM`, the way its object model is meant to be driven from a
//! script: a workbook's sheets are listed and a range's cells are read cell
//! by cell, so no whole sheet is rewritten; one cell is set by its `Value2`
//! or `Formula`, which keeps its formatting.
//!
//! Every call runs on the blocking pool of the `MCP` server, so its `COM`
//! apartment is initialized and released on that same thread, as
//! Word's is.

use tokio_util::sync::CancellationToken;

use super::address::{MAX_CELLS, column_name};
use super::ports::{Cell, CellContent, CellValue, CellWrite, Excel, Sheet, com_text};
use crate::com::{Dispatch, Value, with_app};
use crate::document::{Kind, OpenDocument, Selector};
use crate::error::OfficeError;
use crate::paths::matches;

/// Excel's automation name, and how a refusal names it.
const PROGID: &str = "Excel.Application";
const APP: &str = "Excel";

/// The implementation of [`Excel`] over `COM`.
#[derive(Debug)]
pub(crate) struct SystemExcel;

impl Excel for SystemExcel {
    fn list_open(&self) -> Result<Vec<OpenDocument>, OfficeError> {
        with_app(PROGID, APP, |application| {
            let workbooks = application.get("Workbooks")?.object()?;
            open_workbooks(&workbooks)
        })
    }

    fn read(
        &self,
        selector: &Selector,
        sheet: Option<&str>,
        range: Option<&str>,
    ) -> Result<Vec<Sheet>, OfficeError> {
        with_app(PROGID, APP, |application| {
            let workbook = find_workbook(application, selector)?;
            let collection = workbook.get("Worksheets")?.object()?;
            let count = collection.get("Count")?.count()?;
            let mut selected = Vec::new();
            for index in 1..=count {
                let worksheet = collection
                    .get_with("Item", vec![Value::integer(index)])?
                    .object()?;
                let name = worksheet.get("Name")?.text()?;
                if let Some(wanted) = sheet
                    && name.to_lowercase() != wanted.to_lowercase()
                {
                    continue;
                }
                selected.push((worksheet, name));
            }
            if let Some(wanted) = sheet
                && selected.is_empty()
            {
                return Err(OfficeError::NoSheet(wanted.to_owned()));
            }
            selected
                .into_iter()
                .map(|(worksheet, name)| read_sheet(&worksheet, name, range))
                .collect()
        })
    }

    fn write(
        &self,
        selector: &Selector,
        write: &CellWrite,
        cancel: &CancellationToken,
    ) -> Result<String, OfficeError> {
        with_app(PROGID, APP, |application| {
            let workbook = find_workbook(application, selector)?;
            let collection = workbook.get("Worksheets")?.object()?;
            let worksheet = find_sheet(&collection, &write.sheet)?;
            if cancel.is_cancelled() {
                return Err(OfficeError::Cancelled);
            }
            let range = worksheet
                .get_with("Range", vec![Value::string(&write.cell.to_string())])?
                .object()?;
            if cancel.is_cancelled() {
                return Err(OfficeError::Cancelled);
            }
            let written = match &write.content {
                CellContent::Value(CellValue::Number(number)) => {
                    range.put("Value2", Value::number(*number))?;
                    format!("the number {number}")
                }
                CellContent::Value(CellValue::Text(text)) => {
                    let literal = com_text(text);
                    range.put("Value2", Value::string(&literal))?;
                    format!("the text {text:?}")
                }
                CellContent::Formula(formula) => {
                    range.put("Formula", Value::string(formula))?;
                    format!("the formula {formula:?}")
                }
            };
            Ok(format!(
                "Wrote {written} to {}!{}.",
                write.sheet, write.cell
            ))
        })
    }
}

/// The open workbooks, in Excel's order.
fn open_workbooks(collection: &Dispatch) -> Result<Vec<OpenDocument>, OfficeError> {
    let count = collection.get("Count")?.count()?;
    let mut open = Vec::new();
    for index in 1..=count {
        let workbook = collection
            .get_with("Item", vec![Value::integer(index)])?
            .object()?;
        open.push(OpenDocument {
            kind: Kind::Excel,
            name: workbook.get("Name")?.text()?,
            path: workbook.get("FullName")?.text()?,
        });
    }
    Ok(open)
}

/// The open workbook `selector` names.
fn find_workbook(application: &Dispatch, selector: &Selector) -> Result<Dispatch, OfficeError> {
    let collection = application.get("Workbooks")?.object()?;
    let count = collection.get("Count")?.count()?;
    for index in 1..=count {
        let workbook = collection
            .get_with("Item", vec![Value::integer(index)])?
            .object()?;
        if matches(
            selector,
            &workbook.get("Name")?.text()?,
            &workbook.get("FullName")?.text()?,
        )? {
            return Ok(workbook);
        }
    }
    Err(OfficeError::NoDocument(selector.describe()))
}

/// The sheet `name` names, as Excel compares sheet names (without case).
fn find_sheet(collection: &Dispatch, name: &str) -> Result<Dispatch, OfficeError> {
    let count = collection.get("Count")?.count()?;
    let wanted = name.to_lowercase();
    for index in 1..=count {
        let worksheet = collection
            .get_with("Item", vec![Value::integer(index)])?
            .object()?;
        if worksheet.get("Name")?.text()?.to_lowercase() == wanted {
            return Ok(worksheet);
        }
    }
    Err(OfficeError::NoSheet(name.to_owned()))
}

/// One sheet's used range, and the cells of `range` when it is given.
fn read_sheet(
    worksheet: &Dispatch,
    name: String,
    range: Option<&str>,
) -> Result<Sheet, OfficeError> {
    let used = worksheet.get("UsedRange")?.object()?;
    let first_row = used.get("Row")?.count()?;
    let first_column = used.get("Column")?.count()?;
    let rows = used.get("Rows")?.object()?.get("Count")?.count()?;
    let columns = used.get("Columns")?.object()?.get("Count")?.count()?;
    let used_range = address_range(first_row, first_column, rows, columns);
    let cells = match range {
        Some(range) => Some(read_range(worksheet, range)?),
        None => None,
    };
    Ok(Sheet {
        name,
        used_range,
        rows,
        columns,
        cells,
    })
}

/// The cells one `A1` range holds, empty ones left out.
fn read_range(worksheet: &Dispatch, range: &str) -> Result<Vec<Cell>, OfficeError> {
    let selected = worksheet
        .get_with("Range", vec![Value::string(range)])?
        .object()?;
    let first_row = selected.get("Row")?.count()?;
    let first_column = selected.get("Column")?.count()?;
    let rows = selected.get("Rows")?.object()?.get("Count")?.count()?;
    let columns = selected.get("Columns")?.object()?.get("Count")?.count()?;
    // Each cell is a `COM` call.
    if i64::from(rows) * i64::from(columns) > i64::try_from(MAX_CELLS).unwrap_or(i64::MAX) {
        return Err(OfficeError::Invalid(format!(
            "the range holds more than {MAX_CELLS} cells: read a smaller one"
        )));
    }
    let collection = selected.get("Cells")?.object()?;
    let mut read = Vec::new();
    for row_offset in 0..rows {
        for column_offset in 0..columns {
            let cell = collection
                .get_with(
                    "Item",
                    vec![
                        Value::integer(first_row + row_offset),
                        Value::integer(first_column + column_offset),
                    ],
                )?
                .object()?;
            let text = cell.get("Text")?.text()?;
            if text.is_empty() {
                continue;
            }
            read.push(Cell {
                address: cell_address(first_row + row_offset, first_column + column_offset),
                text,
            });
        }
    }
    Ok(read)
}

/// A range's address, `B2`, or `B2:D9` when it holds more than one cell.
fn address_range(start_row: i32, start_column: i32, height: i32, width: i32) -> String {
    let start = cell_address(start_row, start_column);
    if height == 1 && width == 1 {
        start
    } else {
        format!(
            "{start}:{}",
            cell_address(start_row + height - 1, start_column + width - 1)
        )
    }
}

/// One cell's `A1` address.
fn cell_address(row: i32, column: i32) -> String {
    format!("{}{row}", column_name(column))
}
