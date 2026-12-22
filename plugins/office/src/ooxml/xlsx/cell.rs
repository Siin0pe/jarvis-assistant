//! One cell of a sheet's XML: what refuses a change, and the change itself.

use jarvis_ooxml::xml::{Element, Node, is_xml_char};

use super::nodes::{elements, elements_mut, is_true};
use crate::error::OfficeError;
use crate::excel::{Area, CellContent, CellValue, Position};

/// The longest text of a cell and the longest formula, in UTF-16 units
/// ([Excel's limits](https://support.microsoft.com/office/1672b34d-7043-467e-8e27-269d656771c3)).
const MAX_TEXT: usize = 32_767;
const MAX_FORMULA: usize = 8_192;

/// Refuses a cell whose change would not show or would break the sheet: a
/// protected sheet, a cell under a merge, a formula shared with other cells.
pub(super) fn check(sheet: &Element, at: Position) -> Result<(), OfficeError> {
    let refused = |why: &str| Err(OfficeError::Invalid(format!("{at} {why}")));
    if sheet
        .child("sheetProtection")
        .and_then(|protection| protection.attr("sheet"))
        .is_some_and(is_true)
    {
        return refused("is on a protected sheet");
    }
    let merged = sheet
        .child("mergeCells")
        .into_iter()
        .flat_map(elements)
        .filter_map(|merge| Area::parse(merge.attr("ref")?))
        .find(|area| area.contains(at) && area.first != at);
    if let Some(area) = merged {
        return refused(&format!(
            "is hidden by the merged cells {area}: write to {}",
            area.first
        ));
    }
    for (place, cell) in cells(sheet) {
        let Some(formula) = cell.child("f") else {
            continue;
        };
        let area = formula.attr("ref").and_then(Area::parse);
        match formula.attr("t") {
            Some("array" | "dataTable") if area.is_some_and(|area| area.contains(at)) => {
                return refused("belongs to a formula that fills several cells");
            }
            // The first cell of a shared formula holds the text of them all.
            Some("shared") if place == at && area.is_some() => {
                return refused("holds the formula other cells copy: change it in a spreadsheet");
            }
            _ => {}
        }
    }
    Ok(())
}

/// Every cell of the sheet and its place. A row or a cell may leave its
/// address out: it then follows the one before.
fn cells(sheet: &Element) -> impl Iterator<Item = (Position, &Element)> {
    let mut row = 0;
    sheet
        .child("sheetData")
        .into_iter()
        .flat_map(elements)
        .filter(|element| element.name == "row")
        .flat_map(move |element| {
            row = row_number(element).unwrap_or(row + 1);
            let (row, mut column) = (row, 0);
            elements(element)
                .filter(|element| element.name == "c")
                .map(move |cell| {
                    column = column_number(cell).unwrap_or(column + 1);
                    (Position { row, column }, cell)
                })
        })
}

fn row_number(row: &Element) -> Option<u32> {
    row.attr("r")?.parse().ok()
}

fn column_number(cell: &Element) -> Option<u32> {
    Some(Position::parse(cell.attr("r")?)?.column)
}

/// Sets the cell at `at`, made if it is missing; its style is kept.
pub(super) fn set(
    sheet: &mut Element,
    at: Position,
    content: &CellContent,
) -> Result<(), OfficeError> {
    let (kind, children) = xml_of(content)?;
    let column_style = column_style(sheet, at.column);
    let data = sheet
        .child_mut("sheetData")
        .ok_or_else(|| OfficeError::Invalid("the sheet has no cells to write to".to_owned()))?;
    let row = place(data, "row", at.row, row_number, || {
        let mut row = Element::new("row");
        row.set_attr("r", &at.row.to_string());
        row
    })?;
    let row_style = row
        .attr("customFormat")
        .is_some_and(is_true)
        .then(|| row.attr("s").map(str::to_owned))
        .flatten();
    let before = row.children.len();
    let cell = place(row, "c", at.column, column_number, || {
        let mut cell = Element::new("c");
        cell.set_attr("r", &at.to_string());
        // A new cell takes the look of its row or its column, as in Excel.
        if let Some(style) = row_style.or(column_style) {
            cell.set_attr("s", &style);
        }
        cell
    })?;
    // What described the old content goes with it; the address and the style
    // stay.
    cell.attrs.retain(|(name, _)| name == "r" || name == "s");
    if let Some(kind) = kind {
        cell.set_attr("t", kind);
    }
    cell.children = children;
    if row.children.len() > before {
        // An optional hint of the columns the row holds, now out of date.
        row.attrs.retain(|(name, _)| name != "spans");
    }
    extend_dimension(sheet, at);
    Ok(())
}

