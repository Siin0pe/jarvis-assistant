//! Whether a text stops in the middle of a sentence: on a hesitation
//! (« euh ») or on a word that calls for another (« le », « et », « de »).
//!
//! Read on the last word alone. Nemotron seldom ends a text with a
//! punctuation mark, finished or not, so a missing full stop says nothing,
//! and it often leaves « euh » out, so the word before it decides
//! (`docs/research/stt-bench.md`). A word cut in its middle (« com ») looks
//! like any other: the core joins what follows it to the request. Each
//! language's words sit in its own module (`fr.rs`, `en.rs`).

mod en;
mod fr;
mod word;

use jarvis_protocol::Lang;

#[cfg(test)]
use self::en::ENGLISH;
#[cfg(test)]
use self::fr::{FRENCH, NO_ORDER as FRENCH_NO_ORDER};

/// Whether `text`, in `lang`, stops in the middle of a sentence.
pub(super) fn is_unfinished(text: &str, lang: Lang) -> bool {
    let Some(last) = word::last_word(text) else {
        return false;
    };
    match lang {
        Lang::Fr => fr::is_unfinished(last),
        Lang::En => en::is_unfinished(last),
    }
}

/// Whether `text`, in `lang`, is an order of one verb and its pronoun
/// (« ouvre-le », « éteins les »), alone or after an answer to a card
/// (« oui, supprime le »): it is whole though it ends on a word of the lists.
/// « Ouvre la… porte », cut here, is joined again by the core.
pub(super) fn is_whole_order(text: &str, lang: Lang) -> bool {
    match lang {
        Lang::Fr => fr::is_whole_order(text),
        Lang::En => false,
    }
}

#[cfg(test)]
mod tests {
    use super::{ENGLISH, FRENCH, FRENCH_NO_ORDER, Lang, is_unfinished, is_whole_order};

    #[test]
    fn a_text_that_ends_on_a_hesitation_or_an_open_word_is_unfinished() {
        for text in [
            "Le Bitcoin est à",
            "Mets un minuteur de, euh",
            "Montre-moi le fichier Ben",
            "Je veux acheter un",
            "Montre-moi un E",
            "Ouvre-le",
            "Et l'",
            "Parle-moi d’",
            "Est-ce qu'",
            "J'ai besoin d’un",
            "Va jusqu'à",
            "Euh…",
        ] {
            assert!(is_unfinished(text, Lang::Fr), "{text}");
        }
        for text in ["Set a timer for uh", "Turn off the light in the", "Um,"] {
            assert!(is_unfinished(text, Lang::En), "{text}");
        }
    }

    #[test]
    fn a_finished_request_is_not_unfinished() {
        for text in [
            "",
            "…",
            "Quelle heure est-il ?",
            "Baisse le son",
            "Est-ce que tu es là",
            "Stop",
            "Non",
            "Parle-m'en",
            "Parle-moi de la vitamine D",
            "Le Bitcoin est à combien aujourd'hui",
        ] {
            assert!(!is_unfinished(text, Lang::Fr), "{text}");
        }
        for text in [
            "Turn it on",
            "What are you looking for",
            "Where is it from",
            "What is it made of",
        ] {
            assert!(!is_unfinished(text, Lang::En), "{text}");
        }
    }

    #[test]
    fn an_order_of_a_verb_and_its_pronoun_is_whole() {
        for text in [
            "Ouvre-le",
            "Éteins-les",
            "Supprime le",
            "Fermez-la",
            "Jarvis, euh, lis-le",
            "Oui, supprime-le.",
            "Euh, oui, supprime le",
            "Ouais vas-y ferme-les",
            "Oui, Jarvis, supprime-le",
            "Oui bien sûr, supprime-les",
            "Je confirme, supprime-le",
            "Non, annule-le",
            "Bien, mets le",
            "D'accord, supprime-le",
            "Ok, ouvre-le",
        ] {
            assert!(is_whole_order(text, Lang::Fr), "{text}");
        }
        for text in [
            "",
            "Oui",
            "Le",
            "Vas-y, le",
            "Je le",
            "Tu les",
            "Avec le",
            "Dans le",
            "Tous les",
            "J'aimerais la",
            "Alors, les",
            "Oui dans le",
            "Oui et le",
            "Oui, c'est le",
            "Je cherche le",
            "Tu ouvres le",
            "Supprime",
            "Supprime le de",
            "Supprime le dossier et le",
        ] {
            assert!(!is_whole_order(text, Lang::Fr), "{text}");
        }
        assert!(!is_whole_order("Ouvre le", Lang::En));
    }

    #[test]
    fn the_words_are_those_of_the_language() {
        assert!(!is_unfinished("Vitamine a", Lang::Fr));
        assert!(!is_unfinished("I like jazz et", Lang::En));
    }

    #[test]
    fn the_lists_hold_lower_case_words_once() {
        for words in [FRENCH, ENGLISH, FRENCH_NO_ORDER] {
            for (at, word) in words.iter().enumerate() {
                assert_eq!(*word, word.to_lowercase());
                assert!(!words[at + 1..].contains(word), "{word} is listed twice");
            }
        }
    }
}
