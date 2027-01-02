//! An EPUB book, chapter by chapter in its reading order.

use std::io::Cursor;
use std::path::Path;
use std::sync::Arc;

use jarvis_ooxml::Package;
use mail_parser::html_to_text;
use rbook::Epub;
use tokio_util::sync::CancellationToken;

use super::gathered::{Gathered, UNPACKED_MAX_BYTES, unreadable, wanted};
use crate::error::FilesError;

pub(super) fn read(
    path: &Path,
    bytes: Arc<[u8]>,
    cancel: &CancellationToken,
    out: &mut Gathered,
) -> Result<(), FilesError> {
    // `rbook` decompresses a part whatever its size.
    Package::from_bytes(path.to_owned(), Arc::clone(&bytes))
        .check_parts(UNPACKED_MAX_BYTES, || wanted(cancel))?;
    let book = Epub::read(Cursor::new(bytes)).map_err(|error| unreadable(path, &error))?;
    for (index, chapter) in book.reader().enumerate() {
        wanted(cancel)?;
        let text = match chapter {
            Ok(chapter) => body_text(chapter.content()),
            Err(error) => format!("[this chapter could not be read: {error}]"),
        };
        if !(out.line(&format!("[Chapter {}]", index + 1)) && out.line(&text)) {
            break;
        }
    }
    Ok(())
}

/// The text of a chapter's body. Its head is left out before the markup is
/// read: an empty `<script/>` there, valid XHTML, would hide all that follows.
fn body_text(xhtml: &str) -> String {
    let body = xhtml.find("<body").map_or(xhtml, |at| &xhtml[at..]);
    html_to_text(body).trim().to_owned()
}
