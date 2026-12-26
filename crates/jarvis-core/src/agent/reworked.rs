//! Requests that hand over a text to correct, translate or rewrite: its words
//! are no order (JAR-553).
//!
//! Asked « corrige cette phrase : je passe a la chanson suivante », the model
//! called `music.next`. Such a call is answered instead of run, and the
//! answer, the user's own sentence in better words, claims nothing: « Je passe
//! à la chanson suivante. » would be replaced by the honest notice.
//!
//! Told by the words alone, from closed lists: every word around the text must
//! be known, so « corrige la cellule B4 : 1250 » stays an order. A request
//! missed is read as before, while one taken by mistake would lose the check
//! on what Jarvis claims.

use jarvis_protocol::{ChatMessage, ToolCall};

use crate::direct_command::words;

/// What the model reads in the result's place.
const NOT_AN_ORDER: &str = "Not run: the user gave these words as a text to work on, not as an \
     order. Answer with the text they asked for.";

/// The tools a text on music makes the model call.
const MUSIC: &str = "music.";

/// The words that may come before the verb, as [`words`] folds them.
const BEFORE: &[&str] = &[
    "jarvis", "bonjour", "salut", "s'il", "te", "vous", "plait", "stp", "svp", "est", "ce", "que",
    "tu", "peux", "pourrais", "pouvez", "pourriez", "me", "m", "ok", "hello", "please", "can",
    "could", "you",
];

/// The verbs that ask for the text back in other words.
const REWORKS: &[&str] = &[
    "traduis",
    "traduire",
    "traduisez",
    "reformule",
    "reformuler",
    "reformulez",
    "reecris",
    "reecrire",
    "reecrivez",
    "translate",
    "rephrase",
    "rewrite",
];

/// Those also said of anything wrong: they need one of [`TEXT`] beside.
const CORRECTS: &[&str] = &[
    "corrige",
    "corriger",
    "corrigez",
    "correct",
    "fix",
    "proofread",
];

/// What a text given is called.
const TEXT: &[&str] = &[
    "phrase",
    "phrases",
    "texte",
    "mot",
    "mots",
    "message",
    "paragraphe",
    "orthographe",
    "l'orthographe",
    "grammaire",
    "faute",
    "fautes",
    "d'orthographe",
    "sentence",
    "sentences",
    "text",
    "word",
    "words",
    "message",
    "paragraph",
    "spelling",
    "grammar",
    "typos",
];

/// The other words around it: articles, politeness and languages.
const AROUND: &[&str] = &[
    "moi",
    "cette",
    "ces",
    "ca",
    "la",
    "le",
    "les",
    "de",
    "du",
    "dans",
    "suivante",
    "suivant",
    "et",
    "en",
    "a",
    "the",
    "this",
    "these",
    "following",
    "in",
    "into",
    "to",
    "and",
    "anglais",
    "francais",
    "espagnol",
    "italien",
    "allemand",
    "portugais",
    "arabe",
    "chinois",
    "japonais",
    "russe",
    "neerlandais",
    "english",
    "french",
    "spanish",
    "italian",
    "german",
    "portuguese",
    "arabic",
    "chinese",
    "japanese",
    "russian",
    "dutch",
];

/// What opens a second order after the text: « traduis : bonjour. Ensuite
/// mets la musique en pause ».
const THEN: &[&str] = &["et", "puis", "ensuite", "apres", "and", "then"];

