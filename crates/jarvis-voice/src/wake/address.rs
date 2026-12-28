//! Whether a transcript that names « Jarvis » calls him or only speaks of
//! him (EF-25): the rule between the transcript and `voice.wake`.
//!
//! The listening thread transcribes each utterance at rest, and
//! [`Addressing::read`] classifies the text. Only an [`Addressing::Call`] is
//! to open a turn (the listening thread applies the rule): a name the
//! punctuation does not set apart from the sentence (« Jarvis a dit… »,
//! « ask Jarvis », « Jarvis quelle heure… ») opens nothing. A request said
//! before the name (« Quelle heure est-il ? Jarvis. »,
//! « What do you think, Jarvis? ») is the call's request.
//!
//! A pure function on the text, French and English, written against
//! Nemotron's transcripts of a name on the reference machine. It
//! reads the commas a recognizer writes around a name said to someone
//! (Nemotron punctuates), and the words on each side of the name.

mod lexicon;

use jarvis_protocol::spoken_name::{is_spoken_name, sounds_like_name};
use lexicon::{GLUED, GREETINGS, HEARD_ALONE_ONSETS, HEARD_ONSETS, INTERJECTIONS};
use unicode_normalization::char::is_combining_mark;

use crate::answer::ShortAnswer;
use crate::words::fold;

/// Longest request, in characters, of a call with more than interjections
/// before the name in its sentence: past it, the text is a flow of speech
/// (a group conversation, a video call), not a request to Jarvis, and not a
/// call.
pub const REQUEST_CHARS: usize = 200;

/// Longest request, in characters, of a call with only interjections or
/// nothing before the name in its sentence (« Jarvis, … »): a request
/// dictated at length passes, about 70 words.
pub const REQUEST_CHARS_AT_HEAD: usize = 400;

/// Who a transcript that names « Jarvis » speaks to.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Addressing {
    /// Spoken to Jarvis: « Jarvis, quelle heure est-il ? », « What do you
    /// think, Jarvis? ». The only one meant to emit `voice.wake`.
    Call {
        /// What the user asks, without the name: what follows it when it
        /// opens the sentence, otherwise the sentence without the name and
        /// its commas, a request said before the name included. Empty when
        /// the name came alone (« Hey Jarvis. »): the request is the next
        /// utterance.
        request: String,
    },
    /// Not a call: spoken of Jarvis, no spelling of the name in the text
    /// (« J'arrive »), or no punctuation setting the name apart. Opens
    /// nothing.
    NotACall,
}

/// A word of the text: its bytes in the text, and its folded form.
struct Word {
    start: usize,
    end: usize,
    key: String,
}

impl Addressing {
    /// Classifies `text`, the transcript of an utterance, French or
    /// English. Each spelling of the name is read in its own
    /// sentence, and the first call wins: « Demande à Jarvis. Jarvis,
    /// éteins la lumière. » is a call.
    #[must_use]
    pub fn read(text: &str) -> Self {
        let words = words(text);
        let ends = sentence_ends(text);
        for at in names(text, &words, &ends) {
            let found = classify(text, &words, &ends, at);
            if matches!(found, Self::Call { .. }) {
                return found;
            }
        }
        Self::NotACall
    }

    /// Whether `text` holds a spelling of the name, a call or not.
    #[must_use]
    pub(crate) fn names(text: &str) -> bool {
        !names(text, &words(text), &sentence_ends(text)).is_empty()
    }

    /// The folded words of `text`, as the call rule cuts them.
    pub(crate) fn keys(text: &str) -> Vec<String> {
        words(text).into_iter().map(|word| word.key).collect()
    }
}

