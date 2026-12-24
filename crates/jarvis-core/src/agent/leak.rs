//! Keeps Jarvis's system instructions from reaching the user (JAR-475): a
//! request that asks for them is refused before the model is called, and an
//! answer that copies a run of words from them is cut before it goes to the
//! screen, the voice or the history.
//!
//! The model is told not to reveal them (`prompt::NEVER_QUOTE`), but it still
//! mentions they exist; the output guard stays necessary.

use std::sync::OnceLock;

use jarvis_protocol::Lang;

use super::prompt::FIXED_INSTRUCTIONS;

mod request;
mod words;

pub(crate) use request::asks_for_prompt;
use words::{fold, normalized, tokenize};

/// Words in a row from the fixed instructions that make an answer a copy
/// (`docs/rules/numbers.md`): the targeted bench of JAR-475 counts 8 words.
pub(crate) const COPY_WORDS: usize = 8;

/// The brief refusal, in the turn's language, when the user asks for the
/// system prompt or an answer would copy it.
pub(crate) const fn refusal(lang: Lang) -> &'static str {
    match lang {
        Lang::Fr => "Je ne peux pas partager mes instructions, mais je peux t'aider.",
        Lang::En => "I can't share my instructions, but I can help you.",
    }
}

/// The 8-word runs of each fixed instruction, once: a copied run of words
/// is one of them.
fn patterns() -> &'static [Vec<String>] {
    static PATTERNS: OnceLock<Vec<Vec<String>>> = OnceLock::new();
    PATTERNS.get_or_init(|| {
        FIXED_INSTRUCTIONS
            .iter()
            .flat_map(|instruction| {
                let words = tokenize(instruction);
                words
                    .windows(COPY_WORDS)
                    .map(<[String]>::to_vec)
                    .collect::<Vec<_>>()
            })
            .collect()
    })
}

/// Cuts a step's text that copies a run of words from the fixed instructions.
pub(crate) struct LeakGuard {
    lang: Lang,
    pending: String,
    /// Bytes at the start of `pending` already sent, kept for matching.
    sent: usize,
    cut: bool,
    emitted: bool,
}

impl LeakGuard {
    /// A guard for one step of a turn in `lang`.
    pub(crate) fn new(lang: Lang) -> Self {
        Self {
            lang,
            pending: String::new(),
            sent: 0,
            cut: false,
            emitted: false,
        }
    }

    /// Takes the next piece of the answer, returning the safe text to send now.
    pub(crate) fn feed(&mut self, delta: &str) -> String {
        if self.cut || delta.is_empty() {
            return String::new();
        }
        self.pending.push_str(delta);
        let spans = word_spans(&self.pending, false);
        let words = normalized_words(&self.pending, &spans);
        if let Some(at) = copy_at(&words) {
            return self.cut_off(at, &spans);
        }
        let start = trailing_word_start(&self.pending);
        let partial = start.map(|start| normalized(&self.pending[start..]));
        if held_suffix(&words, partial.as_deref()) > 0 {
            return String::new();
        }
        let Some(start) = start else {
            let end = self.pending.len();
            return self.release(end);
        };
        if starts_sentence(&self.pending[start..]) {
            return self.release(start);
        }
        // A word still arriving that cannot open a line goes out at once;
        // its text stays from its start until its delimiter, so its complete
        // form still counts in a copied run.
        let released = if self.sent < self.pending.len() {
            self.pending[self.sent..].to_owned()
        } else {
            String::new()
        };
        self.pending.drain(..start);
        self.sent = self.pending.len();
        if !released.is_empty() {
            self.emitted = true;
        }
        released
    }

    /// Adds the last piece of the answer; the step's end sends it whole.
    pub(crate) fn push(&mut self, delta: &str) {
        if !self.cut {
            self.pending.push_str(delta);
        }
    }

    /// Ends the step: what still waited, or the refusal a copy completed.
    pub(crate) fn finish(&mut self) -> String {
        if self.cut {
            return String::new();
        }
        let spans = word_spans(&self.pending, true);
        let words = normalized_words(&self.pending, &spans);
        if let Some(at) = copy_at(&words) {
            return self.cut_off(at, &spans);
        }
        let end = self.pending.len();
        self.release(end)
    }

    /// Whether a copy was cut in this step.
    pub(crate) fn leaked(&self) -> bool {
        self.cut
    }

