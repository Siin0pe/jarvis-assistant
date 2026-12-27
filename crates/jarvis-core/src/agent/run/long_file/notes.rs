//! What is kept of what the model wrote about one part of a long file: what
//! the part is about, and the sentences it copied, once found in the part.

use std::collections::HashSet;

use crate::direct_command::words;

/// What starts the line on what a part is about.
const ABOUT: &str = "ABOUT:";

/// The longest line on what a part is about that is waited for, beside the
/// room of the part (proposed): three times those measured, 190 bytes at most.
const ABOUT_BYTES: usize = 600;

/// The least the copied sentences of one part may take, one of them, whatever
/// the room.
const COPIED_MIN_BYTES: usize = 200;

/// How many words in a row are looked for in the part (proposed).
const RUN: usize = 3;

/// Ends what is cut.
pub(super) const CUT: &str = " […]";

/// The most the model may write about a part whose room is `most` bytes.
pub(super) fn longest(most: usize) -> usize {
    most.max(COPIED_MIN_BYTES) + ABOUT_BYTES
}

/// `written` about `part` in `most` bytes, `None` when nothing is left. The
/// first line says what the part is about. The others stay when they are
/// [`copied`], and win over the first when all does not fit. `whole` is false
/// when the model was still writing: the last line may lack its end.
pub(super) fn kept(written: &str, part: &str, whole: bool, most: usize) -> Option<String> {
    let source = Source::new(part);
    let mut lines: Vec<_> = written
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .collect();
    if !whole && lines.len() > 1 {
        lines.pop();
    }
    let about = lines
        .first()
        .is_some_and(|first| first.starts_with(ABOUT) || !source.holds(first))
        .then(|| lines.remove(0));
    let asked = lines.len();
    lines.retain(|line| source.holds(line));
    if lines.len() < asked {
        tracing::debug!(
            left_out = asked - lines.len(),
            "sentences the part does not hold"
        );
    }
    let copied = lines.join("\n");
    let about = about.map(|about| {
        let about = about.strip_prefix(ABOUT).unwrap_or(about).trim();
        [ABOUT, " ", about].concat()
    });
    match about {
        Some(about) if copied.is_empty() => cut(&about, whole, most),
        Some(about) if whole && about.len() + 1 + copied.len() <= most => {
            Some([&about, "\n", &copied].concat())
        }
        _ => cut(&copied, whole, most.max(COPIED_MIN_BYTES)),
    }
}

/// `text` in `most` bytes, cut at a line when it can be.
fn cut(text: &str, whole: bool, most: usize) -> Option<String> {
    if whole && text.len() <= most {
        return (!text.is_empty()).then(|| text.to_owned());
    }
    let room = most.saturating_sub(CUT.len());
    let mut kept = &text[..text.floor_char_boundary(room)];
    if kept.len() < text.len() {
        kept = kept.rfind('\n').map_or(kept, |end| &kept[..end]);
    }
    let kept = kept.trim_end();
    (!kept.is_empty()).then(|| [kept, CUT].concat())
}

/// The words of a part, to look for a sentence in it.
struct Source {
    words: Vec<String>,
    /// Its numbers, « 15 » and « 30 » of « 15h30 ».
    numbers: HashSet<String>,
}

impl Source {
    fn new(part: &str) -> Self {
        Self {
            words: words(part),
            numbers: numbers(part).map(str::to_owned).collect(),
        }
    }

    /// Whether `line` is copied from the part: half of its runs of [`RUN`]
    /// words are there, and all its numbers. Asked for a date, the 4B model
    /// wrote « La réunion est de déplacée à aujourd'hui. » as if copied from a
    /// part that names no meeting. Of 45 lines read, those copied had 94% of
    /// their runs in the part, at least, and that one none. Half leaves room
    /// for a word cut at the end of a line in a PDF.
    fn holds(&self, line: &str) -> bool {
        let said = words(line);
        let run = RUN.min(said.len());
        if run == 0 || !numbers(line).all(|number| self.numbers.contains(number)) {
            return false;
        }
        let runs = said.len() + 1 - run;
        let sought: HashSet<_> = said.windows(run).collect();
        let found: HashSet<_> = self
            .words
            .windows(run)
            .filter(|words| sought.contains(words))
            .collect();
        said.windows(run)
            .filter(|words| found.contains(words))
            .count()
            * 2
            >= runs
    }
}

/// The numbers of `text`, its runs of digits.
fn numbers(text: &str) -> impl Iterator<Item = &str> {
    text.split(|c: char| !c.is_numeric())
        .filter(|number| !number.is_empty())
}

#[cfg(test)]
mod tests;
