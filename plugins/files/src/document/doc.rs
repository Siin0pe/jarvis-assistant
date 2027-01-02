//! A binary Word document (`.doc`): its text, then its headers, notes and
//! comments. A `.doc` that is RTF or plain text is read as what it is.

use std::borrow::Cow;
use std::io::Cursor;
use std::path::Path;
use std::sync::Arc;

use encoding_rs::Encoding;
use office_oxide::doc::DocDocument;
use tokio_util::sync::CancellationToken;

use super::decoded;
use super::gathered::{Gathered, unreadable, wanted};
use super::rtf;
use crate::error::FilesError;

pub(super) fn read(
    path: &Path,
    bytes: Arc<[u8]>,
    cancel: &CancellationToken,
    out: &mut Gathered,
) -> Result<(), FilesError> {
    wanted(cancel)?;
    // Programs also save RTF, HTML or plain text under this name.
    if bytes.starts_with(br"{\rtf") {
        return rtf::read(path, &bytes, cancel, out);
    }
    if let Some(text) = plain(path, &bytes) {
        for line in text.lines() {
            if !out.line(line) {
                break;
            }
        }
        return Ok(());
    }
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

/// `bytes` as text, UTF-8 or what [`decoded`] reads; `None` for a document
/// of Word, which holds a NUL and starts with no byte order mark.
fn plain<'a>(path: &Path, bytes: &'a [u8]) -> Option<Cow<'a, str>> {
    if bytes.contains(&0) && Encoding::for_bom(bytes).is_none() {
        return None;
    }
    match std::str::from_utf8(bytes) {
        Ok(text) => Some(Cow::Borrowed(text)),
        Err(_) => decoded(path, bytes).ok().map(Cow::Owned),
    }
}
