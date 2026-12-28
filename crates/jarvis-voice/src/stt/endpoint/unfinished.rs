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
/// « le », « la » and « les » stay in although « ouvre-le » is a request:
/// [`is_whole_order`] tells it. An elision (« l' », « qu' ») is not listed: any word it cuts is open.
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

/// The words that end as an order's verb does (« ouvre », « éteins »,
/// « fermez ») and are none, beside those of [`FRENCH`]: « je le… », « tous
/// les… ».
const FRENCH_NO_ORDER: &[&str] = &[
    "je",
    "elle",
    "nous",
    "vous",
    "ils",
    "elles",
    "tous",
    "toute",
    "toutes",
    "entre",
    "sous",
    "sans",
    "après",
    "pas",
    "plus",
    "comme",
    "alors",
    "puis",
    "depuis",
    "ensuite",
    "même",
    "encore",
    "derrière",
    "contre",
];

/// Whether `text`, in `lang`, is an order of one verb and its pronoun
/// (« ouvre-le », « éteins les »), alone or after an answer to a card
/// (« oui, supprime le »): it is whole though it ends on a word of the lists.
/// « Ouvre la… porte », cut here, is joined again by the core.
pub(super) fn is_whole_order(text: &str, lang: Lang) -> bool {
    if lang != Lang::Fr {
        return false;
    }
    let text = text.to_lowercase();
    let words: Vec<&str> = text
        .split(|c: char| !c.is_alphanumeric() && !is_apostrophe(c))
        .filter(|word| !matches!(*word, "" | "euh" | "heu" | "ben" | "bah"))
        .filter(|word| !is_spoken_name(word))
        .collect();
    let mut order = words.as_slice();
    while let ["je", "confirme", rest @ ..]
    | [
        "oui" | "ouais" | "ok" | "okay" | "d'accord" | "d’accord" | "non" | "confirme" | "bon"
        | "vas" | "allez" | "y" | "bien" | "sûr",
        rest @ ..,
    ] = order
    {
        order = rest;
    }
    let [verb, "le" | "la" | "les"] = order else {
        return false;
    };
    // « J'aime les… » opens on an elision, no order does.
    verb.ends_with(['e', 's', 'z'])
        && !verb.contains(is_apostrophe)
        && !FRENCH.contains(verb)
        && !FRENCH_NO_ORDER.contains(verb)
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
