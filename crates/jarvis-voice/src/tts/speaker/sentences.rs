//! The sentences of an answer, and the rule that joins a short one to the
//! next one of its turn.

use jarvis_protocol::{Lang, TurnId};
use tokio_util::sync::CancellationToken;

/// One sentence to speak.
#[derive(Debug)]
pub(super) struct Sentence {
    pub(super) text: String,
    pub(super) turn_id: TurnId,
    pub(super) lang: Lang,
    /// Its turn's token: cancelled by a stop, it drops the sentence wherever
    /// it is, and cuts it while it plays.
    pub(super) stop: CancellationToken,
    /// Optional relevance token for a wait announcement (ADR-0118): when
    /// cancelled before playback begins, the sentence is dropped without
    /// cutting speech that has already started.
    pub(super) still_relevant: Option<CancellationToken>,
    /// Its index in its turn, in the order the speaker took them. Joined to
    /// the next one, a short sentence takes the next one's.
    pub(super) index: u32,
}

/// Holds a short sentence until the next one of its turn comes, then joins
/// them.
#[derive(Debug)]
pub(super) struct ShortSentences {
    min_chars: usize,
    held: Option<Sentence>,
}

impl ShortSentences {
    pub(super) fn new(min_chars: usize) -> Self {
        Self {
            min_chars,
            held: None,
        }
    }

    /// The sentences ready to synthesize, in order, once `sentence` is in.
    pub(super) fn push(&mut self, sentence: Sentence) -> Vec<Sentence> {
        if sentence.text.trim().is_empty() {
            return Vec::new();
        }
        let mut ready = Vec::new();
        // A cancellable wait announcement is never joined with another
        // sentence: cancelling it must drop only itself.
        if sentence.still_relevant.is_some() {
            if let Some(held) = self.held.take() {
                ready.push(held);
            }
            ready.push(sentence);
            return ready;
        }
        let sentence = match self.held.take() {
            // Joined with a space: the core cut the text after a sentence's
            // end and trimmed it.
            Some(held) if held.turn_id == sentence.turn_id && held.lang == sentence.lang => {
                Sentence {
                    text: format!("{} {}", held.text, sentence.text),
                    ..sentence
                }
            }
            // Another turn or language: the held one goes alone, first.
            Some(held) => {
                ready.push(held);
                sentence
            }
            None => sentence,
        };
        if sentence.text.trim().chars().count() < self.min_chars {
            self.held = Some(sentence);
        } else {
            ready.push(sentence);
        }
        ready
    }

    /// The held sentence of `turn_id`, which no next sentence will join.
    pub(super) fn end_turn(&mut self, turn_id: &TurnId) -> Option<Sentence> {
        self.held.take_if(|held| &held.turn_id == turn_id)
    }
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::*;

    fn sentence(text: &str, turn: &str, lang: Lang) -> Sentence {
        Sentence {
            text: text.to_owned(),
            turn_id: TurnId::new(turn),
            lang,
            stop: CancellationToken::new(),
            still_relevant: None,
            index: 0,
        }
    }

    fn texts(sentences: &[Sentence]) -> Vec<&str> {
        sentences.iter().map(|s| s.text.as_str()).collect()
    }

    const NOTHING: [&str; 0] = [];

    fn end_text(short: &mut ShortSentences, turn: &str) -> Option<String> {
        short.end_turn(&TurnId::new(turn)).map(|held| held.text)
    }

    #[test]
    fn a_long_sentence_goes_at_once() {
        let mut short = ShortSentences::new(10);
        let ready = short.push(sentence("Il fait beau à Paris.", "a", Lang::Fr));
        assert_eq!(texts(&ready), ["Il fait beau à Paris."]);
    }

    #[test]
    fn a_short_sentence_waits_and_joins_the_next() {
        // « Oui. Bien. » is 10 characters.
        let mut short = ShortSentences::new(12);
        assert_eq!(texts(&short.push(sentence("Oui.", "a", Lang::Fr))), NOTHING);
        assert_eq!(
            texts(&short.push(sentence("Bien.", "a", Lang::Fr))),
            NOTHING
        );
        let ready = short.push(sentence("Je regarde ça.", "a", Lang::Fr));
        assert_eq!(texts(&ready), ["Oui. Bien. Je regarde ça."]);
        assert_eq!(end_text(&mut short, "a"), None);
    }

