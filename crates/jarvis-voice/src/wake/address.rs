//! Whether a transcript that names « Jarvis » calls him or only speaks of
//! him (EF-25): the rule between the transcript and `voice.wake`.
//!
//! The listening thread transcribes each utterance at rest, and
//! [`Addressing::read`] classifies the text. Only a [`Addressing::Call`] is
//! to open a turn (the listening thread applies the rule): someone
//! who speaks of Jarvis in the room (« Jarvis a dit… », « ask Jarvis »)
//! opens nothing, and neither does a doubt. A request said before the name
//! (« Quelle heure est-il ? Jarvis. », « What do you think, Jarvis? ») is
//! the call's request.
//!
//! A pure function on the text, French and English, written against
//! Nemotron's transcripts of a name on the reference machine. It
//! reads the commas a recognizer writes around a name said to someone
//! (Nemotron punctuates), and the words on each side of the name.

mod lexicon;

use jarvis_protocol::spoken_name::{is_spoken_name, sounds_like_name};
use lexicon::{
    ADDRESSED_SUBJECTS, AFTER_MENTION, AUXILIARIES, BEFORE_MENTION, GLUED, GREETINGS,
    HEARD_ALONE_ONSETS, HEARD_ONSETS, HEARD_YOU, HYPHENATED_SUBJECTS, INTERJECTIONS,
    INVERTED_SUBJECTS, NEGATED_ORDERS, REQUEST_OPENERS, YOU,
};
use unicode_normalization::char::is_combining_mark;

use crate::answer::ShortAnswer;
use crate::words::fold;

/// Longest request, in characters, of a call whose name does not open the
/// sentence: past it, the text is a flow of speech (a group conversation, a
/// video call), not a request to Jarvis, and it is a doubt.
pub const REQUEST_CHARS: usize = 200;

/// Longest request, in characters, of a call whose name opens the sentence
/// (« Jarvis, … »): a request dictated at length passes, about 70 words.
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
    /// Spoken of Jarvis to someone else: « Jarvis a dit… », « avec
    /// Jarvis », « ask Jarvis ». Opens nothing.
    Mention,
    /// Neither for sure, or no spelling of the name in the text
    /// (« J'arrive »). Opens nothing.
    Doubt,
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
        let mut first = None;
        for at in names(text, &words, &ends) {
            let found = classify(text, &words, &ends, at);
            if matches!(found, Self::Call { .. }) {
                return found;
            }
            first.get_or_insert(found);
        }
        first.unwrap_or(Self::Doubt)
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

/// Classifies the name at `words[at]` by its sentence.
fn classify(text: &str, words: &[Word], ends: &[usize], at: usize) -> Addressing {
    let name = &words[at];
    let after = &text[name.end..];
    // A name that ends its sentence (« Quelle heure est-il ? Jarvis. ») keeps
    // the sentences before it, where its request may be; otherwise the
    // sentence starts after the previous one ends.
    let next_char = after.trim_start().chars().next();
    let ends_sentence = next_char.is_none_or(|c| matches!(c, '.' | '?' | '!' | '…'));
    let (start, stop) = if ends_sentence {
        (0, name.end)
    } else {
        let start = ends.iter().copied().rfind(|&end| end <= name.start);
        let stop = ends.iter().copied().find(|&end| end > name.end);
        (start.unwrap_or(0), stop.unwrap_or(text.len()))
    };
    let before_words: Vec<&Word> = words[..at].iter().filter(|w| w.start >= start).collect();
    let after_words: Vec<&Word> = words[at + 1..]
        .iter()
        .take_while(|w| w.end <= stop)
        .collect();
    let before = &text[start..name.start];

    let comma_before = before.trim_end().ends_with(',');
    let comma_after = next_char == Some(',');
    let punctuation_after = ends_sentence || matches!(next_char, Some(',' | ';' | ':'));
    let previous = before_words.last().map(|w| w.key.as_str());
    let next = after_words.first().map(|w| w.key.as_str());
    // « Jarvis can you… »: the sentence speaks to him. Only right after the
    // verb: « Jarvis doesn't understand you » is still about him.
    let you = after_words
        .get(1)
        .is_some_and(|w| YOU.contains(&w.key.as_str()));
    let at_head = before_words.iter().all(|w| is_interjection(&w.key));
    // « Jarvis is it raining », « Jarvis est-ce que… »: a question.
    let asks = text[name.end..stop].trim_end().ends_with('?');
    let inverted = at_head && inverted_question(text, &after_words, asks);
    // « Est-ce que Jarvis… »: this « que » is not « ce que Jarvis dit ».
    let keys: Vec<&str> = before_words.iter().map(|w| w.key.as_str()).collect();
    let est_ce_que = keys.ends_with(&["est", "ce", "que"]);
    // « Jarvis a dit… », unless the sentence speaks to someone. No order
    // follows « est-ce que Jarvis ».
    let about_him = !punctuation_after
        && !inverted
        && !you
        && next.is_some_and(|w| AFTER_MENTION.contains(&w))
        && (est_ce_que || !speaks_to_him(text, &after_words));
    let call_at_head = at_head || keys == ["est", "ce", "que"];
    let mention_before =
        !comma_before && !est_ce_que && previous.is_some_and(|w| BEFORE_MENTION.contains(&w));

    if call_at_head {
        if about_him {
            return Addressing::Mention;
        }
    } else if after_words.is_empty() {
        if mention_before {
            return Addressing::Mention;
        }
    } else if !(comma_before && comma_after) {
        // Inside a sentence without commas around it, and neither a mention
        // nor a sentence about him: not a clear call, even with « tu » (a
        // group conversation is full of them).
        return if mention_before || about_him {
            Addressing::Mention
        } else {
            Addressing::Doubt
        };
    }

    let request = if at_head {
        request_at_head(text, &before_words, after)
    } else {
        request_around(before, after)
    };
    let limit = if call_at_head {
        REQUEST_CHARS_AT_HEAD
    } else {
        REQUEST_CHARS
    };
    if request.chars().count() > limit {
        return Addressing::Doubt;
    }
    Addressing::Call { request }
}

