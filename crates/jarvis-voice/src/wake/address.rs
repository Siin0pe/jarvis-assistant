//! Whether a transcript that names « Jarvis » calls him or only speaks of
//! him (JAR-95, EF-25): the rule between the wake word and `voice.wake`.
//!
//! openWakeWord hears « Jarvis » in the audio, not who it is said to; once
//! it fires, the audio kept around it is transcribed and [`Addressing::read`]
//! classifies the text. Only a [`Addressing::Call`] opens a turn: someone
//! who speaks of Jarvis in the room (« Jarvis a dit… », « ask Jarvis »)
//! opens nothing, and neither does a doubt. A request said before the name
//! (« Quelle heure est-il ? Jarvis. », « What do you think, Jarvis? ») is
//! the call's request.
//!
//! A pure function on the text, French and English, ported from Kobi's
//! `interpellation` (`kobi-app/src/mot_cle.rs`, KOB-168, KOB-237), which
//! classified Nemotron's transcripts of its own name on this machine. It
//! reads the commas a recognizer writes around a name said to someone
//! (Nemotron punctuates), and the words on each side of the name.

mod lexicon;

use lexicon::{
    AFTER_MENTION, AUXILIARIES, BEFORE_MENTION, GLUED, HEARD, HYPHENATED_SUBJECTS, INTERJECTIONS,
    INVERTED_SUBJECTS, NAME_ENDINGS, SAID_ALONE, YOU,
};
use unicode_normalization::char::is_combining_mark;

use crate::words::fold;

/// Longest request, in characters, of a call whose name does not open the
/// sentence: past it, the text is a flow of speech (a group conversation, a
/// video call), not a request to Jarvis, and it is a doubt. Kobi's
/// `QUESTION_CARACTERES` (KOB-237), measured on the same recognizer and
/// machine; proposed, to be confirmed by the human.
pub const REQUEST_CHARS: usize = 200;

/// Longest request, in characters, of a call whose name opens the sentence
/// (« Jarvis, … »): a request dictated at length passes, about 70 words.
/// Kobi's `QUESTION_CARACTERES_APPEL` (KOB-237); proposed, to be confirmed
/// by the human.
pub const REQUEST_CHARS_AT_HEAD: usize = 400;

/// Who a transcript that the wake word fired on speaks to.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Addressing {
    /// Spoken to Jarvis: « Jarvis, quelle heure est-il ? », « What do you
    /// think, Jarvis? ». The only one that emits `voice.wake`.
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
    /// Neither for sure, or no spelling of the name in the text (the wake
    /// word heard « J'arrive »). Opens nothing.
    Doubt,
}

/// A word of the text: its bytes in the text, and its folded form.
struct Word {
    start: usize,
    end: usize,
    key: String,
}

