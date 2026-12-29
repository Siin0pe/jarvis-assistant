//! An answer that claimed an action or a refusal and called no tool, asked
//! again once in a turn (`claims.rs`), and what each step then shows. When no
//! tool did what it claims, one line after it says so (JAR-425): the answer
//! itself always stands (ADR-0192).
//!
//! While a plugin waits for the user's answer (`pending.rs`), an answer that
//! does not call the awaited tool is asked again once, unsaid; the second
//! one goes out, followed by the question again.

use jarvis_protocol::Thinking;

use super::super::claims::{self, Claim, Done, SECOND_TRY_THINKING_TOKENS, Watch};
use super::super::pending::Pending;
use super::plan::{Changed, PlanEnd};
use super::said::StepText;

/// Where the turn's single retry stands.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
enum State {
    /// No answer asked again yet.
    #[default]
    Idle,
    /// First answer was cut unseen and unheard; the second try runs now.
    SecondAfterCut,
    /// First answer already streamed (its claim came after sentence 1); the
    /// second try runs held, only for any tool it calls.
    SecondAfterSaid { claimed_action: bool },
    /// A rule refused the turn's last plan whole: an action claim reports what
    /// did not run (JAR-484), and is followed by the line, never asked again.
    Refused,
    /// The user said « not now » to linking an account, the turn's last
    /// plan. The request may go on without it (ADR-0134), but what the model
    /// then says is never shown: it tells of a success or a breakdown, or
    /// offers the same step again (JAR-500).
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
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Next {
    /// Ask the model again with `thinking`, ending the first answer with a
    /// newline when `add_newline` holds.
    AskAgain {
        thinking: Thinking,
        add_newline: bool,
    },
    /// No tool did what the answer claims: say that nothing was done, on a new
    /// line when `after_text` holds.
    SayNotDone { after_text: bool },
    /// Say `text`, an answer kept unsaid until then, followed by the line when
    /// `not_done` holds.
    SayKept { text: String, not_done: bool },
    /// The user refused the step: say that it is left undone.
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
    /// What the turn's calls changed.
    changed: Changed,
    /// Whether one of the turn's calls ran, or failed as it did.
    ran: bool,
    /// What was done before the model answers.
    done: Done,
    /// Whether the user asked for words, which may say « je » for another.
    for_words: bool,
    /// Whether the user heard a change claimed, which the second try may do.
    heard_change: bool,
    /// The first answer, while it is unsaid.
    first: Option<String>,
    /// The answer a plugin waited for when the turn began.
    pending: Option<Pending>,
}

impl Retry {
    /// The state of a turn that begins with the user's `request`, while
    /// `pending` is awaited, if anything.
    pub(super) fn new(request: &str, pending: Option<Pending>) -> Self {
        Self {
            state: if pending.is_some() {
                State::Awaiting
            } else {
                State::Idle
            },
            for_words: claims::asks_for_words(request),
            pending,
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

    /// The text of the next step.
    pub(super) fn step(&self, acted: bool, second: bool, thinking: Thinking) -> StepText {
        self.watched(acted, second, thinking)
            .judged(self.done, self.for_words)
    }

    /// The text of the next step: before any tool, a first step watches for
    /// any claim while thinking is off; a second try after a cut waits on an
    /// action claim, which its call may follow (while a true refusal streams);
    /// a second try after a said answer is held.
    fn watched(&self, acted: bool, second: bool, thinking: Thinking) -> StepText {
        match self.state {
            State::UserRefused | State::SecondAfterRead | State::Awaiting => {
                return StepText::held();
            }
            State::SecondAwaiting => return StepText::until_ended(),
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
    /// says is still judged: after a refusal, an awaited tool not called, or
    /// with no call that ran (`acted`) to back a claim. `after_cut` and
    /// `after_answer` then never ask again.
    pub(super) fn last_step(&mut self, acted: bool) -> Option<StepText> {
        match self.state {
            // No step is left to call the tool: this one is the second try.
            State::Awaiting => self.state = State::SecondAwaiting,
            State::SecondAwaiting
            | State::Refused
            | State::UserRefused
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
            State::Idle | State::SecondAfterCut | State::SecondAfterSaid { .. } | State::Done => {
                return None;
            }
        }
        Some(
            self.watched(false, true, Thinking::Off)
                .judged(self.done, self.for_words),
        )
    }

    /// Whether `text`, said after calls that only read, claims a change.
    pub(super) fn claims_unbacked(&self, text: &str) -> bool {
        self.changed == Changed::Nothing
            && claims::claims_an_action(text, Done::Read, self.for_words)
    }

    /// What `text` claims that nothing did before any tool of the model's ran.
    fn claimed(&self, text: &str) -> Option<Claim> {
        claims::claimed(text, self.done, self.for_words)
    }

    /// The awaited answer the turn still owes a reminder of, its wait not
    /// ended.
    pub(super) fn unanswered(&self) -> Option<&Pending> {
        self.pending.as_ref().filter(|pending| {
            !pending.reminded() && matches!(self.state, State::Awaiting | State::SecondAwaiting)
        })
    }

    /// A plan ended as `end`. After one a rule refused whole, a claim is
    /// followed by the line, never asked again: a second try could show the
    /// same card twice. `proposed`: the tools of the calls the gate
    /// reviewed. `changed`: what those that ran changed. Returns how
    /// the turn ends when the model is not to be asked again: the user said
    /// « non » to the plan.
    pub(super) fn after_plan(
        &mut self,
        proposed: &[String],
        end: PlanEnd,
        changed: Changed,
    ) -> Option<Next> {
        self.changed = self.changed.max(changed);
        let ran = matches!(end, PlanEnd::Failed | PlanEnd::Ran);
        self.ran |= ran;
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
            // What ran before is done: nothing says that nothing was.
            PlanEnd::Refused if self.changed == Changed::Something => self.state = State::Done,
            PlanEnd::Refused => {
                self.state = State::Refused;
                if self.ran && self.done == Done::Nothing {
                    self.done = Done::Refused;
                }
            }
            PlanEnd::UserRefused => return Some(Next::SayRefused),
            PlanEnd::NotNow => self.state = State::UserRefused,
            PlanEnd::Empty => {}
            PlanEnd::Ran | PlanEnd::Failed => {
                self.state = match self.state {
                    State::Refused | State::UserRefused | State::SecondAfterRead => State::Done,
                    state @ (State::Idle
                    | State::SecondAfterCut
                    | State::SecondAfterSaid { .. }
                    | State::Awaiting
                    | State::SecondAwaiting
                    | State::Done) => state,
                };
            }
        }
        None
    }

    /// The core opened the request's files, before the model's first step, and
    /// that plan ended as `end`; `None` when nothing was to open. It is no act
    /// of the model: « je déplace la photo » with no call is still asked again,
    /// but not what it tells of a file ([`Done::OpenedFiles`]). As another tool that
    /// ran, it ends the wait for an answer (ADR-0155). Files the user refused
    /// to open leave that wait; without one, what the model says of them is not
    /// shown, as for its own calls. Files a rule refused change nothing.
    pub(super) fn after_opening(&mut self, end: Option<PlanEnd>) {
        match end {
            Some(PlanEnd::Ran | PlanEnd::Failed) => {
                self.done = Done::OpenedFiles;
                if self.state == State::Awaiting {
                    self.state = State::Idle;
                }
            }
            Some(PlanEnd::UserRefused | PlanEnd::NotNow) if self.state != State::Awaiting => {
                self.state = State::UserRefused;
            }
            Some(PlanEnd::UserRefused | PlanEnd::NotNow | PlanEnd::Refused | PlanEnd::Empty)
            | None => {}
        }
    }

    /// A step answered `text`, a watched claim, and called no tool, unsaid.
    pub(super) fn after_cut(&mut self, text: String) -> Next {
        match self.state {
            State::SecondAwaiting => {
                self.state = State::Done;
                if self.pending.as_ref().is_some_and(Pending::reminded) {
                    Next::SayKept {
                        text,
                        not_done: true,
                    }
                } else {
                    Next::SayReminder { after_text: false }
                }
            }
            State::Idle => {
                self.state = State::SecondAfterCut;
                self.first = Some(text);
                Next::AskAgain {
                    thinking: Thinking::Budget(SECOND_TRY_THINKING_TOKENS),
                    add_newline: false,
                }
            }
            // No other step is cut (`watched`).
            State::Awaiting
            | State::UserRefused
            | State::SecondAfterCut
            | State::SecondAfterSaid { .. }
            | State::SecondAfterRead
            | State::Refused
            | State::Done => {
                self.state = State::Done;
                Next::SayKept {
                    text,
                    not_done: true,
                }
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
            let claimed = self.claimed(text) == Some(Claim::Action);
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
        // Its second try only read.
        if acted && self.heard_change && self.changed == Changed::Nothing {
            self.state = State::Done;
            return not_done(true, said);
        }
        if acted && self.state != State::Refused {
            return self.after_reading(text, thinking, said);
        }
        match self.state {
            State::Idle => {
                let Some(claim) = self.claimed(text) else {
                    return Next::Finish;
                };
                let claimed_action = claim == Claim::Action;
                if thinking != Thinking::Off {
                    // The model already thought.
                    self.state = State::Done;
                    return not_done(claimed_action, said);
                }
                self.state = State::SecondAfterSaid { claimed_action };
                self.heard_change = claimed_action && claims::claims_a_change(text, self.done);
                Next::AskAgain {
                    thinking: Thinking::Budget(SECOND_TRY_THINKING_TOKENS),
                    add_newline: said,
                }
            }
            State::SecondAfterCut | State::Refused => {
                self.state = State::Done;
                if text.trim().is_empty()
                    && let Some(first) = self.first.take()
                {
                    let not_done = self.claimed(&first) == Some(Claim::Action);
                    return Next::SayKept {
                        text: first,
                        not_done,
                    };
                }
                not_done(self.claimed(text) == Some(Claim::Action), said)
            }
            State::SecondAfterSaid { claimed_action } => {
                self.state = State::Done;
                // The newline was already emitted after the first answer.
                not_done(
                    claimed_action || self.claimed(text) == Some(Claim::Action),
                    false,
                )
            }
            // A question back or a true « je ne peux pas »: the model already
            // thought.
            State::UserRefused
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
        if self.pending.as_ref().is_some_and(Pending::reminded) {
            not_done(claimed, said)
        } else {
            Next::SayReminder { after_text: said }
        }
    }

    /// An answer after tools ran: asked again when they only read and it says
    /// Jarvis changed something, or announces a step it does not call. The
    /// second try has nothing to run twice. An answer already asked again is
    /// followed by the line.
    fn after_reading(&mut self, text: &str, thinking: Thinking, said: bool) -> Next {
        if !self.claims_unbacked(text) {
            return Next::Finish;
        }
        if thinking != Thinking::Off || self.state != State::Idle {
            self.state = State::Done;
            return not_done(true, said);
        }
        self.state = State::SecondAfterRead;
        self.heard_change = claims::claims_a_change(text, Done::Read);
        Next::AskAgain {
            thinking: Thinking::Budget(SECOND_TRY_THINKING_TOKENS),
            add_newline: said,
        }
    }
}

/// The end of an answer that stands: followed by the line when it `claimed` an
/// action.
fn not_done(claimed: bool, after_text: bool) -> Next {
    if claimed {
        Next::SayNotDone { after_text }
    } else {
        Next::Finish
    }
}
