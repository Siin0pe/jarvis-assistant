//! Cutting a page's text at the tool's size limit.

use super::model::Page;

/// A page's text as kept under the limit.
pub(crate) struct Taken {
    /// The text kept.
    pub(crate) text: String,
    /// Whether it was cut to fit.
    pub(crate) cut: bool,
}

/// The pages a reader kept under the limit.
pub(crate) struct Extracted {
    /// The pages kept, in order.
    pub(crate) pages: Vec<Page>,
    /// How many pages the file holds.
    pub(crate) total: usize,
    /// Whether a page was cut or left out to fit.
    pub(crate) truncated: bool,
}

/// `text` without trailing whitespace, cut at a character boundary to at most
/// `max_bytes`.
pub(crate) fn take(mut text: String, max_bytes: usize) -> Taken {
    text.truncate(text.trim_end().len());
    let cut = text.len() > max_bytes;
    if cut {
        text.truncate(text.floor_char_boundary(max_bytes));
    }
    // The page is kept: it must not hold the room of what was cut.
    text.shrink_to_fit();
    Taken { text, cut }
}
