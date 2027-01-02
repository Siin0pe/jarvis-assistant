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
    // Only the reading order is used. A table of contents or metadata nested
    // deep enough overflows `rbook`'s stack, which ends the plugin.
    let book = Epub::options()
        .skip_toc(true)
        .skip_metadata(true)
        .read(Cursor::new(bytes))
        .map_err(|error| unreadable(path, &error))?;
    chapters(&book, UNPACKED_MAX_BYTES, cancel, out)
}

/// What a chapter that cannot be read counts for (proposed).
const BROKEN_COST: u64 = jarvis_ooxml::MAX_PART_BYTES / 16;

/// The chapters of `book`, at most `left` bytes of markup in all: the reading
/// order may name one chapter any number of times.
pub(super) fn chapters(
    book: &Epub,
    mut left: u64,
    cancel: &CancellationToken,
    out: &mut Gathered,
) -> Result<(), FilesError> {
    for (index, chapter) in book.reader().enumerate() {
        wanted(cancel)?;
        // A chapter that fails may have been decompressed whole: it counts too.
        let size = chapter.as_ref().map_or(BROKEN_COST, |chapter| {
            u64::try_from(chapter.content().len()).unwrap_or(u64::MAX)
        });
        let Some(rest) = left.checked_sub(size) else {
            out.line("[the rest of the book is not read: it is too large]");
            break;
        };
        left = rest;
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
    html_to_text(&without_empty_hidden(body)).trim().to_owned()
}

/// The elements whose content `html_to_text` leaves out.
const HIDDEN: [&str; 3] = ["<script", "<style", "<template"];

/// `xhtml` without the hidden elements that close themselves: `html_to_text`
/// reads `<script/>`, valid XHTML, as an opening tag and hides what follows.
fn without_empty_hidden(xhtml: &str) -> String {
    let mut kept = String::with_capacity(xhtml.len());
    let mut rest = xhtml;
    while let Some(at) = rest.find('<') {
        let (before, tag) = rest.split_at(at);
        kept.push_str(before);
        if let Some(length) = empty_hidden(tag) {
            rest = &tag[length..];
        } else {
            kept.push('<');
            rest = &tag[1..];
        }
    }
    kept.push_str(rest);
    kept
}

/// The length of the self-closing hidden element `tag` starts with.
fn empty_hidden(tag: &str) -> Option<usize> {
    let after = HIDDEN.iter().find_map(|name| tag.strip_prefix(name))?;
    if !after.starts_with(|next: char| next.is_ascii_whitespace() || next == '/') {
        return None;
    }
    let mut quote = None;
    let mut slash = false;
    for (at, byte) in after.bytes().enumerate() {
        match (quote, byte) {
            // No attribute holds one: the scan stays linear.
            (_, b'<') => return None,
            (Some(open), _) if byte == open => quote = None,
            (None, b'"' | b'\'') => quote = Some(byte),
            (None, b'>') => return slash.then(|| tag.len() - after.len() + at + 1),
            (Some(_) | None, _) => {}
        }
        slash = byte == b'/';
    }
    None
}
