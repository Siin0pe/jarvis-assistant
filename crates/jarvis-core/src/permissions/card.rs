//! The validation card of a plan (ADR-0010): opened by the gate's review,
//! answered by `permission.decide` or a spoken « oui » / « non » (JAR-114),
//! closed whichever way the wait ends.

use jarvis_protocol::{
    CommandError, Event, PermissionRequest, PlanId, ToolCallId, ToolPlan, TurnId, UserDecision,
};
use tokio::sync::oneshot;
use tokio_util::sync::CancellationToken;

use super::PermissionGate;
use crate::orchestrator::{Cards, SpokenAnswer};

/// An open card: its calls, and where its answer goes.
#[derive(Debug)]
pub(super) struct Card {
    /// The turn that waits on it: a spoken « oui » answers its card.
    turn_id: TurnId,
    /// The card names untrusted sources (ADR-0030): a spoken « oui »,
    /// given without seeing them, does not answer it.
    untrusted: bool,
    calls: Vec<ToolCallId>,
    answer: oneshot::Sender<Answer>,
}

#[derive(Debug)]
pub(super) struct Answer {
    pub(super) decision: UserDecision,
    pub(super) rejected: Vec<ToolCallId>,
}

impl PermissionGate {
    /// Opens the card of `plan` for the calls `to_validate`, and waits for
    /// its answer; `None` when the turn ends first. The card is closed
    /// whichever way this ends, even when the wait is dropped.
    pub(super) async fn ask(
        &self,
        turn_id: &TurnId,
        plan: &ToolPlan,
        to_validate: Vec<ToolCallId>,
        cancel: &CancellationToken,
    ) -> Option<Answer> {
        let (send, receive) = oneshot::channel();
        self.inner.open.lock().insert(
            plan.id.clone(),
            Card {
                turn_id: turn_id.clone(),
                untrusted: !plan.untrusted_sources.is_empty(),
                calls: to_validate,
                answer: send,
            },
        );
        // Closes a card that was not answered (the turn ended, or this wait
        // was dropped): a late answer then gets `unknown_plan`.
        scopeguard::defer! {
            self.inner.open.lock().remove(&plan.id);
        }
        let bus = &self.inner.bus;
        bus.publish(
            Some(turn_id.clone()),
            Event::PermissionRequest {
                request: PermissionRequest { plan: plan.clone() },
            },
        );
        let answer = tokio::select! {
            answer = receive => answer.ok(),
            () = cancel.cancelled() => None,
        }?;
        bus.publish(
            Some(turn_id.clone()),
            Event::PermissionDecision {
                plan_id: plan.id.clone(),
                decision: answer.decision,
                rejected: answer.rejected.clone(),
            },
        );
        Some(answer)
    }

    /// Answers the card of `plan_id`.
    pub(super) fn decide(
        &self,
        plan_id: &PlanId,
        decision: UserDecision,
        rejected: Vec<ToolCallId>,
    ) -> Result<(), CommandError> {
        let mut open = self.inner.open.lock();
        let card = open.get(plan_id).ok_or_else(|| CommandError::UnknownPlan {
            plan_id: plan_id.clone(),
        })?;
        // Checked before the card closes: a mistyped id leaves it open.
        if let Some(unknown) = rejected.iter().find(|id| !card.calls.contains(id)) {
            return Err(CommandError::UnknownToolCall {
                call_id: unknown.clone(),
            });
        }
        if let Some(card) = open.remove(plan_id) {
            card.send(Answer { decision, rejected });
        }
        Ok(())
    }
}

impl Card {
    fn send(self, answer: Answer) {
        if self.answer.send(answer).is_err() {
            tracing::debug!("a card was answered as its turn ended");
        }
    }
}

impl Cards for PermissionGate {
    fn decide_open(&self, turn_id: &TurnId, decision: UserDecision) -> SpokenAnswer {
        let mut open = self.inner.open.lock();
        let Some((plan_id, card)) = open.iter().find(|(_, card)| &card.turn_id == turn_id) else {
            return SpokenAnswer::NoCard;
        };
        if card.untrusted && decision != UserDecision::Deny {
            return SpokenAnswer::OnScreenOnly;
        }
        let plan_id = plan_id.clone();
        match open.remove(&plan_id) {
            Some(card) => {
                card.send(Answer {
                    decision,
                    rejected: Vec::new(),
                });
                SpokenAnswer::Decided
            }
            None => SpokenAnswer::NoCard,
        }
    }
}
