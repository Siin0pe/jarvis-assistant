//! [`SentenceSplitter`]: cuts the streamed answer into sentences, so the voice
//! can start on the first one while the model still writes (EF-04, ENF-01).

/// Characters that end a sentence, alone or in a run (`?!`, `...`).
const TERMINATORS: [char; 4] = ['.', '!', '?', '…'];

/// Closing quotes and brackets that belong to the sentence they follow.
const CLOSERS: [char; 7] = ['»', '"', '”', '’', '\'', ')', ']'];

/// Words that a single `.` follows without ending the sentence, lowercase.
/// French and English (EF-03).
const ABBREVIATIONS: &[&str] = &[
    // French
    "m", "mme", "mlle", "mm", "dr", "pr", "st", "ste", "cf", "ex", "env", // English
    "mr", "mrs", "ms", "prof", "sr", "jr", "vs", "e.g", "i.e", "approx",
];

/// Groups the text deltas of an answer into whole sentences.
///
/// A sentence ends at `.`, `!`, `?` or `…` (or a run of them), with its
/// closing quotes, once whitespace follows; or at a line break, so list items
/// are spoken one by one. A `.` inside a number (`3.14`), an address
/// (`jarvis.fr`), after an abbreviation (`M.`, `e.g.`), an initial (`J.`) or a
/// list number at the start of a line (`1.`) does not end a sentence.
///
/// A sentence is released as soon as the character after it arrives: the
/// splitter adds no other wait before the first word (ENF-01). Text without
/// any end mark stays until [`flush`](Self::flush).
///
/// # Example
///
/// ```
/// use jarvis_core::SentenceSplitter;
///
/// let mut splitter = SentenceSplitter::new();
/// assert_eq!(splitter.feed("Bonjour M. Dupont. Il fait 21.5"), ["Bonjour M. Dupont."]);
/// assert_eq!(splitter.feed(" °C aujourd'hui !"), Vec::<String>::new());
/// assert_eq!(splitter.flush().as_deref(), Some("Il fait 21.5 °C aujourd'hui !"));
/// ```
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SentenceSplitter {
    pending: String,
}

impl SentenceSplitter {
    /// An empty splitter, for one answer.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds a delta and returns the sentences it completes, in order, trimmed.
    pub fn feed(&mut self, delta: &str) -> Vec<String> {
        self.pending.push_str(delta);
        let mut sentences = Vec::new();
        while let Some(end) = boundary(&self.pending) {
            let sentence: String = self.pending.drain(..end).collect();
            let sentence = sentence.trim();
            if !sentence.is_empty() {
                sentences.push(sentence.to_owned());
            }
        }
        sentences
    }

    /// Returns what is left at the end of the answer, trimmed, and empties
    /// the splitter; `None` when nothing is left.
    pub fn flush(&mut self) -> Option<String> {
        let rest = std::mem::take(&mut self.pending);
        let rest = rest.trim();
        (!rest.is_empty()).then(|| rest.to_owned())
    }
}

/// Byte offset where the first complete sentence of `text` ends, if any.
fn boundary(text: &str) -> Option<usize> {
    let chars: Vec<(usize, char)> = text.char_indices().collect();
    let char_at = |index: usize| chars.get(index).map(|&(_, c)| c);
    let offset = |index: usize| chars.get(index).map_or(text.len(), |&(at, _)| at);
    let is_space = |c: char| c.is_whitespace() && c != '\n';

    for (index, &(at, c)) in chars.iter().enumerate() {
        if c == '\n' {
            return Some(offset(index + 1));
        }
        if !TERMINATORS.contains(&c) {
            continue;
        }
        let mut end = index + 1;
        while char_at(end).is_some_and(|c| TERMINATORS.contains(&c)) {
            end += 1;
        }
        let single_dot = c == '.' && end == index + 1;
        // Closing quotes, also after a space as French writes « … ».
        loop {
            let mut next = end;
            while char_at(next).is_some_and(is_space) {
                next += 1;
            }
            if char_at(next).is_some_and(|c| CLOSERS.contains(&c)) {
                end = next + 1;
            } else {
                break;
            }
        }
        match char_at(end) {
            // Nothing after yet: the next delta decides.
            None => return None,
            Some(next) if next.is_whitespace() => {
                if single_dot && keeps_going(text, at) {
                    continue;
                }
                let mut after = end;
                while char_at(after).is_some_and(is_space) {
                    after += 1;
                }
                // Only spaces so far: a closing quote may still come.
                char_at(after)?;
                return Some(offset(end));
            }
            // "3.14", "jarvis.fr", "1,5": not an end.
            Some(_) => {}
        }
    }
    None
}

