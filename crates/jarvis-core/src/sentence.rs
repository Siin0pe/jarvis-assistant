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

    /// Bytes fed and not yet released in a sentence: the fed text's last
    /// sentence ends this many bytes before its end.
    pub(crate) fn pending_len(&self) -> usize {
        self.pending.len()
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
/// nothing.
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
mod tests;
