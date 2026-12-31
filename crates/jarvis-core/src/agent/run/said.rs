//! What of a step's text is shown and spoken: all of it, as it comes, unless
//! the step waits for a plugin's words (`written.rs`) or for an awaited tool
//! (`retry.rs`). Text written before a call goes out in every case.

/// What a step lets out of its text, one state at a time.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Release {
    /// Everything goes out as it comes.
    Open,
    /// The plugins' words are said in place of the step's
    /// (`StepText::replaced_by`).
    Replaced,
    /// The first try of an awaited tool: nothing goes out until the step
    /// calls a tool or reaches the length limit, and an answer never does.
    Held,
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
            instead: None,
            adds: false,
        }
    }

    /// A step whose text goes out as it comes.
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

    /// The first try of an awaited tool (`Release::Held`).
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
        match self.release {
            Release::Open => self.take(),
            Release::Held | Release::UntilEnded => None,
            Release::Replaced => {
                let lists = self.text.trim().contains('\n');
                lists.then(|| self.instead.take()).flatten()
            }
        }
    }

    /// Ends the step (`end`): its text and what is left to send. A step that
    /// calls tools sends what it wrote before them.
    pub(super) fn finish(mut self, end: StepEnd) -> Ended {
        // The plugins' words went out, or wait for the step that answers.
        if self.release == Release::Replaced && (end != StepEnd::Calls || self.instead.is_none()) {
            // Only what the user heard stays before a call.
            if end == StepEnd::Calls {
                self.text.clear();
            }
            return Ended {
                text: self.text,
                rest: None,
            };
        }
        // An answer without the awaited tool is asked again, unsaid.
        let rest = if self.release == Release::Held && end == StepEnd::Answer {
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