/// Whether the `.` at byte `dot` follows an abbreviation, an initial or a
/// list number at the start of a line, and so does not end the sentence.
fn keeps_going(text: &str, dot: usize) -> bool {
    let before = text.get(..dot).unwrap_or_default();
    let word = before
        .rsplit(|c: char| c.is_whitespace() || matches!(c, '(' | '«' | '"' | '“'))
        .next()
        .unwrap_or_default();
    let mut letters = word.chars();
    let initial = matches!(
        (letters.next(), letters.next()),
        (Some(letter), None) if letter.is_uppercase()
    );
    let line_start = before
        .strip_suffix(word)
        .unwrap_or(before)
        .trim_end_matches(|c: char| c.is_whitespace() && c != '\n');
    let list_number = !word.is_empty()
        && word.chars().all(|c| c.is_ascii_digit())
        && (line_start.is_empty() || line_start.ends_with('\n'));
    initial || list_number || ABBREVIATIONS.contains(&word.to_lowercase().as_str())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// All the sentences of `text`, fed at once.
    fn split(text: &str) -> Vec<String> {
        let mut splitter = SentenceSplitter::new();
        let mut sentences = splitter.feed(text);
        sentences.extend(splitter.flush());
        sentences
    }

    /// Same, fed one character at a time, as a slow stream would.
    fn split_streamed(text: &str) -> Vec<String> {
        let mut splitter = SentenceSplitter::new();
        let mut sentences = Vec::new();
        for c in text.chars() {
            sentences.extend(splitter.feed(&c.to_string()));
        }
        sentences.extend(splitter.flush());
        sentences
    }

    #[test]
    fn splits_french_with_its_spaces() {
        assert_eq!(
            split("Bonjour ! Comment vas-tu ? Très bien. Et toi"),
            ["Bonjour !", "Comment vas-tu ?", "Très bien.", "Et toi"]
        );
    }

    #[test]
    fn splits_english() {
        assert_eq!(
            split("Hi there. How are you? Great!"),
            ["Hi there.", "How are you?", "Great!"]
        );
    }

    #[test]
    fn keeps_numbers_addresses_and_times_whole() {
        assert_eq!(
            split("Il fait 21.5 degrés. Va sur jarvis.fr. Il est 14 h 30."),
            [
                "Il fait 21.5 degrés.",
                "Va sur jarvis.fr.",
                "Il est 14 h 30."
            ]
        );
    }

    #[test]
    fn keeps_abbreviations_and_initials() {
        assert_eq!(
            split(
                "M. Dupont et Mme Durand arrivent. J. K. Rowling écrit. Par ex. ceci, e.g. that."
            ),
            [
                "M. Dupont et Mme Durand arrivent.",
                "J. K. Rowling écrit.",
                "Par ex. ceci, e.g. that."
            ]
        );
    }

    #[test]
    fn keeps_runs_of_marks_together() {
        assert_eq!(
            split("Attends... Bon ! Quoi ?! Oui… Non."),
            ["Attends...", "Bon !", "Quoi ?!", "Oui…", "Non."]
        );
    }

    #[test]
    fn keeps_closing_quotes_with_their_sentence() {
        assert_eq!(
            split("Il a dit : « Bonjour. » Puis il est parti. He said \"Hi.\" Then left."),
            [
                "Il a dit : « Bonjour. »",
                "Puis il est parti.",
                "He said \"Hi.\"",
                "Then left."
            ]
        );
    }

    #[test]
    fn says_list_items_one_by_one() {
        assert_eq!(
            split("Voici :\n- le budget\n- le planning\n1. Ouvrir le fichier\n2. Le relire"),
            [
                "Voici :",
                "- le budget",
                "- le planning",
                "1. Ouvrir le fichier",
                "2. Le relire"
            ]
        );
        // An indented list number still starts its line; a number in the
        // middle of a line ends its sentence.
        assert_eq!(
            split("Étapes :\n  2. Ouvrir le fichier. Il en reste 3. Voilà."),
            [
                "Étapes :",
                "2. Ouvrir le fichier.",
                "Il en reste 3.",
                "Voilà."
            ]
        );
    }

    #[test]
    fn only_a_single_dot_follows_an_initial() {
        assert_eq!(
            split("Passe au plan B! Ensuite on verra."),
            ["Passe au plan B!", "Ensuite on verra."]
        );
    }

    #[test]
    fn a_slow_stream_gives_the_same_sentences() {
        for text in [
            "Bonjour ! Il fait 21.5 degrés. M. Dupont arrive…",
            "Il a dit : « Bonjour. » Puis il est parti. Va sur jarvis.fr.",
            "Voici :\n1. Ouvrir\n2. Lire. Fin ?! Oui",
        ] {
            assert_eq!(split_streamed(text), split(text), "{text}");
        }
    }

    #[test]
    fn releases_a_sentence_as_soon_as_the_next_character_arrives() {
        let mut splitter = SentenceSplitter::new();
        assert_eq!(splitter.feed("Bonjour."), Vec::<String>::new());
        assert_eq!(splitter.feed(" "), Vec::<String>::new());
        assert_eq!(splitter.feed("C"), ["Bonjour."]);
    }

    #[test]
    fn waits_when_a_dot_may_be_a_decimal_point() {
        let mut splitter = SentenceSplitter::new();
        assert_eq!(splitter.feed("Il fait 21."), Vec::<String>::new());
        assert_eq!(splitter.feed("5 degrés. "), Vec::<String>::new());
        assert_eq!(splitter.feed("Ok"), ["Il fait 21.5 degrés."]);
    }

    #[test]
    fn flush_returns_the_rest_once() {
        let mut splitter = SentenceSplitter::new();
        assert_eq!(
            splitter.feed("  une phrase sans point  "),
            Vec::<String>::new()
        );
        assert_eq!(splitter.flush().as_deref(), Some("une phrase sans point"));
        assert_eq!(splitter.flush(), None);
        assert_eq!(splitter.feed("   \n  "), Vec::<String>::new());
        assert_eq!(splitter.flush(), None);
    }
}