impl Addressing {
    /// Classifies `text`, a transcript of the audio the wake word fired on,
    /// French or English.
    #[must_use]
    pub fn read(text: &str) -> Self {
        let text = sentence_of_name(text);
        let words = words(text);
        let Some(at) = find_name(text, &words) else {
            return Self::Doubt;
        };
        let (before_words, rest) = words.split_at(at);
        let name = &rest[0];
        let after_words = &rest[1..];
        let before = &text[..name.start];
        let after = &text[name.end..];

        let comma_before = before.trim_end().ends_with(',');
        let comma_after = after.trim_start().starts_with(',');
        let punctuation_after = after
            .trim_start()
            .chars()
            .next()
            .is_none_or(|c| matches!(c, ',' | '.' | '?' | '!' | ';' | ':' | '…'));
        let previous = before_words.last().map(|w| w.key.as_str());
        let next = after_words.first().map(|w| w.key.as_str());
        let you = words.iter().any(|w| YOU.contains(&w.key.as_str()));
        let at_head = before_words
            .iter()
            .all(|w| INTERJECTIONS.contains(&w.key.as_str()));
        // « Jarvis is it raining », « Jarvis est-ce que… »: a question.
        let inverted = at_head && inverted_question(text, after_words);
        let subject =
            !punctuation_after && !inverted && next.is_some_and(|w| AFTER_MENTION.contains(&w));
        // « Est-ce que Jarvis… »: this « que » is not « ce que Jarvis dit ».
        let keys: Vec<&str> = before_words.iter().map(|w| w.key.as_str()).collect();
        let est_ce_que = keys.ends_with(&["est", "ce", "que"]);
        let call_at_head = at_head || keys == ["est", "ce", "que"];
        let mention_before =
            !comma_before && !est_ce_que && previous.is_some_and(|w| BEFORE_MENTION.contains(&w));

        let addressing = if call_at_head {
            if subject && !you {
                Self::Mention
            } else {
                Self::call()
            }
        } else if after_words.is_empty() {
            if mention_before {
                Self::Mention
            } else {
                Self::call()
            }
        } else if comma_before && comma_after {
            Self::call()
        } else if mention_before || (subject && !you) {
            Self::Mention
        } else {
            // Inside a sentence without commas around it: not a clear call,
            // even with « tu » (a group conversation is full of them).
            Self::Doubt
        };
        if addressing != Self::call() {
            return addressing;
        }

        let request = if at_head {
            request_at_head(text, before_words, after)
        } else {
            request_around(before, after)
        };
        let limit = if call_at_head {
            REQUEST_CHARS_AT_HEAD
        } else {
            REQUEST_CHARS
        };
        if request.chars().count() > limit {
            return Self::Doubt;
        }
        Self::Call { request }
    }

    /// A call whose request is still to be built.
    fn call() -> Self {
        Self::Call {
            request: String::new(),
        }
    }
}

/// The request of a call whose name opens the sentence: what follows the
/// name, or the answer or greeting said before it when nothing follows
/// (« Oui Jarvis. » is « Oui »).
fn request_at_head(text: &str, before_words: &[Word], after: &str) -> String {
    let request = clean(after);
    if has_letters(request) {
        return request.to_owned();
    }
    let alone: Vec<&str> = before_words
        .iter()
        .filter(|w| SAID_ALONE.contains(&w.key.as_str()))
        .map(|w| &text[w.start..w.end])
        .collect();
    alone.join(" ")
}

