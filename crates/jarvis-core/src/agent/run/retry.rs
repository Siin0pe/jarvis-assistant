//! An answer that claimed an action or a refusal and called no tool, asked
//! again once in a turn (`claims::second_try`), and what each step then
//! shows. When the second try still calls no tool and claims an action, an
//! honest notice takes its place (JAR-425).

use jarvis_protocol::Thinking;

use super::super::claims::{self, Claim, Given, SECOND_TRY_THINKING_TOKENS, Watch};
use super::plan::PlanEnd;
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

    /// How the turn's first step thinks, `turn` being its own thinking: a
    /// short one makes the model call the tool that knows the figure.
    pub(super) fn first_thinking(&self, turn: Thinking) -> Thinking {
        if self.state == State::Checking && turn == Thinking::Off {
            Thinking::Budget(SECOND_TRY_THINKING_TOKENS)
        } else {
            turn
        }
    }

    /// The text of the next step: before any tool, a first step watches for
    /// any claim while thinking is off; a second try after a cut watches for
    /// action claims so a repeated false claim is never shown (while a true
    /// refusal passes through); a second try after a said answer is held.
    pub(super) fn step(&self, acted: bool, second: bool, thinking: Thinking) -> StepText {
        self.watched(acted, second, thinking).given(self.given)
    }

    /// What [`step`](Self::step) lets out and watches for.
    fn watched(&self, acted: bool, second: bool, thinking: Thinking) -> StepText {
        match self.state {
            State::UserRefused | State::SecondAfterRead => return StepText::held(),
            State::Checking | State::Counting => return StepText::until_checked(),
            State::SecondAfterCount => return StepText::until_ended(),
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
                | State::Done => StepText::new(false),
            };
        }
        let watch = (self.state == State::Idle && thinking == Thinking::Off).then_some(Watch::Any);
        StepText::of_step(false, false, watch)
    }

    /// A plan ended as `end`. After one refused whole, a claim is replaced by
    /// the honest notice, never asked again: a second try could show the same
    /// card twice. `changed`: a call that may change something ran.
    pub(super) fn after_plan(&mut self, end: PlanEnd, changed: bool) {
        self.changed |= changed;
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
    pub(super) fn after_opening(&mut self, end: Option<PlanEnd>) {
        match end {
            Some(end @ (PlanEnd::Ran | PlanEnd::Failed)) => {
                self.given = Given::Files;
                // With no file read, a calculation is still counted.
                let from_a_file = match self.state {
                    State::Checking => true,
                    State::Counting => end == PlanEnd::Ran,
                    _ => false,
                };
                if from_a_file {
                    self.state = State::Idle;
                }
            }
            Some(PlanEnd::UserRefused) => self.state = State::UserRefused,
            Some(PlanEnd::Refused | PlanEnd::Empty) | None => {}
        }
    }

    /// A step made a watched claim, or gave a figure to check, and called no
    /// tool, unsaid.
    pub(super) const fn after_cut(&mut self) -> Next {
        match self.state {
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
                let Some(second) = claims::second_try(text, self.given, thinking, false) else {
                    return Next::Finish;
                };
                let claimed_action = claims::claim(text, self.given) == Some(Claim::Action);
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
                if claims::claim(text, self.given) == Some(Claim::Action) {
                    Next::SayNotDone { after_text: said }
                } else {
                    Next::Finish
                }
            }
            State::SecondAfterSaid { claimed_action } => {
                self.state = State::Done;
                if claimed_action || claims::claim(text, self.given) == Some(Claim::Action) {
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
            | State::Done => Next::Finish,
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
