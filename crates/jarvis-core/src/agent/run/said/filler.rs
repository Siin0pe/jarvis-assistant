//! The sentences that open a step's text by announcing or refusing
//! (`claims::opening`), held until another sentence or the step's end
//! (JAR-499). What goes out is the model's text as written, line breaks
//! included.

use super::super::super::claims::{self, Opening};
use crate::SentenceSplitter;

/// The text held at the start of a step.
#[derive(Default)]
struct Held {
    raw: String,
    /// Where each opening sentence held ends in `raw`.
    openings: Vec<(usize, Opening)>,
    splitter: SentenceSplitter,
}

impl Held {
    /// Where the sentence being written starts in `raw`.
    fn start(&self) -> usize {
        self.openings.last().map_or(0, |(end, _)| *end)
    }

    /// The text to let out now that `next` follows the openings: those that
    /// give way to it are left out when every call succeeded.
    fn release(self, next: &str, succeeded: bool) -> String {
        if self.openings.is_empty() {
            return self.raw;
        }
        let mut out = String::with_capacity(self.raw.len());
        let (mut from, mut dropped) = (0, 0);
        for (end, opening) in &self.openings {
            if succeeded && opening.gives_way_to(next) {
                dropped += end - from;
            } else {
                out.push_str(&self.raw[from..*end]);
            }
            from = *end;
        }
        out.push_str(&self.raw[from..]);
        if dropped == 0 {
            return out;
        }
        // Its size only: the text is the user's conversation.
        tracing::debug!(bytes = dropped, "a step's opening is not said");
        out.trim_start().to_owned()
    }
}

/// The start of one step's text, held while it only announces or refuses.
pub(super) struct Lead {
    /// `None` once the text flows.
    held: Option<Held>,
    /// Whether the turn ran calls and every one succeeded: only then does an
    /// answer prove an opening wrong.
    succeeded: bool,
}

impl Lead {
    /// A lead that holds the opening sentences.
    pub(super) fn holding() -> Self {
        Self {
            held: Some(Held::default()),
            succeeded: false,
        }
    }

    /// A lead that holds nothing.
    pub(super) fn flowing() -> Self {
        Self {
            held: None,
            succeeded: false,
        }
    }

    pub(super) fn set_succeeded(&mut self, succeeded: bool) {
        self.succeeded = succeeded;
    }

    /// Adds text on its way out; returns what may go now.
    pub(super) fn feed(&mut self, text: String) -> Option<String> {
        let Some(held) = self.held.as_mut() else {
            return Some(text);
        };
        held.raw.push_str(&text);
        for sentence in held.splitter.feed(&text) {
            let start = held.start();
            let end = held.raw[start..]
                .find(&sentence)
                .map_or(held.raw.len(), |at| start + at + sentence.len());
            let Some(opening) = claims::opening(&sentence) else {
                return self.flow(&sentence);
            };
            held.openings.push((end, opening));
        }
        let tail = &held.raw[held.start()..];
        if claims::may_open(tail)
            || (self.succeeded && !held.openings.is_empty() && claims::may_present(tail))
        {
            return None;
        }
        // Once per step: the release takes the buffer the tail is in.
        let tail = tail.to_owned();
        self.flow(&tail)
    }

    /// The step called tools: the openings are dropped, as nothing is said
    /// before a tool (ADR-0118). `rest` is what was still to come.
    pub(super) fn before_calls(&mut self, rest: Option<String>) -> Option<String> {
        if let Some(out) = rest.and_then(|rest| self.feed(rest)) {
            return Some(out);
        }
        let held = self.held.take()?;
        let tail = &held.raw[held.start()..];
        if held.openings.is_empty() && claims::opening(tail).is_none() {
            return (!held.raw.is_empty()).then_some(held.raw);
        }
        tracing::debug!(bytes = held.raw.len(), "a step's opening is not said");
        None
    }

    /// The step is the answer: what is held goes out, without the openings
    /// its last sentence proves wrong.
    pub(super) fn at_answer(&mut self, rest: Option<String>) -> Option<String> {
        if let Some(out) = rest.and_then(|rest| self.feed(rest)) {
            return Some(out);
        }
        let last = self.held.as_mut()?.splitter.flush();
        match last {
            Some(last) if claims::opening(&last).is_none() => self.flow(&last),
            Some(_) | None => self.whole(None),
        }
    }

    /// The step's end with nothing dropped.
    pub(super) fn whole(&mut self, rest: Option<String>) -> Option<String> {
        if let Some(out) = rest.and_then(|rest| self.feed(rest)) {
            return Some(out);
        }
        self.held
            .take()
            .map(|held| held.raw)
            .filter(|raw| !raw.is_empty())
    }

    /// `next`, a sentence that opens nothing, ends the hold.
    fn flow(&mut self, next: &str) -> Option<String> {
        let held = self.held.take()?;
        Some(held.release(next, self.succeeded))
    }
}