/// The request of a call whose name does not open the sentence: the
/// sentence without the name and its commas, its final punctuation kept
/// (« Tu en penses quoi, Jarvis ? » is « Tu en penses quoi ? »).
fn request_around(before: &str, after: &str) -> String {
    let before = before.trim_end();
    let before = before.strip_suffix(',').unwrap_or(before).trim_end();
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
/// it », « est-ce », « a-t-il ».
fn inverted_question(text: &str, after_words: &[Word]) -> bool {
    let [verb, rest @ ..] = after_words else {
        return false;
    };
    if !AFTER_MENTION.contains(&verb.key.as_str()) {
        return false;
    }
    // « a-t-il »: the euphonic « t » stands between the verb and the subject.
    let rest = match rest {
        [t, rest @ ..] if t.key == "t" && text[verb.end..t.start].trim() == "-" => rest,
        _ => rest,
    };
    let Some(subject) = rest.first() else {
        return false;
    };
    let key = subject.key.as_str();
    if HYPHENATED_SUBJECTS.contains(&key) {
        text[verb.end..subject.start].contains('-')
    } else {
        AUXILIARIES.contains(&verb.key.as_str()) && INVERTED_SUBJECTS.contains(&key)
    }
}

/// The words of `text`: runs of letters and digits, combining marks
/// included, cut at apostrophes, hyphens, spaces and punctuation.
fn words(text: &str) -> Vec<Word> {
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

/// The index of the name in `words`: the first sure spelling anywhere, or
/// else, first in the sentence after interjections only, a spelling glued
/// to an interjection (« Heyjarvis ») or a heard one followed by a comma
/// (« Javis, … »).
fn find_name(text: &str, words: &[Word]) -> Option<usize> {
    if let Some(at) = words.iter().position(|w| is_name(&w.key)) {
        return Some(at);
    }
    let at = words
        .iter()
        .position(|w| !INTERJECTIONS.contains(&w.key.as_str()))?;
    let word = &words[at];
    let glued = GLUED.iter().any(|prefix| {
        word.key
            .strip_prefix(prefix)
            .is_some_and(|rest| rest.chars().count() >= 4 && is_name(rest))
    });
    let heard = HEARD.contains(&reduced(&word.key).as_str())
        && text[word.end..].trim_start().starts_with(',');
    (glued || heard).then_some(at)
}

/// Whether a folded word is a sure spelling of « Jarvis »: `j` or `dj`,
/// `arv`, and an ending of [`NAME_ENDINGS`], repeated letters reduced.
fn is_name(key: &str) -> bool {
    let reduced = reduced(key);
    let rest = reduced
        .strip_prefix("dj")
        .or_else(|| reduced.strip_prefix('j'));
    rest.and_then(|rest| rest.strip_prefix("arv"))
        .is_some_and(|ending| NAME_ENDINGS.contains(&ending))
}

/// `key` with each run of one letter reduced to one (« jarvisse » is
/// `jarvise`).
fn reduced(key: &str) -> String {
    let mut letters: Vec<char> = key.chars().collect();
    letters.dedup();
    letters.into_iter().collect()
}

/// The sentence that holds the name, when the name opens a sentence after
/// another one in the same transcript and something follows it: « … on en
/// reparlera. Jarvis, éteins la lumière. » is « Jarvis, éteins la
/// lumière. ». A name alone at the end (« Quelle heure est-il ? Jarvis. »)
/// keeps the sentence before as its request; an initial (« M. Jarvis »)
/// does not end a sentence.
fn sentence_of_name(text: &str) -> &str {
    let words = words(text);
    let Some(at) = find_name(text, &words) else {
        return text;
    };
    let name = &words[at];
    if clean(&text[name.end..]).is_empty() {
        return text;
    }
    let before = &text[..name.start];
    let cut = before
        .char_indices()
        .filter(|&(i, c)| {
            matches!(c, '.' | '?' | '!' | '…')
                && before[i + c.len_utf8()..].starts_with(char::is_whitespace)
                && before[..i]
                    .trim_end()
                    .split(|c: char| !c.is_alphanumeric())
                    .next_back()
                    .is_some_and(|word| word.chars().count() > 1)
        })
        .map(|(i, c)| i + c.len_utf8())
        .next_back();
    cut.map_or(text, |i| text[i..].trim_start())
}

/// `part` without the spaces and punctuation around it, nor the quotes a
/// recognizer leaves loose before it (Kobi's KOB-267); a final « ? » is
/// kept, it says the request is a question.
fn clean(part: &str) -> &str {
    let loose = |c: char| c.is_whitespace() || matches!(c, ',' | '.' | '!' | ';' | ':');
    let mut rest = part.trim_matches(loose);
    loop {
        let without = rest.trim_start_matches(['\'', '’', '"', '“', '”', '`']);
        if without.len() == rest.len() || without.starts_with(char::is_alphanumeric) {
            return rest;
        }
        rest = without.trim_start_matches(loose);
    }
}

/// Whether `text` holds a letter or a digit: « ? » alone is no request.
fn has_letters(text: &str) -> bool {
    text.chars().any(char::is_alphanumeric)
}

#[cfg(test)]
mod tests {
    use super::{Addressing, is_name};

    #[test]
    fn spellings_of_the_name_are_reduced_before_they_are_compared() {
        for name in [
            "jarvis", "jarvisse", "jarviss", "jarvi", "djarvis", "jarvys",
        ] {
            assert!(is_name(name), "{name}");
        }
        for word in ["jarret", "jardin", "jarvik", "gervais", "javis", "arrive"] {
            assert!(!is_name(word), "{word}");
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
