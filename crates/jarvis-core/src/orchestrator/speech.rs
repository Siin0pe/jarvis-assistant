//! What the voice says of a sentence: its text without the Markdown. The
//! HUD shows the answer with its marks hidden; the voice never reads « astérisque »,
//! a link's address, an id or a code block (EF-04, `unreadable`), nor a tool's name or a call
//! the model wrote as text instead of making it. A tool is said by its
//! label (`ToolNames`), as the answer and the card show it.
//!
//! Each sentence is parsed with `pulldown-cmark`, the CommonMark parser
//! rustdoc uses. Only what spans several sentences is tracked here: a code
//! block, followed line by line as the screen follows it (`Markdown`), a
//! written call, and emphasis opened in one sentence and closed in the next.

use std::sync::Arc;

use pulldown_cmark::{Event, LinkType, Options, Parser, Tag};

use super::markdown::Markdown;
use super::tool_names::ToolNames;
use crate::model_markup;
use crate::sentence::Sentence;

mod unreadable;

/// Marks of a JSON tool call written on one line, outside chat-template tags.
const JSON_CALL_MARKS: [&str; 2] = ["\"arguments\":", "\"arguments\" :"];

/// Turns the sentences of one answer into text to speak.
#[derive(Debug)]
pub(super) struct SpeechFilter {
    /// The lines read so far: nothing of a code block is spoken.
    lines: Markdown,
    /// Closing tag of a call block written as text and still open: nothing is
    /// spoken until it appears.
    open_call_close: Option<&'static str>,
    /// The tools' names, and what is said in their place.
    names: Arc<ToolNames>,
}

/// A filter that knows the core's tools alone, with no label: a sentence
/// that names one is not said.
impl Default for SpeechFilter {
    fn default() -> Self {
        Self::new(Arc::new(ToolNames::core_unlabelled()))
    }
}

impl SpeechFilter {
    /// A filter that says the tools of `names` by their labels.
    pub(super) fn new(names: Arc<ToolNames>) -> Self {
        Self {
            lines: Markdown::default(),
            open_call_close: None,
            names,
        }
    }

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
    /// when nothing is left to say (a code line, a fence, a rule like `---`),
    /// when it writes a call, or when it names a tool with no label: a
    /// sentence cut of its tool's name would mean nothing. A tool with a
    /// label is said by its label, never by its name.
    fn said_of(&mut self, sentence: &str) -> Option<String> {
        if self.lines.in_code() {
            return None;
        }
        let line = sentence.trim();
        if muted_by_call_block(&mut self.open_call_close, line) {
            return None;
        }
        if model_markup::call_lines()
            .chain(JSON_CALL_MARKS)
            .any(|mark| line.contains(mark))
        {
            return None;
        }
        if self.names.names_unlabelled(line) {
            return None;
        }
        let plain = plain_text(&self.names.said(line));
        // Some names stand as words only once the marks are gone (`_name_`).
        if self.names.names_unlabelled(&plain) {
            return None;
        }
        let mut text = self.names.said(&plain);
        // Marks of emphasis that spans sentences stay unparsed in each one.
        text.retain(|c| !matches!(c, '*' | '`'));
        let text = without_loose_underscores(&text);
        // A name behind such a mark stands as a word only now.
        if self.names.names_unlabelled(&text) {
            return None;
        }
        let text = unreadable::readable(&self.names.said(&text))?;
        // Whatever the removals above glued to a name, none that the sentence
        // wrote as a word is said.
        if self.names.survives(&without_escapes(line), &text) {
            return None;
        }
        // Decoration only: nothing to say.
        if !text.chars().any(char::is_alphanumeric) {
            return None;
        }
        // One space between words, where a removed part left two.
        Some(text.split_whitespace().collect::<Vec<_>>().join(" "))
    }
}

/// Tracks whether `line` falls inside or contains a call block written as
/// text, updating `open_close` with the closing tag still expected after
/// `line`. Each opened block closes only on its own closing tag.
fn muted_by_call_block(open_close: &mut Option<&'static str>, line: &str) -> bool {
    let mut muted = open_close.is_some();
    let mut rest = line;
    loop {
        if let Some(close) = *open_close {
            let Some(end) = rest.find(close) else {
                return true;
            };
            *open_close = None;
            rest = &rest[end + close.len()..];
        } else {
            let Some((start, block)) = model_markup::call_blocks()
                .filter_map(|block| rest.find(block.open).map(|at| (at, block)))
                .min_by_key(|(at, _)| *at)
            else {
                return muted;
            };
            muted = true;
            *open_close = Some(block.close);
            rest = &rest[start + block.open.len()..];
        }
    }
}

/// `line` as the rule of the word reads it: without the `\` of an escape,
/// which the Markdown parser drops even inside a name, and without its loose
/// `_`. A `\` ahead of a letter or a digit is a path's, and stays. The other
/// marks of Markdown already end a word for that rule.
fn without_escapes(line: &str) -> String {
    let mut bare = String::with_capacity(line.len());
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        if c != '\\' {
            bare.push(c);
            continue;
        }
        match chars.peek() {
            Some(next) if next.is_ascii_punctuation() => {}
            Some(next) if next.is_alphanumeric() => bare.push(c),
            _ => bare.push(' '),
        }
    }
    without_loose_underscores(&bare)
}

/// `text` without its runs of `_` that are not inside a word: a voice does
/// not say them, and one left by an emphasis would hide a tool's name.
/// `mon_fichier` stays whole.
fn without_loose_underscores(text: &str) -> String {
    let mut kept = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find('_') {
        let (before, run) = rest.split_at(at);
        kept.push_str(before);
        rest = run.trim_start_matches('_');
        if kept
            .trim_end_matches(unreadable::is_accent)
            .ends_with(char::is_alphanumeric)
            && rest.starts_with(char::is_alphanumeric)
        {
            kept.push_str(&run[..run.len() - rest.len()]);
        }
    }
    kept.push_str(rest);
    kept
}

/// The text of a line of Markdown: what a reader hears, without marks,
/// addresses, images or HTML.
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

/// Content read silently: an image, a code block, a bare address.
fn is_unspoken(tag: &Tag<'_>) -> bool {
    matches!(
        tag,
        Tag::Image { .. }
            | Tag::CodeBlock(_)
            | Tag::HtmlBlock
            | Tag::Link {
                link_type: LinkType::Autolink | LinkType::Email,
                ..
            }
    )
}

#[cfg(test)]
mod tests;