/// The request of a call whose name opens the sentence: what follows the
/// name, or the answer or greeting said before it when nothing follows
/// (« Oui Jarvis. » is « Oui »).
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

/// The request of a call whose name does not open the sentence: the
/// sentence without the name and its commas, its final punctuation kept
/// (« Tu en penses quoi, Jarvis ? » is « Tu en penses quoi ? »).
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

/// Whether the verb after the name, then a subject, ask a question: « is
/// it », « est-ce », « peut-on »; or an English auxiliary at the head of a
/// sentence that ends with « ? » (« Jarvis is the door locked? »).
fn inverted_question(text: &str, after_words: &[&Word], asks: bool) -> bool {
    let [verb, rest @ ..] = after_words else {
        return false;
    };
    let Some(subject) = rest.first() else {
        return false;
    };
    let key = subject.key.as_str();
    if HYPHENATED_SUBJECTS.contains(&key) {
        AFTER_MENTION.contains(&verb.key.as_str()) && text[verb.end..subject.start].contains('-')
    } else {
        AUXILIARIES.contains(&verb.key.as_str()) && (asks || INVERTED_SUBJECTS.contains(&key))
    }
}

/// Whether the words after the name, though the first is one of
/// [`AFTER_MENTION`], still speak to Jarvis: « à midi… », « s'il te
/// plaît… », « n'oublie pas… », « m'entends-tu ? ».
fn speaks_to_him(text: &str, after_words: &[&Word]) -> bool {
    let [first, rest @ ..] = after_words else {
        return false;
    };
    // « à » folds to the verb « a »: only its accent tells them apart. It
    // opens an order or a question (« à midi rappelle-moi… ») as well as a
    // sentence about him (« à la maison marche bien »).
    if first.key == "a" {
        return !text[first.start..first.end].eq_ignore_ascii_case("a") && asks_him(text, rest);
    }
    let [verb, rest @ ..] = rest else {
        return false;
    };
    match first.key.as_str() {
        "s" => {
            verb.key == "il"
                && matches!(rest, [you, please, ..]
                    if matches!(you.key.as_str(), "te" | "vous") && please.key == "plait")
        }
        // « oublie » is written the same about him: only « n'oublie pas »
        // is an order, not « n'oublie jamais rien » or « n'oublie-t-il ».
        "n" | "ne" if verb.key == "oublie" => rest.first().is_some_and(|w| w.key == "pas"),
        "n" | "ne" => NEGATED_ORDERS.contains(&verb.key.as_str()),
        "m" => {
            HEARD_YOU.contains(&verb.key.as_str())
                || rest.first().is_some_and(|subject| {
                    ADDRESSED_SUBJECTS.contains(&subject.key.as_str())
                        && text[verb.end..subject.start].contains('-')
                })
        }
        _ => false,
    }
}

/// Whether `words` hold an order or a question to him: a word of
/// [`REQUEST_OPENERS`], the second person, or « -moi » after a verb.
fn asks_him(text: &str, words: &[&Word]) -> bool {
    words.iter().any(|w| {
        let key = w.key.as_str();
        REQUEST_OPENERS.contains(&key)
            || YOU.contains(&key)
            || (key == "moi" && text[..w.start].ends_with('-'))
    })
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
/// followed by a comma or a request (« Travis, … », « Travis quelle… »).
fn names(text: &str, words: &[Word], ends: &[usize]) -> Vec<usize> {
    let mut found = Vec::new();
    let mut ends = ends.iter().peekable();
    let mut opens = true;
    for (i, word) in words.iter().enumerate() {
        while ends.next_if(|&&end| end <= word.start).is_some() {
            opens = true;
        }
        let key = word.key.as_str();
        if is_spoken_name(key) || (opens && half_heard(text, word, words.get(i + 1))) {
            found.push(i);
        }
        opens &= is_interjection(key);
    }
    found
}

/// Whether `word`, followed by `next`, is a spelling of the name that
/// counts only where a call stands: glued to an interjection, or one that
/// sounds like it followed by a comma, by a word that opens a request, or
/// said alone, the whole text (« Charvis. »).
fn half_heard(text: &str, word: &Word, next: Option<&Word>) -> bool {
    let glued = GLUED
        .iter()
        .any(|prefix| word.key.strip_prefix(prefix).is_some_and(is_spoken_name));
    let alone = text[..word.start].trim().is_empty()
        && text[word.end..]
            .chars()
            .all(|c| c.is_whitespace() || matches!(c, '.' | '!' | '?' | '…'));
    let request_follows = (alone && sounds_like_name(&word.key, HEARD_ALONE_ONSETS))
        || text[word.end..].trim_start().starts_with(',')
        || next.is_some_and(|next| {
            REQUEST_OPENERS.contains(&next.key.as_str())
                && text[word.end..next.start].trim().is_empty()
        });
    glued || (sounds_like_name(&word.key, HEARD_ONSETS) && request_follows)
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
        // « à » as « a » followed by U+0300: still « à Jarvis », a mention.
        assert_eq!(
            Addressing::read("J'en ai parle\u{301} a\u{300} Jarvis."),
            Addressing::Mention
        );
    }
}
