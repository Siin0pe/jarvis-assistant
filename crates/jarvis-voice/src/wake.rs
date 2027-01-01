//! The wake on the name « Jarvis » at rest (spec §6.1, ADR-0245): the
//! listening thread transcribes each utterance the speech detector finds,
//! and a transcript that says the name wakes him (ADR-0245): `voice.wake`,
//! then the whole transcript as the request.

use jarvis_protocol::spoken_name::is_spoken_name;
use jarvis_protocol::spoken_words::{Apostrophes, SpokenWord, spoken_words};

/// Whether `text` says a spelling of the name, French or English.
#[must_use]
pub fn names_jarvis(text: &str) -> bool {
    words(text).iter().any(|word| is_spoken_name(&word.key))
}

/// The folded words of `text`, cut as the name is looked for.
pub(crate) fn keys(text: &str) -> Vec<String> {
    words(text).into_iter().map(|word| word.key).collect()
}

/// The [`spoken_words`] of `text`, apostrophes cutting them, except a `j'`
/// before the rest of the name, read with it (« J'arvis »).
fn words(text: &str) -> Vec<SpokenWord> {
    let mut words = spoken_words(text, Apostrophes::CutWords);
    let mut i = 0;
    while i + 1 < words.len() {
        let joined = format!("j{}", words[i + 1].key);
        if words[i].key == "j"
            && matches!(
                &text[words[i].span.end..words[i + 1].span.start],
                "'" | "\u{2019}"
            )
            && is_spoken_name(&joined)
        {
            let next = words.remove(i + 1);
            words[i].span.end = next.span.end;
            words[i].key = joined;
        }
        i += 1;
    }
    words
}
