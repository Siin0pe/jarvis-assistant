//! A `PowerPoint` course file, slide by slide, through the OOXML package.

use std::path::Path;

use jarvis_ooxml::Package;
use jarvis_ooxml::xml::Element;
use tokio_util::sync::CancellationToken;

use crate::course::limit::{Extracted, Taken, take};
use crate::course::model::Page;
use crate::error::StudyError;

/// The text of each slide, the presentation's slide count, and whether the
/// text was cut.
pub(crate) fn read(
    path: &Path,
    cancel: &CancellationToken,
    max_text: usize,
) -> Result<Extracted, StudyError> {
    let package = Package::new(path.to_path_buf());
    let order = jarvis_ooxml::pptx::slide_parts(&package)?;
    let total = order.len();
    let mut pages = Vec::new();
    let mut used = 0;
    let mut truncated = false;
    for (index, part) in order.iter().enumerate() {
        if cancel.is_cancelled() {
            return Err(StudyError::Cancelled);
        }
        let slide = package.load(part)?;
        let mut text = String::new();
        if let Some(root) = slide.root() {
            collect(root, &mut text);
        }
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

/// Appends what `element` says to `text`: its runs, `<a:br>` as a line break,
/// `<a:tab>` as a tab, and a line break after each paragraph.
fn collect(element: &Element, text: &mut String) {
    match element.local_name() {
        "t" => text.push_str(&element.text()),
        "br" => text.push('\n'),
        "tab" => text.push('\t'),
        name => {
            for child in element.elements() {
                collect(child, text);
            }
            if name == "p" {
                text.push('\n');
            }
        }
    }
}