    #[test]
    fn the_last_short_sentence_goes_at_the_end_of_its_turn() {
        let mut short = ShortSentences::new(10);
        assert_eq!(
            texts(&short.push(sentence("Voilà.", "a", Lang::Fr))),
            NOTHING
        );
        assert_eq!(end_text(&mut short, "b"), None, "another turn");
        assert_eq!(end_text(&mut short, "a").as_deref(), Some("Voilà."));
    }

    #[test]
    fn a_short_sentence_never_joins_another_turn_or_language() {
        let mut short = ShortSentences::new(10);
        assert_eq!(texts(&short.push(sentence("Oui.", "a", Lang::Fr))), NOTHING);
        let ready = short.push(sentence("A new answer here.", "b", Lang::En));
        assert_eq!(texts(&ready), ["Oui.", "A new answer here."]);
        assert_eq!(texts(&short.push(sentence("Yes.", "b", Lang::En))), NOTHING);
        let ready = short.push(sentence("Une autre langue.", "b", Lang::Fr));
        assert_eq!(texts(&ready), ["Yes.", "Une autre langue."]);
        assert_eq!(ready[0].lang, Lang::En);
    }

    #[test]
    fn a_blank_sentence_is_dropped() {
        let mut short = ShortSentences::new(0);
        assert_eq!(texts(&short.push(sentence(" \n", "a", Lang::Fr))), NOTHING);
        assert_eq!(end_text(&mut short, "a"), None);
    }

    #[test]
    fn a_sentence_of_exactly_the_threshold_goes_at_once() {
        // « Oui voilà. » is 10 characters, the threshold.
        let mut short = ShortSentences::new(10);
        let ready = short.push(sentence("Oui voilà.", "a", Lang::Fr));
        assert_eq!(texts(&ready), ["Oui voilà."]);
        assert_eq!(end_text(&mut short, "a"), None);
    }

    #[test]
    fn a_blank_sentence_leaves_the_one_held_for_the_next() {
        let mut short = ShortSentences::new(10);
        assert_eq!(texts(&short.push(sentence("Oui.", "a", Lang::Fr))), NOTHING);
        assert_eq!(texts(&short.push(sentence("  ", "a", Lang::Fr))), NOTHING);
        let ready = short.push(sentence("Bien.", "a", Lang::Fr));
        assert_eq!(texts(&ready), ["Oui. Bien."]);
    }

    #[test]
    fn counts_characters_not_bytes() {
        // 9 characters, 13 bytes.
        let mut short = ShortSentences::new(10);
        assert_eq!(
            texts(&short.push(sentence("Ça été ?", "a", Lang::Fr))),
            NOTHING
        );
        let mut short = ShortSentences::new(9);
        assert_eq!(short.push(sentence("Ça été ?!", "a", Lang::Fr)).len(), 1);
    }

    proptest! {
        /// Whatever the threshold, every word is spoken once, in order, and
        /// only the turn's end may leave a sentence shorter than it.
        #[test]
        fn every_word_is_spoken_once_in_order(
            words in prop::collection::vec("[a-zà-ÿ]{1,12}", 1..20),
            min_chars in 0_usize..40,
        ) {
            let mut short = ShortSentences::new(min_chars);
            let mut spoken = Vec::new();
            for word in &words {
                spoken.extend(short.push(sentence(word, "a", Lang::Fr)));
            }
            let pushed = spoken.len();
            spoken.extend(short.end_turn(&TurnId::new("a")));
            for (index, said) in spoken.iter().enumerate() {
                prop_assert!(
                    index >= pushed || said.text.chars().count() >= min_chars,
                    "{:?} spoken before the end", said.text
                );
            }
            let joined: Vec<String> = spoken.iter().map(|s| s.text.clone()).collect();
            prop_assert_eq!(joined.join(" "), words.join(" "));
        }
    }
}
