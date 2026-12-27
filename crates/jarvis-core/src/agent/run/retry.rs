//! An answer that claimed an action or a refusal and called no tool, asked
//! again once in a turn (`claims::second_try`), and what each step then
//! shows. When the second try still calls no tool and claims an action, an
//! honest notice takes its place (JAR-425).
//!
//! While a plugin waits for the user's answer (`pending.rs`), an answer that
//! does not call the awaited tool is asked again once, unsaid; the second
//! one goes out, followed by the question again.

use jarvis_protocol::Thinking;

use super::super::claims::{self, Claim, Given, SECOND_TRY_THINKING_TOKENS, Watch};
use super::super::pending::Pending;
use super::plan::{Calls, PlanEnd, PlanOutcome};
use super::said::StepText;

/// Where the turn's single retry stands.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
enum State {
    /// No answer asked again yet.
    #[default]
    Idle,
    /// The request asks for a figure that changes, and no tool ran yet: an
    /// answer that gives one comes from memory (JAR-507).
    Checking,
    /// The request asks for a calculation, and no tool gave one yet: a figure is
    /// counted by the model, and asked again once (JAR-567).
    Counting,
    /// First answer was cut unseen and unheard; the second try runs now.
    SecondAfterCut,
    /// The model counted by itself; the second try runs now, and its answer
    /// stands.
    SecondAfterCount,
    /// First answer already streamed (its claim came after sentence 1); the
    /// second try runs held, only for any tool it calls.
    SecondAfterSaid { claimed_action: bool },
    /// A rule refused the turn's last plan whole: an action claim would
    /// report what did not run (JAR-484).
    Refused,
    /// The user refused the turn's last plan. What the model then says is
    /// never shown: whatever the tool's result asks, it tells of a success
    /// or a breakdown, or offers the same step again (JAR-500).
    UserRefused,
    /// The first answer said Jarvis changed something (JAR-502) or was about
    /// to do something (JAR-527), after tools that only read; the second try
    /// runs held, only for any tool it calls.
    SecondAfterRead,
    /// A plugin waits for the user's answer: nothing is said until the step
    /// calls its tool.
    Awaiting,
    /// The awaited tool was not called; the second try runs, its text said
    /// only once it ends.
    SecondAwaiting,
    /// Second try ended.
    Done,
}

/// What the loop does after a step that called no tool (cut or answered).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Next {
    /// Ask the model again with `thinking`, ending the first answer with a
    /// newline when `add_newline` holds.
    AskAgain {
        thinking: Thinking,
        add_newline: bool,
    },
    /// Second try still called no tool after an action claim: emit an honest
    /// notice, starting with a newline when `after_text` holds.
    SayNotDone { after_text: bool },
    /// The model gave from memory a figure that changes: say it is not
    /// checked, in its place.
    SayNotChecked,
    /// The user refused the step, and the model called nothing else: say
    /// that it is left undone.
    SayRefused,
    /// The second try still did not call the awaited tool: say the answer is
    /// not taken and the question again, starting with a newline when
    /// `after_text` holds.
    SayReminder { after_text: bool },
    /// The answer stands as is; end the turn.
    Finish,
}

/// Tracks the turn's single retry of an answer that called no tool.
#[derive(Debug, Default)]
pub(super) struct Retry {
    state: State,
    /// Whether a call that may change something ran in the turn.
    changed: bool,
    /// What the model was given before it answers.
    given: Given,
    /// How the turn's calls went so far, those that opened its files included.
    calls: Calls,
    /// Whether a call of the model's was not done.
    missed: bool,
    /// The answer a plugin waited for when the turn began.
    pending: Option<Pending>,
}

impl Retry {
    /// The state of a turn that asks for a figure that changes.
    pub(super) fn checking() -> Self {
        Self {
            state: State::Checking,
            ..Self::default()
        }
    }

    /// The state of a turn that asks for a calculation.
    pub(super) fn counting() -> Self {
        Self {
            state: State::Counting,
            ..Self::default()
        }
    }

