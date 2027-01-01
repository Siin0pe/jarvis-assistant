//! The tools' arguments from the model, parsed into types with
//! `deny_unknown_fields` before anything touches an application (ADR-0240).

use jarvis_protocol::connection::{is_invisible, reorders_text};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Deserializer};
use serde_json::{Map, Value};

use crate::edit::{Edit, Occurrences};
use crate::error::OfficeError;
use crate::excel::{Area, CellContent, CellValue, CellWrite, check_cell, check_range};
use crate::powerpoint::PresentationEdit;

/// A `content` or a `change`, which must be an object: serde would also take an
/// array of its fields in order, where the card's `{/content/value}` shows
/// nothing.
fn object<'de, D, T>(deserializer: D) -> Result<T, D::Error>
where
    D: Deserializer<'de>,
    T: DeserializeOwned,
{
    let fields = Map::<String, Value>::deserialize(deserializer)?;
    T::deserialize(Value::Object(fields)).map_err(serde::de::Error::custom)
}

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

/// What `docx.edit` takes.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct EditArgs {
    /// The document's window name, or its full path.
    pub(crate) document: String,
    /// The change to make.
    #[serde(deserialize_with = "object")]
    change: Edit,
}

impl EditArgs {
    /// The change these arguments ask for.
    ///
    /// # Errors
    ///
    /// [`OfficeError::Invalid`] when a text that must not be empty is, or the
    /// format is not a usable one.
    pub(crate) fn plan(self) -> Result<Edit, OfficeError> {
        word_change(self.change)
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
    #[serde(deserialize_with = "object")]
    change: Edit,
}

impl FileEditArgs {
    /// The change these arguments ask for.
    ///
    /// # Errors
    ///
    /// As [`EditArgs::plan`].
    pub(crate) fn plan(self) -> Result<Edit, OfficeError> {
        word_change(self.change)
    }
}

/// The change a Word edit asks for, whatever names the document.
fn word_change(change: Edit) -> Result<Edit, OfficeError> {
    match &change {
        Edit::Replace { find, .. } => required(find, "find")?,
        Edit::Insert { text } => required(text, "text")?,
        Edit::Format { find, format } => {
            format.check()?;
            required(find, "find")?;
        }
    }
    Ok(change)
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

/// What `pptx.edit` takes: one change on one slide.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct PptxEditArgs {
    /// The presentation's window name, or its full path.
    pub(crate) document: String,
    /// The slide's number, 1-based.
    slide: i32,
    /// The change to make.
    #[serde(deserialize_with = "object")]
    change: SlideChange,
}

/// The two changes `pptx.edit` offers, each with the fields it needs.
#[derive(Debug, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
enum SlideChange {
    /// Find and replace on the slide.
    Replace {
        /// The text to find.
        find: String,
        /// The text that takes its place.
        replace: String,
        /// Which occurrences change.
        which: Occurrences,
    },
    /// Append text to one shape.
    Insert {
        /// The shape's index on the slide, 1-based.
        shape: i32,
        /// The text to append.
        text: String,
    },
}

impl PptxEditArgs {
    /// The change these arguments ask for.
    ///
    /// # Errors
    ///
    /// [`OfficeError::Invalid`] when the slide or shape is not 1 or more, or a
    /// text that must not be empty is.
    pub(crate) fn plan(self) -> Result<PresentationEdit, OfficeError> {
        slide_change(self.slide, self.change)
    }
}

/// What `pptx.edit_file` takes: `pptx.edit`'s change, on a file's path.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct PptxFileEditArgs {
    /// The file's full path.
    path: String,
    /// The slide's number, 1-based.
    slide: i32,
    /// The change to make.
    #[serde(deserialize_with = "object")]
    change: SlideChange,
}

impl PptxFileEditArgs {
    /// The file, and the change these arguments ask for.
    ///
    /// # Errors
    ///
    /// As [`PptxEditArgs::plan`].
    pub(crate) fn plan(self) -> Result<(String, PresentationEdit), OfficeError> {
        Ok((self.path, slide_change(self.slide, self.change)?))
    }
}

/// The change a call asks for, whatever names the presentation.
fn slide_change(slide: i32, change: SlideChange) -> Result<PresentationEdit, OfficeError> {
    slide_number(Some(slide))?;
    match change {
        SlideChange::Replace {
            find,
            replace,
            which,
        } => {
            required(&find, "find")?;
            Ok(PresentationEdit::Replace {
                slide,
                find,
                replace,
                which,
            })
        }
        SlideChange::Insert { shape, text } => {
            if shape < 1 {
                return Err(OfficeError::Invalid("shape must be 1 or more".to_owned()));
            }
            required(&text, "text")?;
            Ok(PresentationEdit::Insert { slide, shape, text })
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

/// What one cell is set to, as the model says it.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct CellInput {
    /// Whether the value is a number or a text.
    #[serde(rename = "type")]
    kind: ValueKind,
    /// The value, as the model writes it.
    value: String,
}

/// The two kinds of value a cell takes; a formula has tools of its own, which
/// ask on a card each time.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
enum ValueKind {
    /// Written as a number.
    Number,
    /// Written as text.
    Text,
}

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
    /// The value to write.
    #[serde(deserialize_with = "object")]
    content: CellInput,
}

impl XlsxWriteArgs {
    /// The workbook and the cell value write these arguments ask for.
    ///
    /// # Errors
    ///
    /// [`OfficeError::Invalid`] when the sheet is blank, the cell is not an
    /// `A1` reference, the value starts with `=` or is not the number it is
    /// said to be, or an argument shown on the card holds control, invisible or
    /// reading-order characters.
    pub(crate) fn plan(self) -> Result<(String, CellWrite), OfficeError> {
        check_shown(&self.document, "document")?;
        let write = cell_value_write(self.sheet, &self.cell, self.content, FORMULA_TOOL)?;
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
    /// The value to write.
    #[serde(deserialize_with = "object")]
    content: CellInput,
}

impl XlsxFileWriteArgs {
    /// The file, and the cell value write these arguments ask for.
    ///
    /// # Errors
    ///
    /// As [`XlsxWriteArgs::plan`].
    pub(crate) fn plan(self) -> Result<(String, CellWrite), OfficeError> {
        check_shown(&self.path, "path")?;
        let write = cell_value_write(self.sheet, &self.cell, self.content, FILE_FORMULA_TOOL)?;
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
    content: CellInput,
    formula_tool: &str,
) -> Result<CellWrite, OfficeError> {
    check_sheet(&sheet)?;
    let cell = check_cell(cell)?;
    let CellInput { kind, value } = content;
    check_shown(&value, "value")?;
    if value.trim_start().starts_with('=') {
        return Err(OfficeError::Invalid(format!(
            "a value cannot start with '=': formulas are written by {formula_tool}"
        )));
    }
    let value = match kind {
        ValueKind::Number => CellValue::number(&value)?,
        ValueKind::Text => CellValue::Text(value),
    };
    Ok(CellWrite {
        sheet,
        cell,
        content: CellContent::Value(value),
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

/// Refuses an empty text where one is needed.
fn required(value: &str, name: &str) -> Result<(), OfficeError> {
    if value.is_empty() {
        return Err(OfficeError::Invalid(format!("{name} cannot be empty")));
    }
    Ok(())
}

#[cfg(test)]
mod tests;
