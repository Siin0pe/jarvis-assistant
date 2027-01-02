//! The text of a document: a PDF, a Word or `PowerPoint` package, a binary
//! `.doc`, an `OpenDocument` text, an EPUB book, a Rich Text Format file, a
//! spreadsheet, or a CSV that is not UTF-8. What is not read as written (a
//! page with no text, a formula with no current result, a text past the limit)
//! is said in the text.

mod doc;
mod epub;
mod gathered;
mod odt;
mod rtf;

use std::io::Cursor;
use std::path::Path;
use std::sync::Arc;

use calamine::{
    CellType, Data, Range, Reader as _, SheetType, Sheets, Xls, open_workbook_auto_from_rs,
};
use jarvis_ooxml::Package;
use jarvis_ooxml::sheet::{awaits_calculation, cell_text};
use tokio_util::sync::CancellationToken;

use self::gathered::{Gathered, UNPACKED_MAX_BYTES, unreadable, wanted};
use crate::error::FilesError;

/// The largest document opened: what one part of an Office file may hold.
pub(crate) const DOCUMENT_MAX_BYTES: u64 = jarvis_ooxml::MAX_PART_BYTES;

/// How a compound file starts: an old `.xls`. Anything else is read as a
/// `ZIP` package, whatever may stand before the archive.
const COMPOUND_FILE: [u8; 4] = [0xD0, 0xCF, 0x11, 0xE0];

/// A kind of document, told by the file's extension: its reader needs it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Document {
    Pdf,
    Word,
    Slides,
    Workbook,
    BinaryWord,
    OpenText,
    Book,
    RichText,
}

impl Document {
    pub(crate) fn of(path: &Path) -> Option<Self> {
        match extension(path)?.as_str() {
            "pdf" => Some(Self::Pdf),
            "docx" | "docm" => Some(Self::Word),
            "pptx" | "pptm" => Some(Self::Slides),
            "xlsx" | "xlsm" | "xls" | "ods" => Some(Self::Workbook),
            "doc" => Some(Self::BinaryWord),
            "odt" => Some(Self::OpenText),
            "epub" => Some(Self::Book),
            "rtf" => Some(Self::RichText),
            _ => None,
        }
    }
}

fn extension(path: &Path) -> Option<String> {
    Some(path.extension()?.to_str()?.to_ascii_lowercase())
}

/// Whether `path` names a table of text, which a spreadsheet often saves in
/// another encoding than UTF-8.
pub(crate) fn is_delimited(path: &Path) -> bool {
    matches!(extension(path).as_deref(), Some("csv" | "tsv"))
}

/// The text of a CSV that is not UTF-8: UTF-16 by its byte order mark,
/// Windows-1252 otherwise, what Excel writes in Western Europe.
///
/// # Errors
///
/// [`FilesError::NotText`] for bytes that hold a NUL: no text.
pub(crate) fn decoded(path: &Path, bytes: &[u8]) -> Result<String, FilesError> {
    let (text, _, _) = encoding_rs::WINDOWS_1252.decode(bytes);
    if text.contains('\0') {
        return Err(FilesError::NotText(path.to_owned()));
    }
    Ok(text.into_owned())
}

/// The text of the document `bytes`, read at `path`, of at most `max` bytes.
///
/// # Errors
///
/// The file is not a readable document of its kind, or the call is cancelled.
pub(crate) fn text(
    kind: Document,
    path: &Path,
    bytes: Vec<u8>,
    max: usize,
    cancel: &CancellationToken,
) -> Result<String, FilesError> {
    let mut out = Gathered::new(max);
    // The file is not opened again: what is read is what `path` held when it
    // was checked.
    let package = |bytes: Vec<u8>| Package::from_bytes(path.to_owned(), bytes.into());
    match kind {
        Document::Pdf => pdf(path, &bytes, cancel, &mut out)?,
        Document::Word => word(&package(bytes), cancel, &mut out)?,
        Document::Slides => slides(&package(bytes), cancel, &mut out)?,
        Document::Workbook => workbook(path, bytes.into(), cancel, &mut out)?,
        Document::BinaryWord => doc::read(path, bytes.into(), cancel, &mut out)?,
        Document::OpenText => odt::read(&package(bytes), cancel, &mut out)?,
        Document::Book => epub::read(path, bytes.into(), cancel, &mut out)?,
        Document::RichText => rtf::read(path, &bytes, cancel, &mut out)?,
    }
    Ok(out.done())
}

fn pdf(
    path: &Path,
    bytes: &[u8],
    cancel: &CancellationToken,
    out: &mut Gathered,
) -> Result<(), FilesError> {
    let document =
        sillstone_pdf::Document::open(bytes).map_err(|error| unreadable(path, &error))?;
    // No page of it would be read: one refusal, not one note per page.
    if document.is_encrypted() {
        return Err(unreadable(path, &"it is encrypted"));
    }
    for index in 0..document.pages() {
        wanted(cancel)?;
        let page = match document.page_text(index) {
            Ok(text) if text.trim().is_empty() => {
                "[no text on this page: it may be a picture]".to_owned()
            }
            Ok(text) => text.trim_end().to_owned(),
            Err(error) => format!("[this page could not be read: {error}]"),
        };
        if !(out.line(&format!("[Page {}]", index + 1)) && out.line(&page)) {
            break;
        }
    }
    Ok(())
}

