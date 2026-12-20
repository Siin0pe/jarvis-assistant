//! An answer that claimed an action and called no tool, asked again once in
//! a turn (`claims::second_try`), and what each step then shows.

use jarvis_protocol::Thinking;

use super::super::claims::{self, SECOND_TRY_THINKING_TOKENS};
use super::said::StepText;

/// Whether the turn asked an answer again, and whether that answer was said.
#[derive(Debug, Default)]
pub(super) struct Retry {
    asked: bool,
    first_said: bool,
}

impl Retry {
    /// The text of the next step: a first step is judged while an answer
    /// may still be asked again; the second try is held when the answer it
    /// replaces was said (`second`, the step thinks otherwise than the
    /// turn's `thinking`).
    pub(super) fn step(&self, acted: bool, second: bool, thinking: Thinking) -> StepText {
        let may_ask_again = !second && !acted && !self.asked && thinking == Thinking::Off;
        StepText::of_step(acted, second && self.first_said, may_ask_again)
    }

    /// The step claimed an action and called no tool, unsaid: the thinking
    /// to ask it again with.
    pub(super) const fn after_cut(&mut self) -> Thinking {
        self.asked = true;
        self.first_said = false;
        Thinking::Budget(SECOND_TRY_THINKING_TOKENS)
    }

    /// The step answered `text` with no call, `said` or not: the thinking to
    /// ask it again with, when it claimed an action and nothing ran or was
    /// asked again yet (`acted`).
    pub(super) fn after_answer(
        &mut self,
        text: &str,
        thinking: Thinking,
        acted: bool,
        said: bool,
    ) -> Option<Thinking> {
        let second = claims::second_try(text, thinking, acted || self.asked)?;
        self.asked = true;
        self.first_said = said;
        Some(second)
    }
}