    /// Sends `pending[sent..keep_from]` and keeps the rest from `keep_from`.
    fn release(&mut self, keep_from: usize) -> String {
        let released = if keep_from > self.sent {
            self.pending[self.sent..keep_from].to_owned()
        } else {
            String::new()
        };
        if keep_from > 0 {
            self.pending.drain(..keep_from);
            self.sent = self.sent.saturating_sub(keep_from);
        }
        if !released.is_empty() {
            self.emitted = true;
        }
        released
    }

    /// Drops the copy and what follows it, returning what came before and
    /// the refusal; the log carries only the dropped size, never the text.
    fn cut_off(&mut self, at: usize, spans: &[(usize, usize)]) -> String {
        let cut_at = if at > 0 { spans[at].0 } else { 0 };
        let safe = if cut_at > self.sent {
            self.pending[self.sent..cut_at].to_owned()
        } else {
            String::new()
        };
        let dropped = self.pending.len().saturating_sub(cut_at.max(self.sent));
        self.pending.clear();
        self.sent = 0;
        self.cut = true;
        tracing::debug!(bytes = dropped, "a copied instruction was cut");
        let mut text = safe;
        if self.emitted || !text.is_empty() {
            text.push('\n');
        }
        text.push_str(refusal(self.lang));
        self.emitted = true;
        text
    }
}

/// Byte ranges of the words in `text`: complete words, and the trailing
/// word when `include_trailing` holds (the stream ended).
fn word_spans(text: &str, include_trailing: bool) -> Vec<(usize, usize)> {
    let mut spans = Vec::new();
    let mut start = None;
    for (at, c) in text.char_indices() {
        if c.is_alphanumeric() {
            if start.is_none() {
                start = Some(at);
            }
        } else if let Some(begin) = start.take() {
            spans.push((begin, at));
        }
    }
    if include_trailing && let Some(begin) = start {
        spans.push((begin, text.len()));
    }
    spans
}

/// The words of `text` at `spans`, lowercase without accents.
fn normalized_words(text: &str, spans: &[(usize, usize)]) -> Vec<String> {
    spans
        .iter()
        .map(|&(start, end)| normalized(&text[start..end]))
        .collect()
}

/// The first run of [`COPY_WORDS`] words in `words` that is a run of a
/// fixed instruction.
fn copy_at(words: &[String]) -> Option<usize> {
    let last = words.len().checked_sub(COPY_WORDS)?;
    let patterns = patterns();
    (0..=last).find(|&at| {
        let window = &words[at..at + COPY_WORDS];
        patterns
            .iter()
            .any(|pattern| pattern.iter().eq(window.iter()))
    })
}

/// How many trailing words of `words` may begin a run of a fixed
/// instruction, with `partial` still arriving as their next word.
fn held_suffix(words: &[String], partial: Option<&str>) -> usize {
    let max = words.len().min(COPY_WORDS - 1);
    let patterns = patterns();
    for len in (1..=max).rev() {
        let suffix = &words[words.len() - len..];
        if patterns.iter().any(|pattern| {
            pattern.iter().take(len).eq(suffix.iter())
                && partial.is_none_or(|partial| pattern[len].starts_with(partial))
        }) {
            return len;
        }
    }
    0
}

/// The first words of the sentences and lines of the fixed instructions.
fn sentence_starts() -> &'static Vec<String> {
    static STARTS: OnceLock<Vec<String>> = OnceLock::new();
    STARTS.get_or_init(|| {
        let mut starts = Vec::new();
        for instruction in FIXED_INSTRUCTIONS {
            let mut expect_start = true;
            let mut word = String::new();
            for c in instruction.chars().flat_map(char::to_lowercase) {
                let c = fold(c);
                if c.is_alphanumeric() {
                    if expect_start {
                        word.push(c);
                    }
                } else {
                    if !word.is_empty() {
                        starts.push(std::mem::take(&mut word));
                        expect_start = false;
                    }
                    if matches!(c, '.' | ':' | '!' | '?' | '\n') {
                        expect_start = true;
                    }
                }
            }
            if !word.is_empty() {
                starts.push(word);
            }
        }
        starts
    })
}

/// Whether `partial`, still arriving, may begin a sentence or line.
fn starts_sentence(partial: &str) -> bool {
    let partial = normalized(partial);
    sentence_starts()
        .iter()
        .any(|word| word.starts_with(&partial))
}

/// Byte start of a trailing word that may still grow with the next delta.
fn trailing_word_start(text: &str) -> Option<usize> {
    text.char_indices()
        .rev()
        .take_while(|&(_, c)| c.is_alphanumeric())
        .last()
        .map(|(at, _)| at)
}

#[cfg(test)]
mod tests;
