//! What the voice says of a confirmation card's question, and whether it says
//! all of it: a spoken « oui » answers only a question said whole (ADR-0251).

use jarvis_protocol::Lang;

use super::speech::SpeechFilter;
use crate::messages;

/// Whether the voice says every character of `announcement`, spaces aside:
/// false when the filter removes or changes any of it (HTML, an image, an
/// address, a link's target, an id, a mark), or says nothing of it.
pub(crate) fn said_whole(announcement: &str) -> bool {
    filtered(announcement).is_some_and(|said| same_but_spaces(announcement, &said))
}

/// What the voice says to ask `announcement`, in `lang`: the announcement as
/// the filter leaves it, then, unless that is all of it, that the answer is
/// given on screen; that sentence alone when nothing of it is left.
pub(super) fn question(announcement: &str, lang: Lang) -> String {
    let on_screen = messages::part_not_read(lang);
    match filtered(announcement) {
        Some(said) if same_but_spaces(announcement, &said) => said,
        Some(said) => format!("{said} {on_screen}"),
        None => on_screen,
    }
}

/// `announcement` through a filter of its own, which no code block left open
/// in the answer can mute.
fn filtered(announcement: &str) -> Option<String> {
    SpeechFilter::default().speakable(announcement)
}

/// Whether `said` holds the characters of `written`, in the same order, none
/// more and none less, spaces aside.
fn same_but_spaces(written: &str, said: &str) -> bool {
    let visible = |c: &char| !c.is_whitespace();
    written
        .chars()
        .filter(visible)
        .eq(said.chars().filter(visible))
}

#[cfg(test)]
mod tests {
    use super::{Lang, question, said_whole};

    #[test]
    fn a_question_said_whole_is_asked_as_written() {
        for (lang, asked) in [
            (Lang::Fr, "Je vais supprimer a.txt, je le fais ?"),
            (
                Lang::En,
                "I will write “1 250 €” to mon_fichier.txt, shall I?",
            ),
            // The mark `jarvis.system` puts where it cuts a window's title.
            (Lang::Fr, "Je vais fermer « Reader: abc[…] », je le fais ?"),
            // A name, an id and a written address are read as they are.
            (
                Lang::Fr,
                "Je vais ouvrir https://jarvis.fr/r382028250040053540 avec ui.show, je le fais ?",
            ),
        ] {
            assert!(said_whole(asked), "{asked}");
            assert_eq!(question(asked, lang), asked);
        }
    }

    #[test]
    fn a_question_cut_of_a_part_says_so() {
        assert_eq!(
            question("Je vais écrire « <b>x</b> », je le fais ?", Lang::Fr),
            "Je vais écrire « x », je le fais ? Une partie n'est pas lue : réponds à l'écran."
        );
        assert_eq!(
            question("I will open [x](https://example.com/a), shall I?", Lang::En),
            "I will open x, shall I? Part of it isn't read out: answer on screen."
        );
    }

    #[test]
    fn a_question_the_voice_would_not_say_is_only_the_added_sentence() {
        assert!(!said_whole("🎉"));
        assert_eq!(
            question("🎉", Lang::Fr),
            "Une partie n'est pas lue : réponds à l'écran."
        );
    }

    #[test]
    fn the_added_sentence_is_said_whole() {
        for lang in [Lang::Fr, Lang::En] {
            // Nothing of a pictogram is said: the sentence comes alone.
            let added = question("🎉", lang);
            assert!(said_whole(&added), "{added}");
        }
    }

    #[test]
    fn a_lost_or_changed_character_is_not_said_whole() {
        for announcement in [
            "Je vais supprimer *.txt, je le fais ?",
            r"Je vais écrire « a\.b », je le fais ?",
            "Je vais écrire « 🎉 », je le fais ?",
            "Je vais écrire « &amp; », je le fais ?",
            "Je vais supprimer __init__.py, je le fais ?",
            "",
        ] {
            assert!(!said_whole(announcement), "{announcement}");
        }
    }
}
