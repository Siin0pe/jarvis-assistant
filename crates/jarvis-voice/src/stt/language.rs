//! The language of a final transcript, read from its text: Nemotron gives
//! none in sherpa-onnx 2.0.3 ([ADR-0034]). Jarvis hears French and English
//! (EF-03).
//!
//! [ADR-0034]: https://github.com/Siin0pe/jarvis-assistant/blob/main/docs/decisions/ADR-0034-voice-models.md

use jarvis_protocol::Lang;

/// Confidence of whatlang 0.18 under which a text's language is not
/// trusted. Measured on 33 short requests and replies, French and English
/// (JAR-97): every answer at 0.5 or above was right (the lowest, « quel
/// temps fait-il demain », 0.52), and every wrong one was at 0.27 or below
/// (« set a timer for five minutes » French at 0.05, « non » English at
/// 0.10). whatlang's own `is_reliable` (above 0.9) refused right answers
/// such as « what time is it in Tokyo » (English, 0.74).
const MIN_CONFIDENCE: f64 = 0.5;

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

    /// The user's language, given to a text that does not tell its own.
    pub(super) const fn fallback(&self) -> Lang {
        self.fallback
    }

    /// The user changed their language setting.
    pub(super) const fn set_fallback(&mut self, fallback: Lang) {
        self.fallback = fallback;
    }

    /// French or English, as the text reads; the fallback when the text
    /// does not tell it surely enough. With two languages allowed, whatlang
    /// 0.18 always picks one: « non », « merci » or « d'accord » come out
    /// English, at low confidence (found in review, JAR-97), so only an
    /// answer at [`MIN_CONFIDENCE`] or above counts.
    pub(super) fn of(&self, text: &str) -> Lang {
        match self.detector.detect(text) {
            Some(info) if info.confidence() >= MIN_CONFIDENCE => match info.lang() {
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
        let fr = LanguageGuess::new(Lang::Fr);
        let en = LanguageGuess::new(Lang::En);
        // Below whatlang's « reliable » 0.9, above 0.5.
        assert_eq!(fr.of("what time is it in Tokyo"), Lang::En);
        assert_eq!(
            en.of("rappelle-moi d'acheter du pain demain matin"),
            Lang::Fr
        );
        // whatlang 0.18 reads these as the other language, at low
        // confidence: the user's language wins.
        assert_eq!(fr.of("non"), Lang::Fr);
        assert_eq!(fr.of("merci"), Lang::Fr);
        assert_eq!(en.of("set a timer for five minutes"), Lang::En);
        assert_eq!(fr.of("42"), Lang::Fr);
        assert_eq!(en.of("42"), Lang::En);
    }
}
