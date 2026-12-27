//! What of a step's text is shown and spoken: nothing before or between tools,
//! then the answer (ADR-0118).
//!
//! The loop knows whether a step ends with tool calls only at its finish,
//! while the text streams first. Once a tool has run in the turn, a step's
//! text waits until its first sentence closes, then goes out as it comes: the
//! first word after a tool waits one sentence, never the whole answer
//! (ENF-01). A step that ends with calls drops what still waited; a full
//! sentence written between two tools has gone out by then, which the prompt
//! asks the model never to write.
//!
//! The turn's first step, before any tool ran, streams as it comes unless its
//! first words may begin a watched claim (`claims::second_try`): a wait there
//! would hold the first word of every direct answer that calls no tool
//! (ENF-01). When a first step begins a claim (« Je cherche sur le web. »,
//! « Je n'ai pas… »), it waits for its end: if tool calls follow, the claim is
//! dropped (the core handles long-task announcements, ADR-0118); if none
//! follows, the step is cut, unseen and unheard, and the loop asks again
//! (JAR-413). « Il fait » goes out at once.
//!
//! The second try of an answer already said, whose claim came after its
//! first sentence, says nothing: the second only counts for the tool it
//! calls. Without a call it would say the same answer twice.
//!
//! A step's first sentences that only announce or refuse wait for another one
//! (`filler.rs`): dropped before a tool, and in an answer they are dropped
//! only when every call succeeded and what follows proves them wrong
//! (JAR-499).
//!
//! The model still reads its whole text in the conversation: only what the
//! user sees and hears is cut. One exception: on a request for a figure that
//! changes (`agent/live.rs`), what it writes before its call comes from
//! memory, « le bitcoin est à 101 950 dollars » just before the call that
//! says 47 558. It is dropped for the model too, which would otherwise
//! repeat it later.

use super::super::claims::{self, Given, Watch};
use super::super::live;
use crate::SentenceSplitter;

mod filler;

use filler::Lead;

/// What a step lets out of its text, one state at a time.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Release {
    /// Everything goes out as it comes.
    Open,
    /// Nothing until the step ends as an answer: a step after a tool that
    /// calls another tool drops all its text (ADR-0118).
    UntilSentence,
    /// The first words may begin a watched claim: they wait until they
    /// cannot, or until the first sentence closes and is judged.
    Judging(Watch),
    /// The first sentence made a watched claim: the step waits for its end,
    /// dropped when tool calls follow it, cut when none does.
    Claimed,
    /// Nothing goes out: the second try of an answer already said.
    Held,
    /// The request asks for a figure that changes, or for a calculation, and
    /// no tool gave it yet: the step waits for its end. What comes before a
    /// call is dropped, and an answer that gives a figure is cut.
    UntilChecked,
    /// The plugins' words are said in place of the step's
    /// (`StepText::replaced_by`).
    Replaced,
    /// As [`UntilChecked`](Self::UntilChecked), but a figure stands: the
    /// model was already asked again.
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
pub(super) enum Ended {
    /// The step's whole text, for the model, and what is left to send.
    Kept { text: String, rest: Option<String> },
    /// The step claimed an action and called no tool: nothing of it went
    /// out, and the loop asks again.
    Cut,
}

