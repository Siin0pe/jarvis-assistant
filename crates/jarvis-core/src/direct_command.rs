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
    /// « pause »: pause listening and keep the session (EF-26).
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
    (DirectCommand::Pause, &["pause"]),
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
mod tests {
    use std::collections::HashSet;

    use proptest::prelude::*;
    use proptest::sample::select;

    use super::*;

    use DirectCommand::{
        CloseFollowUp, EndSession, Interrupt, MuteVoice, NewConversation, No, Pause, Repeat,
        Shorter, UnmuteVoice, Yes,
    };

    #[test]
    fn recognizes_each_family_as_a_transcript_writes_it() {
        for (text, command) in [
            ("Stop.", Interrupt),
            (" stop ", Interrupt),
            ("Arrête !", Interrupt),
            ("Tais-toi.", Interrupt),
            ("Tais toi", Interrupt),
            ("Attends…", Interrupt),
            ("Jarvis, stop !", Interrupt),
            ("JARVIS stop", Interrupt),
            ("Jarvis… Jarvis, stop !", Interrupt),
            ("Stop, Jarvis, Jarvis.", Interrupt),
            ("Ça suffit.", Interrupt),
            ("That’s enough.", Interrupt),
            ("Be quiet!", Interrupt),
            ("Wait.", Interrupt),
            ("Merci.", CloseFollowUp),
            ("Merci Jarvis !", CloseFollowUp),
            ("C’est bon.", CloseFollowUp),
            ("C'est tout, Jarvis.", CloseFollowUp),
            ("Laisse tomber.", CloseFollowUp),
            ("Thanks!", CloseFollowUp),
            ("Thank you.", CloseFollowUp),
            ("That's all.", CloseFollowUp),
            ("Never mind.", CloseFollowUp),
            ("Jarvis, pause.", Pause),
            ("Pause !", Pause),
            ("Arrête d’écouter.", EndSession),
            ("Arrête d'écouter, Jarvis.", EndSession),
            ("Au revoir !", EndSession),
            ("Au revoir Jarvis.", EndSession),
            ("Stop listening.", EndSession),
            ("Goodbye!", EndSession),
            ("Répète.", Repeat),
            ("Jarvis, répète !", Repeat),
            ("Repeat.", Repeat),
            ("Plus court.", Shorter),
            ("Shorter.", Shorter),
            ("Oui.", Yes),
            ("Yes!", Yes),
            ("Non.", No),
            ("No.", No),
            ("« Non »", No),
            ("Nouvelle conversation.", NewConversation),
            ("Jarvis, on recommence !", NewConversation),
            ("New conversation.", NewConversation),
            ("Start over.", NewConversation),
            ("Réponds par écrit.", MuteVoice),
            ("Coupe ta voix.", MuteVoice),
            ("Tais-toi pour de bon.", MuteVoice),
            ("Text only.", MuteVoice),
            ("Mute your voice.", MuteVoice),
            ("Reparle !", UnmuteVoice),
            ("Remets ta voix.", UnmuteVoice),
            ("Speak again.", UnmuteVoice),
            ("Voice on.", UnmuteVoice),
        ] {
            assert_eq!(DirectCommand::recognize(text), Some(command), "{text}");
        }
    }

    #[test]
    fn a_phrase_close_to_a_command_goes_to_the_model() {
        for text in [
            "",
            "Jarvis",
            "Jarvis, Jarvis",
            "…",
            "Stop le minuteur.",
            "Stop, en fait cherche-moi la météo.",
            "Stop and tell me the weather.",
            "Comment arrêter Windows ?",
            "Arrête la musique.",
            "Attends deux minutes puis rappelle-moi.",
            "Merci pour la recette, et pour demain ?",
            "Merci beaucoup.",
            "C'est bon pour la santé ?",
            "C'est tout ce que tu sais ?",
            "Thanks for nothing, what else?",
            "Mets la musique en pause.",
            "Pause the music.",
            "Arrête d'écouter la radio.",
            "Au revoir, je pars en vacances demain, note-le.",
            "Dis au revoir à Paul.",
            "Goodbye message for Anna.",
            "Répète après moi : bonjour.",
            "Repeat the last alarm every day.",
            "Plus court chemin vers Lyon.",
            "Le plus court possible.",
            "Shorter than what?",
            "Oui mais non.",
            "Oui, et ajoute du sel.",
            "Non, l'autre fichier.",
            "Yes please send it to Paul.",
            "No idea.",
            "Stop stop.",
            "Oui oui.",
            "Jarvis, stop, Jarvis, stop.",
            "Nouvelle conversation avec Paul, note-le.",
            "On recommence l'exercice ?",
            // Held until the human says what it erases (JAR-191).
            "Oublie ça.",
            "Start a new conversation about cats.",
            "How do I start over in this game?",
            "Coupe ta voix et cherche-moi la météo.",
            "Réponds par écrit à Marie.",
            "Tais-toi pour de bon, s'il te plaît.",
            "Text only my brother.",
            "Mute your voice on the video.",
            "Reparle-moi de la recette.",
            "Remets ta voix à demain.",
            "Speak again to the manager.",
            "Voice on the radio.",
        ] {
            assert_eq!(DirectCommand::recognize(text), None, "{text}");
        }
    }

