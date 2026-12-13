//! A sentence cut into what the reading rules look at: runs of letters,
//! numbers written in digits, single spaces and other marks.

use jarvis_protocol::Lang;

use crate::words::read_number;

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

/// The pieces of `text`; numbers are read with the separators of `lang`.
pub(super) fn pieces(text: &str, lang: Lang) -> Vec<Piece> {
    let chars: Vec<char> = text.chars().collect();
    let mut pieces = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c.is_ascii_digit() {
            let (int, frac, next) = read_number(&chars, i, lang);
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
