//! A `.docx` file edited as `OOXML`, without Office.
//!
//! The main part, `word/document.xml`, is read into the tree of
//! `jarvis-ooxml`, the edit changes it, and it is written back into the
//! package. Every change is a tracked change by `Jarvis`: text is deleted in
//! `w:del` / `w:delText` and added in `w:ins`, and formatting is changed
//! through `w:rPrChange`, so the user can accept or reject each one in Word.

mod edit;
mod format;
mod insert;
mod mark;
mod names;
mod run;

#[cfg(test)]
mod tests;

use std::cell::RefCell;
use std::path::Path;

use tokio_util::sync::CancellationToken;

use self::mark::Mark;
use crate::edit::{Document, Edit, Occurrences, apply_edit};
use crate::error::OfficeError;
use crate::format::Format;
use jarvis_ooxml::package::Package;
use jarvis_ooxml::xml::{Document as XmlDocument, Element, Node};

pub(crate) use jarvis_ooxml::docx::WORD_PART;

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
    Ok(jarvis_ooxml::docx::read(path)?)
}

/// Applies `change` to a closed Word document, as tracked changes.
///
/// # Errors
///
/// The errors of [`read`], the change's own refusal (a text it does not find, a
/// format it cannot write), [`OfficeError::Cancelled`] when the call is
/// cancelled before the file is written, and [`OfficeError::Io`] when the new
/// package cannot replace the file.
pub(crate) fn edit(
    path: &str,
    change: &Edit,
    cancel: &CancellationToken,
) -> Result<String, OfficeError> {
    edit_at(path, change, cancel, jiff::Timestamp::now().to_string())
}

/// [`edit()`] with the date every revision carries, for a test to know.
fn edit_at(
    path: &str,
    change: &Edit,
    cancel: &CancellationToken,
    date: String,
) -> Result<String, OfficeError> {
    let path = jarvis_ooxml::docx::document_path(path)?;
    let document = jarvis_ooxml::docx::load(&path)?;
    let next_id = max_id(document.root().ok_or_else(no_body)?).saturating_add(1);
    let server = DocxDocument {
        state: RefCell::new(State {
            document,
            mark: Mark::new(date, next_id),
        }),
    };
    let report = apply_edit(&server, change, cancel)?;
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

/// A closed document being changed, behind the trait an edit is written for.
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

    fn replace(&self, find: &str, replace: &str, which: Occurrences) -> Result<(), OfficeError> {
        let State { document, mark } = &mut *self.state.borrow_mut();
        let root = document.root_mut().ok_or_else(no_body)?;
        let changed = edit::replace_in(root, find, replace, which, mark);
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
