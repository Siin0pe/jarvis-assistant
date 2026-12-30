//! The validation cards of the plans (ADR-0010): opened by the gate's
//! review, answered by `permission.decide` or a spoken « oui » / « non »
//! (ADR-0106), closed whichever way the wait ends. A card that adds a
//! connection (ADR-0105) takes only « non » by voice: its « oui » is a
//! click on what the user reads. One that links an account Jarvis knows
//! (ADR-0134) takes both: the user still signs in in the browser. A card
//! whose announcement the voice cannot say whole takes only « non » too
//! (ADR-0156), and so does one that teaches a procedure (ADR-0183). A leaf
//! of the gate: the open cards and the rules of their answers live here, and
//! the gate only delegates to them.

use std::collections::HashMap;

use jarvis_protocol::{
    AlwaysOffer, CommandError, Event, Localized, PermissionRequest, PlanId, ToolCallId, ToolPlan,
    TurnId, UserDecision,
};
use parking_lot::Mutex;
use tokio::sync::oneshot;
use tokio_util::sync::CancellationToken;

use crate::connections_tool;
use crate::direct_command::{StepVerb, only_does};
use crate::events::EventBus;
use crate::memory_tool;
use crate::orchestrator::{SpokenAnswer, said_whole};

/// An open card: its calls, and where its answer goes.
#[derive(Debug)]
struct Card {
    /// The turn that waits on it: a spoken « oui » answers its card.
    turn_id: TurnId,
    /// The calls of the plan that wait for this answer: the ones a
    /// `permission.decide` may reject.
    calls: Vec<ToolCallId>,
    /// The card as announced, for a client that reloads (`status`).
    request: PermissionRequest,
    answer: oneshot::Sender<Answer>,
}

impl Card {
    fn send(self, answer: Answer) {
        if self.answer.send(answer).is_err() {
            tracing::debug!("a card was answered as its turn ended");
        }
    }
}

/// The user's answer to a card.
#[derive(Debug)]
pub(super) struct Answer {
    /// « Oui », « non » or « toujours »: « toujours » only when the card
    /// offered it.
    pub(super) decision: UserDecision,
    /// The calls the user took off the card: refused, the others as decided.
    pub(super) rejected: Vec<ToolCallId>,
}

/// The cards waiting for an answer, by plan.
#[derive(Debug, Default)]
pub(super) struct OpenCards(Mutex<HashMap<PlanId, Card>>);

