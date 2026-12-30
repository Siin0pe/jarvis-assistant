//! The tools' arguments from the model, parsed into types with
//! `deny_unknown_fields` before anything touches an application (ADR-0007).

use jarvis_protocol::connection::{is_invisible, reorders_text};
use serde::Deserialize;

use crate::edit::Edit;
use crate::error::OfficeError;
use crate::excel::{Area, CellContent, CellValue, CellWrite, check_cell, check_range};
use crate::format::Format;
use crate::powerpoint::PresentationEdit;

/// What `docx.read` takes.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct DocumentArgs {
    /// The document's window name, or its full path.
    pub(crate) document: String,
}

/// What `office.list_open` takes: nothing.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct EmptyArgs {}

/// What `docx.edit` takes: one of `replace`, `insert` or `format`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct EditArgs {
    /// The document's window name, or its full path.
    pub(crate) document: String,
    /// The change to make.
    action: Action,
    /// The text to find, for `replace` and `format`.
    find: Option<String>,
    /// The text that replaces every occurrence, for `replace`.
    replace: Option<String>,
    /// The text to insert at the end, for `insert`.
    text: Option<String>,
    /// The formatting to apply, for `format`.
    format: Option<Format>,
}

/// The three changes `docx.edit` offers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Action {
    /// Find and replace every occurrence.
    Replace,
    /// Add text at the end of the document.
    Insert,
    /// Format every occurrence of a text.
    Format,
}

impl EditArgs {
    /// The change these arguments ask for.
    ///
    /// # Errors
    ///
    /// [`OfficeError::Invalid`] when the action's own argument is missing,
    /// blank where it must not be, or not a usable format.
    pub(crate) fn plan(self) -> Result<Edit, OfficeError> {
        word_change(self.action, self.find, self.replace, self.text, self.format)
    }
}

/// What `docx.read_file` takes: the path of a `.docx` file, which the gate
/// canonicalizes and checks against the protected folders.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct FileReadArgs {
    /// The file's full path.
    pub(crate) path: String,
}

/// What `docx.edit_file` takes: `docx.edit`'s change, on a file's path.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct FileEditArgs {
    /// The file's full path.
    pub(crate) path: String,
    /// The change to make.
    action: Action,
    /// The text to find, for `replace` and `format`.
    find: Option<String>,
    /// The text that replaces every occurrence, for `replace`.
    replace: Option<String>,
    /// The text to insert at the end, for `insert`.
    text: Option<String>,
    /// The formatting to apply, for `format`.
    format: Option<Format>,
}

impl FileEditArgs {
    /// The change these arguments ask for.
    ///
    /// # Errors
    ///
    /// As [`EditArgs::plan`].
    pub(crate) fn plan(self) -> Result<Edit, OfficeError> {
        word_change(self.action, self.find, self.replace, self.text, self.format)
    }
}

/// The change a Word edit asks for, whatever names the document.
fn word_change(
    action: Action,
    find: Option<String>,
    replace: Option<String>,
    text: Option<String>,
    format: Option<Format>,
) -> Result<Edit, OfficeError> {
    let edit = match action {
        Action::Replace => Edit::Replace {
            find: required(find, "find")?,
            replace: replace.ok_or_else(|| {
                OfficeError::Invalid("replace is required for a replacement".to_owned())
            })?,
        },
        Action::Insert => Edit::Insert {
            text: required(text, "text")?,
        },
        Action::Format => {
            let format = format.ok_or_else(|| {
                OfficeError::Invalid("format is required for a format change".to_owned())
            })?;
            format.check()?;
            Edit::Format {
                find: required(find, "find")?,
                format,
            }
        }
    };
    Ok(edit)
}

/// What `pptx.read` takes: a presentation, and maybe one slide.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct PptxReadArgs {
    /// The presentation's window name, or its full path.
    pub(crate) document: String,
    /// One slide's number, 1-based; every slide when left out.
    slide: Option<i32>,
}

impl PptxReadArgs {
    /// The slide these arguments ask for.
    ///
    /// # Errors
    ///
    /// [`OfficeError::Invalid`] when the number is not 1 or more.
    pub(crate) fn slide(&self) -> Result<Option<i32>, OfficeError> {
        slide_number(self.slide)
    }
}

