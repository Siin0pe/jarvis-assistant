//! Direct commands: short utterances that the core handles itself instead of
//! sending them to the model (JAR-113), in French and English, on the word
//! families decided in JAR-15. Only an utterance that is nothing but the
//! command counts: « stop, en fait cherche-moi… » is a request for the model.

use std::sync::LazyLock;

/// A command recognized in an utterance by [`DirectCommand::recognize`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DirectCommand {
    /// « stop », « tais-toi », « attends »: stop the voice and the running
    /// turn (EF-05). The follow-up window and the session stay open.
    Interrupt,
    /// « merci », « c'est bon », « thanks »: close the follow-up window; the
    /// conversation stays open.
    CloseFollowUp,
    /// « pause », « arrête de me répondre »: pause listening and keep the
    /// session (EF-26). A request to stop worded otherwise goes to the
    /// model, which calls `listen.pause` (JAR-297).
    Pause,
    /// « arrête d'écouter », « au revoir », « goodbye »: stop listening and
    /// close the session (EF-27).
    EndSession,
    /// « répète »: say the last answer again.
    Repeat,
    /// « plus court »: ask for a shorter answer.
    Shorter,
    /// « oui »: accept the pending card.
    Yes,
    /// « non »: refuse the pending card.
    No,
    /// « nouvelle conversation », « on recommence »: close the session, which
    /// stays in the history, and go on listening (JAR-191).
    NewConversation,
    /// « coupe ta voix », « réponds par écrit »: answer in text only, as
    /// `voice.output` off (EF-14).
    MuteVoice,
    /// « reparle », « remets ta voix »: speak the answers again, as
    /// `voice.output` on.
    UnmuteVoice,
    /// « oui, relance-le »: turn on again the plugin whose notice asks for
    /// it (JAR-176).
    Relaunch,
}

/// Each command's phrases, French then English. Both languages are checked
/// whatever the transcript's language: speech recognition may tag a short
/// word with the wrong one. A phrase belongs to one command only. Keep the
/// list short: anything else goes to the model.
const PHRASES: &[(DirectCommand, &[&str])] = &[
    (
        DirectCommand::Interrupt,
        &[
            "stop",
            "tais-toi",
            "attends",
            "arrête",
            "arrête-toi",
            "silence",
            "ça suffit",
            "wait",
            "stop it",
            "be quiet",
            "quiet",
            "enough",
            "that's enough",
        ],
    ),
    (
        DirectCommand::CloseFollowUp,
        &[
            "merci",
            "c'est bon",
            "c'est tout",
            "laisse tomber",
            "thanks",
            "thank you",
            "that's all",
            "never mind",
        ],
    ),
    // The requests to stop answering of the beta's history (JAR-297), said
    // alone: any longer wording goes to the model and its `listen.pause`.
    (
        DirectCommand::Pause,
        &[
            "pause",
            "arrête de me répondre",
            "arrête de répondre",
            "ne me réponds plus",
            "ne réponds plus",
            "stop answering",
            "stop answering me",
            "stop responding",
        ],
    ),
    (
        DirectCommand::EndSession,
        &["arrête d'écouter", "au revoir", "stop listening", "goodbye"],
    ),
    (DirectCommand::Repeat, &["répète", "repeat"]),
    (DirectCommand::Shorter, &["plus court", "shorter"]),
    (DirectCommand::Yes, &["oui", "yes"]),
    (DirectCommand::No, &["non", "no"]),
    // Proposed by JAR-191, to be validated by the human.
    (
        DirectCommand::NewConversation,
        &[
            "nouvelle conversation",
            "on recommence",
            "new conversation",
            "start over",
        ],
    ),
    (
        DirectCommand::MuteVoice,
        &[
            "réponds par écrit",
            "coupe ta voix",
            "tais-toi pour de bon",
            "text only",
            "mute your voice",
        ],
    ),
    (
        DirectCommand::UnmuteVoice,
        &["reparle", "remets ta voix", "speak again", "voice on"],
    ),
    (
        DirectCommand::Relaunch,
        &[
            "oui relance-le",
            "relance-le",
            "yes restart it",
            "restart it",
        ],
    ),
];

/// The words of each phrase of [`PHRASES`] and its command, split once.
static SPLIT_PHRASES: LazyLock<Vec<(Vec<String>, DirectCommand)>> = LazyLock::new(|| {
    PHRASES
        .iter()
        .flat_map(|(command, phrases)| phrases.iter().map(|phrase| (words(phrase), *command)))
        .collect()
});

/// The name the user may say before or after a command: « Jarvis, stop »,
/// « merci Jarvis ».
const NAME: &str = "jarvis";

impl DirectCommand {
    /// The command `text` asks for, or `None` when it is anything else, to
    /// be sent to the model.
    ///
    /// Case, punctuation, hyphens, typographic apostrophes and the
    /// assistant's name at the start or the end do not count.
    ///
    /// # Example
    ///
    /// ```
    /// use jarvis_core::DirectCommand;
    ///
    /// assert_eq!(DirectCommand::recognize("Jarvis, pause !"), Some(DirectCommand::Pause));
    /// assert_eq!(DirectCommand::recognize("C’est bon, merci."), None);
    /// assert_eq!(DirectCommand::recognize("Stop le minuteur."), None);
    /// ```
    #[must_use]
    pub fn recognize(text: &str) -> Option<Self> {
        let said = words(text);
        let said = without_name(&said);
        if said.is_empty() {
            return None;
        }
        SPLIT_PHRASES
            .iter()
            .find(|(phrase, _)| said == phrase.as_slice())
            .map(|(_, command)| *command)
    }
}

/// The words of `text`, lowercase: letters, digits and apostrophes inside a
/// word (« c'est »), any apostrophe written `'`. Everything else, hyphens
/// included (« arrête-toi », « arrête toi »), separates words.
fn words(text: &str) -> Vec<String> {
    text.to_lowercase()
        .split(|c: char| !c.is_alphanumeric() && !is_apostrophe(c))
        .map(|word| word.trim_matches(is_apostrophe))
        .filter(|word| !word.is_empty())
        .map(|word| word.replace(is_apostrophe, "'"))
        .collect()
}

/// The apostrophes a transcript may write: straight, typographic (U+2019),
/// opening quote (U+2018) and modifier letter (U+02BC).
fn is_apostrophe(c: char) -> bool {
    matches!(c, '\'' | '\u{2019}' | '\u{2018}' | '\u{2bc}')
}

/// `words` without the assistant's name at the start and at the end, said
/// once or more: the wake word may stay in a transcript that names Jarvis
/// again (« Jarvis… Jarvis, stop »).
fn without_name(mut words: &[String]) -> &[String] {
    while let [first, rest @ ..] = words
        && first == NAME
    {
        words = rest;
    }
    while let [rest @ .., last] = words
        && last == NAME
    {
        words = rest;
    }
    words
}

#[cfg(test)]
mod tests;
