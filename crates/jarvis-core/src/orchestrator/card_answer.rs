//! The card the running turn waits on, answered in words, said or typed
//! (ADR-0106, ADR-0130).

use jarvis_protocol::{Lang, Timestamp, ToolPlan, UserDecision};

use super::Orchestrator;
use super::confirmation::Confirmation;
use super::ports::SpokenAnswer;
use crate::DirectCommand;
use crate::direct_command::{Refusal, StepVerb, only_does};

impl Orchestrator {
    /// The plan of the card the running turn waits on, if any. The cards
    /// come first: asked for while a turn is being ended, the running turn
    /// makes its caller wait, and the voice's next events behind it.
    pub(super) async fn open_card(&self) -> Option<ToolPlan> {
        let card = self.cards.pending().into_iter().next()?;
        self.running_turn().await.map(|_| card.plan)
    }

    /// The refusal `text` is to the open card: « annule », « laisse
    /// tomber ». With no card open, these words are not one.
    pub(super) async fn refusal(&self, text: &str) -> Option<Refusal> {
        let refusal = Refusal::recognize(text)?;
        self.open_card().await.map(|_| refusal)
    }

    /// Refuses the open card. « annule » said to a card that asks to cancel
    /// something may as well accept: it stays open, and Jarvis says that he
    /// did not understand.
    pub(super) async fn refuse_card(&self, refusal: Refusal, lang: Lang) {
        if refusal == Refusal::Cancel
            && let Some(plan) = self.open_card().await
            && only_does(&plan, StepVerb::Cancel)
        {
            self.confirm(Confirmation::Unclear, lang);
            return;
        }
        if self.decide_card(DirectCommand::No, None).await != Some(SpokenAnswer::Decided) {
            tracing::debug!("a refusal came as its card closed");
        }
    }

    /// Answers the card the running turn waits on with `command`, a « oui »,
    /// a « non » or a step confirmed; `None` when no turn runs, or for
    /// any other command.
    ///
    /// A « oui » said, its speech ended at `said_at_ms`, before the card
    /// asked is for an earlier one, whose transcript comes late: it answers
    /// nothing, as one said with no card open. A « non » always counts.
    pub(super) async fn decide_card(
        &self,
        command: DirectCommand,
        said_at_ms: Option<Timestamp>,
    ) -> Option<SpokenAnswer> {
        let (decision, verb) = match command {
            DirectCommand::Yes => (UserDecision::AllowOnce, None),
            DirectCommand::No => (UserDecision::Deny, None),
            DirectCommand::ConfirmStep(verb) => (UserDecision::AllowOnce, Some(verb)),
            DirectCommand::Interrupt
            | DirectCommand::CloseFollowUp
            | DirectCommand::Pause
            | DirectCommand::EndSession
            | DirectCommand::Repeat
            | DirectCommand::Shorter
            | DirectCommand::NewConversation
            | DirectCommand::MuteVoice
            | DirectCommand::UnmuteVoice
            | DirectCommand::Relaunch
            | DirectCommand::Presence => return None,
        };
        let turn_id = self.running_turn().await?;
        if decision != UserDecision::Deny
            && let Some(said_at_ms) = said_at_ms
            && let Some(card) = self.open_card().await
            && !self.shared.lock().said.asked_by(&card.id, said_at_ms)
        {
            tracing::debug!("yes said before the card asked: ignored");
            return Some(SpokenAnswer::NoCard);
        }
        let heard = self.shared.lock().said.heard_plans(&turn_id);
        let answer = match verb {
            None => self.cards.decide_open(&turn_id, decision, &heard),
            Some(verb) => self.cards.confirm_step(&turn_id, verb, &heard),
        };
        if answer == SpokenAnswer::Decided {
            self.listen.on_activity().await;
        }
        Some(answer)
    }
}
