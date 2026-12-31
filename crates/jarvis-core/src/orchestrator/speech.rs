//! What the voice says of a sentence: its text without the Markdown and the
//! pictograms. The HUD shows the answer with its marks hidden; the voice
//! never reads « astérisque », a link's target or a code block (EF-04).
//! Every sentence of the answer is said.
//!
//! Each sentence is parsed with `pulldown-cmark`, the CommonMark parser
//! rustdoc uses. Only what spans several sentences is tracked here: a code
//! block, followed line by line as the screen follows it (`Markdown`), and
//! emphasis opened in one sentence and closed in the next.

use pulldown_cmark::{Event, Options, Parser, Tag};

use super::markdown::Markdown;
use crate::sentence::Sentence;

/// The marks a voice reads or pauses on, beside letters, digits and ASCII.
const MARKS: &str = "’‘“”«»‹›–—…€£¥°×÷±²³§%‰−≤≥≈≠";

/// Turns the sentences of one answer into text to speak.
#[derive(Debug, Default)]
pub(super) struct SpeechFilter {
    /// The lines read so far: nothing of a code block is spoken.
    lines: Markdown,
}

impl SpeechFilter {
    /// The text to speak for `line`, a line of its own: a line break in a
    /// value it quotes opens no block. See [`Self::said_of`].
    pub(super) fn speakable(&mut self, line: &str) -> Option<String> {
        // One line for the block reader and the Markdown parser alike: a
        // fence in the value would cut the sentence short.
        let line = line.replace(['\n', '\r'], " ");
        self.lines.break_line();
        for c in line.chars() {
            self.lines.pass(c);
        }
        self.said_of(&line)
    }

    /// The text to speak for the next sentence of an answer, which may go on
    /// with the line of the one ahead of it. See [`Self::said_of`].
    pub(super) fn speakable_next(&mut self, sentence: &Sentence) -> Option<String> {
        if sentence.breaks == 0 {
            // The splitter trimmed it: « 1. » then a fence is still one.
            self.lines.pass(' ');
        }
        // Two of them end a quoted block left open, as on screen.
        for _ in 0..sentence.breaks {
            self.lines.break_line();
        }
        for c in sentence.text.chars() {
            self.lines.pass(c);
        }
        self.said_of(&sentence.text)
    }

    /// The text to speak for `sentence`, just read into `lines`, or `None`
    /// when nothing is left to say (a code line, a fence, a rule like `---`).
    fn said_of(&self, sentence: &str) -> Option<String> {
        if self.lines.in_code() {
            return None;
        }
        let mut text = plain_text(sentence.trim());
        // Marks of emphasis that spans sentences stay unparsed in each one.
        text.retain(|c| !matches!(c, '*' | '`'));
        let text: String = without_loose_underscores(&text)
            .chars()
            .map(|c| if is_said(c) { c } else { ' ' })
            .collect();
        // Decoration only: nothing to say.
        if !text.chars().any(char::is_alphanumeric) {
            return None;
        }
        // One space between words, where a removed part left two.
        Some(text.split_whitespace().collect::<Vec<_>>().join(" "))
    }
}

/// Whether the voice can say `c`, or pauses on it: not a pictogram.
fn is_said(c: char) -> bool {
    c.is_alphanumeric() || c.is_whitespace() || c.is_ascii() || MARKS.contains(c) || is_accent(c)
}

/// Whether `c` is an accent written after its letter.
fn is_accent(c: char) -> bool {
    ('\u{300}'..='\u{36f}').contains(&c)
}

/// `text` without its runs of `_` that are not inside a word: a voice does
/// not say them. `mon_fichier` stays whole.
fn without_loose_underscores(text: &str) -> String {
    let mut kept = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find('_') {
        let (before, run) = rest.split_at(at);
        kept.push_str(before);
        rest = run.trim_start_matches('_');
        if kept
            .trim_end_matches(is_accent)
            .ends_with(char::is_alphanumeric)
            && rest.starts_with(char::is_alphanumeric)
        {
            kept.push_str(&run[..run.len() - rest.len()]);
        }
    }
    kept.push_str(rest);
    kept
}

/// The text of a line of Markdown: what a reader hears, without marks, a
/// link's target, images or HTML.
fn plain_text(line: &str) -> String {
    let options = Options::ENABLE_STRIKETHROUGH | Options::ENABLE_TABLES;
    let mut text = String::with_capacity(line.len());
    // One entry per open tag: whether its content is left unspoken.
    let mut hidden = Vec::new();
    for event in Parser::new_ext(line, options) {
        match event {
            Event::Start(tag) => hidden.push(is_unspoken(&tag)),
            Event::End(_) => {
                hidden.pop();
            }
            Event::Text(part) | Event::Code(part) if !hidden.contains(&true) => {
                text.push_str(&part);
            }
            Event::SoftBreak | Event::HardBreak => text.push(' '),
            _ => {}
        }
    }
    text
}

/// Content read silently: an image, a code block.
fn is_unspoken(tag: &Tag<'_>) -> bool {
    matches!(tag, Tag::Image { .. } | Tag::CodeBlock(_) | Tag::HtmlBlock)
}

#[cfg(test)]
mod tests;
