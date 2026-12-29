//! What the voice reads of a sentence: numbers, dates, times, units and
//! Roman numerals written out in words, in the language of the sentence, so
//! a voice that reads letters only never skips « XIV » or « 14h30 ». The HUD
//! shows the sentence as written; the voice and the echo filter get this
//! text.
//!
//! The shared pipeline cuts the sentence into pieces and reads each number
//! from its context; the rules of each language, its separators, dates,
//! times, units, ordinals and spelled numbers, live in its own module
//! (`fr.rs`, `en.rs`). The numbers are spelled by `num2words`.

mod en;
mod fr;
mod language;
mod pieces;
mod regnal;
mod roman;
mod spell;
mod units;

use jarvis_protocol::Lang;

use self::language::Reading;
use self::pieces::{Number, Piece, gap, listed, mark, number, pieces as scan, word};
use self::units::Unit;

/// The reading rules of `lang`.
fn rules(lang: Lang) -> &'static Reading {
    match lang {
        Lang::Fr => &fr::RULES,
        Lang::En => &en::RULES,
    }
}

/// Whether a Roman numeral after `word` is a plain number, in any language: a
/// sentence may quote a title of the other one (« Section IV »).
fn numbered(word: &str) -> bool {
    [fr::NUMBERED, en::NUMBERED]
        .iter()
        .any(|list| listed(list, word))
}

/// Whether a Roman numeral before `word` is an ordinal, in any language.
fn century(word: &str) -> bool {
    [fr::CENTURY, en::CENTURY]
        .iter()
        .any(|list| listed(list, word))
}

/// `text` as the voice reads it in `lang`.
pub(crate) fn spoken(text: &str, lang: Lang) -> String {
    let pieces = pieces(text, lang);
    let mut out = String::with_capacity(text.len() + text.len() / 2);
    let mut i = 0;
    while i < pieces.len() {
        if let Some((said, next)) = read(&pieces, i, lang) {
            join(&mut out, &said);
            i = next;
        } else {
            let start = out.len();
            pieces[i].write(&mut out);
            // A word written against a number read out: « 4K ».
            if out[..start].ends_with(char::is_alphanumeric)
                && out[start..].starts_with(char::is_alphanumeric)
            {
                out.insert(start, ' ');
            }
            i += 1;
        }
    }
    out
}

/// The pieces of `text`, numbers and separators read in `lang`.
fn pieces(text: &str, lang: Lang) -> Vec<Piece> {
    let chars: Vec<char> = text.chars().collect();
    let parsed = (rules(lang).separators)(&chars);
    scan(&chars, &parsed, lang)
}

/// Appends `said`, a space before it when it would touch a word.
fn join(out: &mut String, said: &str) {
    if out.ends_with(char::is_alphanumeric) && said.starts_with(char::is_alphanumeric) {
        out.push(' ');
    }
    out.push_str(said);
}

/// What the pieces from `i` read as, and the index past them; `None` keeps
/// the piece as written.
fn read(p: &[Piece], i: usize, lang: Lang) -> Option<(String, usize)> {
    match &p[i] {
        Piece::Number(number) => Some(number_at(p, i, number, lang)),
        Piece::Word(word) => word_at(p, i, word, lang),
        Piece::Mark(mark) => mark_at(p, i, *mark, lang),
        Piece::Space(_) => None,
    }
}

/// A number, with what follows it.
fn number_at(p: &[Piece], i: usize, n: &Number, lang: Lang) -> (String, usize) {
    let rules = rules(lang);
    (rules.date)(p, i)
        .or_else(|| (rules.time)(p, i))
        .or_else(|| {
            let said = (rules.ordinal_word)(n.whole()?, word(p, i + 1)?)?;
            Some((said, i + 2))
        })
        .or_else(|| rules.decade.and_then(|decade| decade(p, i, n)))
        .or_else(|| {
            let (unit, next) = unit_after(p, gap(p, i + 1))?;
            Some(((rules.quantity)(n, unit), next))
        })
        .unwrap_or_else(|| ((rules.plain)(p, i, n), i + 1))
}

/// The unit written from `j`, and the index past it: the longest symbol of
/// one to three pieces (« km/h » before « km »).
fn unit_after(p: &[Piece], j: usize) -> Option<(Unit, usize)> {
    (1..=3).rev().find_map(|len| {
        let mut symbol = String::new();
        for piece in p.get(j..j + len)? {
            match piece {
                Piece::Word(w) => symbol.push_str(w),
                Piece::Mark(c) => symbol.push(*c),
                Piece::Number(_) | Piece::Space(_) => return None,
            }
        }
        let unit = units::by_symbol(&symbol)?;
        // « 1 l'a » is no litre, « 5m2 » no metre.
        let next = p.get(j + len);
        let free = !matches!(next, Some(Piece::Mark('\'' | '’') | Piece::Number(_)));
        free.then_some((unit, j + len))
    })
}

/// A mark: a minus sign or a currency written before its number.
fn mark_at(p: &[Piece], i: usize, c: char, lang: Lang) -> Option<(String, usize)> {
    match c {
        // A minus sign against a number, at the start or after a space:
        // « -5 °C », not « 2020-2026 ».
        '-' | '−'
            if number(p, i + 1).is_some()
                && (i == 0 || matches!(p[i - 1], Piece::Space(_) | Piece::Mark('('))) =>
        {
            Some((rules(lang).minus.to_owned(), i + 1))
        }
        // A currency written first: « $12 », « €5 ».
        '$' | '€' | '£' => {
            let n = number(p, i + 1)?;
            let unit = units::by_symbol(c.encode_utf8(&mut [0; 4]))?;
            Some(((rules(lang).quantity)(n, unit), i + 2))
        }
        _ => None,
    }
}

/// A word: « n° », a Roman numeral with its suffix or in its context.
fn word_at(p: &[Piece], i: usize, w: &str, lang: Lang) -> Option<(String, usize)> {
    if matches!(w, "n" | "N") && mark(p, i + 1) == Some('°') {
        return Some((rules(lang).number_word.to_owned(), i + 2));
    }
    roman_with_suffix(w, lang)
        .or_else(|| (rules(lang).roman_in_context)(p, i, w))
        .map(|said| (said, i + 1))
}

/// A Roman numeral with an ordinal suffix: `XXe`, `Ier`, `IIIrd`.
/// A lone L, C, D or M is a word (« Le », « Ces », « Des »).
fn roman_with_suffix(w: &str, lang: Lang) -> Option<String> {
    let end = w.find(|c: char| !matches!(c, 'I' | 'V' | 'X' | 'L' | 'C' | 'D' | 'M'))?;
    let (numeral, suffix) = w.split_at(end);
    if numeral.is_empty() || (numeral.len() == 1 && !matches!(numeral, "I" | "V" | "X")) {
        return None;
    }
    (rules(lang).ordinal_word)(roman::value(numeral)?, suffix)
}

#[cfg(test)]
mod tests;
