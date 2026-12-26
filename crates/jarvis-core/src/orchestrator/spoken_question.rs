//! What the voice says of a confirmation card's question, and whether it says
//! all of it: a spoken « oui » answers only a question said whole (ADR-0156).

use jarvis_protocol::Lang;

use super::speech::SpeechFilter;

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
    let on_screen = match lang {
        Lang::Fr => "Une partie n'est pas lue : réponds à l'écran.",
        Lang::En => "Part of it isn't read out: answer on screen.",
    };
    match filtered(announcement) {
        Some(said) if same_but_spaces(announcement, &said) => said,
        Some(said) => format!("{said} {on_screen}"),
        None => on_screen.to_owned(),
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
    use super::*;

    #[test]
    fn a_question_said_whole_is_asked_as_written() {
        for (lang, asked) in [
            (Lang::Fr, "Je vais supprimer a.txt, d'accord ?"),
            (
                Lang::En,
                "I will write “1 250 €” to mon_fichier.txt, all right?",
            ),
            // The mark `jarvis.system` puts where it cuts a window's title.
            (Lang::Fr, "Je vais fermer « Reader: abc[…] », d'accord ?"),
        ] {
            assert!(said_whole(asked), "{asked}");
            assert_eq!(question(asked, lang), asked);
        }
    }

    #[test]
    fn a_question_cut_of_a_part_says_so() {
        assert_eq!(
            question("Je vais écrire « <b>x</b> », d'accord ?", Lang::Fr),
            "Je vais écrire « x », d'accord ? Une partie n'est pas lue : réponds à l'écran."
        );
        assert_eq!(
            question(
                "I will open [x](https://example.com/a), all right?",
                Lang::En
            ),
            "I will open x, all right? Part of it isn't read out: answer on screen."
        );
    }

    #[test]
    fn a_question_the_voice_would_not_say_is_only_the_added_sentence() {
        assert!(!said_whole("Je vais appeler ui.show, d'accord ?"));
        assert_eq!(
            question("Je vais appeler ui.show, d'accord ?", Lang::Fr),
            "Une partie n'est pas lue : réponds à l'écran."
        );
    }

    #[test]
    fn the_added_sentence_is_said_whole() {
        for lang in [Lang::Fr, Lang::En] {
            // Nothing of a tool's name is said: the sentence comes alone.
            let added = question("ui.show", lang);
            assert!(said_whole(&added), "{added}");
        }
    }

    #[test]
    fn a_lost_or_changed_character_is_not_said_whole() {
        for announcement in [
            "Je vais supprimer *.txt, d'accord ?",
            r"Je vais écrire « a\.b », d'accord ?",
            "Je vais écrire « 🎉 », d'accord ?",
            "Je vais écrire « &amp; », d'accord ?",
            "Je vais supprimer __init__.py, d'accord ?",
            "",
        ] {
            assert!(!said_whole(announcement), "{announcement}");
        }
    }
}
