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
pub(crate) fn take(text: &str, max_bytes: usize) -> Taken {
    let text = text.trim_end();
    if text.len() <= max_bytes {
        return Taken {
            text: text.to_owned(),
            cut: false,
        };
    }
    let mut end = max_bytes;
    while end > 0 && !text.is_char_boundary(end) {
        end -= 1;
    }
    Taken {
        text: text[..end].to_owned(),
        cut: true,
    }
}