/// The text of one step, and how much of it went out.
pub(super) struct StepText {
    /// Everything the model wrote in this step.
    text: String,
    /// Bytes of `text` already sent.
    sent: usize,
    release: Release,
    splitter: SentenceSplitter,
    /// What the model was given, against which its claims are read.
    given: Given,
    /// What of the text on its way out still waits.
    lead: Lead,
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
            given: Given::default(),
            lead: Lead::holding(),
            instead: None,
            adds: false,
        }
    }

    /// This step, its claims read as those of an answer to `given`.
    pub(super) fn given(self, given: Given) -> Self {
        Self { given, ..self }
    }

    /// The same step, in a turn whose calls all succeeded (`succeeded`).
    pub(super) fn after_success(mut self, succeeded: bool) -> Self {
        self.lead.set_succeeded(succeeded);
        self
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
        Self {
            lead: Lead::flowing(),
            ..Self::with(Release::Open)
        }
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

    /// The second try of an answer already said: nothing of it goes out.
    pub(super) fn held() -> Self {
        Self::with(Release::Held)
    }

    /// A step that owes a figure no tool gave yet (`Release::UntilChecked`).
    pub(super) fn until_checked() -> Self {
        Self::with(Release::UntilChecked)
    }

    /// The second try of a figure the model counted (`Release::UntilEnded`).
    pub(super) fn until_ended() -> Self {
        Self::with(Release::UntilEnded)
    }

    /// The text of a step of a turn where a tool ran (`acted`): held when
    /// it is the second try of an answer already said (`held`), its start
    /// judged against `watch` while a claim may still be cut.
    pub(super) fn of_step(acted: bool, held: bool, watch: Option<Watch>) -> Self {
        if held {
            Self::held()
        } else if let Some(watch) = watch {
            Self::with(Release::Judging(watch))
        } else {
            Self::new(acted)
        }
    }

    /// Adds a delta; returns the text to send now, if any.
    pub(super) fn feed(&mut self, delta: &str) -> Option<String> {
        self.text.push_str(delta);
        let closed = self.splitter.feed(delta);
        self.release = match self.release {
            // An answer after a tool goes out from its first sentence: held
            // until the step's end, the first word after a tool would wait
            // for the whole answer (ENF-01).
            Release::UntilSentence if !closed.is_empty() => Release::Open,
            Release::Judging(watch) => match closed.first() {
                Some(first) if claims::matches(first, self.given, watch) => Release::Claimed,
                None if claims::could_begin(&self.text, watch) => Release::Judging(watch),
                Some(_) | None => Release::Open,
            },
            unchanged => unchanged,
        };
        match self.release {
            Release::Open => {
                let out = self.take()?;
                self.lead.feed(out)
            }
            Release::UntilSentence
            | Release::Judging(_)
            | Release::Claimed
            | Release::Held
            | Release::UntilChecked
            | Release::UntilEnded => None,
            Release::Replaced => {
                let lists = self.text.trim().contains('\n');
                lists.then(|| self.instead.take()).flatten()
            }
        }
    }

    /// Ends the step (`end`): its text and what is left to send. A step
    /// that makes a watched claim and calls no tool is cut. Any text still
    /// held when tool calls follow is dropped so Jarvis speaks neither before
    /// nor between tools (ADR-0118). An answer cut by the length limit keeps
    /// its text, never asked again.
    pub(super) fn finish(mut self, end: StepEnd) -> Ended {
        if self.release == Release::Replaced {
            // Only what the user heard stays before a call.
            if end == StepEnd::Calls {
                self.text.clear();
            }
            return Ended::Kept {
                text: self.text,
                rest: None,
            };
        }
        if matches!(self.release, Release::UntilChecked | Release::UntilEnded) {
            if end == StepEnd::Calls {
                self.text.clear();
            } else if (self.release == Release::UntilChecked && live::gives_figure(&self.text))
                || claims::matches(&self.text, self.given, Watch::ActionOnly)
            {
                return Ended::Cut;
            }
        }
        let claims = match self.release {
            Release::Claimed => true,
            Release::Judging(watch) => claims::matches(&self.text, self.given, watch),
            Release::Open
            | Release::UntilSentence
            | Release::Held
            | Release::UntilChecked
            | Release::UntilEnded
            | Release::Replaced => false,
        };
        if claims && end == StepEnd::Answer {
            return Ended::Cut;
        }
        let drop_on_calls = match self.release {
            Release::Held
            | Release::Claimed
            | Release::UntilSentence
            | Release::UntilChecked
            | Release::UntilEnded
            | Release::Replaced => true,
            Release::Judging(_) => claims,
            Release::Open => false,
        };
        let rest = if self.release == Release::Held || (end == StepEnd::Calls && drop_on_calls) {
            let dropped = self.text.len() - self.sent;
            if dropped > 0 {
                // Its size only: the text is the user's conversation.
                tracing::debug!(bytes = dropped, "a step's text is not said");
            }
            None
        } else {
            self.take()
        };
        let rest = match end {
            StepEnd::Calls => self.lead.before_calls(rest),
            StepEnd::Answer => self.lead.at_answer(rest),
            StepEnd::Length => self.lead.whole(rest),
        };
        Ended::Kept {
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
