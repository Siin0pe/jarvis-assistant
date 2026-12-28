//! French words that end no request, or hardly ever, and the order they
//! leave whole.

use jarvis_protocol::spoken_name::is_spoken_name;

use super::word::{is_apostrophe, is_one_of};

/// French words that end no request, or hardly ever. A word that often ends
/// one stays out: « baisse le son », « c'est quand », « tu viens avec ».
/// « le », « la » and « les » stay in although « ouvre-le » is a request:
/// [`is_whole_order`] tells it. An elision (« l' », « qu' ») is not listed: any word it cuts is open.
pub(super) const FRENCH: &[&str] = &[
    // Hesitations; Nemotron also writes « euh » as « E ».
    "euh", "heu", "e", "hum", "hm", "hmm", "ben", "bah", "donc", // Conjunctions.
    "et", "ou", "mais", "que", "parce", "si", // Articles and determiners.
    "le", "la", "les", "un", "une", "d'un", "d'une", "qu'un", "qu'une", "des", "du", "au", "aux",
    "ce", "cet", "cette", "ces", "mon", "ma", "mes", "ta", "tes", "sa", "ses", "notre",
    "votre", // Prepositions.
    "de", "à", "jusqu'à", "pour", "dans", "sur", "par", "en", "chez", "vers",
];

/// The words that end as an order's verb does (« ouvre », « éteins »,
/// « fermez ») and are none, beside those of [`FRENCH`]: « je le… », « tous
/// les… ».
pub(super) const NO_ORDER: &[&str] = &[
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

/// Whether `last` ends an unfinished French sentence.
pub(super) fn is_unfinished(last: &str) -> bool {
    last.ends_with(is_apostrophe) || is_one_of(FRENCH, last)
}

/// Whether French `text` is an order of one verb and its pronoun
/// (« ouvre-le », « éteins les »), alone or after an answer to a card
/// (« oui, supprime le »): it is whole though it ends on a word of the lists.
/// « Ouvre la… porte », cut here, is joined again by the core.
pub(super) fn is_whole_order(text: &str) -> bool {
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
        && !NO_ORDER.contains(verb)
}
