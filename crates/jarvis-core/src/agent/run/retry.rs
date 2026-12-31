//! The one case where an answer with no call is asked again: while a plugin
//! waits for the user's answer (`pending.rs`), an answer that does not call
//! the awaited tool is asked again once, unsaid; the second one goes out,
//! followed by the question again. What an answer says never has it cut nor
//! asked again.

use jarvis_protocol::Thinking;

use super::super::pending::Pending;
use super::plan::PlanEnd;
use super::said::StepText;

/// Thinking tokens of the second try (`docs/rules/numbers.md`).
const SECOND_TRY_THINKING_TOKENS: u32 = 32;

/// Where the turn stands with an answer that called no tool.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
enum State {
    /// The answer stands as it is.
    #[default]
    Idle,
    /// The user said « not now » to linking an account, the turn's last
    /// plan. The request may go on without it (ADR-0134), but what the model
    /// then says is never shown: it tells of a success or a breakdown, or
    /// offers the same step again (JAR-500).
    UserRefused,
    /// A plugin waits for the user's answer: nothing is said until the step
    /// calls its tool.
    Awaiting,
    /// The awaited tool was not called; the second try runs, its text said
    /// only once it ends.
    SecondAwaiting,
}

/// What the loop does after a step that called no tool.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Next {
    /// Ask the model again with `thinking`.
    AskAgain { thinking: Thinking },
    /// The user refused the step: say that it is left undone.
    SayRefused,
    /// The second try still did not call the awaited tool: say the answer is
    /// not taken and the question again, starting with a newline when
    /// `after_text` holds.
    SayReminder { after_text: bool },
    /// The answer stands as is; end the turn.
    Finish,
}

/// Tracks what the turn holds an answer with no call to.
#[derive(Debug, Default)]
pub(super) struct Retry {
    state: State,
    /// The answer a plugin waited for when the turn began.
    pending: Option<Pending>,
}

impl Retry {
    /// The state of a turn that begins while `pending` is awaited.
    pub(super) fn awaiting(pending: Pending) -> Self {
        Self {
            state: State::Awaiting,
            pending: Some(pending),
        }
    }

    /// What is awaited, if the turn began awaiting it.
    pub(super) fn pending(&self) -> Option<&Pending> {
        self.pending.as_ref()
    }

    /// The message the next step reads besides the conversation, if any.
    pub(super) fn second_try_line(&self) -> Option<String> {
        self.pending
            .as_ref()
            .filter(|_| self.state == State::SecondAwaiting)
            .map(Pending::second_try_line)
    }

    /// The text of the next step, `acted` when a tool ran in the turn.
    pub(super) fn step(&self, acted: bool) -> StepText {
        match self.state {
            State::UserRefused | State::Awaiting => StepText::held(),
            State::SecondAwaiting => StepText::until_ended(),
            State::Idle => StepText::new(acted),
        }
    }

    /// The text of the last step of a turn ended on a repetition, when what it
    /// says is still held back: after a « not now », or an awaited tool not
    /// called. `after_answer` then never asks again.
    pub(super) fn last_step(&mut self) -> Option<StepText> {
        match self.state {
            // No step is left to call the tool: this one is the second try.
            State::Awaiting => self.state = State::SecondAwaiting,
            State::SecondAwaiting | State::UserRefused => {}
            State::Idle => return None,
        }
        Some(self.step(false))
    }

    /// The awaited answer the turn still owes a reminder of, its wait not
    /// ended.
    pub(super) fn unanswered(&self) -> Option<&Pending> {
        self.pending.as_ref().filter(|pending| {
            !pending.reminded() && matches!(self.state, State::Awaiting | State::SecondAwaiting)
        })
    }

    /// A plan ended as `end`. `proposed`: the tools of the calls the gate
    /// reviewed. Returns how the turn ends when the model is not to be asked
    /// again: the user said « non » to the plan.
    pub(super) fn after_plan(&mut self, proposed: &[String], end: PlanEnd) -> Option<Next> {
        let ran = matches!(end, PlanEnd::Failed | PlanEnd::Ran);
        if self
            .pending
            .as_ref()
            .is_some_and(|pending| pending.ended_by(proposed, ran))
        {
            self.state = match self.state {
                State::Awaiting | State::SecondAwaiting => State::Idle,
                state @ (State::Idle | State::UserRefused) => state,
            };
        }
        match end {
            // Never asked again: a second try could show the same card twice.
            PlanEnd::Refused => self.state = State::Idle,
            PlanEnd::UserRefused => return Some(Next::SayRefused),
            PlanEnd::NotNow => self.state = State::UserRefused,
            PlanEnd::Ran | PlanEnd::Failed if self.state == State::UserRefused => {
                self.state = State::Idle;
            }
            PlanEnd::Empty | PlanEnd::Ran | PlanEnd::Failed => {}
        }
        None
    }

    /// A step answered with no call, its text `said` or not; `thinking` is the
    /// turn's.
    pub(super) fn after_answer(&mut self, thinking: Thinking, said: bool) -> Next {
        match self.state {
            // Whatever ran before (`ended_by`): a tool only loaded did nothing.
            State::Awaiting => {
                self.state = State::SecondAwaiting;
                Next::AskAgain {
                    thinking: if thinking == Thinking::Off {
                        Thinking::Budget(SECOND_TRY_THINKING_TOKENS)
                    } else {
                        thinking
                    },
                }
            }
            // The second try, without the call: the question again, unless it
            // was just said.
            State::SecondAwaiting => {
                self.state = State::Idle;
                if self.pending.as_ref().is_some_and(Pending::reminded) {
                    Next::Finish
                } else {
                    Next::SayReminder { after_text: said }
                }
            }
            State::UserRefused => {
                self.state = State::Idle;
                Next::SayRefused
            }
            State::Idle => Next::Finish,
        }
    }
}