impl OpenCards {
    /// Opens the card of `plan` for the calls `to_validate`, announces it
    /// on `bus`, and waits for its answer; `None` when the turn ends first.
    /// The card is closed whichever way this ends, even when the wait is
    /// dropped.
    pub(super) async fn ask(
        &self,
        bus: &EventBus,
        turn_id: &TurnId,
        plan: &ToolPlan,
        to_validate: Vec<ToolCallId>,
        links: Option<Localized>,
        cancel: &CancellationToken,
    ) -> Option<Answer> {
        let (send, receive) = oneshot::channel();
        let mut request = PermissionRequest::new(plan.clone());
        request.links = links;
        request.spoken_yes &= !adds_connection(plan);
        request.spoken_yes &= !teaches_procedure(plan);
        request.spoken_yes &= said_whole(&plan.announcement);
        {
            let mut open = self.0.lock();
            if cancel.is_cancelled() {
                return None;
            }
            open.insert(
                plan.id.clone(),
                Card {
                    turn_id: turn_id.clone(),
                    calls: to_validate,
                    request: request.clone(),
                    answer: send,
                },
            );
            bus.publish(Some(turn_id.clone()), Event::PermissionRequest { request });
        }
        // Closes a card that was not answered (the turn ended, or this wait
        // was dropped): a late answer then gets `unknown_plan`.
        scopeguard::defer! {
            self.0.lock().remove(&plan.id);
        }
        let answer = tokio::select! {
            biased;
            () = cancel.cancelled() => None,
            answer = receive => answer.ok(),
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

    /// Closes every open card belonging to `turn_id` at once (ADR-0165), so
    /// neither a spoken « oui » nor `permission.decide` can accept a card of
    /// a turn the core has already closed.
    pub(super) fn close_turn(&self, turn_id: &TurnId) {
        self.0.lock().retain(|_, card| &card.turn_id != turn_id);
    }

    /// The cards waiting for an answer, as they were announced, by plan id:
    /// the same order at each call (`status`).
    pub(super) fn pending(&self) -> Vec<PermissionRequest> {
        let mut pending: Vec<PermissionRequest> = self
            .0
            .lock()
            .values()
            .map(|card| card.request.clone())
            .collect();
        pending.sort_by(|a, b| a.plan.id.as_str().cmp(b.plan.id.as_str()));
        pending
    }

    /// Answers the card of `plan_id` (`permission.decide`). « Always » on a
    /// card that does not offer it counts once: the card said so.
    pub(super) fn decide(
        &self,
        plan_id: &PlanId,
        decision: UserDecision,
        rejected: Vec<ToolCallId>,
    ) -> Result<(), CommandError> {
        let mut open = self.0.lock();
        let card = open.get(plan_id).ok_or_else(|| CommandError::UnknownPlan {
            plan_id: plan_id.clone(),
        })?;
        // Checked before the card closes: a mistyped id leaves it open.
        if let Some(unknown) = rejected.iter().find(|id| !card.calls.contains(id)) {
            return Err(CommandError::UnknownToolCall {
                call_id: unknown.clone(),
            });
        }
        let decision = match (decision, card.request.always) {
            (UserDecision::AlwaysAllow, AlwaysOffer::Never) => UserDecision::AllowOnce,
            (decision, _) => decision,
        };
        if let Some(card) = open.remove(plan_id) {
            card.send(Answer { decision, rejected });
        }
        Ok(())
    }

    /// Answers the open card of `turn_id` by voice. « Non » always; « oui »
    /// only when the card takes a spoken « oui » and, after untrusted
    /// sources, its plan is among the `heard` ones: the user answers the
    /// step Jarvis said aloud (ADR-0106).
    pub(super) fn decide_spoken(
        &self,
        turn_id: &TurnId,
        decision: UserDecision,
        heard: &[PlanId],
    ) -> SpokenAnswer {
        self.decide_if(turn_id, decision, heard, |_| true)
    }

    /// « Oui, annule » said to the open card of `turn_id`: a spoken « oui »,
    /// taken only when every step the card asks for does what `verb` says.
    /// A mail is never sent on « vas-y supprime » (ADR-0157).
    pub(super) fn confirm_step(
        &self,
        turn_id: &TurnId,
        verb: StepVerb,
        heard: &[PlanId],
    ) -> SpokenAnswer {
        let answer = self.decide_if(turn_id, UserDecision::AllowOnce, heard, |plan| {
            only_does(plan, verb)
        });
        match answer {
            SpokenAnswer::NoCard => SpokenAnswer::AnotherStep,
            answer => answer,
        }
    }

    /// [`decide_spoken`](Self::decide_spoken), for a card whose plan
    /// `answers` accepts, checked under the lock that closes the card.
    fn decide_if(
        &self,
        turn_id: &TurnId,
        decision: UserDecision,
        heard: &[PlanId],
        answers: impl FnOnce(&ToolPlan) -> bool,
    ) -> SpokenAnswer {
        let mut open = self.0.lock();
        let Some((plan_id, card)) = open.iter().find(|(_, card)| &card.turn_id == turn_id) else {
            return SpokenAnswer::NoCard;
        };
        if !answers(&card.request.plan) {
            return SpokenAnswer::AnotherStep;
        }
        let untrusted = !card.request.plan.untrusted_sources.is_empty();
        let taken = card.request.spoken_yes && (!untrusted || heard.contains(plan_id));
        if decision != UserDecision::Deny && !taken {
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

/// Whether one of `plan`'s calls adds a connection: its card takes its
/// « oui » on the screen only (ADR-0105).
fn adds_connection(plan: &ToolPlan) -> bool {
    plan.calls
        .iter()
        .any(|planned| connections_tool::is_add(&planned.call))
}

/// Whether one of `plan`'s calls teaches a procedure: Jarvis names the task
/// and never says the steps, so its card takes its « oui » on the screen only
/// (ADR-0183).
fn teaches_procedure(plan: &ToolPlan) -> bool {
    plan.calls
        .iter()
        .any(|planned| memory_tool::is_procedure(&planned.call))
}

#[cfg(test)]
mod tests;
