//! A sentence cut into what the reading rules look at: runs of letters,
//! numbers written in digits, single spaces and other marks.

use jarvis_protocol::Lang;

use super::units;
use crate::words::{digits_at, read_number};

/// One piece of a sentence.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Piece {
    /// A run of letters: « Louis », `XIVe`, « h ».
    Word(String),
    /// A number written in digits.
    Number(Number),
    /// One white space.
    Space(char),
    /// Any other character: punctuation, a symbol, a sign.
    Mark(char),
}

/// A number written in digits, its thousands grouped or not.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Number {
    /// The digits of the integer part.
    pub(super) int: String,
    /// The digits of the decimal part, if any.
    pub(super) frac: Option<String>,
    /// The number as written.
    pub(super) text: String,
}

impl Number {
    /// The value of a whole number written as plain digits, `max_len` at
    /// most: « 14 » in « 14h30 », not « 1 000 ».
    pub(super) fn plain(&self, max_len: usize) -> Option<u64> {
        if self.frac.is_some()
            || self.text.len() > max_len
            || !self.text.bytes().all(|b| b.is_ascii_digit())
        {
            return None;
        }
        self.text.parse().ok()
    }

    /// The value of a whole number, its thousands grouped or not.
    pub(super) fn whole(&self) -> Option<u64> {
        if self.frac.is_some() {
            return None;
        }
        self.int.parse().ok()
    }
}

impl Piece {
    /// Appends the piece as written.
    pub(super) fn write(&self, out: &mut String) {
        match self {
            Self::Word(word) => out.push_str(word),
            Self::Number(number) => out.push_str(&number.text),
            Self::Space(c) | Self::Mark(c) => out.push(*c),
        }
    }
}

/// The word at `i`.
pub(super) fn word(p: &[Piece], i: usize) -> Option<&str> {
    match p.get(i) {
        Some(Piece::Word(word)) => Some(word.as_str()),
        _ => None,
    }
}

/// The number at `i`.
pub(super) fn number(p: &[Piece], i: usize) -> Option<&Number> {
    match p.get(i) {
        Some(Piece::Number(number)) => Some(number),
        _ => None,
    }
}

/// The mark at `i`.
pub(super) fn mark(p: &[Piece], i: usize) -> Option<char> {
    match p.get(i) {
        Some(Piece::Mark(mark)) => Some(*mark),
        _ => None,
    }
}

/// The index past one space at `j`, or `j` when there is none.
pub(super) fn gap(p: &[Piece], j: usize) -> usize {
    if matches!(p.get(j), Some(Piece::Space(_))) {
        j + 1
    } else {
        j
    }
}

/// The word one space before `i`.
pub(super) fn word_before(p: &[Piece], i: usize) -> Option<&str> {
    match p.get(i.checked_sub(1)?)? {
        Piece::Space(_) => word(p, i.checked_sub(2)?),
        _ => None,
    }
}

/// Whether `word`, in lower case, is one of `list`.
pub(super) fn listed(list: &[&str], word: &str) -> bool {
    let lower = word.to_lowercase();
    list.contains(&lower.as_str())
}

/// What stands for a dot that separates no part of a number.
const NO_SEPARATOR: char = '\0';

/// `chars` as [`read_number`] parses a sentence to read out: the separators
/// an answer writes rewritten one for one, so a number keeps its text. A
/// transcript is not rewritten: the echo filter counts its words piece by
/// piece between spaces.
fn separators(chars: &[char], lang: Lang) -> Vec<char> {
    let mut parsed = chars.to_vec();
    group_by_spaces(chars, &mut parsed);
    read_dots(chars, lang, &mut parsed);
    parsed
}

