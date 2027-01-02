//! A binary Word document (`.doc`): its text, then its headers, notes and
//! comments.

use std::io::Cursor;
use std::path::Path;
use std::sync::Arc;

use office_oxide::doc::DocDocument;
use tokio_util::sync::CancellationToken;

use super::gathered::{Gathered, unreadable, wanted};
use crate::error::FilesError;

pub(super) fn read(
    path: &Path,
    bytes: Arc<[u8]>,
    cancel: &CancellationToken,
    out: &mut Gathered,
) -> Result<(), FilesError> {
    wanted(cancel)?;
    let document =
        DocDocument::from_reader(Cursor::new(bytes)).map_err(|error| unreadable(path, &error))?;
    // Said first: a cut at the limit would take a note at the end.
    if !document.text_complete() && !out.line("[part of this document could not be read]") {
        return Ok(());
    }
    for line in document.plain_text().lines() {
        if !out.line(line) {
            break;
        }
    }
    Ok(())
}
