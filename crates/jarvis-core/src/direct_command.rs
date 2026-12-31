//! Direct commands: short utterances that the core handles itself instead of
//! sending them to the model, in French and English, on fixed word
//! families. Only an utterance that is nothing but the
//! command counts: « stop, en fait cherche-moi… » is a request for the model.
//! « stop » said several times (« stop, stop ») is still a stop: it is never
//! a request. Only « oui » or « yes » accepts a card, and only « non » or
//! « no » refuses it.

use std::sync::LazyLock;

use caseless::Caseless;
use jarvis_protocol::spoken_name::is_spoken_name;
use jarvis_protocol::stop_words::{STOP, nothing_but};
use unicode_normalization::UnicodeNormalization;
use unicode_normalization::char::is_combining_mark;

mod command;
mod en;
mod fr;

pub use command::DirectCommand;

/// Each command's phrases in every language, French then English, but those of
/// [`DirectCommand::Interrupt`], the single word [`STOP`]. Every
/// language is checked whatever the transcript's: speech recognition may tag a
/// short word with the wrong one. A phrase belongs to one command only. Keep
/// the lists short: anything else goes to the model.
static PHRASES: LazyLock<Vec<(DirectCommand, &'static [&'static str])>> =
    LazyLock::new(|| fr::PHRASES.iter().chain(en::PHRASES).copied().collect());

/// The words of [`STOP`] and of each phrase of [`PHRASES`] and its command,
/// split once.
static SPLIT_PHRASES: LazyLock<Vec<(Vec<String>, DirectCommand)>> = LazyLock::new(|| {
    let stop = vec![(vec![STOP.to_owned()], DirectCommand::Interrupt)];
    let others = PHRASES
        .iter()
        .flat_map(|(command, phrases)| phrases.iter().map(|phrase| (words(phrase), *command)));
    stop.into_iter().chain(others).collect()
});

/// The sounds of someone who hesitates, which change no command: « euh,
/// oui ». « ah » and « oh » are not here: « ah oui ? » is no « oui ».
static HESITATIONS: LazyLock<Vec<&'static str>> = LazyLock::new(|| {
    fr::HESITATIONS
        .iter()
        .chain(en::HESITATIONS)
        .copied()
        .collect()
});

impl DirectCommand {
    /// The command `text` asks for, or `None` when it is anything else, to
    /// be sent to the model.
    ///
    /// Case, accents, punctuation, hyphens, typographic apostrophes and the
    /// assistant's name at the start or the end do not count. Phrases of
    /// [`DirectCommand::Interrupt`] said one after the other, the name
    /// between them or not, are one interrupt. The sounds of someone who
    /// hesitates (« euh ») do not count either.
    ///
    /// # Example
    ///
    /// ```
    /// use jarvis_core::DirectCommand;
    ///
    /// assert_eq!(DirectCommand::recognize("Jarvis, stop !"), Some(DirectCommand::Interrupt));
    /// assert_eq!(DirectCommand::recognize("C’est bon, merci."), None);
    /// assert_eq!(DirectCommand::recognize("Stop le minuteur."), None);
    /// assert_eq!(DirectCommand::recognize("Oui."), Some(DirectCommand::Yes));
    /// assert_eq!(DirectCommand::recognize("Ouais, vas-y."), None);
    /// ```
    #[must_use]
    pub fn recognize(text: &str) -> Option<Self> {
        let said = without_hesitations(text);
        let said = without_name(&said);
        if said.is_empty() {
            return None;
        }
        SPLIT_PHRASES
            .iter()
            .find(|(phrase, _)| said == phrase.as_slice())
            .map(|(_, command)| *command)
            .or_else(|| in_a_row(said))
    }
}

/// The command `said` asks for with several phrases one after the other:
/// « stop, stop ».
fn in_a_row(said: &[String]) -> Option<DirectCommand> {
    let stops = SPLIT_PHRASES
        .iter()
        .filter(|(_, command)| *command == DirectCommand::Interrupt)
        .map(|(phrase, _)| phrase);
    nothing_but(said, stops).then_some(DirectCommand::Interrupt)
}

/// The words of `text`, case folded and without accents (« arrete » is
/// « arrête »: a transcript may drop them): letters, digits and apostrophes
/// inside a word (« c'est »), any apostrophe written `'`. Everything else,
/// hyphens included (« arrête-toi », « arrête toi »), separates words.
///
/// The folding is the Unicode canonical caseless match (`caseless` for the
/// case, `unicode-normalization` for NFD), then without combining marks.
pub(crate) fn words(text: &str) -> Vec<String> {
    let folded: String = text
        .nfd()
        .default_case_fold()
        .nfd()
        .filter(|c| !is_combining_mark(*c))
        .collect();
    folded
        .split(|c: char| !c.is_alphanumeric() && !is_apostrophe(c))
        .map(|word| word.trim_matches(is_apostrophe))
        .filter(|word| !word.is_empty())
        .map(|word| word.replace(is_apostrophe, "'"))
        .collect()
}

/// The [`words`] of `text` without [`HESITATIONS`].
pub(crate) fn without_hesitations(text: &str) -> Vec<String> {
    let mut said = words(text);
    said.retain(|word| !HESITATIONS.contains(&word.as_str()));
    said
}

/// The phrases of `said`, folded words, that accept a card, in order: « oui »
/// and « yes ». Words that only go with them (« bien sûr », « merci ») are
/// none.
pub(crate) fn accepting(mut said: &[String]) -> Vec<&[String]> {
    let mut found = Vec::new();
    while !said.is_empty() {
        let longest = SPLIT_PHRASES
            .iter()
            .filter(|(_, command)| *command == DirectCommand::Yes)
            .map(|(phrase, _)| phrase)
            .filter(|phrase| said.starts_with(phrase))
            .map(Vec::len)
            .max();
        let (phrase, rest) = said.split_at(longest.unwrap_or(1));
        if longest.is_some() {
            found.push(phrase);
        }
        said = rest;
    }
    found
}

/// The apostrophes a transcript may write: straight, typographic (U+2019),
/// opening quote (U+2018) and modifier letter (U+02BC).
fn is_apostrophe(c: char) -> bool {
    matches!(c, '\'' | '\u{2019}' | '\u{2018}' | '\u{2bc}')
}

/// `words` without the assistant's name at the start and at the end, said
/// once or more: the wake word may stay in a transcript that names Jarvis
/// again (« Jarvis… Jarvis, stop »), in any of its spellings (« Jarvisse »).
pub(crate) fn without_name(mut words: &[String]) -> &[String] {
    while let [first, rest @ ..] = words
        && is_spoken_name(first)
    {
        words = rest;
    }
    while let [rest @ .., last] = words
        && is_spoken_name(last)
    {
        words = rest;
    }
    words
}

#[cfg(test)]
mod tests;
