//! A `.docx` file edited as `OOXML`, without Office.
//!
//! The main part, `word/document.xml`, is read into the tree of
//! [`super::xml`], the plan changes it, and it is written back into the
//! package. Every change is a tracked change by `Jarvis`: text is deleted in
//! `w:del` / `w:delText` and added in `w:ins`, and formatting is changed
//! through `w:rPrChange`, so the user can accept or reject each one in Word.

mod edit;
mod format;
mod insert;
mod mark;
mod run;

#[cfg(test)]
mod tests;

use std::cell::RefCell;
use std::path::{Path, PathBuf};

use tokio_util::sync::CancellationToken;

use self::mark::Mark;
use super::package::Package;
use super::xml::{self, Document as XmlDocument, Element, Node};
use crate::edit::{Document, EditPlan, apply_plan};
use crate::error::OfficeError;
use crate::format::Format;

/// The part that holds a Word document's text.
const WORD_PART: &str = "word/document.xml";

/// The whole text of a closed Word document.
///
/// # Errors
///
/// [`OfficeError::Path`] when the path cannot be resolved,
/// [`OfficeError::Invalid`] when it is not a `.docx` file,
/// [`OfficeError::Io`] when the file cannot be read, and
/// [`OfficeError::Document`] when it is not a Word package or its XML cannot
/// be read.
pub(crate) fn read(path: &str) -> Result<String, OfficeError> {
    let path = document_path(path)?;
    let document = load(&path)?;
    Ok(text_of(&document))
}

/// Applies `plan` to a closed Word document, as tracked changes.
///
/// # Errors
///
/// The errors of [`read`], the plan's own refusal (a text it does not find, a
/// format it cannot write), [`OfficeError::Cancelled`] when the call is
/// cancelled before the file is written, and [`OfficeError::Io`] when the new
/// package cannot replace the file.
pub(crate) fn edit(
    path: &str,
    plan: &EditPlan,
    cancel: &CancellationToken,
) -> Result<Vec<String>, OfficeError> {
    edit_at(path, plan, cancel, &jiff::Timestamp::now().to_string())
}

/// [`edit()`] with the date every revision carries, for a test to know.
fn edit_at(
    path: &str,
    plan: &EditPlan,
    cancel: &CancellationToken,
    date: &str,
) -> Result<Vec<String>, OfficeError> {
    let path = document_path(path)?;
    let document = load(&path)?;
    let next_id = max_id(document.root().ok_or_else(no_body)?).saturating_add(1);
    let server = DocxDocument {
        state: RefCell::new(State {
            document,
            mark: Mark::new(date, next_id),
        }),
    };
    let report = apply_plan(&server, plan, cancel)?;
    if cancel.is_cancelled() {
        return Err(OfficeError::Cancelled);
    }
    let State { document, .. } = server.state.into_inner();
    let bytes = document.to_bytes().map_err(|error| OfficeError::Document {
        path: display(&path),
        reason: error.to_string(),
    })?;
    Package::new(path).replace_part(WORD_PART, &bytes)?;
    Ok(report)
}

/// The file's canonical path, checked to be a `.docx` file.
fn document_path(path: &str) -> Result<PathBuf, OfficeError> {
    let canonical = std::fs::canonicalize(path).map_err(|source| OfficeError::Path {
        path: path.to_owned(),
        source,
    })?;
    let metadata = std::fs::metadata(&canonical).map_err(|source| OfficeError::Io {
        path: display(&canonical),
        source,
    })?;
    if !metadata.is_file() {
        return Err(OfficeError::Invalid(format!("{path:?} is not a file")));
    }
    let extension = canonical.extension().and_then(std::ffi::OsStr::to_str);
    if !extension.is_some_and(|extension| extension.eq_ignore_ascii_case("docx")) {
        return Err(OfficeError::Invalid(format!(
            "{path:?} is not a .docx file"
        )));
    }
    Ok(canonical)
}

/// Reads and parses the main part of a Word package.
fn load(path: &Path) -> Result<XmlDocument, OfficeError> {
    let package = Package::new(path.to_path_buf());
    let bytes = package.read_part(WORD_PART)?;
    let document = xml::parse(&bytes).map_err(|error| OfficeError::Document {
        path: display(path),
        reason: error.to_string(),
    })?;
    let root = document.root().ok_or_else(no_body)?;
    if root.name != "w:document" || root.child("w:body").is_none() {
        return Err(OfficeError::Document {
            path: display(path),
            reason: "word/document.xml is not a Word document body".to_owned(),
        });
    }
    Ok(document)
}

/// A closed document being changed, behind the trait the plan is written for.
struct DocxDocument {
    state: RefCell<State>,
}

/// What one change reads and writes.
struct State {
    document: XmlDocument,
    mark: Mark,
}

impl Document for DocxDocument {
    fn track_changes(&self) -> Result<bool, OfficeError> {
        // An `OOXML` change is always a tracked one, written as `w:ins` / `w:del`.
        Ok(true)
    }

    fn set_track_changes(&self, _on: bool) -> Result<(), OfficeError> {
        Ok(())
    }

    fn replace(&self, find: &str, replace: &str) -> Result<(), OfficeError> {
        let State { document, mark } = &mut *self.state.borrow_mut();
        let root = document.root_mut().ok_or_else(no_body)?;
        let changed = edit::replace_in(root, find, replace, mark);
        if changed == 0 {
            Err(OfficeError::NotFound(find.to_owned()))
        } else {
            Ok(())
        }
    }

    fn insert(&self, text: &str) -> Result<(), OfficeError> {
        let State { document, mark } = &mut *self.state.borrow_mut();
        insert::insert_at_end(document, text, mark)
    }

    fn format(&self, find: &str, format: &Format) -> Result<usize, OfficeError> {
        let State { document, mark } = &mut *self.state.borrow_mut();
        let root = document.root_mut().ok_or_else(no_body)?;
        let changed = edit::format_in(root, find, format, mark)?;
        if changed == 0 {
            Err(OfficeError::NotFound(find.to_owned()))
        } else {
            Ok(changed)
        }
    }
}

/// The whole visible text: deleted text and field codes left out, a line break
/// after each paragraph.
fn text_of(document: &XmlDocument) -> String {
    let mut text = String::new();
    if let Some(root) = document.root() {
        collect_text(root, &mut text);
    }
    let end = text.trim_end_matches('\n').len();
    text.truncate(end);
    text
}

fn collect_text(element: &Element, text: &mut String) {
    for child in &element.children {
        let Node::Element(child) = child else {
            continue;
        };
        match child.name.as_str() {
            "w:del" | "w:instrText" => {}
            "w:t" => text.push_str(&child.text()),
            "w:tab" => text.push('\t'),
            "w:br" | "w:cr" => text.push('\n'),
            "w:noBreakHyphen" => text.push('-'),
            "w:p" => {
                collect_text(child, text);
                text.push('\n');
            }
            _ => collect_text(child, text),
        }
    }
}

/// The highest tracked-change id in the part, so new ones never share it.
fn max_id(element: &Element) -> u32 {
    let mut highest = 0;
    // An id that is not a positive number is not one a tracked change uses;
    // the new ids start above every id that is one.
    if let Some(value) = element.attr("w:id")
        && let Ok(id) = value.parse::<u32>()
    {
        highest = id;
    }
    for child in &element.children {
        if let Node::Element(child) = child {
            highest = highest.max(max_id(child));
        }
    }
    highest
}

/// The refusal of a document whose main part has no Word body.
fn no_body() -> OfficeError {
    OfficeError::Invalid("the document has no Word body".to_owned())
}

fn display(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}
