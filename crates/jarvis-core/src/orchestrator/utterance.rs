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
}