/// Classifies the name at `words[at]` by its punctuation: a call when the
/// sentence head before it holds interjections only or the text before it
/// ends with a comma, and the text after it ends or starts with punctuation.
fn classify(text: &str, words: &[Word], ends: &[usize], at: usize) -> Addressing {
    let name = &words[at];
    let after = &text[name.end..];
    // A name that ends its sentence keeps the sentence before it, where its
    // request may be: « Quelle heure est-il ? Jarvis. » is a call.
    let next_char = after.trim_start().chars().next();
    let ends_sentence = next_char.is_none_or(|c| matches!(c, '.' | '?' | '!' | '…'));
    let sentence_start = ends
        .iter()
        .copied()
        .rfind(|&end| end <= name.start)
        .unwrap_or(0);
    let before = &text[sentence_start..name.start];
    let at_head = words[..at]
        .iter()
        .filter(|w| w.start >= sentence_start)
        .all(|w| is_interjection(&w.key));
    let comma_before = before.trim_end().ends_with(',');
    let punctuation_after =
        next_char.is_none_or(|c| matches!(c, '.' | '?' | '!' | '…' | ',' | ';' | ':'));
    if !(at_head || comma_before) || !punctuation_after {
        return Addressing::NotACall;
    }

    // The request keeps its construction: a name ending its sentence reads
    // the text from the start, where a request said before it stands.
    let request_start = if ends_sentence { 0 } else { sentence_start };
    let request_words: Vec<&Word> = words[..at]
        .iter()
        .filter(|w| w.start >= request_start)
        .collect();
    let request_before = &text[request_start..name.start];
    let request = if request_words.iter().all(|w| is_interjection(&w.key)) {
        request_at_head(text, &request_words, after)
    } else {
        request_around(request_before, after)
    };
    let limit = if at_head {
        REQUEST_CHARS_AT_HEAD
    } else {
        REQUEST_CHARS
    };
    if request.chars().count() > limit {
        return Addressing::NotACall;
    }
    Addressing::Call { request }
}

/// The request of a call whose left side holds only interjections: what
/// follows the name, or the answer or greeting said before it when
/// nothing follows (« Oui Jarvis. » is « Oui »).
fn request_at_head(text: &str, before_words: &[&Word], after: &str) -> String {
    let request = clean(after);
    if has_letters(request) {
        return request.to_owned();
    }
    let alone: Vec<&str> = before_words
        .iter()
        .filter(|w| GREETINGS.contains(&w.key.as_str()) || is_yes_or_no(&w.key))
        .map(|w| &text[w.start..w.end])
        .collect();
    alone.join(" ")
}

