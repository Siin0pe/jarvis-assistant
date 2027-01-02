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
    let document = RtfDocument::from_bytes(bytes).map_err(|error| unreadable(path, &error))?;
    for line in document.get_text().lines() {
        if !out.line(line) {
            break;
        }
    }
    Ok(())
}
