//! What of a step's text is shown and spoken: at most one sentence before
//! the turn's first tool, nothing between two tools, then the answer.
//!
//! The loop knows whether a step ends with tool calls only at its finish,
//! while the text streams first. So past the sentences a step may say at
//! once, its text waits until it proves to be an answer (a further sentence
//! starts) or the step ends without a call; a step that ends with calls
//! drops what waited. The voice loses no time to the wait: the speaker's
//! splitter releases a sentence when the character after it arrives, the
//! same character that releases it here (`SentenceSplitter`).
//!
//! The model still reads its whole text in the conversation: only what the
//! user sees and hears is cut.

use crate::SentenceSplitter;

/// The text of one step, and how much of it went out.
pub(super) struct StepText {
    /// Everything the model wrote in this step.
    text: String,
    /// Bytes of `text` already sent.
    sent: usize,
    /// Sentences that go out as they stream, before any wait.
    free: usize,
    /// Sentences of `text` the splitter has closed.
    closed: usize,
    /// Where the last free sentence ends, once it closed.
    free_end: usize,
    /// The step proved to be an answer: the rest streams.
    open: bool,
    splitter: SentenceSplitter,
}

impl StepText {
    /// A step of a turn where a tool ran (`acted`) says nothing before it
    /// proves to be an answer; the turn's first steps may say one sentence
    /// before their tools.
    pub(super) fn new(acted: bool) -> Self {
        Self::with_free(usize::from(!acted))
    }

    /// A step that cannot call a tool: everything streams.
    pub(super) fn open() -> Self {
        let mut step = Self::with_free(0);
        step.open = true;
        step
    }

    fn with_free(free: usize) -> Self {
        Self {
            text: String::new(),
            sent: 0,
            free,
            closed: 0,
            free_end: 0,
            open: false,
            splitter: SentenceSplitter::new(),
        }
    }

    /// Adds a delta; returns the text to send now, if any.
    pub(super) fn feed(&mut self, delta: &str) -> Option<String> {
        self.text.push_str(delta);
        if !self.open {
            let before = self.closed;
            self.closed += self.splitter.feed(delta).len();
            if before < self.free && self.closed == self.free {
                self.free_end = self.text.len() - self.splitter.pending_len();
            }
            // A sentence past the free ones closed: an answer, not a word
            // before a tool.
            self.open = self.closed > self.free;
        }
        let until = if self.open || self.closed < self.free {
            self.text.len()
        } else {
            self.free_end.max(self.sent)
        };
        self.take(until)
    }

    /// Ends the step; returns its text and what is left to send: the
    /// waiting text when no tool call follows it (`calls`), else nothing.
    pub(super) fn finish(mut self, calls: bool) -> (String, Option<String>) {
        let rest = if calls {
            let dropped = self.text.len() - self.sent;
            if dropped > 0 {
                // Its size only: the text is the user's conversation.
                tracing::debug!(bytes = dropped, "text between tool calls is not said");
            }
            None
        } else {
            self.take(self.text.len())
        };
        (self.text, rest)
    }

    fn take(&mut self, until: usize) -> Option<String> {
        let out = self
            .text
            .get(self.sent..until)
            .filter(|out| !out.is_empty())?;
        let out = out.to_owned();
        self.sent = until;
        Some(out)
    }
}

#[cfg(test)]
mod tests;
