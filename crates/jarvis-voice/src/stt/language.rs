//! The language of a final transcript, read from its text: Nemotron gives
//! none in sherpa-onnx 2.0.3 ([ADR-0034]). Jarvis hears French and English
//! (EF-03).
//!
//! [ADR-0034]: https://github.com/Siin0pe/jarvis-assistant/blob/main/docs/decisions/ADR-0034-voice-models.md

use jarvis_protocol::Lang;

/// Tells French from English with whatlang's trigrams (no model file).
pub(super) struct LanguageGuess {
    detector: whatlang::Detector,
    /// The language of a text that does not tell it: the user's.
    fallback: Lang,
}

impl LanguageGuess {
    /// A guess that gives `fallback`, the user's language setting, to a
    /// text that does not tell its language reliably.
    pub(super) fn new(fallback: Lang) -> Self {
        Self {
            detector: whatlang::Detector::with_allowlist(vec![
                whatlang::Lang::Fra,
                whatlang::Lang::Eng,
            ]),
            fallback,
        }
    }

    /// French or English, as the text reads; the fallback when the text
    /// does not tell it reliably. With two languages allowed, whatlang 0.18
    /// always picks one: « non », « merci » or « d'accord » come out
    /// English, unreliable (found in review, JAR-97), so only a reliable
    /// answer counts.
    pub(super) fn of(&self, text: &str) -> Lang {
        match self.detector.detect(text) {
            Some(info) if info.is_reliable() => match info.lang() {
                whatlang::Lang::Eng => Lang::En,
                whatlang::Lang::Fra => Lang::Fr,
                _ => self.fallback,
            },
            _ => self.fallback,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sentence_tells_its_language_and_a_short_reply_takes_the_users() {
        let guess = LanguageGuess::new(Lang::Fr);
        assert_eq!(
            guess.of("remind me to buy bread tomorrow morning"),
            Lang::En
        );
        assert_eq!(
            guess.of("rappelle-moi d'acheter du pain demain matin"),
            Lang::Fr
        );
        // whatlang 0.18 reads these as English, unreliable.
        assert_eq!(guess.of("non"), Lang::Fr);
        assert_eq!(guess.of("merci"), Lang::Fr);
        assert_eq!(guess.of("42"), Lang::Fr);
        assert_eq!(LanguageGuess::new(Lang::En).of("42"), Lang::En);
    }
}
