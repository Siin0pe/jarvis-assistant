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
            let sentence = self.pending[..end].trim();
            if !sentence.is_empty() {
                sentences.push(sentence.to_owned());
            }
            self.pending.drain(..end);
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
///
/// Scans `text` in place: it runs once per text delta, so it collects
/// nothing (`JAR-293`).
fn boundary(text: &str) -> Option<usize> {
    let is_space = |c: char| c.is_whitespace() && c != '\n';

    for (at, c) in text.char_indices() {
        if c == '\n' {
            return Some(at + c.len_utf8());
        }
        if !TERMINATORS.contains(&c) {
            continue;
        }
        let mut end = at + c.len_utf8();
        while let Some(next) = text[end..].chars().next() {
            if !TERMINATORS.contains(&next) {
                break;
            }
            end += next.len_utf8();
        }
        let single_dot = c == '.' && end == at + c.len_utf8();
        // Closing quotes, also after a space as French writes « … ».
        loop {
            let mut next = end;
            while let Some(ch) = text[next..].chars().next() {
                if !is_space(ch) {
                    break;
                }
                next += ch.len_utf8();
            }
            match text[next..].chars().next() {
                Some(closer) if CLOSERS.contains(&closer) => end = next + closer.len_utf8(),
                _ => break,
            }
        }
        // Nothing after yet: the next delta decides.
        let next = text[end..].chars().next()?;
        if next.is_whitespace() {
            if single_dot && keeps_going(text, at) {
                continue;
            }
            let mut after = end;
            while let Some(ch) = text[after..].chars().next() {
                if !is_space(ch) {
                    break;
                }
                after += ch.len_utf8();
            }
            // Only spaces so far: a closing quote may still come.
            text[after..].chars().next()?;
            return Some(end);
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
    use proptest::prelude::*;
    use proptest::sample::select;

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

    /// The sentences of `text` fed in pieces cut at `cuts`, character
    /// offsets taken modulo the length, as the model's deltas would.
    fn split_in_pieces(text: &str, cuts: &[usize]) -> Vec<String> {
        let chars: Vec<char> = text.chars().collect();
        let mut offsets: Vec<usize> = cuts.iter().map(|cut| cut % (chars.len() + 1)).collect();
        offsets.extend([0, chars.len()]);
        offsets.sort_unstable();
        offsets.dedup();
        let mut splitter = SentenceSplitter::new();
        let mut sentences = Vec::new();
        for range in offsets.windows(2) {
            let piece: String = chars[range[0]..range[1]].iter().collect();
            sentences.extend(splitter.feed(&piece));
        }
        sentences.extend(splitter.flush());
        sentences
    }

    /// Text made of what the splitter looks at: abbreviations, initials,
    /// numbers, addresses, runs of marks, quotes and every kind of space.
    fn tricky_text() -> impl Strategy<Value = String> {
        let token = select(vec![
            "Bonjour", "été", "M", "Mme", "e.g", "i.e", "J", "K", "jarvis", "fr", "21", "1", "5",
            ".", ".", ".", "!", "?", "…", "...", "?!", ",", "«", "»", "\"", "“", "”", "’", "'",
            "(", ")", "[", "]", "-", " ", " ", " ", "  ", "\n", "\u{a0}", "\t", "\r\n",
        ]);
        prop::collection::vec(token, 0..40).prop_map(|tokens| tokens.concat())
    }

    fn any_text() -> impl Strategy<Value = String> {
        prop_oneof![tricky_text(), any::<String>()]
    }

    fn without_spaces(text: &str) -> String {
        text.chars().filter(|c| !c.is_whitespace()).collect()
    }

    proptest! {
        #[test]
        fn any_cut_gives_the_same_sentences(
            text in any_text(),
            cuts in prop::collection::vec(any::<usize>(), 0..12),
        ) {
            prop_assert_eq!(split_in_pieces(&text, &cuts), split(&text));
        }

        #[test]
        fn a_character_at_a_time_gives_the_same_sentences(text in tricky_text()) {
            prop_assert_eq!(split_streamed(&text), split(&text));
        }

        #[test]
        fn sentences_keep_every_character_and_are_trimmed(text in any_text()) {
            let sentences = split(&text);
            prop_assert_eq!(without_spaces(&sentences.concat()), without_spaces(&text));
            for sentence in &sentences {
                prop_assert!(!sentence.is_empty());
                prop_assert_eq!(sentence.trim(), sentence.as_str());
            }
        }
    }
}
