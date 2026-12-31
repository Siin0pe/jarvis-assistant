//! The wake on the name « Jarvis » at rest (spec §6.1, ADR-0080): the
//! listening thread transcribes each utterance the speech detector finds,
//! and a transcript that says the name wakes him (ADR-0197): `voice.wake`,
//! then the whole transcript as the request.

use caseless::Caseless;
use jarvis_protocol::spoken_name::is_spoken_name;
use unicode_normalization::UnicodeNormalization;
use unicode_normalization::char::is_combining_mark;

/// `text` case folded and without accents: the Unicode canonical caseless
/// match (`caseless` for the case folding, `unicode-normalization` for
/// NFD), then without its combining marks. The name's spellings are
/// compared folded this way.
fn fold(text: &str) -> String {
    text.nfd()
        .default_case_fold()
        .nfd()
        .filter(|c| !is_combining_mark(*c))
        .collect()
}

/// A word of the text: its bytes in the text, and its folded form.
struct Word {
    start: usize,
    end: usize,
    key: String,
}

/// Whether `text` says a spelling of the name, French or English.
#[must_use]
pub fn names_jarvis(text: &str) -> bool {
    words(text).iter().any(|word| is_spoken_name(&word.key))
}

/// The folded words of `text`, cut as the name is looked for.
pub(crate) fn keys(text: &str) -> Vec<String> {
    words(text).into_iter().map(|word| word.key).collect()
}

/// The words of `text`: runs of letters and digits, combining marks
/// included, cut at apostrophes, hyphens, spaces and punctuation, except a
/// `j'` before the rest of the name, read with it (« J'arvis »).
fn words(text: &str) -> Vec<Word> {
    let mut words = split(text);
    let mut i = 0;
    while i + 1 < words.len() {
        let joined = format!("j{}", words[i + 1].key);
        if words[i].key == "j"
            && matches!(&text[words[i].end..words[i + 1].start], "'" | "\u{2019}")
            && is_spoken_name(&joined)
        {
            let next = words.remove(i + 1);
            words[i].end = next.end;
            words[i].key = joined;
        }
        i += 1;
    }
    words
}

/// The runs of letters and digits of `text`, combining marks included.
fn split(text: &str) -> Vec<Word> {
    let mut words = Vec::new();
    let mut start = None;
    let ends = text.char_indices().map(Some).chain([None]);
    for item in ends {
        let in_word = item.is_some_and(|(_, c)| c.is_alphanumeric() || is_combining_mark(c));
        match (item, in_word, start) {
            (Some((i, _)), true, None) => start = Some(i),
            (_, false, Some(first)) => {
                let end = item.map_or(text.len(), |(i, _)| i);
                words.push(Word {
                    start: first,
                    end,
                    key: fold(&text[first..end]),
                });
                start = None;
            }
            _ => {}
        }
    }
    words
}
