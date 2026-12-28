//! What is kept of what the model wrote about one part of a long file: what
//! the part is about, and the sentences it copied, once found in the part.

use std::collections::HashSet;

use crate::direct_command::words;

/// What starts the line on what a part is about.
const ABOUT: &str = "ABOUT:";

/// The longest line on what a part is about that is waited for, beside the
/// room of the part (proposed): nearly three times those measured, 216 bytes
/// at most.
const ABOUT_BYTES: usize = 600;

/// The least the copied sentences of one part may take, one of them, whatever
/// the room.
const COPIED_MIN_BYTES: usize = 200;

/// The most lines looked for in a part (proposed): four times what is asked.
const LINES_MAX: usize = 20;

/// How many words in a row are looked for in the part (proposed).
const RUN: usize = 3;

/// Ends what is cut.
pub(super) const CUT: &str = " […]";

/// The most the model may write about a part whose room is `most` bytes.
pub(super) fn longest(most: usize) -> usize {
    most.max(COPIED_MIN_BYTES) + ABOUT_BYTES
}

/// `written` about `part` in `most` bytes, `None` when nothing is left. The
/// first line says what the part is about. The others stay when the part
/// [holds](Source::holds) them, and win over the first when there is room for
/// one of the two only. `whole` is false when the model was still writing: the
/// last line may lack its end.
pub(super) fn kept(written: &str, part: &str, whole: bool, most: usize) -> Option<String> {
    let source = Source::new(part);
    let (named, written) = without_label(written);
    let mut lines: Vec<_> = written
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .collect();
    let about = lines
        .first()
        .is_some_and(|first| named || !source.holds(first))
        .then(|| [ABOUT, " ", lines.remove(0)].concat());
    if !whole && !written.ends_with('\n') {
        lines.pop();
    }
    let whole = whole && lines.len() <= LINES_MAX;
    lines.truncate(LINES_MAX);
    let asked = lines.len();
    lines.retain(|line| source.holds(line) || source.holds(without_number(line)));
    if lines.len() < asked {
        tracing::debug!(
            left_out = asked - lines.len(),
            "sentences the part does not hold"
        );
    }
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

/// `line` without the number a list gives it, « 2. » or « 2) ».
fn without_number(line: &str) -> &str {
    line.trim_start_matches(|c: char| c.is_ascii_digit())
        .strip_prefix(['.', ')'])
        .filter(|rest| rest.starts_with(char::is_whitespace))
        .unwrap_or(line)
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
    numbers: HashSet<String>,
}

impl Source {
    fn new(part: &str) -> Self {
        Self {
            words: words(part),
            numbers: numbers(part).map(str::to_owned).collect(),
        }
    }

    /// Whether `line` is copied from the part, which holds all its numbers, and
    /// two thirds of its runs of [`RUN`] words or, for a table's row
    /// (`| Dupont | 1200 |`), all its words in order, a cell apart.
    ///
    /// Asked for a date, the 4B model wrote « La réunion est de déplacée à
    /// aujourd'hui. » as if copied from a part that names no meeting. The part
    /// held none of its runs, 94% at least of those of the sentences copied,
    /// and 59% at most of those of what the 9B model said in its own words. A
    /// word changed in a long sentence, without a number, is not seen.
    fn holds(&self, line: &str) -> bool {
        let said = words(line);
        if said.is_empty() || !numbers(line).all(|number| self.numbers.contains(number)) {
            return false;
        }
        self.holds_runs(&said) || self.holds_row(&said, line.matches('|').count())
    }

    fn holds_runs(&self, said: &[String]) -> bool {
        let run = RUN.min(said.len());
        let sought: HashSet<_> = said.windows(run).collect();
        let found: HashSet<_> = self
            .words
            .windows(run)
            .filter(|words| sought.contains(words))
            .collect();
        let held = said
            .windows(run)
            .filter(|words| found.contains(words))
            .count();
        held * 3 >= (said.len() + 1 - run) * 2
    }

    /// Whether the part holds the words of `said`, a row with `bars`, in their
    /// order, with no more than one other word for each bar: a sheet gives its
    /// cells their address (`A2 = Dupont`).
    fn holds_row(&self, said: &[String], bars: usize) -> bool {
        bars > 0
            && (0..self.words.len()).any(|start| {
                let mut near = self.words[start..].iter().take(said.len() + bars);
                said.iter().all(|word| near.any(|held| held == word))
            })
    }
}

/// The numbers of `text`, « 15 » and « 30 » of « 15h30 ».
fn numbers(text: &str) -> impl Iterator<Item = &str> {
    text.split(|c: char| !c.is_numeric())
        .filter(|number| !number.is_empty())
}

#[cfg(test)]
mod tests;
