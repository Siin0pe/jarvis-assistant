//! Cutting a page's text at the tool's size limit.

/// `text` without trailing whitespace, cut at a character boundary to at most
/// `max_bytes`; the flag says whether it was cut.
pub(crate) fn take(text: &str, max_bytes: usize) -> (String, bool) {
    let text = text.trim_end();
    if text.len() <= max_bytes {
        return (text.to_owned(), false);
    }
    let mut end = max_bytes;
    while end > 0 && !text.is_char_boundary(end) {
        end -= 1;
    }
    (text[..end].to_owned(), true)
}
