//! The validation cards of the plans (ADR-0010): opened by the gate's
//! review, answered by `permission.decide` or a spoken « oui » / « non »
//! (ADR-0106), closed whichever way the wait ends. A card that adds a
//! connection (ADR-0105) takes only « non » by voice: its « oui » is a
//! click on what the user reads. One that links an account Jarvis knows
//! (ADR-0134) takes both: the user still signs in in the browser. A card
//! whose announcement the voice cannot say whole takes only « non » too
//! (ADR-0156). A leaf of the gate: the open cards and the rules of their answers live here, and
//! the gate only delegates to them.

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
        cancel: &CancellationToken,
    ) -> Option<Answer> {
        let (send, receive) = oneshot::channel();
        let mut request = PermissionRequest::new(plan.clone());
        request.spoken_yes &= !adds_connection(plan);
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
        let mut open = self.0.lock();
        let Some((plan_id, card)) = open.iter().find(|(_, card)| &card.turn_id == turn_id) else {
            return SpokenAnswer::NoCard;
        };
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

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use jarvis_protocol::{PermissionReason, PlannedCall, PluginId, ToolCall};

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

    /// A card after text from outside, for a step that stays on the
    /// computer and is said in one sentence: it takes a spoken « oui ».
    fn local_after_untrusted() -> ToolPlan {
        let call = PlannedCall {
            call: ToolCall {
                id: ToolCallId::new("t1.1"),
                plugin_id: PluginId::new("jarvis.writing"),
                tool: "writing.replace_selection".to_owned(),
                arguments: serde_json::json!({ "original": "hello world", "text": "Bonjour" }),
                decision: None,
                summary: None,
                label: None,
            },
            summary: "Remplacer « hello world » par « Bonjour »".to_owned(),
            read_only: false,
            reason: Some(PermissionReason::EditDocument),
            needs_validation: true,
            value: None,
            folder: None,
            always: AlwaysOffer::Never,
        };
        ToolPlan {
            id: PlanId::new("p1"),
            calls: vec![call],
            announcement: "Je vais remplacer « hello world » par « Bonjour », d'accord ?"
                .to_owned(),
            untrusted_sources: vec!["writing.get_selection".to_owned()],
        }
    }

    /// Opens `plan`'s card for turn `t1`, waits for it, answers it by voice
    /// with `decision` and the `heard` plans, and returns what that did and
    /// the answer the turn got, if any.
    async fn spoken(
        plan: ToolPlan,
        decision: UserDecision,
        heard: &[PlanId],
    ) -> (SpokenAnswer, Option<UserDecision>) {
        let cards = Arc::new(OpenCards::default());
        let bus = EventBus::new();
        let mut events = bus.subscribe();
        let turn = TurnId::new("t1");
        let waiting = opened(&cards, &bus, &plan, &turn);
        while !matches!(
            events.recv().await.unwrap().event,
            Event::PermissionRequest { .. }
        ) {}
        let said = cards.decide_spoken(&turn, decision, heard);
        if said == SpokenAnswer::Decided {
            return (said, waiting.await.unwrap().map(|answer| answer.decision));
        }
        waiting.abort();
        (said, None)
    }

    #[tokio::test]
    async fn a_spoken_yes_after_untrusted_text_answers_the_step_the_user_heard() {
        let plan = local_after_untrusted();
        let heard = [plan.id.clone()];
        assert_eq!(
            spoken(plan.clone(), UserDecision::AllowOnce, &heard).await,
            (SpokenAnswer::Decided, Some(UserDecision::AllowOnce))
        );
        // Not heard (the voice is off, or cut): the screen answers.
        assert_eq!(
            spoken(plan.clone(), UserDecision::AllowOnce, &[]).await,
            (SpokenAnswer::OnScreenOnly, None)
        );
        // « Non » is always taken.
        assert_eq!(
            spoken(plan, UserDecision::Deny, &[]).await,
            (SpokenAnswer::Decided, Some(UserDecision::Deny))
        );
    }

    #[tokio::test]
    async fn a_spoken_yes_never_sends_something_out_after_untrusted_text() {
        let mut plan = local_after_untrusted();
        plan.calls[0].reason = Some(PermissionReason::SendMail);
        let heard = [plan.id.clone()];
        assert_eq!(
            spoken(plan.clone(), UserDecision::AllowOnce, &heard).await,
            (SpokenAnswer::OnScreenOnly, None)
        );
        assert_eq!(
            spoken(plan, UserDecision::Deny, &heard).await,
            (SpokenAnswer::Decided, Some(UserDecision::Deny))
        );
    }

    #[tokio::test]
    async fn a_spoken_yes_answers_a_card_without_untrusted_text_heard_or_not() {
        let mut plan = local_after_untrusted();
        plan.untrusted_sources.clear();
        plan.calls[0].reason = Some(PermissionReason::SendMail);
        assert_eq!(
            spoken(plan.clone(), UserDecision::AllowOnce, &[]).await,
            (SpokenAnswer::Decided, Some(UserDecision::AllowOnce))
        );
        assert_eq!(
            spoken(plan, UserDecision::Deny, &[]).await,
            (SpokenAnswer::Decided, Some(UserDecision::Deny))
        );
    }

    /// A spoken « oui » to a card announced as `announcement` is refused, with
    /// and without text from outside, even heard; a « non » is taken.
    async fn assert_only_a_no_by_voice(announcement: &str) {
        for untrusted in [true, false] {
            let mut plan = local_after_untrusted();
            plan.announcement = announcement.to_owned();
            if !untrusted {
                plan.untrusted_sources.clear();
            }
            let heard = [plan.id.clone()];
            assert_eq!(
                spoken(plan.clone(), UserDecision::AllowOnce, &heard).await,
                (SpokenAnswer::OnScreenOnly, None),
                "{announcement} (untrusted: {untrusted})"
            );
            assert_eq!(
                spoken(plan, UserDecision::Deny, &heard).await,
                (SpokenAnswer::Decided, Some(UserDecision::Deny)),
                "{announcement} (untrusted: {untrusted})"
            );
        }
    }

    #[tokio::test]
    async fn a_spoken_yes_never_accepts_a_value_holding_html() {
        assert_only_a_no_by_voice(
            "Je vais remplacer « a » par « b <span title=\"c\">d</span> », d'accord ?",
        )
        .await;
    }

    #[tokio::test]
    async fn a_spoken_yes_never_accepts_a_value_holding_an_image() {
        assert_only_a_no_by_voice("Je vais remplacer « a » par « b ![c](d.png) », d'accord ?")
            .await;
    }

    #[tokio::test]
    async fn a_spoken_yes_never_accepts_a_value_holding_an_address() {
        for address in [
            "<https://example.com/a>",
            "https://example.com/a",
            "[b](https://example.com/a)",
        ] {
            assert_only_a_no_by_voice(&format!(
                "Je vais remplacer « a » par « {address} », d'accord ?"
            ))
            .await;
        }
    }

    #[tokio::test]
    async fn a_spoken_yes_never_accepts_a_question_the_voice_would_not_say() {
        assert_only_a_no_by_voice("Je vais remplacer « a » par « ui.show », d'accord ?").await;
    }

    #[tokio::test]
    async fn an_announcement_in_plain_words_takes_a_spoken_yes() {
        for untrusted in [true, false] {
            let mut plan = local_after_untrusted();
            if !untrusted {
                plan.untrusted_sources.clear();
            }
            let heard = [plan.id.clone()];
            assert_eq!(
                spoken(plan, UserDecision::AllowOnce, &heard).await,
                (SpokenAnswer::Decided, Some(UserDecision::AllowOnce)),
                "untrusted: {untrusted}"
            );
        }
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
            cards.decide_spoken(&TurnId::new("t1"), UserDecision::Deny, &[]),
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
                arguments: serde_json::json!({ "url": "https://mcp.example.com/mcp" }),
                decision: Some(Decision::Ask),
                summary: None,
                label: None,
            },
            summary: "Ajouter la connexion mcp.example.com".to_owned(),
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
            cards.decide_spoken(
                &turn,
                UserDecision::AllowOnce,
                std::slice::from_ref(&plan.id)
            ),
            SpokenAnswer::OnScreenOnly
        );
        assert_eq!(cards.pending().len(), 1, "still open for a click");
        assert_eq!(
            cards.decide_spoken(&turn, UserDecision::Deny, &[]),
            SpokenAnswer::Decided
        );
        assert_eq!(waiting.await.unwrap().unwrap().decision, UserDecision::Deny);
    }

    #[tokio::test]
    async fn a_cancelled_turn_opens_no_late_card() {
        let cards = Arc::new(OpenCards::default());
        let bus = EventBus::new();
        let mut events = bus.subscribe();
        let cancel = CancellationToken::new();
        cancel.cancel();

        let answer = cards
            .ask(&bus, &TurnId::new("t1"), &plan(), Vec::new(), &cancel)
            .await;
        assert!(answer.is_none());
        assert_eq!(cards.pending(), [] as [PermissionRequest; 0]);
        assert!(events.try_recv().is_err(), "no PermissionRequest published");
    }

    #[tokio::test]
    async fn closing_a_turn_drops_its_open_card() {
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

        cards.close_turn(&turn);
        assert_eq!(cards.pending(), [] as [PermissionRequest; 0]);
        assert_eq!(
            cards.decide_spoken(
                &turn,
                UserDecision::AllowOnce,
                std::slice::from_ref(&plan.id)
            ),
            SpokenAnswer::NoCard
        );
        assert_eq!(
            cards.decide(&plan.id, UserDecision::AllowOnce, Vec::new()),
            Err(CommandError::UnknownPlan { plan_id: plan.id })
        );
        assert!(waiting.await.unwrap().is_none());
    }
}