/// What `pptx.read_file` takes: `pptx.read`'s choice, on a file's path.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct PptxFileReadArgs {
    /// The file's full path.
    path: String,
    /// One slide's number, 1-based; every slide when left out.
    slide: Option<i32>,
}

impl PptxFileReadArgs {
    /// The file, and the slide these arguments ask for.
    ///
    /// # Errors
    ///
    /// As [`PptxReadArgs::slide`].
    pub(crate) fn check(self) -> Result<(String, Option<i32>), OfficeError> {
        Ok((self.path, slide_number(self.slide)?))
    }
}

/// A slide's number, when it is given, 1 or more.
fn slide_number(slide: Option<i32>) -> Result<Option<i32>, OfficeError> {
    if slide.is_some_and(|number| number < 1) {
        return Err(OfficeError::Invalid("slide must be 1 or more".to_owned()));
    }
    Ok(slide)
}

/// What `pptx.edit` takes: one of `replace` or `insert` on one slide.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct PptxEditArgs {
    /// The presentation's window name, or its full path.
    pub(crate) document: String,
    /// The change to make.
    action: PptxAction,
    /// The slide's number, 1-based.
    slide: i32,
    /// The text to find, for `replace`.
    find: Option<String>,
    /// The text that replaces every occurrence, for `replace`.
    replace: Option<String>,
    /// The text to append, for `insert`.
    text: Option<String>,
    /// The shape's index on the slide, 1-based, for `insert`.
    shape: Option<i32>,
}

/// The two changes `pptx.edit` offers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
enum PptxAction {
    /// Find and replace every occurrence on the slide.
    Replace,
    /// Append text to one shape.
    Insert,
}

impl PptxEditArgs {
    /// The change these arguments ask for.
    ///
    /// # Errors
    ///
    /// [`OfficeError::Invalid`] when the slide or shape is not 1 or more, or
    /// the action's own argument is missing or empty.
    pub(crate) fn plan(self) -> Result<PresentationEdit, OfficeError> {
        slide_change(
            self.action,
            self.slide,
            self.find,
            self.replace,
            self.text,
            self.shape,
        )
    }
}

/// What `pptx.edit_file` takes: `pptx.edit`'s change, on a file's path.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct PptxFileEditArgs {
    /// The file's full path.
    path: String,
    /// The change to make.
    action: PptxAction,
    /// The slide's number, 1-based.
    slide: i32,
    /// The text to find, for `replace`.
    find: Option<String>,
    /// The text that replaces every occurrence, for `replace`.
    replace: Option<String>,
    /// The text to append, for `insert`.
    text: Option<String>,
    /// The shape's index on the slide, 1-based, for `insert`.
    shape: Option<i32>,
}

impl PptxFileEditArgs {
    /// The file, and the change these arguments ask for.
    ///
    /// # Errors
    ///
    /// As [`PptxEditArgs::plan`].
    pub(crate) fn plan(self) -> Result<(String, PresentationEdit), OfficeError> {
        let change = slide_change(
            self.action,
            self.slide,
            self.find,
            self.replace,
            self.text,
            self.shape,
        )?;
        Ok((self.path, change))
    }
}

/// The change a call asks for, whatever names the presentation.
fn slide_change(
    action: PptxAction,
    slide: i32,
    find: Option<String>,
    replace: Option<String>,
    text: Option<String>,
    shape: Option<i32>,
) -> Result<PresentationEdit, OfficeError> {
    slide_number(Some(slide))?;
    match action {
        PptxAction::Replace => Ok(PresentationEdit::Replace {
            slide,
            find: required(find, "find")?,
            replace: replace.ok_or_else(|| {
                OfficeError::Invalid("replace is required for a replacement".to_owned())
            })?,
        }),
        PptxAction::Insert => {
            let shape = shape.ok_or_else(|| {
                OfficeError::Invalid("shape is required for an insertion".to_owned())
            })?;
            if shape < 1 {
                return Err(OfficeError::Invalid("shape must be 1 or more".to_owned()));
            }
            Ok(PresentationEdit::Insert {
                slide,
                shape,
                text: required(text, "text")?,
            })
        }
    }
}