/// Whether `request` only asks to rework the text it gives, after a colon or
/// between quotation marks. A single word may name a file: « lettre.docx ».
pub(super) fn gives_a_text(request: &str) -> bool {
    let Some(at) = request.find([':', '«', '"', '“']) else {
        return false;
    };
    let (order, given) = request.split_at(at);
    // What follows the closing mark is the order's again: « … » en anglais.
    let (text, after) = match given.chars().next() {
        Some(':') | None => (given, ""),
        Some(_) => given
            .rfind(['»', '"', '”'])
            .map_or((given, ""), |closing| given.split_at(closing)),
    };
    let is_in = |word: &String, list: &[&str]| list.contains(&word.as_str());
    let order = words(order);
    let after = words(after);
    let asked = order
        .iter()
        .find(|word| !is_in(word, BEFORE))
        .is_some_and(|verb| {
            is_in(verb, REWORKS)
                || is_in(verb, CORRECTS) && order.iter().any(|word| is_in(word, TEXT))
        });
    let nothing_more = order.iter().chain(&after).all(|word| {
        [BEFORE, REWORKS, CORRECTS, TEXT, AROUND]
            .iter()
            .any(|list| is_in(word, list))
    });
    let several = text
        .trim_matches(|c: char| !c.is_alphanumeric())
        .contains(char::is_whitespace);
    asked && nothing_more && several && !orders_more(text)
}

/// Whether a later sentence of `text` opens a second order.
fn orders_more(text: &str) -> bool {
    text.split(['.', '!', '?', ';', '\n'])
        .skip(1)
        .any(|sentence| {
            words(sentence)
                .first()
                .is_some_and(|word| THEN.contains(&word.as_str()))
        })
}

/// Splits the `calls` of a request that [gives a text](gives_a_text) into
/// those that may run and the answers to those the text alone asked for.
pub(super) fn split(
    calls: Vec<(String, ToolCall)>,
    request: &str,
) -> (Vec<(String, ToolCall)>, Vec<ChatMessage>) {
    if !gives_a_text(request) {
        return (calls, Vec::new());
    }
    let (of_the_text, run): (Vec<_>, Vec<_>) = calls
        .into_iter()
        .partition(|(_, call)| call.tool.starts_with(MUSIC));
    let answers = of_the_text
        .into_iter()
        .map(|(call_id, _)| ChatMessage::Tool {
            call_id,
            text: NOT_AN_ORDER.to_owned(),
        })
        .collect();
    (run, answers)
}

#[cfg(test)]
mod tests {
    use super::gives_a_text;

    #[test]
    fn a_text_to_correct_translate_or_rewrite_is_given() {
        for request in [
            "corrige cette phrase : je passe a la chanson suivante",
            "Bonjour Jarvis, corrige l'orthographe et la grammaire : je passe a la chanson",
            "Est-ce que tu peux corriger ce texte : mets la musique en pause puis monte le son",
            "Stp Jarvis, peux-tu traduire en anglais : j'arrête la musique ?",
            "S'il te plaît, reformule ce message : la musique reprend",
            "Traduis « mets la chanson suivante » en anglais",
            "Réécris \"je remets la chanson\" stp",
            "Fix this sentence: i skip this song",
            "Translate to French: skip this song",
            "Could you rephrase “stop the music”?",
        ] {
            assert!(gives_a_text(request), "{request}");
        }
    }

    /// Jarvis has something to do: its calls run, and its claims are checked.
    #[test]
    fn an_order_is_no_text() {
        for request in [
            "Mets la chanson suivante",
            "Mets la chanson : Time",
            "Corrige le volume",
            "Corrige cette phrase :",
            "Corrige : la réunion est à 15 h",
            "Corrige mon rappel : 18 h",
            "Corrige la cellule B4 : 1250",
            "Corrige ma mémoire : je m'appelle Paul, pas Pierre",
            "Corrige le texte de ma note : du lait",
            "Corrige les fichiers : enlève les accents",
            "Corrige « Dupond Paul » en « Dupont Paul » dans mon Google Doc",
            "Reformule le paragraphe sélectionné : plus formel",
            "Rewrite the email to Paul: more polite",
            "Traduis D:\\lettre.docx",
            "Traduis « lettre.docx » en anglais",
            "Traduis la page web : https://example.org",
            "Corrige ce texte et mets la musique : bonjour a tous",
            "Traduis « bonjour Paul » en anglais, envoie-le à Paul",
            "Traduis « bonjour Paul » en anglais puis mets la chanson suivante",
            "Traduis : bonjour. Ensuite mets la musique en pause",
            "Mets la musique et traduis : bonjour",
        ] {
            assert!(!gives_a_text(request), "{request}");
        }
    }
}
