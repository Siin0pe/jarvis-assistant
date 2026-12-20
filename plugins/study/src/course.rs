//! Reads a course file page by page: a PDF, a Word `.docx` or a `PowerPoint`
//! `.pptx`.

mod limit;
mod model;
mod path;
mod pdf;
mod pptx;

use std::path::Path;

use tokio_util::sync::CancellationToken;

use self::limit::{Extracted, Taken, take};
use crate::error::StudyError;

pub use self::model::{Course, Kind, Page};

/// The most text one `study.read_course` call returns: 256 KiB, the file
/// read limit proposed in ADR-0063, which a course of 20 pages stays far
/// below (proposed).
pub const MAX_TEXT_BYTES: usize = 256 * 1024;

/// Reads a course file, page by page.
///
/// # Errors
///
/// [`StudyError::Path`] when the path cannot be resolved,
/// [`StudyError::Invalid`] when it is not an absolute file path,
/// [`StudyError::Unsupported`] when its extension is not `.pdf`, `.docx` or
/// `.pptx`, [`StudyError::Io`] when the file cannot be read,
/// [`StudyError::Source`] when its format or a page cannot be read, and
/// [`StudyError::Cancelled`] when the call is cancelled.
pub(crate) fn read(path: &str, cancel: &CancellationToken) -> Result<Course, StudyError> {
    let (path, kind) = self::path::course_path(path)?;
    let Extracted {
        pages,
        total,
        truncated,
    } = match kind {
        Kind::Pdf => pdf::read(&path, cancel, MAX_TEXT_BYTES)?,
        Kind::Word => word(&path, cancel)?,
        Kind::PowerPoint => pptx::read(&path, cancel, MAX_TEXT_BYTES)?,
    };
    Ok(Course {
        kind,
        pages,
        total,
        truncated,
    })
}

/// A Word document's pages, through the shared OOXML crate.
fn word(path: &Path, cancel: &CancellationToken) -> Result<Extracted, StudyError> {
    if cancel.is_cancelled() {
        return Err(StudyError::Cancelled);
    }
    let pages = jarvis_ooxml::docx::read_pages(path).map_err(|error| match error {
        jarvis_ooxml::Error::Invalid(reason) => StudyError::Source {
            path: path.to_string_lossy().into_owned(),
            reason,
        },
        other => StudyError::from(other),
    })?;
    if cancel.is_cancelled() {
        return Err(StudyError::Cancelled);
    }
    let total = pages.len();
    let mut out = Vec::with_capacity(pages.len());
    let mut used = 0;
    let mut truncated = false;
    for page in pages {
        let Taken { text, cut } = take(&page.text, MAX_TEXT_BYTES.saturating_sub(used));
        used = used.saturating_add(text.len());
        out.push(Page {
            number: page.number,
            text,
        });
        if cut || used >= MAX_TEXT_BYTES {
            truncated = true;
            break;
        }
    }
    if out.len() < total {
        truncated = true;
    }
    Ok(Extracted {
        pages: out,
        total,
        truncated,
    })
}
