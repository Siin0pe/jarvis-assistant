//! An answer that claimed an action or a refusal and called no tool, asked
//! again once in a turn (`claims::second_try`), and what each step then
//! shows. When the second try still calls no tool and claims an action, an
//! honest notice takes its place (JAR-425).

use jarvis_protocol::Thinking;

use super::super::claims::{self, Claim, SECOND_TRY_THINKING_TOKENS, Watch};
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
    /// The answer stands as is; end the turn.
    Finish,
}

/// Tracks the turn's single retry of an answer that called no tool.
#[derive(Debug, Default)]
pub(super) struct Retry {
    state: State,
}

impl Retry {
    /// The text of the next step: before any tool, a first step watches for
    /// any claim while thinking is off; a second try after a cut watches for
    /// action claims so a repeated false claim is never shown (while a true
    /// refusal passes through); a second try after a said answer is held.
    pub(super) fn step(&self, acted: bool, second: bool, thinking: Thinking) -> StepText {
        if acted {
            return StepText::new(true);
        }
        if second {
            return match self.state {
                State::SecondAfterSaid { .. } => StepText::held(),
                State::SecondAfterCut => StepText::of_step(false, false, Some(Watch::ActionOnly)),
                State::Idle | State::Done => StepText::new(false),
            };
        }
        let watch = (self.state == State::Idle && thinking == Thinking::Off).then_some(Watch::Any);
        StepText::of_step(false, false, watch)
    }

    /// A step made a watched claim and called no tool, unsaid.
    pub(super) const fn after_cut(&mut self) -> Next {
        match self.state {
            State::Idle => {
                self.state = State::SecondAfterCut;
                Next::AskAgain {
                    thinking: Thinking::Budget(SECOND_TRY_THINKING_TOKENS),
                    add_newline: false,
                }
            }
            State::SecondAfterCut | State::SecondAfterSaid { .. } | State::Done => {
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
        if acted {
            return Next::Finish;
        }
        match self.state {
            State::Idle => {
                let Some(second) = claims::second_try(text, thinking, false) else {
                    return Next::Finish;
                };
                let claimed_action = claims::claim(text) == Some(Claim::Action);
                self.state = State::SecondAfterSaid { claimed_action };
                Next::AskAgain {
                    thinking: second,
                    add_newline: said,
                }
            }
            State::SecondAfterCut => {
                self.state = State::Done;
                if claims::claim(text) == Some(Claim::Action) {
                    Next::SayNotDone { after_text: said }
                } else {
                    Next::Finish
                }
            }
            State::SecondAfterSaid { claimed_action } => {
                self.state = State::Done;
                if claimed_action || claims::claim(text) == Some(Claim::Action) {
                    // The newline was already emitted after the first answer.
                    Next::SayNotDone { after_text: false }
                } else {
                    Next::Finish
                }
            }
            State::Done => Next::Finish,
        }
    }
}
