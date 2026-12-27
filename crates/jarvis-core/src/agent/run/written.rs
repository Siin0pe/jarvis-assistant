//! What the plugins wrote for the user, said as it is (ADR-0166).
//!
//! The model copies a date wrong. So it reads the result and may still act;
//! once it only answers, its text is dropped, the plugins' words are said,
//! and it goes on from them as from its own: it adds what else was asked, or
//! nothing.

use jarvis_protocol::{ChatMessage, EngineEvent, RequestedToolCall};
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

use super::exact::{Exact, PlanWords};
use super::plan::Calls;
use super::retry::Next;
use super::said::StepText;
use super::stop::{Stop, emit};
use crate::SentenceSplitter;

/// Where the plugins' words stand in the turn.
#[derive(Default)]
pub(super) enum Written {
    /// None to say.
    #[default]
    Nothing,
    /// To say once the model calls nothing more.
    Waiting(Vec<Exact>),
    /// Said; the model goes on from them.
    Said {
        words: String,
        /// What the model asked in the text dropped for them, said if it
        /// adds nothing.
        question: Option<String>,
    },
}

impl Written {
    /// Notes what a plan wrote. After one whose `calls` did not all succeed,
    /// the model explains it itself.
    pub(super) fn note(&mut self, plan: PlanWords, calls: Calls) {
        let mut all = match std::mem::take(self) {
            Self::Waiting(before) => before,
            Self::Nothing | Self::Said { .. } => Vec::new(),
        };
        all.retain(|one| !(one.reads && plan.plugins.contains(&one.plugin)));
        all.extend(plan.exact);
        if calls != Calls::NotAllDone && !all.is_empty() {
            *self = Self::Waiting(all);
        }
    }

    /// The text of the next step, `otherwise` when no words stand.
    pub(super) fn step(&self, otherwise: impl FnOnce() -> StepText) -> StepText {
        match self {
            Self::Nothing => otherwise(),
            Self::Waiting(all) => StepText::replaced_by(words(all)),
            Self::Said { .. } => StepText::added(),
        }
    }

    /// Whether the next step goes on from words already said.
    pub(super) const fn are_said(&self) -> bool {
        matches!(self, Self::Said { .. })
    }

    /// The step wrote `text`, then asked for `tool_calls`: its message joins
    /// `messages`. Words already heard (`said` for those of this step) are
    /// part of it, and are not said again.
    pub(super) fn push_calls(
        &mut self,
        text: String,
        said: bool,
        tool_calls: Vec<RequestedToolCall>,
        messages: &mut Vec<ChatMessage>,
    ) {
        let text = match std::mem::take(self) {
            Self::Said { words, .. } => {
                // The step went on from this message: they are one.
                messages.pop();
                words + &text
            }
            Self::Waiting(all) if said => words(&all),
            waiting => {
                *self = waiting;
                text
            }
        };
        messages.push(ChatMessage::Assistant { text, tool_calls });
    }

    /// The step answered `text`, and `next` is what the loop makes of it.
    /// Words that wait are said, unless they went out already (`said`), and
    /// the model is asked to go on from them: returns whether to ask it. When
    /// the answer is judged wrong, they wait for the second try, or come
    /// before what Jarvis says of it.
    pub(super) async fn after_answer(
        &mut self,
        next: Next,
        text: &str,
        said: bool,
        messages: &mut Vec<ChatMessage>,
        cancel: &CancellationToken,
        events: &mpsc::Sender<EngineEvent>,
    ) -> Result<bool, Stop> {
        let all = match std::mem::take(self) {
            Self::Nothing => return Ok(false),
            Self::Said { question, .. } => {
                if let Some(question) = question.filter(|_| !said && next == Next::Finish) {
                    let line = format!("\n{question}");
                    emit(events, cancel, EngineEvent::TextDelta(line)).await?;
                }
                return Ok(false);
            }
            Self::Waiting(all) => all,
        };
        if !said && matches!(next, Next::AskAgain { .. }) {
            *self = Self::Waiting(all);
            return Ok(false);
        }
        let words = words(&all);
        if !said {
            let end = if next == Next::Finish { "" } else { "\n" };
            let out = format!("{words}{end}");
            emit(events, cancel, EngineEvent::TextDelta(out)).await?;
        }
        messages.push(ChatMessage::Assistant {
            text: words.clone(),
            tool_calls: Vec::new(),
        });
        if next != Next::Finish {
            return Ok(false);
        }
        *self = Self::Said {
            words,
            question: last_question(text),
        };
        Ok(true)
    }

    /// The turn can ask the model nothing more: the words that still wait.
    pub(super) fn into_waiting(self) -> Option<String> {
        match self {
            Self::Waiting(all) => Some(words(&all)),
            Self::Nothing | Self::Said { .. } => None,
        }
    }
}

fn words(all: &[Exact]) -> String {
    let texts: Vec<&str> = all.iter().map(|one| one.text.as_str()).collect();
    texts.join("\n")
}

/// The question `text` ends on: « Lequel veux-tu annuler ? ».
fn last_question(text: &str) -> Option<String> {
    let mut splitter = SentenceSplitter::new();
    let mut sentences = splitter.feed(text);
    sentences.extend(splitter.flush());
    sentences
        .pop()
        .filter(|last| last.trim_end().ends_with('?'))
}