/// What `xlsx.read` takes: a workbook, maybe one sheet, maybe one range.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct XlsxReadArgs {
    /// The workbook's window name, or its full path.
    pub(crate) document: String,
    /// One sheet's name; every sheet when left out.
    sheet: Option<String>,
    /// An `A1` range to read, which needs a sheet.
    range: Option<String>,
}

impl XlsxReadArgs {
    /// The sheet and range these arguments ask for.
    ///
    /// # Errors
    ///
    /// [`OfficeError::Invalid`] when the sheet is blank, the range is not an
    /// `A1` reference, or a range is given without a sheet.
    pub(crate) fn check(self) -> Result<(Option<String>, Option<Area>), OfficeError> {
        sheet_and_range(self.sheet, self.range.as_deref())
    }
}

/// What `xlsx.read_file` takes: `xlsx.read`'s choice, on a file's path.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct XlsxFileReadArgs {
    /// The file's full path.
    path: String,
    /// One sheet's name; every sheet when left out.
    sheet: Option<String>,
    /// An `A1` range to read, which needs a sheet.
    range: Option<String>,
}

impl XlsxFileReadArgs {
    /// The file, and the sheet and range these arguments ask for.
    ///
    /// # Errors
    ///
    /// As [`XlsxReadArgs::check`].
    pub(crate) fn check(self) -> Result<(String, Option<String>, Option<Area>), OfficeError> {
        let (sheet, range) = sheet_and_range(self.sheet, self.range.as_deref())?;
        Ok((self.path, sheet, range))
    }
}

/// The sheet and range a read asks for, whatever names the workbook.
fn sheet_and_range(
    sheet: Option<String>,
    range: Option<&str>,
) -> Result<(Option<String>, Option<Area>), OfficeError> {
    if sheet.as_ref().is_some_and(|sheet| sheet.trim().is_empty()) {
        return Err(OfficeError::Invalid("sheet is empty".to_owned()));
    }
    if range.is_some() && sheet.is_none() {
        return Err(OfficeError::Invalid("a range needs a sheet".to_owned()));
    }
    let range = range.map(check_range).transpose()?;
    Ok((sheet, range))
}

/// The formula tool for an open Excel workbook.
const FORMULA_TOOL: &str = "xlsx.write_formula";

/// The formula tool for a closed Excel file.
const FILE_FORMULA_TOOL: &str = "xlsx.write_formula_file";

/// What `xlsx.write` takes: one cell's value.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct XlsxWriteArgs {
    /// The workbook's window name, or its full path.
    document: String,
    /// The sheet's name.
    sheet: String,
    /// The cell's `A1` address.
    cell: String,
    /// The value to write, as text or as a plain number.
    value: String,
}

impl XlsxWriteArgs {
    /// The workbook and the cell value write these arguments ask for.
    ///
    /// # Errors
    ///
    /// [`OfficeError::Invalid`] when the sheet is blank, the cell is not an
    /// `A1` reference, the value starts with `=`, or an argument shown on the
    /// card holds control, invisible or reading-order characters.
    pub(crate) fn plan(self) -> Result<(String, CellWrite), OfficeError> {
        check_shown(&self.document, "document")?;
        let write = cell_value_write(self.sheet, &self.cell, self.value, FORMULA_TOOL)?;
        Ok((self.document, write))
    }
}

/// What `xlsx.write_formula` takes: one cell's formula.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct XlsxWriteFormulaArgs {
    /// The workbook's window name, or its full path.
    document: String,
    /// The sheet's name.
    sheet: String,
    /// The cell's `A1` address.
    cell: String,
    /// The formula to write, starting with `=`.
    formula: String,
}

impl XlsxWriteFormulaArgs {
    /// The workbook and the formula write these arguments ask for.
    ///
    /// # Errors
    ///
    /// [`OfficeError::Invalid`] when the sheet is blank, the cell is not an
    /// `A1` reference, the formula does not start with `=` with a body, or an
    /// argument shown on the card holds control, invisible or reading-order
    /// characters.
    pub(crate) fn plan(self) -> Result<(String, CellWrite), OfficeError> {
        check_shown(&self.document, "document")?;
        let write = cell_formula_write(self.sheet, &self.cell, self.formula)?;
        Ok((self.document, write))
    }
}