    /// The state of a turn that begins while `pending` is awaited.
    pub(super) fn awaiting(pending: Pending) -> Self {
        Self {
            state: State::Awaiting,
            pending: Some(pending),
            ..Self::default()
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

    /// How the turn's first step thinks, `turn` being its own thinking: a
    /// short one makes the model call the tool that knows the figure.
    pub(super) fn first_thinking(&self, turn: Thinking) -> Thinking {
        if self.state == State::Checking && turn == Thinking::Off {
            Thinking::Budget(SECOND_TRY_THINKING_TOKENS)
        } else {
            turn
        }
    }

    /// Calls of the model's went as `calls`.
    pub(super) fn note_calls(&mut self, calls: Calls) {
        self.calls = self.calls.max(calls);
        self.missed |= calls == Calls::NotAllDone;
    }

    /// What an answer is read against. Once an act was done, « le rappel est
    /// bien programmé, mais Spotify est bloqué » is true.
    fn given(&self) -> Given {
        if self.given == Given::Files && self.missed && !self.changed {
            Given::FilesThenFailure
        } else {
            self.given
        }
    }

    /// The text of the next step, which knows whether every call succeeded.
    pub(super) fn step(&self, acted: bool, second: bool, thinking: Thinking) -> StepText {
        self.watched(acted, second, thinking)
            .given(self.given())
            .after_success(self.calls == Calls::AllDone)
    }

    /// The text of the next step: before any tool, a first step watches for
    /// any claim while thinking is off; a second try after a cut watches for
    /// action claims so a repeated false claim is never shown (while a true
    /// refusal passes through); a second try after a said answer is held.
    fn watched(&self, acted: bool, second: bool, thinking: Thinking) -> StepText {
        match self.state {
            State::UserRefused | State::SecondAfterRead | State::Awaiting => {
                return StepText::held();
            }
            State::SecondAwaiting | State::SecondAfterCount => return StepText::until_ended(),
            State::Checking | State::Counting => return StepText::until_checked(),
            State::Refused => return StepText::of_step(false, false, Some(Watch::ActionOnly)),
            State::Idle | State::SecondAfterCut | State::SecondAfterSaid { .. } | State::Done => {}
        }
        if acted {
            return StepText::new(true);
        }
        if second {
            return match self.state {
                State::SecondAfterSaid { .. } => StepText::held(),
                State::SecondAfterCut => StepText::of_step(false, false, Some(Watch::ActionOnly)),
                State::Idle
                | State::Checking
                | State::Counting
                | State::SecondAfterCount
                | State::Refused
                | State::UserRefused
                | State::SecondAfterRead
                | State::Awaiting
                | State::SecondAwaiting
                | State::Done => StepText::new(false),
            };
        }
        let watch = (self.state == State::Idle && thinking == Thinking::Off).then_some(Watch::Any);
        StepText::of_step(false, false, watch)
    }

    /// The text of the last step of a turn ended on a repetition, when what it
    /// says is still held back: after a refusal, a figure not checked, an
    /// awaited tool not called, or with no call that ran (`acted`) to back a
    /// claim. `after_cut` and `after_answer` then never ask again.
    pub(super) fn last_step(&mut self, acted: bool) -> Option<StepText> {
        match self.state {
            // No step is left to call the tool: this one is the second try.
            State::Awaiting => self.state = State::SecondAwaiting,
            State::SecondAwaiting
            | State::Refused
            | State::UserRefused
            | State::Checking
            | State::SecondAfterRead => {}
            // The claim already said is still to be answered.
            State::SecondAfterSaid {
                claimed_action: true,
            } if !acted => {}
            State::Idle | State::SecondAfterCut | State::SecondAfterSaid { .. } | State::Done
                if !acted =>
            {
                self.state = State::SecondAfterCut;
            }
            State::Idle
            | State::Counting
            | State::SecondAfterCut
            | State::SecondAfterCount
            | State::SecondAfterSaid { .. }
            | State::Done => return None,
        }
        Some(self.watched(false, true, Thinking::Off).given(self.given()))
    }

    /// Whether `text`, said after calls that only read, claims a change: the
    /// case `after_reading` asks again, with no step left to do it here.
    pub(super) fn claims_unbacked(&self, text: &str) -> bool {
        self.state == State::Idle && !self.changed && claims::says_it_changed(text)
    }

    /// A plan ended as `outcome` says. After one refused whole, a claim is replaced by
    /// the honest notice, never asked again: a second try could show the same
    /// card twice. `proposed`: the tools of the calls the gate reviewed.
    pub(super) fn after_plan(&mut self, proposed: &[String], outcome: &PlanOutcome) {
        let end = outcome.end;
        self.note_calls(outcome.calls);
        self.changed |= outcome.changed;
        let ran = matches!(end, PlanEnd::Failed | PlanEnd::Ran);
        if self
            .pending
            .as_ref()
            .is_some_and(|pending| pending.ended_by(proposed, ran))
        {
            self.state = match self.state {
                State::Awaiting => State::Idle,
                State::SecondAwaiting => State::Done,
                state => state,
            };
        }
        match end {
            PlanEnd::Refused => self.state = State::Refused,
            PlanEnd::UserRefused => self.state = State::UserRefused,
            PlanEnd::Empty => {}
            PlanEnd::Ran | PlanEnd::Failed => {
                self.state = match self.state {
                    State::Refused | State::UserRefused | State::SecondAfterRead => State::Done,
                    // Written wrong: the calculation is still to be worked out.
                    state @ (State::Counting | State::SecondAfterCount)
                        if end == PlanEnd::Failed =>
                    {
                        state
                    }
                    State::Checking | State::Counting | State::SecondAfterCount => State::Idle,
                    state @ (State::Idle
                    | State::SecondAfterCut
                    | State::SecondAfterSaid { .. }
                    | State::Awaiting
                    | State::SecondAwaiting
                    | State::Done) => state,
                };
            }
        }
    }

    /// The core opened the request's files, before the model's first step. It
    /// is no act of the model: « je déplace la photo » with no call is still
    /// asked again, but not what it tells of a file ([`Given::Files`]). A
    /// figure may now come from a file (« le prix sur ce ticket »), so it is
    /// no longer taken for one from memory, nor for one the model counted;
    /// and what the model says of files the user refused to open is not
    /// shown, as for its own calls. Files a rule refused change nothing else.
    /// `calls` count as the model's own do. As another tool that ran, they end
    /// the wait for an answer (ADR-0155); files the user refused to open leave
    /// it, whatever they answered beside.
    pub(super) fn after_opening(&mut self, end: Option<PlanEnd>, calls: Calls) {
        self.calls = self.calls.max(calls);
        match end {
            Some(end @ (PlanEnd::Ran | PlanEnd::Failed)) => {
                self.given = Given::Files;
                // With no file read, a calculation is still counted.
                let settled = match self.state {
                    State::Checking | State::Awaiting => true,
                    State::Counting => end == PlanEnd::Ran,
                    _ => false,
                };
                if settled {
                    self.state = State::Idle;
                }
            }
            Some(PlanEnd::UserRefused) if self.state != State::Awaiting => {
                self.state = State::UserRefused;
            }
            Some(PlanEnd::UserRefused | PlanEnd::Refused | PlanEnd::Empty) | None => {}
        }
    }

    /// A step made a watched claim, or gave a figure to check, and called no
    /// tool, unsaid.
    pub(super) fn after_cut(&mut self) -> Next {
        match self.state {
            State::Awaiting => self.ask_awaited(Thinking::Off),
            State::SecondAwaiting => self.after_second_awaiting(true, false),
            State::Idle | State::Counting => {
                self.state = match self.state {
                    State::Counting => State::SecondAfterCount,
                    _ => State::SecondAfterCut,
                };
                Next::AskAgain {
                    thinking: Thinking::Budget(SECOND_TRY_THINKING_TOKENS),
                    add_newline: false,
                }
            }
            State::Checking => {
                self.state = State::Done;
                Next::SayNotChecked
            }
            State::UserRefused => {
                self.state = State::Done;
                Next::SayRefused
            }
            State::SecondAfterCut
            | State::SecondAfterCount
            | State::SecondAfterSaid { .. }
            | State::SecondAfterRead
            | State::Refused
            | State::Done => {
                self.state = State::Done;
                Next::SayNotDone { after_text: false }
            }
        }
    }

    /// A step answered `text` with no call, `said` or not.
    pub(super) fn after_answer(
        &mut self,
        text: &str,
        thinking: Thinking,
        acted: bool,
        said: bool,
    ) -> Next {
        // Whatever ran before (`ended_by`), `acted` included: a tool only
        // loaded did nothing.
        if self.state == State::Awaiting {
            return self.ask_awaited(thinking);
        }
        if self.state == State::SecondAwaiting {
            let claimed = claims::claim_given(text, self.given()) == Some(Claim::Action);
            return self.after_second_awaiting(claimed, said);
        }
        if self.state == State::UserRefused {
            self.state = State::Done;
            return Next::SayRefused;
        }
        if self.state == State::SecondAfterRead {
            self.state = State::Done;
            // The newline was already emitted after the first answer.
            return Next::SayNotDone { after_text: false };
        }
        if acted && self.state != State::Refused {
            return self.after_reading(text, thinking, said);
        }
        match self.state {
            State::Idle | State::Counting => {
                let Some(second) = claims::second_try(text, self.given(), thinking, false) else {
                    return Next::Finish;
                };
                let claimed_action = claims::claim_given(text, self.given()) == Some(Claim::Action);
                self.state = if said {
                    State::SecondAfterSaid { claimed_action }
                } else {
                    // Jarvis had said it all (`run/sight.rs`): the second try
                    // is the answer the user reads.
                    State::SecondAfterCut
                };
                Next::AskAgain {
                    thinking: second,
                    add_newline: said,
                }
            }
            State::SecondAfterCut | State::Refused => {
                self.state = State::Done;
                if claims::claim_given(text, self.given()) == Some(Claim::Action) {
                    Next::SayNotDone { after_text: said }
                } else {
                    Next::Finish
                }
            }
            State::SecondAfterSaid { claimed_action } => {
                self.state = State::Done;
                if claimed_action || claims::claim_given(text, self.given()) == Some(Claim::Action)
                {
                    // The newline was already emitted after the first answer.
                    Next::SayNotDone { after_text: false }
                } else {
                    Next::Finish
                }
            }
            // With no figure in it, a question back or a true « je ne peux
            // pas »: the model already thought.
            State::Checking
            | State::SecondAfterCount
            | State::UserRefused
            | State::SecondAfterRead
            | State::Awaiting
            | State::SecondAwaiting
            | State::Done => Next::Finish,
        }
    }

    /// The second try of an answer that did not call the awaited tool.
    fn ask_awaited(&mut self, turn: Thinking) -> Next {
        self.state = State::SecondAwaiting;
        Next::AskAgain {
            thinking: if turn == Thinking::Off {
                Thinking::Budget(SECOND_TRY_THINKING_TOKENS)
            } else {
                turn
            },
            add_newline: false,
        }
    }

    /// The end of that second try, without the call: the question again,
    /// unless it was just said; then only a claimed action is answered.
    fn after_second_awaiting(&mut self, claimed: bool, said: bool) -> Next {
        self.state = State::Done;
        if !self.pending.as_ref().is_some_and(Pending::reminded) {
            Next::SayReminder { after_text: said }
        } else if claimed {
            Next::SayNotDone { after_text: said }
        } else {
            Next::Finish
        }
    }

    /// An answer after tools ran: asked again when they only read and it says
    /// Jarvis changed something, or announces a step it does not call. The second try has nothing to run twice.
    fn after_reading(&mut self, text: &str, thinking: Thinking, said: bool) -> Next {
        let false_claim = self.state == State::Idle
            && !self.changed
            && thinking == Thinking::Off
            && (claims::says_it_changed(text) || claims::announces(text));
        if !false_claim {
            return Next::Finish;
        }
        self.state = State::SecondAfterRead;
        Next::AskAgain {
            thinking: Thinking::Budget(SECOND_TRY_THINKING_TOKENS),
            add_newline: said,
        }
    }
}
