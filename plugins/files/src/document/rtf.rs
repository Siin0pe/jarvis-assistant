//! A Rich Text Format document: its text, without the markup, in the code
//! pages it declares.

use std::path::Path;

use rtf_parser_tt::RtfDocument;
use tokio_util::sync::CancellationToken;

use super::gathered::{Gathered, unreadable, wanted};
use crate::error::FilesError;

pub(super) fn read(
    path: &Path,
    bytes: &[u8],
    cancel: &CancellationToken,
    out: &mut Gathered,
) -> Result<(), FilesError> {
    wanted(cancel)?;
    let found = scanned(bytes).map_err(|reason| unreadable(path, &reason))?;
    let document = RtfDocument::from_bytes(bytes).map_err(|error| unreadable(path, &error))?;
    // Said first: a cut at the limit would take a note at the end.
    if found.text_boxes && !out.line("[the text boxes of this file are not read]") {
        return Ok(());
    }
    if found.deletions && !out.line("[its tracked deletions are read as part of the text]") {
        return Ok(());
    }
    for line in document.get_text().lines() {
        if !out.line(line) {
            break;
        }
    }
    Ok(())
}

/// The deepest the groups may nest (proposed): the parser keeps a state for
/// each one open.
const DEPTH_MAX: usize = 256;

/// The most escaped line breaks in a row (proposed): the parser reads the rest
/// of the run again at each one.
const BREAKS_MAX: usize = 256;

/// The most braces and backslashes (proposed): the parser keeps a token or two
/// for each.
const MARKS_MAX: usize = 4_000_000;

/// What the parser does not say about a file.
#[derive(Default)]
struct Scanned {
    text_boxes: bool,
    deletions: bool,
}

/// Reads `bytes` once before the parser, which has no bound of its own.
fn scanned(bytes: &[u8]) -> Result<Scanned, &'static str> {
    let mut found = Scanned::default();
    let (mut depth, mut breaks, mut marks) = (0_usize, 0, 0);
    let mut rest = bytes;
    while let Some((&byte, after)) = rest.split_first() {
        rest = after;
        match byte {
            b'{' => depth += 1,
            b'}' => depth = depth.saturating_sub(1),
            b'\\' => {}
            // Not a token: it does not end a run.
            b'\r' | b'\n' => continue,
            _ => {
                breaks = 0;
                continue;
            }
        }
        marks += 1;
        if byte == b'\\' && matches!(after.first(), Some(b'\r' | b'\n')) {
            breaks += 1;
            rest = &after[1..];
        } else {
            breaks = 0;
            if byte == b'\\' {
                let length = after
                    .iter()
                    .take_while(|byte| byte.is_ascii_alphabetic())
                    .count();
                match &after[..length] {
                    b"shptxt" | b"dptxbxtext" => found.text_boxes = true,
                    b"deleted" => found.deletions = true,
                    _ => {}
                }
                // A control symbol is one byte: an escaped brace opens nothing.
                rest = &after[length.max(1).min(after.len())..];
            }
        }
        if depth > DEPTH_MAX || breaks > BREAKS_MAX || marks > MARKS_MAX {
            return Err("its markup is nested or repeated past what is read");
        }
    }
    Ok(found)
}
