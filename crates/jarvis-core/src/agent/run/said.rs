//! What of a step's text is shown and spoken: nothing before or between tools,
//! then the answer (ADR-0118).
//!
//! The loop knows whether a step ends with tool calls only at its finish,
//! while the text streams first. Once a tool has run in the turn, a step's
//! text waits until its first sentence closes, then goes out as it comes: the
//! first word after a tool waits one sentence, never the whole answer
//! (ENF-01). A step that ends with calls drops what still waited; a full
//! sentence written between two tools has gone out by then.
//!
//! The turn's first step, before any tool ran, streams as it comes (ENF-01).
//! No word of a text has it cut.
//!
//! The model still reads its whole text in the conversation: only what the
//! user sees and hears is cut.

use crate::SentenceSplitter;

/// What a step lets out of its text, one state at a time.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Release {
    /// Everything goes out as it comes.
    Open,
    /// Nothing until the step ends as an answer: a step after a tool that
    /// calls another tool drops all its text (ADR-0118).
    UntilSentence,
    /// Nothing goes out: the step is not to be shown.
    Held,
    /// The plugins' words are said in place of the step's
    /// (`StepText::replaced_by`).
    Replaced,
    /// Nothing goes out until the step ends: the second try of an awaited
    /// tool.
    UntilEnded,
}

/// How the model ended a step.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum StepEnd {
    /// It answered, with no tool call.
    Answer,
    /// It called tools.
    Calls,
    /// It reached the length limit: its calls, if any, never run.
    Length,
}

/// How a step ends.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Ended {
    /// The step's whole text, for the model.
    pub(super) text: String,
    /// What is left to send.
    pub(super) rest: Option<String>,
}

/// The text of one step, and how much of it went out.
pub(super) struct StepText {
    /// Everything the model wrote in this step.
    text: String,
    /// Bytes of `text` already sent.
    sent: usize,
    release: Release,
    splitter: SentenceSplitter,
    /// The plugins' words, until they go out (`written.rs`).
    instead: Option<String>,
    /// Whether the step goes on from words already said: what it adds starts
    /// on its own line.
    adds: bool,
}

impl StepText {
    fn with(release: Release) -> Self {
        Self {
            text: String::new(),
            sent: 0,
            release,
            splitter: SentenceSplitter::new(),
            instead: None,
            adds: false,
        }
    }

    /// A step of a turn where a tool ran (`acted`) waits until it proves to
    /// be an answer; before any tool, a step streams.
    pub(super) fn new(acted: bool) -> Self {
        Self::with(if acted {
            Release::UntilSentence
        } else {
            Release::Open
        })
    }

    /// A step that cannot call a tool: everything streams.
    pub(super) fn open() -> Self {
        Self::with(Release::Open)
    }

    /// A step whose text gives way to `words`. They go out as soon as it
    /// writes a second line: it is telling a list, and the user need not wait
    /// for its end. The step itself is never cut, as it may still call a tool.
    pub(super) fn replaced_by(words: String) -> Self {
        Self {
            instead: Some(words),
            ..Self::with(Release::Replaced)
        }
    }

    /// A step that goes on from words already said.
    pub(super) fn added() -> Self {
        Self {
            adds: true,
            ..Self::open()
        }
    }

    /// A step of which nothing goes out.
    pub(super) fn held() -> Self {
        Self::with(Release::Held)
    }

    /// The second try of an awaited tool (`Release::UntilEnded`).
    pub(super) fn until_ended() -> Self {
        Self::with(Release::UntilEnded)
    }

    /// Adds a delta; returns the text to send now, if any.
    pub(super) fn feed(&mut self, delta: &str) -> Option<String> {
        self.text.push_str(delta);
        let closed = self.splitter.feed(delta);
        // An answer after a tool goes out from its first sentence: held until
        // the step's end, the first word after a tool would wait for the
        // whole answer (ENF-01).
        if self.release == Release::UntilSentence && !closed.is_empty() {
            self.release = Release::Open;
        }
        match self.release {
            Release::Open => self.take(),
            Release::UntilSentence | Release::Held | Release::UntilEnded => None,
            Release::Replaced => {
                let lists = self.text.trim().contains('\n');
                lists.then(|| self.instead.take()).flatten()
            }
        }
    }

    /// Ends the step (`end`): its text and what is left to send. Any text
    /// still held when tool calls follow is dropped so Jarvis speaks neither
    /// before nor between tools (ADR-0118). An answer cut by the length limit
    /// keeps its text.
    pub(super) fn finish(mut self, end: StepEnd) -> Ended {
        if self.release == Release::Replaced {
            // Only what the user heard stays before a call.
            if end == StepEnd::Calls {
                self.text.clear();
            }
            return Ended {
                text: self.text,
                rest: None,
            };
        }
        if self.release == Release::UntilEnded && end == StepEnd::Calls {
            self.text.clear();
        }
        let dropped_on_calls = end == StepEnd::Calls && self.release != Release::Open;
        let rest = if self.release == Release::Held || dropped_on_calls {
            let dropped = self.text.len() - self.sent;
            if dropped > 0 {
                // Its size only: the text is the user's conversation.
                tracing::debug!(bytes = dropped, "a step's text is not said");
            }
            None
        } else {
            self.take()
        };
        Ended {
            text: self.text,
            rest,
        }
    }

    fn take(&mut self) -> Option<String> {
        let out = self.text.get(self.sent..).filter(|out| !out.is_empty())?;
        let out = if self.adds {
            let added = out.trim_start();
            if added.is_empty() {
                return None;
            }
            self.adds = false;
            format!("\n{added}")
        } else {
            out.to_owned()
        };
        self.sent = self.text.len();
        Some(out)
    }
}

#[cfg(test)]
mod tests;
