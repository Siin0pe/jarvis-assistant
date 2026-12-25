//! What a person would not read aloud in a sentence: a web address written
//! out, a technical id, a pictogram. The HUD still shows them.

use linkify::{LinkFinder, LinkKind};
use uuid::Uuid;

/// The longest number a person dictates is a phone number, 15 digits at
/// most (ITU-T E.164, §6): a longer run of letters and digits is an id.
const LONGEST_NUMBER: usize = 15;

/// The digits that make a long run an id and not a long word.
const ID_DIGITS: usize = 6;

/// The marks a voice reads or pauses on, beside letters, digits and ASCII.
const MARKS: &str = "’‘“”«»‹›–—…€£¥°×÷±²³§%‰";

/// `text` without what a person would not read. `None` when it only gave an
/// id (« L'identifiant est … »): cut of it, the sentence says nothing.
pub(super) fn readable(text: &str) -> Option<String> {
    let mut kept = String::with_capacity(text.len());
    let mut ends_on_id = false;
    // Only a whole address, with its `https://`: « jarvis.fr » is said.
    for span in LinkFinder::new().spans(text) {
        if span.kind() == Some(&LinkKind::Url) {
            ends_on_id = false;
            continue;
        }
        for word in span.as_str().split_inclusive(char::is_whitespace) {
            if is_id(word) {
                ends_on_id = true;
                continue;
            }
            if word.chars().any(char::is_alphanumeric) {
                ends_on_id = false;
            }
            kept.extend(word.chars().map(|c| if is_said(c) { c } else { ' ' }));
        }
    }
    (!ends_on_id).then_some(kept)
}

/// Whether `word`, its punctuation aside, is a technical id.
fn is_id(word: &str) -> bool {
    let word = word.trim_matches(|c: char| !c.is_alphanumeric());
    let run = word.chars().count() > LONGEST_NUMBER
        && word.chars().all(|c| c.is_ascii_alphanumeric())
        && word.chars().filter(char::is_ascii_digit).count() >= ID_DIGITS;
    run || Uuid::try_parse(word).is_ok()
}

/// Whether the voice can say `c`, or pauses on it.
fn is_said(c: char) -> bool {
    c.is_alphanumeric()
        || c.is_whitespace()
        || c.is_ascii()
        || MARKS.contains(c)
        || is_accent(c)
}

/// Whether `c` is an accent written after its letter.
pub(super) fn is_accent(c: char) -> bool {
    ('\u{300}'..='\u{36f}').contains(&c)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `text` as said, its spaces tidied as the filter does.
    fn said(text: &str) -> Option<String> {
        readable(text).map(|text| text.split_whitespace().collect::<Vec<_>>().join(" "))
    }

    #[test]
    fn a_web_address_written_out_is_not_read() {
        assert_eq!(
            said(
                "Tu peux le voir ici : https://mail.google.com/mail/?authuser=me@example.com#drafts/19b4 et l'envoyer."
            )
            .as_deref(),
            Some("Tu peux le voir ici : et l'envoyer.")
        );
    }

    #[test]
    fn a_short_address_and_a_mail_address_are_read() {
        for text in [
            "Ouvre jarvis.fr ou rapport.docx.",
            "J'écris à paul@example.com.",
        ] {
            assert_eq!(said(text).as_deref(), Some(text));
        }
    }

    #[test]
    fn a_technical_id_is_not_read() {
        assert_eq!(
            said("Le brouillon r382028250040053540 est prêt.").as_deref(),
            Some("Le brouillon est prêt.")
        );
        assert_eq!(
            said("Le rappel (0190a5d2-ac96-774b-bcce-b302099a8057) est posé.").as_deref(),
            Some("Le rappel est posé.")
        );
    }

    #[test]
    fn a_sentence_that_only_gives_an_id_is_not_said() {
        assert_eq!(said("L'ID du brouillon est r382028250040053540."), None);
    }

    #[test]
    fn numbers_people_say_are_read() {
        for text in [
            "Appelle le 0612345678 ou le +33612345678.",
            "Le 22/12/2026 à 14:00, 1 250,50 € et 20 °C.",
            "Ouvre rapport-2026-12-22-final.docx.",
            "C'est anticonstitutionnellement long.",
        ] {
            assert_eq!(said(text).as_deref(), Some(text));
        }
    }

    #[test]
    fn pictograms_are_not_read() {
        assert_eq!(
            said("✅ C'est fait → regarde • l'écran 🎉").as_deref(),
            Some("C'est fait regarde l'écran")
        );
    }

    #[test]
    fn an_accent_after_its_letter_stays() {
        assert_eq!(said("pre\u{302}t").as_deref(), Some("pre\u{302}t"));
    }
}
