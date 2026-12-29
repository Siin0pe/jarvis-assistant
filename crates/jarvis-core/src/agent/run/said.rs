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
//! first words may begin a watched claim (`claims.rs`): a wait there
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
//! The model still reads its whole text in the conversation: only what the
//! user sees and hears is cut.

use super::super::claims::{self, Claim, Done, Watch};
use crate::SentenceSplitter;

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
    /// dropped when tool calls follow it. When none does, a first try is cut,
    /// and a second try goes out.
    Claimed(Watch),
    /// Nothing goes out: the second try of an answer already said.
    Held,
    /// The plugins' words are said in place of the step's
    /// (`StepText::replaced_by`).
    Replaced,
    /// Nothing goes out until the step ends: the second try of an awaited
    /// tool, whose action claims are cut.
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
    /// The step made a watched claim and called no tool: nothing of this text
    /// went out, and the loop asks again.
    Cut(String),
}

/// The text of one step, and how much of it went out.
pub(super) struct StepText {
    /// Everything the model wrote in this step.
    text: String,
    /// Bytes of `text` already sent.
    sent: usize,
    release: Release,
    splitter: SentenceSplitter,
    /// What was done before the step, and whether the user asked for words:
    /// its claims are read against both.
    done: Done,
    for_words: bool,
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
            done: Done::default(),
            for_words: false,
            instead: None,
            adds: false,
        }
    }

    /// This step, its claims read against what was `done` before it, and
    /// whether the user asked for words.
    pub(super) fn judged(self, done: Done, for_words: bool) -> Self {
        Self {
            done,
            for_words,
            ..self
        }
    }

    /// Whether `text`, this step's or its first sentence, makes a claim that
    /// `watch` waits for.
    fn claims(&self, text: &str, watch: Watch) -> bool {
        match claims::claimed(text, self.done, self.for_words) {
            Some(Claim::Action) => true,
            Some(Claim::Refusal) => watch == Watch::Any,
            None => false,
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

    /// The second try of an answer already said: nothing of it goes out.
    pub(super) fn held() -> Self {
        Self::with(Release::Held)
    }

    /// The second try of an awaited tool (`Release::UntilEnded`).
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
                Some(first) if self.claims(first, watch) => Release::Claimed(watch),
                None if claims::could_begin(&self.text, watch) => Release::Judging(watch),
                Some(_) | None => Release::Open,
            },
            unchanged => unchanged,
        };
        match self.release {
            Release::Open => self.take(),
            Release::UntilSentence
            | Release::Judging(_)
            | Release::Claimed(_)
            | Release::Held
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
        if self.release == Release::UntilEnded {
            if end == StepEnd::Calls {
                self.text.clear();
            } else if self.claims(&self.text, Watch::ActionOnly) {
                return Ended::Cut(self.text);
            }
        }
        let claims = match self.release {
            // Its end may do what its first sentence says (« J'ai corrigé ton
            // texte. Le voici : … »).
            Release::Claimed(watch) | Release::Judging(watch) => self.claims(&self.text, watch),
            Release::Open
            | Release::UntilSentence
            | Release::Held
            | Release::UntilEnded
            | Release::Replaced => false,
        };
        let first_try = matches!(
            self.release,
            Release::Claimed(Watch::Any) | Release::Judging(Watch::Any)
        );
        if claims && first_try && end == StepEnd::Answer {
            return Ended::Cut(self.text);
        }
        let drop_on_calls = match self.release {
            Release::Held
            | Release::Claimed(_)
            | Release::UntilSentence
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