/// The request of a call whose left side holds words other than
/// interjections: the sentence without the name and its commas, its final
/// punctuation kept (« Tu en penses quoi, Jarvis ? » is « Tu en penses
/// quoi ? »).
fn request_around(before: &str, after: &str) -> String {
    let before = before.trim_end();
    let before = before.trim_suffix(',').trim_end();
    // A comma after the name goes with it; any other punctuation stays as
    // written, its space included (« penses ? »).
    let after = after
        .trim_start()
        .strip_prefix(',')
        .map_or(after, str::trim_start);
    let joined = after.trim_start();
    let sentence = if joined.is_empty() || joined.starts_with(['.', ',', '…', '?', '!']) {
        format!("{before}{after}")
    } else {
        format!("{before} {joined}")
    };
    let request = clean(&sentence);
    if has_letters(request) {
        request.to_owned()
    } else {
        String::new()
    }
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

/// The indices in `words` of the name, in order: each sure spelling, and
/// the first word of a sentence after interjections only when it is a
/// spelling glued to an interjection (« Heyjarvis ») or a half-heard one
/// followed by a comma or said alone, the whole text (« Travis, … »,
/// « Charvis. »).
fn names(text: &str, words: &[Word], ends: &[usize]) -> Vec<usize> {
    let mut found = Vec::new();
    let mut ends = ends.iter().peekable();
    let mut opens = true;
    for (i, word) in words.iter().enumerate() {
        while ends.next_if(|&&end| end <= word.start).is_some() {
            opens = true;
        }
        let key = word.key.as_str();
        if is_spoken_name(key) || (opens && half_heard(text, word)) {
            found.push(i);
        }
        opens &= is_interjection(key);
    }
    found
}

/// Whether `word` is a spelling of the name that counts only where a call
/// stands: glued to an interjection, or one that sounds like it followed by
/// a comma, or said alone, the whole text (« Charvis. »).
fn half_heard(text: &str, word: &Word) -> bool {
    let glued = GLUED
        .iter()
        .any(|prefix| word.key.strip_prefix(prefix).is_some_and(is_spoken_name));
    let alone = text[..word.start].trim().is_empty()
        && text[word.end..]
            .chars()
            .all(|c| c.is_whitespace() || matches!(c, '.' | '!' | '?' | '…'));
    let counts_where_a_call_stands = (alone && sounds_like_name(&word.key, HEARD_ALONE_ONSETS))
        || text[word.end..].trim_start().starts_with(',');
    glued || (sounds_like_name(&word.key, HEARD_ONSETS) && counts_where_a_call_stands)
}

/// Whether a folded word may stand before a call: an interjection, or a
/// spelling of « oui » or « non ».
fn is_interjection(key: &str) -> bool {
    INTERJECTIONS.contains(&key) || is_yes_or_no(key)
}

/// Whether a folded word is a spelling of « oui » or « non »
/// ([`ShortAnswer`]), not « stop ».
fn is_yes_or_no(key: &str) -> bool {
    matches!(
        ShortAnswer::of_word(key),
        Some(ShortAnswer::Yes | ShortAnswer::No)
    )
}

/// The byte offsets right after each end of sentence in `text`: « . »,
/// « ? », « ! » or « … » followed by a space or the end, but not the dot of
/// an initial (« M. Jarvis »).
fn sentence_ends(text: &str) -> Vec<usize> {
    text.char_indices()
        .filter(|&(i, c)| {
            matches!(c, '.' | '?' | '!' | '…')
                && text[i + c.len_utf8()..]
                    .chars()
                    .next()
                    .is_none_or(char::is_whitespace)
                && !(c == '.' && is_initial(&text[..i]))
        })
        .map(|(i, c)| i + c.len_utf8())
        .collect()
}

/// Whether `before` ends with a capital letter alone, the initial of a
/// dot that follows it.
fn is_initial(before: &str) -> bool {
    let mut chars = before.chars().rev();
    chars.next().is_some_and(char::is_uppercase)
        && chars.next().is_none_or(|c| !c.is_alphanumeric())
}

/// `part` without the spaces and punctuation around it, nor the quotes a
/// recognizer leaves loose before it; a final « ? » is
/// kept, it says the request is a question, but not one before it
/// (« Jarvis? What time is it? »).
fn clean(part: &str) -> &str {
    let loose = |c: char| c.is_whitespace() || matches!(c, ',' | '.' | '!' | ';' | ':');
    let leading = |c: char| loose(c) || matches!(c, '?' | '…');
    let mut rest = part.trim_end_matches(loose).trim_start_matches(leading);
    loop {
        let without = rest.trim_start_matches(['\'', '’', '"', '“', '”', '`']);
        if without.len() == rest.len() || without.starts_with(char::is_alphanumeric) {
            return rest;
        }
        rest = without.trim_start_matches(leading);
    }
}

/// Whether `text` holds a letter or a digit: « ? » alone is no request.
fn has_letters(text: &str) -> bool {
    text.chars().any(char::is_alphanumeric)
}

#[cfg(test)]
mod tests {
    use super::{Addressing, HEARD_ALONE_ONSETS, HEARD_ONSETS, sounds_like_name};

    #[test]
    fn words_that_sound_like_the_name_with_another_first_sound_are_heard() {
        for word in [
            "travis", "tavis", "charvis", "chavis", "garvis", "tchavis", "zarvis", "travi",
            "travisse", "shavis", "chavez", "charvice", "parvis", "pavice", "parvez",
        ] {
            assert!(sounds_like_name(word, HEARD_ONSETS), "{word}");
        }
        for word in [
            "davis", "avis", "gervais", "jervis", "travail", "travers", "gravis", "marvin",
            "service", "trav", "jarive", "chaise", "paris", "pave", "pavillon", "privez",
        ] {
            assert!(!sounds_like_name(word, HEARD_ONSETS), "{word}");
        }
    }

    #[test]
    fn only_some_first_sounds_count_for_a_word_said_alone() {
        for word in ["charvis", "shavis", "tchavis", "chavez", "parvis", "pavice"] {
            assert!(sounds_like_name(word, HEARD_ALONE_ONSETS), "{word}");
        }
        for word in ["travis", "tavis", "drarvis", "garvis", "zarvis"] {
            assert!(!sounds_like_name(word, HEARD_ALONE_ONSETS), "{word}");
        }
    }

    #[test]
    fn a_decomposed_accent_does_not_cut_a_word() {
        // « Hé » as « He » followed by U+0301: still an interjection before
        // the call.
        assert_eq!(
            Addressing::read("He\u{301} Jarvis."),
            Addressing::Call {
                request: String::new()
            }
        );
    }
}