/// « 12 000 »: plain spaces group thousands after one to three digits that
/// can start a number, not « MP3 » or the minutes of « 10:30 ». The groups of
/// a phone number (« 0 800 123 456 », « +33 612 345 678 ») stay apart, and so
/// does a group against a capital that is no unit (« 9 950X », not
/// « 1 500W »). « 000 » is never a number of its own: it is grouped even
/// after a time.
fn group_by_spaces(chars: &[char], parsed: &mut [char]) {
    let mut i = 0;
    while i < chars.len() {
        let first = digits_at(chars, i);
        if first == 0 {
            i += 1;
            continue;
        }
        let before = i.checked_sub(1).map(|before| chars[before]);
        let inside = before
            .is_some_and(|c| c.is_alphanumeric() || matches!(c, ':' | '/' | '.' | ','))
            || (ends_a_time_or_date(&chars[..i], first)
                && !chars[i + first..].starts_with(&[' ', '0', '0', '0']));
        // Not the « 0 » of a score (« 3-0 »).
        let phone = !inside && (before == Some('+') || (chars[i] == '0' && before != Some('-')));
        let starts = first <= 3 && chars[i] != '0' && !inside && !phone;
        i += first;
        if phone {
            while chars.get(i) == Some(&' ') && digits_at(chars, i + 1) > 0 {
                i += 1 + digits_at(chars, i + 1);
            }
        }
        while starts
            && chars.get(i) == Some(&' ')
            && digits_at(chars, i + 1) == 3
            && !names_a_model(&chars[i + 4..])
        {
            parsed[i] = '\u{a0}';
            i += 4;
        }
    }
}

/// Whether `tail`, written against a number, makes it a model's name
/// (« 950X ») rather than an amount (« 500W »).
fn names_a_model(tail: &[char]) -> bool {
    let letters: String = tail.iter().take_while(|c| c.is_alphabetic()).collect();
    letters.starts_with(char::is_uppercase) && units::by_symbol(&letters).is_none()
}

/// Whether the `digits` digits after `head` are the minutes of « 14 h 30 »
/// or the day of « 2026-12-13 ».
fn ends_a_time_or_date(head: &[char], digits: usize) -> bool {
    match head {
        [before @ .., 'h', gap] if gap.is_whitespace() => {
            let hour = before.iter().rfind(|c| !c.is_whitespace());
            digits == 2 && hour.is_some_and(char::is_ascii_digit)
        }
        [year @ .., '-', tens, ones, '-'] => {
            digits <= 2
                && [tens, ones].iter().all(|c| c.is_ascii_digit())
                && year
                    .last_chunk::<4>()
                    .is_some_and(|year| year.iter().all(char::is_ascii_digit))
        }
        _ => false,
    }
}

/// A single dot before one or two digits is a French decimal point. Numbers
/// joined by several dots (« 192.168.1.1 ») stay apart, unless they are
/// French thousands (« 1.234.567 ») not written as an address.
fn read_dots(chars: &[char], lang: Lang, parsed: &mut [char]) {
    let french = matches!(lang, Lang::Fr);
    let mut i = 0;
    while i < chars.len() {
        let first = digits_at(chars, i);
        if first == 0 {
            i += 1;
            continue;
        }
        let mut end = i + first;
        let mut dots = Vec::new();
        let mut thousands = first <= 3;
        while chars.get(end) == Some(&'.') {
            let group = digits_at(chars, end + 1);
            if group == 0 {
                break;
            }
            thousands &= group == 3;
            dots.push(end);
            end += 1 + group;
        }
        match dots.as_slice() {
            &[dot] if french && end - dot <= 3 => parsed[dot] = ',',
            [_, _, ..] if !(french && thousands) || address(&chars[i..end]) => {
                for &dot in &dots {
                    parsed[dot] = NO_SEPARATOR;
                }
            }
            _ => {}
        }
        i = end;
    }
}

/// Whether `dotted` is written as an IPv4 address: four numbers of 255 at
/// most, none with a leading zero, unlike « 1.000.000.000 ».
fn address(dotted: &[char]) -> bool {
    let text: String = dotted.iter().collect();
    text.split('.').count() == 4
        && text
            .split('.')
            .all(|part| part.parse::<u8>().is_ok() && (part.len() == 1 || !part.starts_with('0')))
}

/// The pieces of `text`; numbers are read with the separators of `lang`.
pub(super) fn pieces(text: &str, lang: Lang) -> Vec<Piece> {
    let chars: Vec<char> = text.chars().collect();
    let parsed = separators(&chars, lang);
    let mut pieces = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c.is_ascii_digit() {
            let (int, frac, next) = read_number(&parsed, i, lang);
            pieces.push(Piece::Number(Number {
                int,
                frac,
                text: chars[i..next].iter().collect(),
            }));
            i = next;
        } else if c.is_alphabetic() {
            let start = i;
            while i < chars.len() && chars[i].is_alphabetic() {
                i += 1;
            }
            pieces.push(Piece::Word(chars[start..i].iter().collect()));
        } else {
            pieces.push(if c.is_whitespace() {
                Piece::Space(c)
            } else {
                Piece::Mark(c)
            });
            i += 1;
        }
    }
    pieces
}
