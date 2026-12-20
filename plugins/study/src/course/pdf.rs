//! A PDF course file, page by page, through `sillstone-pdf`.

use std::fs::File;
use std::io::Read as _;
use std::path::Path;

use tokio_util::sync::CancellationToken;

use crate::course::limit::{Extracted, Taken, take};
use crate::course::model::Page;
use crate::error::StudyError;

/// The most a PDF file may hold: a course is far below, and a file this large
/// is not read into memory. Proposed, the OOXML part limit.
const MAX_PDF_BYTES: u64 = 64 * 1024 * 1024;

/// The text of each page, the file's page count, and whether the text was cut.
pub(crate) fn read(
    path: &Path,
    cancel: &CancellationToken,
    max_text: usize,
) -> Result<Extracted, StudyError> {
    let bytes = read_bounded(path)?;
    let document = sillstone_pdf::Document::open(&bytes).map_err(|error| source(path, &error))?;
    let total = document.pages();
    let mut pages = Vec::new();
    let mut used = 0;
    let mut truncated = false;
    for index in 0..total {
        if cancel.is_cancelled() {
            return Err(StudyError::Cancelled);
        }
        let text = document
            .page_text(index)
            .map_err(|error| source(path, &error))?;
        let Taken { text, cut } = take(&text, max_text.saturating_sub(used));
        used = used.saturating_add(text.len());
        pages.push(Page {
            number: u32::try_from(index.saturating_add(1)).unwrap_or(u32::MAX),
            text,
        });
        if cut || used >= max_text {
            truncated = true;
            break;
        }
    }
    if pages.len() < total {
        truncated = true;
    }
    Ok(Extracted {
        pages,
        total,
        truncated,
    })
}

/// The file's bytes, refused past [`MAX_PDF_BYTES`].
fn read_bounded(path: &Path) -> Result<Vec<u8>, StudyError> {
    let metadata = std::fs::metadata(path).map_err(|source| StudyError::Io {
        path: display(path),
        source,
    })?;
    if metadata.len() > MAX_PDF_BYTES {
        return Err(StudyError::Source {
            path: display(path),
            reason: format!("the file is larger than {} MiB", MAX_PDF_BYTES >> 20),
        });
    }
    let file = File::open(path).map_err(|source| StudyError::Io {
        path: display(path),
        source,
    })?;
    let mut bytes = Vec::new();
    file.take(MAX_PDF_BYTES.saturating_add(1))
        .read_to_end(&mut bytes)
        .map_err(|source| StudyError::Io {
            path: display(path),
            source,
        })?;
    if u64::try_from(bytes.len()).map_or(true, |length| length > MAX_PDF_BYTES) {
        return Err(StudyError::Source {
            path: display(path),
            reason: format!("the file is larger than {} MiB", MAX_PDF_BYTES >> 20),
        });
    }
    Ok(bytes)
}

fn source(path: &Path, error: &sillstone_pdf::Error) -> StudyError {
    StudyError::Source {
        path: display(path),
        reason: error.to_string(),
    }
}

fn display(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}
