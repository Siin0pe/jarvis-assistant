//! What an answer may not say after Jarvis told the user that an attached image
//! is not seen, and why (`ending::say_unseen`, ADR-0126).
//!
//! Asked in its instructions not to repeat it, the 4B model still added
//! « Je n'ai pas accès aux fichiers » nearly every time, which is false: the
//! user only has to turn the function on. Other words for the instruction made
//! it promise to look later, or call tools nobody asked for. So the answer goes
//! out without these sentences.

use super::super::claims::{Told, only_denies};
use crate::sentence::keeps_going;

/// Takes out of an answer, as it streams, what Jarvis already said.
#[derive(Debug, Default)]
pub(super) struct Sight {
    /// `None` when Jarvis said nothing: the answer goes out as it comes.
    told: Option<Told>,
    /// The sentence still arriving.
    pending: String,
    /// Whether something of the answer went out.
    said: bool,
    /// Whether what went out last ends its line.
    line_ended: bool,
    /// Whether what follows is written for someone else: « Bonjour Paul, » or
    /// « Voici la traduction : » ended a line, or a quote was left open. There,
    /// « je » is not Jarvis.
    drafting: bool,
}

impl Sight {
    pub(super) fn new(told: Option<Told>) -> Self {
        Self {
            told,
            ..Self::default()
        }
    }

    /// For an answer that goes on from words already said: the line break it
    /// starts with stays.
    pub(super) fn going_on(told: Option<Told>) -> Self {
        Self {
            said: true,
            ..Self::new(told)
        }
    }

    /// Takes the next piece of the answer, and returns what may go out now.
    pub(super) fn feed(&mut self, delta: String) -> String {
        let Some(told) = self.told else {
            return delta;
        };
        self.pending.push_str(&delta);
        let mut out = String::new();
        while let Some(end) = sentence_end(&self.pending) {
            let sentence: String = self.pending.drain(..end).collect();
            self.keep(&sentence, told, &mut out);
        }
        out
    }

    /// Ends the answer: its last sentence.
    pub(super) fn finish(&mut self) -> String {
        let mut out = String::new();
        if let Some(told) = self.told {
            let sentence = std::mem::take(&mut self.pending);
            self.keep(&sentence, told, &mut out);
        }
        out
    }

    /// Adds `sentence` to `out`, unless Jarvis already said it.
    fn keep(&mut self, sentence: &str, told: Told, out: &mut String) {
        if !self.drafting && only_denies(sentence, told) {
            // Its size only: the text is the user's conversation.
            tracing::debug!(
                bytes = sentence.len(),
                "a denial Jarvis already told is not said"
            );
            // The line said before it ends there too, or a list right after
            // would go on with that line.
            if self.said && !self.line_ended && sentence.ends_with('\n') {
                out.push('\n');
                self.line_ended = true;
            }
            return;
        }
        // The line break before it went with what was taken out.
        let kept = if self.said {
            sentence
        } else {
            sentence.trim_start()
        };
        self.said |= !kept.is_empty();
        if !kept.is_empty() {
            self.line_ended = kept.ends_with('\n');
            let announces = kept
                .trim_end_matches(|last: char| last.is_whitespace() || last == '*')
                .ends_with([',', ':']);
            self.drafting |= (self.line_ended && announces) || leaves_a_quote_open(kept);
        }
        out.push_str(kept);
    }
}

/// Whether a quote that starts in `sentence` goes on after it.
fn leaves_a_quote_open(sentence: &str) -> bool {
    let count = |mark: char| sentence.matches(mark).count();
    count('«') > count('»') || count('“') > count('”') || !count('"').is_multiple_of(2)
}

/// Where the first sentence of `text` ends, the white space after it included;
/// `None` while it may still go on. As for the voice, « M. » and the number
/// of a list end none.
fn sentence_end(text: &str) -> Option<usize> {
    let mut closed = false;
    for (at, letter) in text.char_indices() {
        if letter == '\n' {
            return Some(at + 1);
        }
        if letter.is_whitespace() && closed {
            return Some(at + letter.len_utf8());
        }
        // « **144.** » and « "Salut." » end after their mark.
        closed = (letter == '.' && !keeps_going(text, at))
            || matches!(letter, '!' | '?' | '…')
            || (closed && matches!(letter, '*' | '_' | '"' | '”' | '»' | ')'));
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What goes out of `answer`, received letter by letter.
    fn said(answer: &str, told: Option<Told>) -> String {
        let mut sight = Sight::new(told);
        let mut out: String = answer
            .chars()
            .map(|letter| sight.feed(letter.to_string()))
            .collect();
        out.push_str(&sight.finish());
        out
    }

    #[test]
    fn an_answer_goes_out_without_what_jarvis_already_said() {
        let answer = "Je ne peux pas voir les images que tu as attachées.\n\n12 fois 12 font \
                      144. Le nombre pi vaut 3.14 environ";
        assert_eq!(
            said(answer, Some(Told::Files)),
            "12 fois 12 font 144. Le nombre pi vaut 3.14 environ"
        );
        assert_eq!(said(answer, None), answer);
        assert_eq!(
            said("**144.** Je ne peux pas voir l'image.", Some(Told::Files)),
            "**144.** "
        );
        assert_eq!(
            said("Je n'ai pas accès à tes fichiers.", Some(Told::Files)),
            ""
        );
        // A numbered answer, a name and a draft stay whole, and a list stays one.
        for whole in [
            "Bonjour Paul,\nJe n'arrive pas à ouvrir la pièce jointe.\nMerci",
            "Un message : « Bonjour. Je n'arrive pas à ouvrir la pièce jointe. Merci. »",
            "It says: \"Hello. I can't open the attached file. Thanks.\"",
            "**Voici la traduction :**\n\nI can't open the attached file.",
            "1. Je ne peux pas voir l'image.\n2. 12 fois 12 font 144.",
            "Je ne peux pas voir la photo de M. Dupont, mais 12 fois 12 font 144.",
        ] {
            assert_eq!(said(whole, Some(Told::Files)), whole);
        }
        assert_eq!(
            said(
                "Voici. Je ne peux pas voir l'image.\n- un\n- deux",
                Some(Told::Files)
            ),
            "Voici. \n- un\n- deux"
        );
    }

    #[test]
    fn an_answer_that_goes_on_from_words_already_said_keeps_its_own_line() {
        let mut sight = Sight::going_on(Some(Told::Files));
        let mut out = sight.feed(
            "
Je ne peux pas voir l'image. "
                .to_owned(),
        );
        out.push_str(&sight.feed("Voici une blague.".to_owned()));
        out.push_str(&sight.finish());
        assert_eq!(
            out,
            "
Voici une blague."
        );
    }

    #[test]
    fn a_sentence_that_stays_goes_out_as_soon_as_it_ends() {
        let mut sight = Sight::new(Some(Told::Files));
        assert_eq!(sight.feed("C'est fait. Je ne ".to_owned()), "C'est fait. ");
        assert_eq!(sight.feed("peux pas voir l'image. ".to_owned()), "");
        assert_eq!(sight.finish(), "");
    }
}