/// What `xlsx.write_file` takes: `xlsx.write`'s cell value, on a file's path.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct XlsxFileWriteArgs {
    /// The file's full path.
    path: String,
    /// The sheet's name.
    sheet: String,
    /// The cell's `A1` address.
    cell: String,
    /// The value to write, as text or as a plain number.
    value: String,
}

impl XlsxFileWriteArgs {
    /// The file, and the cell value write these arguments ask for.
    ///
    /// # Errors
    ///
    /// As [`XlsxWriteArgs::plan`].
    pub(crate) fn plan(self) -> Result<(String, CellWrite), OfficeError> {
        check_shown(&self.path, "path")?;
        let write = cell_value_write(self.sheet, &self.cell, self.value, FILE_FORMULA_TOOL)?;
        Ok((self.path, write))
    }
}

/// What `xlsx.write_formula_file` takes: `xlsx.write_formula`'s cell, on a
/// file's path.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct XlsxFileWriteFormulaArgs {
    /// The file's full path.
    path: String,
    /// The sheet's name.
    sheet: String,
    /// The cell's `A1` address.
    cell: String,
    /// The formula to write, starting with `=`.
    formula: String,
}

impl XlsxFileWriteFormulaArgs {
    /// The file, and the formula write these arguments ask for.
    ///
    /// # Errors
    ///
    /// As [`XlsxWriteFormulaArgs::plan`].
    pub(crate) fn plan(self) -> Result<(String, CellWrite), OfficeError> {
        check_shown(&self.path, "path")?;
        let write = cell_formula_write(self.sheet, &self.cell, self.formula)?;
        Ok((self.path, write))
    }
}

/// The value write a call asks for, whatever names the workbook.
fn cell_value_write(
    sheet: String,
    cell: &str,
    value: String,
    formula_tool: &str,
) -> Result<CellWrite, OfficeError> {
    check_sheet(&sheet)?;
    let cell = check_cell(cell)?;
    check_shown(&value, "value")?;
    if value.trim_start().starts_with('=') {
        return Err(OfficeError::Invalid(format!(
            "a value cannot start with '=': write a formula with {formula_tool}"
        )));
    }
    Ok(CellWrite {
        sheet,
        cell,
        content: CellContent::Value(CellValue::parse(value)),
    })
}

/// The formula write a call asks for, whatever names the workbook.
fn cell_formula_write(
    sheet: String,
    cell: &str,
    formula: String,
) -> Result<CellWrite, OfficeError> {
    check_sheet(&sheet)?;
    let cell = check_cell(cell)?;
    check_shown(&formula, "formula")?;
    if formula
        .strip_prefix('=')
        .is_none_or(|body| body.trim().is_empty())
    {
        return Err(OfficeError::Invalid(
            "a formula starts with '=' and has a body".to_owned(),
        ));
    }
    Ok(CellWrite {
        sheet,
        cell,
        content: CellContent::Formula(formula),
    })
}

/// A sheet name that is not blank and can be shown on a confirmation card.
fn check_sheet(sheet: &str) -> Result<(), OfficeError> {
    if sheet.trim().is_empty() {
        return Err(OfficeError::Invalid("sheet is empty".to_owned()));
    }
    check_shown(sheet, "sheet")
}

/// Refuses characters the confirmation card cannot show whole: control
/// characters (line breaks included), Unicode line and paragraph separators,
/// reading-order overrides and invisible characters, while keeping the emoji
/// joiners and variation selectors (the Sheets cards of `jarvis-plugins`).
fn check_shown(text: &str, field: &str) -> Result<(), OfficeError> {
    let unshown = |ch: char| {
        ch.is_control()
            || matches!(ch, '\u{2028}' | '\u{2029}')
            || reorders_text(ch)
            || (is_invisible(ch)
                && !matches!(ch, '\u{200c}' | '\u{200d}' | '\u{fe00}'..='\u{fe0f}'))
    };
    if text.chars().any(unshown) {
        return Err(OfficeError::Invalid(format!(
            "{field} holds control, invisible or reading-order characters, which the card cannot \
             show"
        )));
    }
    Ok(())
}

/// A required text that is not empty.
fn required(value: Option<String>, name: &str) -> Result<String, OfficeError> {
    value
        .filter(|text| !text.is_empty())
        .ok_or_else(|| OfficeError::Invalid(format!("{name} is required and cannot be empty")))
}

#[cfg(test)]
mod tests;
