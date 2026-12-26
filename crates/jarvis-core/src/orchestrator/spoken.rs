//! How a command the voice heard was said: a leaf, shared by what runs it
//! and by the card it may answer.

use std::time::Duration;

use jarvis_protocol::Timestamp;

use crate::direct_command::{UNSURE, accepting, without_hesitations, words};

/// How long after his last sample Jarvis's voice still rings in the room:
/// the reverberation of a living room (ADR-0036). The delay that ADR adds
/// for the echo canceller is the longest it searches, not a usual one, and
/// would refuse a quick « oui, d'accord ».
const RINGS_FOR: Duration = Duration::from_millis(500);

/// Accepting phrases he did not say that make an answer the user's: the
/// recognizer may write one of his words « oui » or « vas-y » (« Louis »,
/// « Vassy »), hardly two in a row.
const NEW_PHRASES: usize = 2;

/// The letters two forms of a verb share: « supprime », « supprimer ».
const STEM: usize = 4;

/// When a request was said.
#[derive(Debug, Clone, Copy)]
pub(super) struct SpokenAt {
    /// When its first speech started; `None` when it opened on Jarvis's own
    /// voice, so that the user's start is not known.
    pub(super) start_ms: Option<Timestamp>,
    /// When its speech ended.
    pub(super) end_ms: Timestamp,
}

impl SpokenAt {
    /// Whether the speech had begun before `at_ms`, and went on until then
    /// or later.
    pub(super) fn went_on_at(self, at_ms: Timestamp) -> bool {
        self.start_ms.is_some_and(|start| start < at_ms) && at_ms <= self.end_ms
    }
}

/// How a command that may answer a card was said aloud.
#[derive(Debug, Clone)]
pub(super) struct Spoken {
    pub(super) at: SpokenAt,
    /// Its words, folded, without « euh ».
    words: Vec<String>,
}

impl Spoken {
    pub(super) fn of(text: &str, at: SpokenAt) -> Self {
        Self {
            at,
            words: without_hesitations(text),
        }
    }

    /// Until how long after Jarvis stopped saying `question` these words may
    /// be his own voice heard back, one of them misheard; `None` when they
    /// accept in more ways than that explains: « oui, vas-y ».
    ///
    /// « oui » alone is his only while he speaks. Beside words of his (« oui,
    /// d'accord »), it may be the end of his question, still ringing.
    pub(super) fn may_echo(&self, question: &str) -> Option<Duration> {
        let mut his = words(question);
        his.extend(UNSURE.iter().flat_map(|phrase| words(phrase)));
        // « supprime… oui, d'accord », of « Supprimer Louis, d'accord ? »:
        // his words before the « oui » are his in any form.
        let first = self
            .words
            .iter()
            .position(|word| !his.iter().any(|said| same_stem(said, word)))
            .unwrap_or(self.words.len());
        let answer = self.words.get(first..).unwrap_or_default();
        let mut new = accepting(answer);
        new.retain(|phrase| !phrase.iter().all(|word| his.contains(word)));
        new.sort_unstable();
        new.dedup();
        if new.len() >= NEW_PHRASES {
            return None;
        }
        let holds_his = first > 0 || answer.iter().any(|word| his.contains(word));
        Some(if holds_his { RINGS_FOR } else { Duration::ZERO })
    }
}

/// Whether `said` and `heard` are the same word, or begin alike.
fn same_stem(said: &str, heard: &str) -> bool {
    said == heard
        || (heard.chars().count() >= STEM && said.chars().take(STEM).eq(heard.chars().take(STEM)))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The words alone count here, not when they were said.
    const NEVER_MIND: SpokenAt = SpokenAt {
        start_ms: None,
        end_ms: Timestamp::new(0),
    };

    #[test]
    fn one_new_phrase_may_be_his_question_misheard() {
        let may_echo = |text: &str, question: &str| Spoken::of(text, NEVER_MIND).may_echo(question);
        let louis = "Je vais supprimer « Appeler Louis », d'accord ?";
        for text in [
            "Oui, d'accord.",
            "Oui, ok.",
            "D'accord, oui, oui.",
            "Supprime, oui, d'accord.",
            "Euh, oui, d'accord.",
            "Euh, supprime, oui, d'accord.",
            "Vas-y, d'accord.",
        ] {
            assert_eq!(may_echo(text, louis), Some(RINGS_FOR), "{text}");
        }
        for text in [
            "Oui.",
            "Oui, oui.",
            "Ouais !",
            "Euh, oui.",
            "Vas-y.",
            "Mais oui.",
            "Bien sûr, oui.",
            "Oui, Jarvis.",
        ] {
            assert_eq!(may_echo(text, louis), Some(Duration::ZERO), "{text}");
        }
        assert_eq!(
            may_echo("Confirmé.", "Confirmer le dentiste, d'accord ?"),
            Some(RINGS_FOR)
        );
        assert_eq!(
            may_echo("Yes, all right.", "Delete notes.txt, all right?"),
            Some(RINGS_FOR)
        );
        for text in [
            "Oui, vas-y.",
            "Oui, supprime-le.",
            "Euh, oui, supprime.",
            "Oui, je confirme.",
            "Oui, tu peux le supprimer.",
        ] {
            assert_eq!(may_echo(text, louis), None, "{text}");
        }
    }
    /// Any piece of his question, any one of its words misheard as any
    /// phrase that accepts, may still be told his.
    #[test]
    fn no_word_of_his_question_misheard_makes_it_the_users() {
        for question in [
            "Je vais supprimer « Appeler Louis », d'accord ?",
            "Annuler un rappel : « Train pour Vassy », d'accord ?",
            "Fermer une fenêtre : « Oui, vas-y, je confirme », d'accord ?",
            "I will delete notes.txt and call Edith, all right?",
        ] {
            let his = words(question);
            for phrase in [
                "oui",
                "ouais",
                "euh oui",
                "mais oui",
                "vas-y",
                "allez-y",
                "fais-le",
                "je confirme",
                "confirme",
                "yes",
                "yeah",
                "go ahead",
                "do it",
                "confirm",
            ] {
                for misheard in 0..his.len() {
                    let mut heard = his.clone();
                    heard[misheard] = phrase.to_owned();
                    for start in 0..=misheard {
                        for end in misheard + 1..=his.len() {
                            let text = heard[start..end].join(" ");
                            let spoken = Spoken::of(&text, NEVER_MIND);
                            assert!(spoken.may_echo(question).is_some(), "{text}");
                        }
                    }
                }
            }
        }
    }
}
