//! Numbers read in the language the words are written in, selected from the
//! rule modules of each language.

use jarvis_protocol::Lang;

use super::{en, fr};

pub(super) fn read_number(chars: &[char], i: usize, lang: Lang) -> (String, Option<String>, usize) {
    match lang {
        Lang::Fr => fr::read_number(chars, i),
        Lang::En => en::read_number(chars, i),
    }
}

pub(super) fn integer_words(digits: &str, lang: Lang) -> String {
    match lang {
        Lang::Fr => fr::integer_words(digits),
        Lang::En => en::integer_words(digits),
    }
}

pub(super) fn decimal_words(int: &str, frac: &str, lang: Lang) -> String {
    match lang {
        Lang::Fr => fr::decimal_words(int, frac),
        Lang::En => en::decimal_words(int, frac),
    }
}

pub(super) const fn percent_word(lang: Lang) -> &'static str {
    match lang {
        Lang::Fr => fr::percent_word(),
        Lang::En => en::percent_word(),
    }
}