/// Drops the result each formula left in its cell, and in the cells it fills.
/// Whether there was one.
///
/// `LibreOffice` shows the results an Excel file holds without computing them
/// again, `fullCalcOnLoad` or not: only a result that is missing is computed.
pub(super) fn forget_results(sheet: &mut Element) -> bool {
    let filled: Vec<Area> = cells(sheet)
        .filter_map(|(_, cell)| cell.child("f"))
        .filter(|formula| formula.attr("t") == Some("array"))
        .filter_map(|formula| Area::parse(formula.attr("ref")?))
        .collect();
    let mut forgotten = false;
    let Some(data) = sheet.child_mut("sheetData") else {
        return false;
    };
    let mut row_at = 0;
    for row in elements_mut(data).filter(|element| element.name == "row") {
        row_at = row_number(row).unwrap_or(row_at + 1);
        let mut column = 0;
        for cell in elements_mut(row).filter(|element| element.name == "c") {
            column = column_number(cell).unwrap_or(column + 1);
            let at = Position {
                row: row_at,
                column,
            };
            if cell.child("f").is_none() && !filled.iter().any(|area| area.contains(at)) {
                continue;
            }
            let before = cell.children.len();
            cell.children
                .retain(|child| !matches!(child, Node::Element(element) if element.name == "v"));
            // The type is the result's, a text or an error for example.
            cell.attrs.retain(|(name, _)| name != "t");
            forgotten |= cell.children.len() < before;
        }
    }
    forgotten
}

/// The child of `parent` numbered `number`, or the one `make` gives, put in
/// its order.
fn place<'a>(
    parent: &'a mut Element,
    name: &str,
    number: u32,
    number_of: impl Fn(&Element) -> Option<u32>,
    make: impl FnOnce() -> Element,
) -> Result<&'a mut Element, OfficeError> {
    let mut last = 0;
    let mut index = parent.children.len();
    let mut found = false;
    for (child_index, child) in parent.children.iter().enumerate() {
        let Node::Element(element) = child else {
            continue;
        };
        if element.name != name {
            continue;
        }
        last = number_of(element).unwrap_or(last + 1);
        if last >= number {
            index = child_index;
            found = last == number;
            break;
        }
    }
    if !found {
        parent.children.insert(index, Node::Element(make()));
    }
    match parent.children.get_mut(index) {
        Some(Node::Element(element)) => Ok(element),
        _ => Err(OfficeError::Invalid(
            "the sheet's cells are not in order".to_owned(),
        )),
    }
}

/// The style the sheet gives to a whole column.
fn column_style(sheet: &Element, column: u32) -> Option<String> {
    elements(sheet.child("cols")?)
        .find(|group| {
            let bound = |name| group.attr(name).and_then(|value| value.parse::<u32>().ok());
            matches!((bound("min"), bound("max")), (Some(min), Some(max))
                if (min..=max).contains(&column))
        })?
        .attr("style")
        .map(str::to_owned)
}

/// Widens the area the sheet says it uses.
fn extend_dimension(sheet: &mut Element, at: Position) {
    let Some(dimension) = sheet.child_mut("dimension") else {
        return;
    };
    let Some(used) = dimension.attr("ref").and_then(Area::parse) else {
        return;
    };
    let wider = Area {
        first: Position {
            row: used.first.row.min(at.row),
            column: used.first.column.min(at.column),
        },
        last: Position {
            row: used.last.row.max(at.row),
            column: used.last.column.max(at.column),
        },
    };
    dimension.set_attr("ref", &wider.to_string());
}

/// A cell's type and its children for `content`.
fn xml_of(content: &CellContent) -> Result<(Option<&'static str>, Vec<Node>), OfficeError> {
    Ok(match content {
        CellContent::Value(CellValue::Number(number)) => {
            (None, vec![leaf("v", number.to_string())])
        }
        // In the cell itself: the shared strings are another part, which
        // every sheet counts on.
        CellContent::Value(CellValue::Text(text)) => {
            let mut inner = Element::new("t");
            inner.set_attr("xml:space", "preserve");
            inner
                .children
                .push(Node::Text(checked(text, MAX_TEXT, "text")?));
            let mut string = Element::new("is");
            string.push(inner);
            (Some("inlineStr"), vec![Node::Element(string)])
        }
        CellContent::Formula(formula) => {
            let body = formula.strip_prefix('=').unwrap_or(formula);
            (
                None,
                vec![leaf("f", checked(body, MAX_FORMULA, "formula")?)],
            )
        }
    })
}

fn leaf(name: &str, text: String) -> Node {
    let mut element = Element::new(name);
    element.children.push(Node::Text(text));
    Node::Element(element)
}

/// `text` when a cell can hold it, its lines ended as a file's are.
fn checked(text: &str, most: usize, what: &str) -> Result<String, OfficeError> {
    let text = text.replace("\r\n", "\n");
    if text.encode_utf16().count() > most {
        return Err(OfficeError::Invalid(format!(
            "the {what} holds more than {most} characters"
        )));
    }
    if !text.chars().all(is_xml_char) {
        return Err(OfficeError::Invalid(format!(
            "the {what} holds a control character"
        )));
    }
    Ok(text)
}
