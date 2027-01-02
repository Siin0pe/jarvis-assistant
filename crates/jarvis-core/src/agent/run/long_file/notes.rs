//! What is kept of what the model wrote about one part of a long file: what
//! the part is about, and the sentences it copied, in the room of the part.

use crate::agent::given::adds_address;

/// What starts the line on what a part is about.
const ABOUT: &str = "ABOUT:";

/// The longest line on what a part is about that is waited for, beside the
/// room of the part (proposed): nearly three times those measured, 216 bytes
/// at most.
const ABOUT_BYTES: usize = 600;

/// The least the copied sentences of one part may take, one of them, whatever
/// the room.
const COPIED_MIN_BYTES: usize = 200;

/// Ends what is cut.
pub(super) const CUT: &str = " […]";

/// The most the model may write about a part whose room is `most` bytes.
pub(super) fn longest(most: usize) -> usize {
    most.max(COPIED_MIN_BYTES) + ABOUT_BYTES
}

/// `written` about `part` in `most` bytes, `None` when nothing is left. A first line with
/// [`ABOUT`] says what the part is about. The others are the copied sentences,
/// which win over it when there is room for one of the two only. `whole` is
/// false when the model was still writing: the last line may lack its end. A
/// line with an e-mail address that the part does not name is left out.
pub(super) fn kept(written: &str, part: &str, whole: bool, most: usize) -> Option<String> {
    let (named, written) = without_label(written);
    let mut lines: Vec<_> = written
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .collect();
    let about = (named && !lines.is_empty()).then(|| [ABOUT, " ", lines.remove(0)].concat());
    if !whole && !written.ends_with('\n') {
        lines.pop();
    }
    lines.retain(|line| !adds_address(line, part));
    let about = about.filter(|line| !adds_address(line, part));
    let copied = lines.join("\n");
    let end = if whole { 0 } else { CUT.len() };
    match about {
        Some(about) if copied.is_empty() => cut(&about, whole, most),
        Some(about) if about.len() + 1 + copied.len() + end <= most => {
            cut(&[&about, "\n", &copied].concat(), whole, most)
        }
        _ => cut(&copied, whole, most.max(COPIED_MIN_BYTES)),
    }
}

/// `written` without [`ABOUT`] at its start, and whether it was there, in bold
/// or in small letters too.
fn without_label(written: &str) -> (bool, &str) {
    let around = |c: char| c == '*' || c.is_whitespace();
    let name = ABOUT.trim_end_matches(':');
    match written
        .trim_start_matches(around)
        .split_at_checked(name.len())
    {
        Some((label, rest)) if label.eq_ignore_ascii_case(name) => {
            match rest.trim_start_matches(around).strip_prefix(':') {
                Some(about) => (true, about.trim_start_matches(around)),
                None => (false, written),
            }
        }
        _ => (false, written),
    }
}

/// `text` in `most` bytes, cut at a line when it can be.
fn cut(text: &str, whole: bool, most: usize) -> Option<String> {
    if whole && text.len() <= most {
        // A copy: a slice of the notes, kept after them.
        return (!text.is_empty()).then(|| text.to_owned());
    }
    let room = most.saturating_sub(CUT.len());
    let mut kept = &text[..text.floor_char_boundary(room)];
    if kept.len() < text.len() {
        kept = kept
            .rfind('\n')
            .map_or_else(|| before_address(text, kept.len()), |end| &kept[..end]);
    }
    let kept = kept.trim_end();
    (!kept.is_empty()).then(|| [kept, CUT].concat())
}

/// The first `end` bytes of `text`, without the address that a cut there would
/// shorten: what is left of it may be another one.
fn before_address(text: &str, end: usize) -> &str {
    let (kept, rest) = text.split_at(end);
    let word = kept.rfind(char::is_whitespace).unwrap_or(0);
    if !rest.starts_with(char::is_whitespace) && kept[word..].contains('@') {
        &kept[..word]
    } else {
        kept
    }
}

#[cfg(test)]
mod tests;
