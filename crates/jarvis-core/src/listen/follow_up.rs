//! [`FollowUp`]: what a transcript heard in a follow-up window, the window
//! an answer opens, is: a direct command, a reply, a flow of speech longer
//! than any reply, or nothing but sounds.
//!
//! Without « Jarvis », nothing tells the user's voice from another but the
//! words themselves, and a word list misses the user's real replies: only a
//! flow of speech and a text without words are dropped. What guards a
//! conversation from a television is the bound of requests without the
//! wake word (`FOLLOW_UPS_WITHOUT_WAKE`, ADR-0097, ADR-0193). A pure
//! function on the text, French and English.

mod lexicon;

use std::collections::HashSet;

use lexicon::{COMMON, SOUNDS};

use crate::direct_command::words;

/// Longest transcript, in characters, still a reply: past it, the text is a
/// flow of speech (a video, a group conversation), as for the call rule's
/// request whose name does not open the sentence (`docs/rules/numbers.md`).
pub(crate) const FLOW_CHARS: usize = 200;

/// Letters two words share at their start to be the same word in a
/// transcript and in the exchange: « température » and « températures »,
/// « météo » and « météorologique » (`docs/rules/numbers.md`). Shorter words
/// are left out: they are the language's own (« dans », « pour », « that »).
const STEM_CHARS: usize = 5;

/// What a transcript heard in a follow-up window is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FollowUp {
    /// A direct command (« merci », « stop », « oui »), which includes an
    /// answer to an open card.
    Command,
    /// A reply to Jarvis: a request.
    Reply,
    /// A flow of speech longer than any reply (200 characters,
    /// `FLOW_CHARS`): ignored.
    Flow,
    /// No word of a request: nothing but sounds (« euh », « hmm »), or no
    /// word at all. Never a request, in any window, and the window keeps its
    /// end.
    Empty,
}

/// A transcript as the listening reads it: its reading, and its length for
/// the journal, never its words (ENF-10).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Said {
    /// What it is in a follow-up window.
    pub follow_up: FollowUp,
    /// Its words.
    pub words: usize,
    /// Its characters.
    pub chars: usize,
}

/// What a transcript is to Jarvis.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Heard {
    /// Nothing: another voice, or a sound.
    No,
    /// A request.
    Request,
    /// Heard outside the window, only because it goes on with the last
    /// request.
    AsRest,
}

impl Said {
    /// `said` read as `follow_up`.
    pub(crate) fn as_read(said: &str, follow_up: FollowUp) -> Self {
        Self {
            follow_up,
            words: words(said).len(),
            chars: said.chars().count(),
        }
    }

    /// `said`, heard in a follow-up window.
    pub(crate) fn read(said: &str) -> Self {
        Self::as_read(said, FollowUp::read(said))
    }
}

/// The conversation's last exchange: what the user asked and what Jarvis
/// answered.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Exchange<'a> {
    pub(crate) request: &'a str,
    pub(crate) answer: &'a str,
}

impl Exchange<'_> {
    /// Whether `said` shares a word with the exchange (see [`takes_up`]).
    pub(crate) fn taken_up_by(self, said: &str) -> bool {
        takes_up(&words(said), self)
    }
}

impl FollowUp {
    /// What `said`, heard in a follow-up window, is.
    ///
    /// A flow of speech is never a reply, nor a text with no word but
    /// sounds; anything else is a reply. Direct commands (« oui », « merci »)
    /// are read by the orchestrator ahead of this rule.
    pub(crate) fn read(said: &str) -> Self {
        if said.chars().count() > FLOW_CHARS {
            return Self::Flow;
        }
        let words = words(said);
        if words.iter().all(|word| SOUNDS.contains(&word.as_str())) {
            return Self::Empty;
        }
        Self::Reply
    }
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