fn word(
    package: &Package,
    cancel: &CancellationToken,
    out: &mut Gathered,
) -> Result<(), FilesError> {
    wanted(cancel)?;
    for page in jarvis_ooxml::docx::pages_in(package)? {
        if !(out.line(&format!("[Page {}]", page.number)) && out.line(&page.text)) {
            break;
        }
    }
    Ok(())
}

fn slides(
    package: &Package,
    cancel: &CancellationToken,
    out: &mut Gathered,
) -> Result<(), FilesError> {
    for (index, part) in jarvis_ooxml::pptx::slide_parts(package)?.iter().enumerate() {
        wanted(cancel)?;
        let slide = package.load(part)?;
        let text = slide
            .root()
            .map_or_default(|root| jarvis_ooxml::pptx::paragraphs(root).join("\n"));
        if !(out.line(&format!("[Slide {}]", index + 1)) && out.line(&text)) {
            break;
        }
    }
    Ok(())
}

fn workbook(
    path: &Path,
    bytes: Arc<[u8]>,
    cancel: &CancellationToken,
    out: &mut Gathered,
) -> Result<(), FilesError> {
    let mut old_results = false;
    let source = Cursor::new(Arc::clone(&bytes));
    let mut workbook = if bytes.starts_with(&COMPOUND_FILE) {
        Sheets::Xls(Xls::new(source).map_err(|error| unreadable(path, &error))?)
    } else {
        // A copy: the package owns its path.
        let package = Package::from_bytes(path.to_owned(), bytes);
        // `calamine` decompresses a part whatever its size and its name.
        package.check_parts(UNPACKED_MAX_BYTES, || wanted(cancel))?;
        if package.has_part("xl/workbook.xml")? {
            let book = package.load("xl/workbook.xml")?;
            old_results = book.root().is_some_and(awaits_calculation);
        }
        open_workbook_auto_from_rs(source).map_err(|error| unreadable(path, &error))?
    };
    let names: Vec<String> = workbook
        .sheets_metadata()
        .iter()
        .filter(|sheet| sheet.typ == SheetType::WorkSheet)
        .map(|sheet| sheet.name.clone())
        .collect();
    for name in names {
        wanted(cancel)?;
        let values = workbook
            .worksheet_range(&name)
            .map_err(|error| unreadable(path, &error))?;
        let formulas = workbook
            .worksheet_formula(&name)
            .map_err(|error| unreadable(path, &error))?;
        if !out.line(&format!("[Sheet {name:?}]")) {
            break;
        }
        sheet(&values, &formulas, old_results, cancel, out)?;
    }
    Ok(())
}

/// A cell's row and column, from zero.
type At = (u32, u32);

/// The cells of `range` that hold something, row by row, each at its place in
/// the sheet.
fn used<T: CellType>(range: &Range<T>) -> impl Iterator<Item = (At, &T)> {
    let (top, left) = range.start().unwrap_or_default();
    let from =
        |start: u32, offset: usize| start.saturating_add(u32::try_from(offset).unwrap_or(u32::MAX));
    range
        .used_cells()
        .map(move |(row, column, value)| ((from(top, row), from(left, column)), value))
}

/// One line per row that holds something: its number, then its cells from
/// column A, separated by tabs. A formula may have no value at all, so both
/// ranges are walked together.
fn sheet(
    values: &Range<Data>,
    formulas: &Range<String>,
    old_results: bool,
    cancel: &CancellationToken,
    out: &mut Gathered,
) -> Result<(), FilesError> {
    let mut values = used(values).peekable();
    let mut formulas = used(formulas).peekable();
    let mut line = String::new();
    let mut current: Option<u32> = None;
    let mut column = 0;
    loop {
        let next = [
            values.peek().map(|(at, _)| *at),
            formulas.peek().map(|(at, _)| *at),
        ];
        let Some(at) = next.into_iter().flatten().min() else {
            break;
        };
        let value = values.next_if(|(place, _)| *place == at);
        let formula = formulas.next_if(|(place, _)| *place == at);
        // An empty text is a result: only a value the file does not hold is
        // missing.
        let cell = match formula {
            Some((_, formula)) if old_results || value.is_none() => not_computed(formula),
            _ => value.map_or_default(|(_, value)| cell_text(value)),
        };
        if cell.is_empty() {
            continue;
        }
        if current != Some(at.0) {
            wanted(cancel)?;
            if current.is_some() && !out.line(&line) {
                return Ok(());
            }
            current = Some(at.0);
            line = format!("{}: ", u64::from(at.0) + 1);
            column = 0;
        }
        while column < at.1 {
            line.push('\t');
            column += 1;
        }
        line.push_str(&cell.replace(['\t', '\n', '\r'], " "));
    }
    if current.is_some() {
        out.line(&line);
    }
    Ok(())
}

/// A formula in place of a result the file does not hold, or may hold old: a
/// total never goes missing, and an old one never passes for the new one.
fn not_computed(formula: &str) -> String {
    // An OpenDocument formula starts with its namespace.
    let formula = formula.strip_prefix("of:").unwrap_or(formula);
    let formula = formula.strip_prefix('=').unwrap_or(formula);
    format!("={formula} (not computed yet)")
}

#[cfg(test)]
#[path = "document/tests.rs"]
mod tests;
