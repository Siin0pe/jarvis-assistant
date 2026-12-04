//! What a spoken utterance means for the turn: « stop » ends it, anything
//! else is a request (spec §6.2). A stop is handled by the core, never sent
//! to the model: it would answer « stop » with a sentence.

/// Phrases that only mean « stop », in French and English. Checked in both
/// languages: speech recognition may tag a short word with the wrong one.
const STOP_PHRASES: &[&str] = &[
    // French
    "stop",
    "arrête",
    "arrête-toi",
    "tais-toi",
    "silence",
    "ça suffit",
    // English
    "stop it",
    "be quiet",
    "quiet",
    "enough",
    "that's enough",
];

/// The name that may come before a stop: « Jarvis, stop ».
const NAME: &str = "jarvis";

/// Whether `text` only asks to stop. Punctuation, case and the assistant's
/// name around it do not count.
pub(super) fn is_stop(text: &str) -> bool {
    let text = text.to_lowercase().replace('’', "'");
    let text = trim_marks(&text);
    let text = text
        .strip_prefix(NAME)
        .map_or(text, |rest| trim_marks(rest));
    STOP_PHRASES.contains(&text)
}

/// `text` without the spaces and punctuation around it.
fn trim_marks(text: &str) -> &str {
    text.trim_matches(|c: char| !c.is_alphanumeric())
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;
    use proptest::sample::select;

    use super::*;

    #[test]
    fn recognizes_a_stop_in_any_form() {
        for text in [
            "Stop.",
            " stop ",
            "Arrête !",
            "Tais-toi.",
            "Jarvis, stop !",
            "JARVIS stop",
            "Ça suffit.",
            "That’s enough.",
            "Be quiet!",
        ] {
            assert!(is_stop(text), "{text}");
        }
    }

    #[test]
    fn a_request_that_mentions_stop_is_a_request() {
        for text in [
            "Stop le minuteur.",
            "Comment arrêter Windows ?",
            "Jarvis",
            "",
            "Stop and tell me the weather.",
        ] {
            assert!(!is_stop(text), "{text}");
        }
    }

    /// A stop phrase in any case, as speech recognition may write it.
    fn stop_phrase() -> impl Strategy<Value = String> {
        (
            select(STOP_PHRASES.to_vec()),
            prop::collection::vec(any::<bool>(), 16),
        )
            .prop_map(|(phrase, upper)| {
                phrase
                    .chars()
                    .zip(upper.into_iter().cycle())
                    .map(|(c, upper)| {
                        if upper {
                            c.to_uppercase().collect::<String>()
                        } else {
                            c.to_string()
                        }
                    })
                    .collect()
            })
    }

    /// Spaces and punctuation, as a transcript puts around words.
    fn marks() -> impl Strategy<Value = String> {
        let mark = select(vec![
            " ", "\u{a0}", "\t", "\n", ".", ",", "!", "?", "…", "«", "»", "-",
        ]);
        prop::collection::vec(mark, 0..4).prop_map(|marks| marks.concat())
    }

    /// The name the user may say first: « Jarvis, », or nothing.
    fn name() -> impl Strategy<Value = String> {
        prop_oneof![
            Just(String::new()),
            (select(vec!["Jarvis", "jarvis", "JARVIS"]), "[ ,.!]{1,3}")
                .prop_map(|(name, separator)| format!("{name}{separator}"))
        ]
    }

    /// A word that turns a stop into a request.
    fn other_word() -> impl Strategy<Value = String> {
        "[a-zA-Zéà]{1,8}".prop_filter("not part of a stop", |word| {
            let word = word.to_lowercase();
            word != NAME
                && !STOP_PHRASES
                    .iter()
                    .any(|phrase| phrase.split(' ').any(|part| part == word))
        })
    }

    proptest! {
        #[test]
        fn a_stop_with_any_case_marks_and_name_is_a_stop(
            before in marks(),
            name in name(),
            phrase in stop_phrase(),
            after in marks(),
        ) {
            let text = format!("{before}{name}{phrase}{after}");
            prop_assert!(is_stop(&text), "{:?}", text);
        }

        #[test]
        fn a_stop_with_another_word_is_a_request(
            phrase in stop_phrase(),
            word in other_word(),
            first in any::<bool>(),
            after in marks(),
        ) {
            let text = if first { format!("{word} {phrase}{after}") } else { format!("{phrase} {word}{after}") };
            prop_assert!(!is_stop(&text), "{:?}", text);
        }

        #[test]
        fn marks_around_any_text_change_nothing(
            before in marks(),
            text in prop_oneof![any::<String>(), stop_phrase()],
            after in marks(),
        ) {
            let marked = format!("{before}{text}{after}");
            prop_assert_eq!(is_stop(&marked), is_stop(&text), "{:?}", marked);
        }
    }
}
