//! [`FollowUp`]: whether a transcript heard in a follow-up window, the
//! window an answer opens, answers the conversation or comes from elsewhere
//! in the room: a video, a television, people talking among themselves.
//! A transcript with no word of a request, in any window, is none.
//!
//! Without « Jarvis », nothing tells the user's voice from another but the
//! words themselves. A reply to Jarvis is short, speaks to him, or takes up
//! what was just said; a video talks on, to its audience, about its own
//! subject. A pure function on the text, French and English, read against
//! the conversation's last exchange.

mod lexicon;

use std::collections::HashSet;

use lexicon::{ASKS_YOU, COMMON, FILLERS, IMPERATIVES, PLEASE, SOUNDS, YOU};

use crate::direct_command::words;

/// Longest transcript, in characters, still a reply: past it, the text is a
/// flow of speech (a video, a group conversation), as for the call rule's
/// request whose name does not open the sentence (`docs/rules/numbers.md`).
pub(crate) const FLOW_CHARS: usize = 200;

/// Most words of a reply heard whatever it says: « et demain ? », « oui,
/// vas-y », « le deuxième », « dans dix minutes » (`docs/rules/numbers.md`).
pub(crate) const REPLY_WORDS: usize = 4;

/// Letters two words share at their start to be the same word in a
/// transcript and in the exchange: « température » and « températures »,
/// « météo » and « météorologique » (`docs/rules/numbers.md`). Shorter words
/// are left out: they are the language's own (« dans », « pour », « that »).
const STEM_CHARS: usize = 5;

/// What a transcript heard in a follow-up window is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FollowUp {
    /// A reply to Jarvis: a request.
    Answers,
    /// A flow of speech longer than any reply (200 characters,
    /// `FLOW_CHARS`): ignored.
    Flow,
    /// Neither said to Jarvis nor about the last exchange: ignored.
    Unrelated,
    /// No word of a request: nothing but sounds (« euh », « hmm »), or no
    /// word at all. Never a request, in any window, and the window keeps its
    /// end.
    Empty,
}

/// The conversation's last exchange: what the user asked and what Jarvis
/// answered.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Exchange<'a> {
    pub(crate) request: &'a str,
    pub(crate) answer: &'a str,
}

impl FollowUp {
    /// What `said`, heard in a follow-up window, is after `exchange`.
    ///
    /// A flow of speech is never a reply, nor a text with no word but
    /// sounds. The direct commands (« oui », « merci ») are read before. Without an exchange (a new
    /// conversation asked by voice), nothing says what a reply would be
    /// about, and the transcript answers. Otherwise it answers when it is
    /// short ([`REPLY_WORDS`]), speaks to Jarvis (the second person
    /// singular, « can you », « please », a request's verb at its head),
    /// or takes up a word of the exchange.
    pub(crate) fn read(said: &str, exchange: Option<Exchange<'_>>) -> Self {
        if said.chars().count() > FLOW_CHARS {
            return Self::Flow;
        }
        let words = words(said);
        if words.iter().all(|word| SOUNDS.contains(&word.as_str())) {
            return Self::Empty;
        }
        let Some(exchange) = exchange else {
            return Self::Answers;
        };
        if words.len() <= REPLY_WORDS || speaks_to_jarvis(&words) || takes_up(&words, exchange) {
            Self::Answers
        } else {
            Self::Unrelated
        }
    }
}

/// Whether the folded `words` speak to Jarvis: « tu », « toi », « t'as »,
/// « dis-moi » through its verb; « can you », « please »; a request's verb
/// at the head, after « et », « alors », « ok ». « vous » is left out: it is
/// how a video speaks to its audience.
fn speaks_to_jarvis(words: &[String]) -> bool {
    let you = words
        .iter()
        .any(|word| YOU.contains(&word.as_str()) || word.starts_with("t'"));
    let asks = words.windows(2).any(|pair| {
        let [verb, next] = pair else { return false };
        ASKS_YOU.contains(&verb.as_str()) && next == "you"
    });
    let please = words.iter().any(|word| PLEASE.contains(&word.as_str()));
    let head = words
        .iter()
        .find(|word| !FILLERS.contains(&word.as_str()))
        .is_some_and(|word| IMPERATIVES.contains(&word.as_str()));
    you || asks || please || head
}

/// Whether the folded words `said` share a word with the exchange, compared on
/// its first [`STEM_CHARS`] letters, the language's common words left out.
fn takes_up(said: &[String], exchange: Exchange<'_>) -> bool {
    let said: HashSet<String> = stems(said).collect();
    if said.is_empty() {
        return false;
    }
    let asked = words(exchange.request);
    let answered = words(exchange.answer);
    stems(&asked)
        .chain(stems(&answered))
        .any(|stem| said.contains(&stem))
}

/// The stems of the content words among `words`: the part after an elided
/// article or pronoun (« l'australie » is « australie »), of at least
/// [`STEM_CHARS`] letters, not one of the language's [`COMMON`] words.
fn stems(words: &[String]) -> impl Iterator<Item = String> + '_ {
    words
        .iter()
        .map(|word| word.rsplit('\'').next().unwrap_or(word.as_str()))
        .filter(|word| word.chars().count() >= STEM_CHARS && !COMMON.contains(word))
        .map(|word| word.chars().take(STEM_CHARS).collect())
}

#[cfg(test)]
mod tests;
