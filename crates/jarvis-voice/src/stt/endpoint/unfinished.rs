//! Whether a text stops in the middle of a sentence: on a hesitation
//! (« euh ») or on a word that calls for another (« le », « et », « de »).
//!
//! Read on the last word alone. Nemotron seldom ends a text with a
//! punctuation mark, finished or not, so a missing full stop says nothing,
//! and it often leaves « euh » out, so the word before it decides
//! (`docs/research/stt-bench.md`). A word cut in its middle (« com ») looks
//! like any other: the core joins what follows it to the request.

use jarvis_protocol::Lang;
use jarvis_protocol::spoken_name::is_spoken_name;

/// French words that end no request, or hardly ever. A word that often ends
/// one stays out: « baisse le son », « c'est quand », « tu viens avec ».
/// « le », « la » and « les » stay in although « ouvre-le » is a request,
/// because the recognizer writes « ouvre le » with the hyphen too. An
/// elision (« l' », « qu' ») is not listed: any word it cuts is open.
const FRENCH: &[&str] = &[
    // Hesitations; Nemotron also writes « euh » as « E ».
    "euh", "heu", "e", "hum", "hm", "hmm", "ben", "bah", "donc", // Conjunctions.
    "et", "ou", "mais", "que", "parce", "si", // Articles and determiners.
    "le", "la", "les", "un", "une", "d'un", "d'une", "qu'un", "qu'une", "des", "du", "au", "aux",
    "ce", "cet", "cette", "ces", "mon", "ma", "mes", "ta", "tes", "sa", "ses", "notre",
    "votre", // Prepositions.
    "de", "à", "jusqu'à", "pour", "dans", "sur", "par", "en", "chez", "vers",
];

/// English words that end no request, or hardly ever: « turn it on »,
/// « what is it for », « where is it from » and « what is it made of » are
/// finished.
const ENGLISH: &[&str] = &[
    // Hesitations.
    "uh", "um", "er", "hm", "hmm", // Conjunctions.
    "and", "or", "but", "because", "if", // Articles and determiners.
    "the", "a", "an", "my", "your", "our", "their", // Prepositions.
    "to",
];

/// Whether `text`, in `lang`, stops in the middle of a sentence.
pub(super) fn is_unfinished(text: &str, lang: Lang) -> bool {
    // An apostrophe stays in its word: « parle-m'en » ends on « m'en », not
    // on « en ».
    let Some(last) = text
        .split(|c: char| !c.is_alphanumeric() && !is_apostrophe(c))
        .rfind(|word| word.contains(char::is_alphanumeric))
    else {
        return false;
    };
    let open = match lang {
        Lang::Fr if last.ends_with(is_apostrophe) => return true,
        Lang::Fr => FRENCH,
        Lang::En => ENGLISH,
    };
    let last = last
        .chars()
        .map(|c| if is_apostrophe(c) { '\'' } else { c })
        .flat_map(char::to_lowercase);
    open.iter().any(|word| last.clone().eq(word.chars()))
}

/// The words that answer a card: « oui », « vas-y », « allez-y », « je
/// confirme », « non ».
const FRENCH_ANSWERS: &[&str] = &["oui", "ouais", "vas", "allez", "confirme", "non"];

/// What may stand among them, and answers nothing alone: « oui, bien sûr ».
const FRENCH_BESIDE: &[&str] = &["y", "je", "bien", "sûr"];

/// Whether `text`, in `lang`, is a « oui » or a « non » with one verb and its
/// pronoun: « oui, supprime le », « non, annule le ». It answers a
/// confirmation card, and is whole though it ends on a word of the lists
/// (ADR-0157). With no card open, the core joins what follows to it.
pub(super) fn answers_with_a_step(text: &str, lang: Lang) -> bool {
    if lang != Lang::Fr {
        return false;
    }
    let text = text.to_lowercase();
    let mut words = text
        .split(|c: char| !c.is_alphanumeric() && !is_apostrophe(c))
        .filter(|word| !matches!(*word, "" | "euh" | "heu" | "ben" | "bah"))
        .filter(|word| !is_spoken_name(word))
        .peekable();
    let mut answers = false;
    while let Some(word) =
        words.next_if(|word| FRENCH_ANSWERS.contains(word) || FRENCH_BESIDE.contains(word))
    {
        answers |= FRENCH_ANSWERS.contains(&word);
    }
    // « oui, c'est le… » holds no verb of a step.
    let verb = words
        .next()
        .is_some_and(|word| !FRENCH.contains(&word) && !word.contains(is_apostrophe));
    let pronoun = words
        .next()
        .is_some_and(|word| matches!(word, "le" | "la" | "les"));
    answers && verb && pronoun && words.next().is_none()
}

/// The typewriter's apostrophe and the typographic one.
fn is_apostrophe(c: char) -> bool {
    matches!(c, '\'' | '’')
}

#[cfg(test)]
mod tests {
    use super::*;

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
    fn an_answer_with_a_verb_and_its_pronoun_is_whole() {
        for text in [
            "Oui, supprime-le.",
            "Euh, oui, supprime le",
            "Ouais vas-y ferme-les",
            "Vas-y, envoie-la",
            "Oui, euh, supprime-le",
            "Oui, Jarvis, supprime-le",
            "Oui bien sûr, supprime-les",
            "Je confirme, supprime-le",
            "Non, annule-le",
        ] {
            assert!(answers_with_a_step(text, Lang::Fr), "{text}");
        }
        for text in [
            "",
            "Oui",
            "Supprime le",
            "Oui dans le",
            "Oui et le",
            "Oui, c'est le",
            "Je le",
            "Je cherche le",
            "Bien, mets le",
            "Oui, supprime",
            "Oui, supprime le de",
            "Oui, supprime le dossier et le",
        ] {
            assert!(!answers_with_a_step(text, Lang::Fr), "{text}");
        }
        assert!(!answers_with_a_step("Oui supprime le", Lang::En));
    }

    #[test]
    fn the_words_are_those_of_the_language() {
        assert!(!is_unfinished("Vitamine a", Lang::Fr));
        assert!(!is_unfinished("I like jazz et", Lang::En));
    }

    #[test]
    fn the_lists_hold_lower_case_words_once() {
        for words in [FRENCH, ENGLISH] {
            for (at, word) in words.iter().enumerate() {
                assert_eq!(*word, word.to_lowercase());
                assert!(!words[at + 1..].contains(word), "{word} is listed twice");
            }
        }
    }
}
