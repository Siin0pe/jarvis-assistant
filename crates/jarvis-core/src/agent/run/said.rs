//! What of a step's text is shown and spoken: nothing between two tools,
//! then the answer.
//!
//! The loop knows whether a step ends with tool calls only at its finish,
//! while the text streams first. Once a tool has run in the turn, a step's
//! text waits until it proves to be an answer (its first sentence closes)
//! or the step ends without a call; a step that ends with calls drops what
//! waited. The voice loses no time to the wait: the speaker's splitter
//! releases a sentence when the character after it arrives, the same
//! character that releases the text here (`SentenceSplitter`).
//!
//! The turn's first steps, before any tool ran, stream as they come: a
//! wait there would hold the first word of every answer that calls no tool
//! (ENF-01). The prompt keeps what they say before a tool to one sentence.
//!
//! The second try of an answer that claimed an action (`claims`) says
//! nothing: the first answer was already said, and the second only counts
//! for the tool it calls. Without a call it would say the same answer twice.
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
    /// The step streams: no tool ran yet, or the step proved to be an
    /// answer.
    open: bool,
    /// The step says nothing, whatever it writes: a second try.
    held: bool,
    splitter: SentenceSplitter,
}

impl StepText {
    /// A step of a turn where a tool ran (`acted`) waits until it proves to
    /// be an answer; before any tool, a step streams.
    pub(super) fn new(acted: bool) -> Self {
        Self {
            text: String::new(),
            sent: 0,
            open: !acted,
            held: false,
            splitter: SentenceSplitter::new(),
        }
    }

    /// A step that cannot call a tool: everything streams.
    pub(super) fn open() -> Self {
        Self::new(false)
    }

    /// The text of a step of a turn where a tool ran (`acted`), held when
    /// it is the second try of an answer (`second_try`).
    pub(super) fn of_step(acted: bool, second_try: bool) -> Self {
        if second_try {
            Self::held()
        } else {
            Self::new(acted)
        }
    }

    /// The second try of an answer: nothing of it goes out.
    pub(super) fn held() -> Self {
        Self {
            held: true,
            ..Self::new(true)
        }
    }

    /// Adds a delta; returns the text to send now, if any.
    pub(super) fn feed(&mut self, delta: &str) -> Option<String> {
        self.text.push_str(delta);
        // A sentence closed: an answer, not a word between two tools.
        self.open = self.open || !self.splitter.feed(delta).is_empty();
        if self.open && !self.held {
            self.take()
        } else {
            None
        }
    }

    /// Ends the step; returns its text and what is left to send: the
    /// waiting text when no tool call follows it (`calls`) and the step is
    /// not held, else nothing.
    pub(super) fn finish(mut self, calls: bool) -> (String, Option<String>) {
        let rest = if calls || self.held {
            let dropped = self.text.len() - self.sent;
            if dropped > 0 {
                // Its size only: the text is the user's conversation.
                tracing::debug!(bytes = dropped, "a step's text is not said");
            }
            None
        } else {
            self.take()
        };
        (self.text, rest)
    }

    fn take(&mut self) -> Option<String> {
        let out = self.text.get(self.sent..).filter(|out| !out.is_empty())?;
        let out = out.to_owned();
        self.sent = self.text.len();
        Some(out)
    }
}

#[cfg(test)]
mod tests;