    #[test]
    fn no_phrase_belongs_to_two_commands() {
        let mut seen = HashSet::new();
        for (phrase, _) in SPLIT_PHRASES.iter() {
            assert!(seen.insert(phrase), "{phrase:?}");
        }
    }

    /// A phrase of any command and that command, in any case, its spaces
    /// and hyphens swapped and its apostrophes in any form, as speech
    /// recognition may write it.
    fn command_phrase() -> impl Strategy<Value = (String, DirectCommand)> {
        let phrases: Vec<_> = PHRASES
            .iter()
            .flat_map(|(command, phrases)| phrases.iter().map(|phrase| (*phrase, *command)))
            .collect();
        (
            select(phrases),
            prop::collection::vec(any::<bool>(), 16),
            prop::collection::vec(select(vec![" ", "-", "  ", " - "]), 4),
            prop::collection::vec(select(vec!['\'', '\u{2019}', '\u{2018}', '\u{2bc}']), 4),
        )
            .prop_map(|((phrase, command), upper, separators, apostrophes)| {
                let mut separators = separators.into_iter().cycle();
                let mut apostrophes = apostrophes.into_iter().cycle();
                let mut text = String::new();
                for (c, upper) in phrase.chars().zip(upper.into_iter().cycle()) {
                    match c {
                        ' ' | '-' => text.extend(separators.next()),
                        '\'' => text.extend(apostrophes.next()),
                        c if upper => text.extend(c.to_uppercase()),
                        c => text.push(c),
                    }
                }
                (text, command)
            })
    }

    /// Spaces and punctuation, as a transcript puts around words.
    fn marks() -> impl Strategy<Value = String> {
        let mark = select(vec![
            " ", "\u{a0}", "\t", "\n", ".", ",", "!", "?", "…", "«", "»", "-", "'", "’", "\"",
        ]);
        prop::collection::vec(mark, 0..4).prop_map(|marks| marks.concat())
    }

    /// The name the user may say: « Jarvis », or nothing.
    fn name() -> impl Strategy<Value = String> {
        prop_oneof![
            Just(String::new()),
            select(vec!["Jarvis", "jarvis", "JARVIS"]).prop_map(str::to_owned),
        ]
    }

    /// A word that turns a command into a request.
    fn other_word() -> impl Strategy<Value = String> {
        "[a-zA-Zéàç]{1,8}".prop_filter("not part of a command", |word| {
            let word = word.to_lowercase();
            word != NAME
                && !SPLIT_PHRASES
                    .iter()
                    .any(|(phrase, _)| phrase.contains(&word))
        })
    }

    proptest! {
        #[test]
        fn a_command_with_any_case_marks_and_name_is_recognized(
            before in marks(),
            first in name(),
            (phrase, command) in command_phrase(),
            last in name(),
            after in marks(),
        ) {
            let text = format!("{before}{first} {phrase} {last}{after}");
            prop_assert_eq!(DirectCommand::recognize(&text), Some(command), "{:?}", text);
        }

        #[test]
        fn a_command_with_another_word_goes_to_the_model(
            (phrase, _) in command_phrase(),
            word in other_word(),
            first in any::<bool>(),
            name in name(),
            separator in marks(),
        ) {
            let text = if first {
                format!("{name} {word}{separator} {phrase}")
            } else {
                format!("{name} {phrase}{separator} {word}")
            };
            prop_assert_eq!(DirectCommand::recognize(&text), None, "{:?}", text);
        }

        #[test]
        fn marks_around_any_text_change_nothing(
            before in marks(),
            text in any::<String>(),
            after in marks(),
        ) {
            let marked = format!("{before}{text}{after}");
            prop_assert_eq!(DirectCommand::recognize(&marked), DirectCommand::recognize(&text), "{:?}", marked);
        }
    }
}
