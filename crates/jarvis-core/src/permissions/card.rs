//! The validation cards of the plans (ADR-0010): opened by the gate's
//! review, answered by `permission.decide` or a spoken « oui » / « non »,
//! closed whichever way the wait ends. A card that names untrusted sources
//! (ADR-0030) or adds a connection (ADR-0103) takes only « non » by voice:
//! its « oui » is a click on what the user reads. A leaf of the gate: the
//! open cards and the rules of their answers live here, and the gate only
//! delegates to them.

use std::collections::HashMap;

use jarvis_protocol::{
    AlwaysOffer, CommandError, Event, PermissionRequest, PlanId, ToolCallId, ToolPlan, TurnId,
    UserDecision,
};
use parking_lot::Mutex;
use tokio::sync::oneshot;
use tokio_util::sync::CancellationToken;

use crate::connections_tool;
use crate::events::EventBus;
use crate::orchestrator::SpokenAnswer;

/// An open card: its calls, and where its answer goes.
#[derive(Debug)]
struct Card {
    /// The turn that waits on it: a spoken « oui » answers its card.
    turn_id: TurnId,
    /// The card names untrusted sources (ADR-0030), or adds a connection
    /// (ADR-0103): a spoken « oui », given without reading it, does not
    /// answer it.
    on_screen_only: bool,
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
        cancel: &CancellationToken,
    ) -> Option<Answer> {
        let (send, receive) = oneshot::channel();
        let request = PermissionRequest::new(plan.clone());
        self.0.lock().insert(
            plan.id.clone(),
            Card {
                turn_id: turn_id.clone(),
                on_screen_only: on_screen_only(plan),
                calls: to_validate,
                request: request.clone(),
                answer: send,
            },
        );
        // Closes a card that was not answered (the turn ended, or this wait
        // was dropped): a late answer then gets `unknown_plan`.
        scopeguard::defer! {
            self.0.lock().remove(&plan.id);
        }
        bus.publish(Some(turn_id.clone()), Event::PermissionRequest { request });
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

    /// Answers the open card of `turn_id` by voice: a card that names
    /// untrusted sources or adds a connection takes only « non » that way.
    pub(super) fn decide_spoken(&self, turn_id: &TurnId, decision: UserDecision) -> SpokenAnswer {
        let mut open = self.0.lock();
        let Some((plan_id, card)) = open.iter().find(|(_, card)| &card.turn_id == turn_id) else {
            return SpokenAnswer::NoCard;
        };
        if card.on_screen_only && decision != UserDecision::Deny {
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

/// Whether `plan`'s card takes its « oui » on the screen only: it names
/// untrusted sources, or one of its calls adds a connection.
fn on_screen_only(plan: &ToolPlan) -> bool {
    !plan.untrusted_sources.is_empty()
        || plan
            .calls
            .iter()
            .any(|planned| connections_tool::is_add(&planned.call))
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;

    fn plan() -> ToolPlan {
        ToolPlan {
            id: PlanId::new("p1"),
            calls: Vec::new(),
            announcement: "Je vais agir.".to_owned(),
            untrusted_sources: Vec::new(),
        }
    }

    /// Opens `plan`'s card for `turn_id` and returns what answers it.
    fn opened(
        cards: &Arc<OpenCards>,
        bus: &EventBus,
        plan: &ToolPlan,
        turn_id: &TurnId,
    ) -> tokio::task::JoinHandle<Option<Answer>> {
        let cards = Arc::clone(cards);
        let bus = bus.clone();
        let plan = plan.clone();
        let turn_id = turn_id.clone();
        tokio::spawn(async move {
            cards
                .ask(&bus, &turn_id, &plan, Vec::new(), &CancellationToken::new())
                .await
        })
    }

    #[tokio::test]
    async fn always_on_a_card_that_does_not_offer_it_counts_once() {
        let cards = Arc::new(OpenCards::default());
        let bus = EventBus::new();
        let mut events = bus.subscribe();
        let plan = plan();
        let turn = TurnId::new("t1");
        let waiting = opened(&cards, &bus, &plan, &turn);
        while !matches!(
            events.recv().await.unwrap().event,
            Event::PermissionRequest { .. }
        ) {}
        assert_eq!(cards.pending().len(), 1);

        cards
            .decide(&plan.id, UserDecision::AlwaysAllow, Vec::new())
            .unwrap();
        let answer = waiting.await.unwrap().unwrap();
        assert_eq!(answer.decision, UserDecision::AllowOnce);
        assert_eq!(
            cards.pending(),
            [] as [PermissionRequest; 0],
            "the card is closed"
        );
    }

    #[tokio::test]
    async fn a_mistyped_call_id_leaves_the_card_open() {
        let cards = Arc::new(OpenCards::default());
        let bus = EventBus::new();
        let mut events = bus.subscribe();
        let plan = plan();
        let turn = TurnId::new("t1");
        let waiting = opened(&cards, &bus, &plan, &turn);
        while !matches!(
            events.recv().await.unwrap().event,
            Event::PermissionRequest { .. }
        ) {}

        let unknown = ToolCallId::new("t1.9");
        assert_eq!(
            cards.decide(&plan.id, UserDecision::AllowOnce, vec![unknown.clone()]),
            Err(CommandError::UnknownToolCall { call_id: unknown })
        );
        assert_eq!(cards.pending().len(), 1, "still open for a right answer");

        cards
            .decide(&plan.id, UserDecision::Deny, Vec::new())
            .unwrap();
        assert_eq!(waiting.await.unwrap().unwrap().decision, UserDecision::Deny);
    }

    #[test]
    fn a_card_nobody_opened_is_unknown_and_pending_is_empty() {
        let cards = OpenCards::default();
        assert_eq!(cards.pending(), [] as [PermissionRequest; 0]);
        assert_eq!(
            cards.decide(&PlanId::new("p1"), UserDecision::AllowOnce, Vec::new()),
            Err(CommandError::UnknownPlan {
                plan_id: PlanId::new("p1")
            })
        );
        assert_eq!(
            cards.decide_spoken(&TurnId::new("t1"), UserDecision::Deny),
            SpokenAnswer::NoCard
        );
    }

    #[tokio::test]
    async fn a_card_that_adds_a_connection_takes_only_a_no_by_voice() {
        use jarvis_protocol::{CORE_PLUGIN, Decision, PlannedCall, PluginId, ToolCall};

        let cards = Arc::new(OpenCards::default());
        let bus = EventBus::new();
        let mut events = bus.subscribe();
        let mut plan = plan();
        plan.calls.push(PlannedCall {
            call: ToolCall {
                id: ToolCallId::new("c1"),
                plugin_id: PluginId::new(CORE_PLUGIN),
                tool: "connections.add".to_owned(),
                arguments: serde_json::json!({
                    "url": "https://mcp.example.com/mcp",
                    "name": "Agenda",
                }),
                decision: Some(Decision::Ask),
                summary: None,
                label: None,
            },
            summary: "Ajouter la connexion Agenda".to_owned(),
            read_only: false,
            reason: None,
            needs_validation: true,
            value: None,
            folder: None,
            always: AlwaysOffer::Never,
        });
        let turn = TurnId::new("t1");
        let waiting = opened(&cards, &bus, &plan, &turn);
        while !matches!(
            events.recv().await.unwrap().event,
            Event::PermissionRequest { .. }
        ) {}

        assert_eq!(
            cards.decide_spoken(&turn, UserDecision::AllowOnce),
            SpokenAnswer::OnScreenOnly
        );
        assert_eq!(cards.pending().len(), 1, "still open for a click");
        assert_eq!(
            cards.decide_spoken(&turn, UserDecision::Deny),
            SpokenAnswer::Decided
        );
        assert_eq!(waiting.await.unwrap().unwrap().decision, UserDecision::Deny);
    }
}
