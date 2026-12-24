//! « Je ne vois pas d'écran »: an answer that says it does not see the
//! screen, when a tool looks at it. « Je ne vois pas d'image attachée »: one
//! that says no image or file came, when the request holds it or a tool opens
//! it (ADR-0126).

use super::words::{starts_a_word, subordinate};

/// How an answer says it does not see something.
const NOT_SEEN: &[&str] = &["je ne vois ", "i don't see ", "i do not see "];

/// The words that make it the screen: « je ne vois pas de problème » refuses
/// nothing.
const ON_SCREEN: &[&str] = &["écran", "affiché", "screen"];

/// What follows at once when it is the file sent: « je ne vois pas de chat sur
/// l'image » describes the image.
const NOT_ATTACHED: &[&str] = &[
    "pas d'image",
    "aucune image",
    "pas de photo",
    "aucune photo",
    "pas de pièce jointe",
    "aucune pièce jointe",
    "pas de fichier",
    "aucun fichier",
    "pas l'image",
    "pas la pièce jointe",
    "any image",
    "an image",
    "the image",
    "any attachment",
    "an attachment",
    "the attachment",
];

/// Whether `sentence`, normalized, says the screen is not seen: « Je ne vois
/// rien à l'écran », « Je ne vois pas ce qui est affiché »; or that no file came: « Je ne vois pas
/// d'image attachée ».
pub(super) fn claimed(sentence: &str) -> bool {
    NOT_SEEN.iter().any(|lead| {
        sentence.match_indices(lead).any(|(at, _)| {
            starts_a_word(sentence, at) && !subordinate(&sentence[..at]) && {
                let unseen = &sentence[at + lead.len()..];
                ON_SCREEN.iter().any(|word| unseen.contains(word))
                    || NOT_ATTACHED.iter().any(|words| unseen.starts_with(words))
            }
        })
    })
}

/// Whether `text`, normalized, the start of an answer, may still say so.
pub(super) fn could_begin(text: &str) -> bool {
    NOT_SEEN
        .iter()
        .any(|lead| lead.starts_with(text) || text.starts_with(lead))
}
