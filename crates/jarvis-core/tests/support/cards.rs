//! A double of the orchestrator's validation cards (`Cards`), for its test
//! files: included by `orchestrator.rs`, which re-exports it.

use jarvis_core::{Cards, EventBus, SpokenAnswer, StepVerb};
use jarvis_protocol::{
    AlwaysOffer, Event, PermissionRequest, PlanId, PlannedCall, PluginId, ToolAsk, ToolCall,
    ToolCallId, ToolEffect, ToolPlan, TurnId, UserDecision,
};
use parking_lot::Mutex;

/// Validation cards a test opens for a turn; records each decision.
#[derive(Default)]
pub(crate) struct FakeCards {
    open: Mutex<Option<TurnId>>,
    decided: Mutex<Vec<(TurnId, UserDecision)>>,
    /// The plans said aloud that the last spoken answer came with.
    pub(crate) heard: Mutex<Vec<PlanId>>,
    /// Whether the open card asks another step than the words name.
    pub(crate) another_step: Mutex<bool>,
    /// What `pending` gives.
    pub(crate) pending: Mutex<Vec<PermissionRequest>>,
}

impl FakeCards {
    /// Opens a card for `turn_id`.
    pub(crate) fn open(&self, turn_id: TurnId) {
        *self.open.lock() = Some(turn_id);
    }

    /// Opens the card of a deletion that the running turn `turn_id` asks, its
    /// plan told on `bus` as the agent does, and lets the orchestrator read
    /// it: a card not seen asked takes no spoken « oui ».
    pub(crate) async fn ask(&self, bus: &EventBus, turn_id: &TurnId) {
        let plan = deletion();
        self.open(turn_id.clone());
        *self.pending.lock() = vec![PermissionRequest::new(plan.clone())];
        bus.publish(Some(turn_id.clone()), Event::ToolPlan { plan });
        for _ in 0..100 {
            tokio::task::yield_now().await;
        }
    }

    /// The decisions made, in order.
    pub(crate) fn decided(&self) -> Vec<(TurnId, UserDecision)> {
        self.decided.lock().clone()
    }
}

/// A plan of one step, which deletes a file.
fn deletion() -> ToolPlan {
    ToolPlan {
        id: PlanId::new("p1"),
        calls: vec![PlannedCall {
            call: ToolCall {
                id: ToolCallId::new("c1"),
                plugin_id: PluginId::new("jarvis.files"),
                tool: "files.delete".to_owned(),
                arguments: serde_json::json!({ "path": "a.txt" }),
                decision: None,
                summary: None,
                label: None,
            },
            summary: "Supprimer a.txt".to_owned(),
            read_only: false,
            reason: None,
            effect: ToolEffect {
                changes: true,
                reversible: false,
                leaves: false,
                ask: ToolAsk::Default,
            },
            needs_validation: true,
            value: None,
            folder: None,
            always: AlwaysOffer::Never,
            connection: None,
        }],
        announcement: "Je vais supprimer a.txt, je le fais ?".to_owned(),
        untrusted_sources: Vec::new(),
    }
}

impl Cards for FakeCards {
    fn decide_open(
        &self,
        turn_id: &TurnId,
        decision: UserDecision,
        heard: &[PlanId],
    ) -> SpokenAnswer {
        heard.clone_into(&mut self.heard.lock());
        let mut open = self.open.lock();
        if open.as_ref() != Some(turn_id) {
            return SpokenAnswer::NoCard;
        }
        let on_screen = |card: &PermissionRequest| !card.spoken_yes;
        if decision != UserDecision::Deny && self.pending.lock().first().is_some_and(on_screen) {
            return SpokenAnswer::OnScreenOnly;
        }
        *open = None;
        self.decided.lock().push((turn_id.clone(), decision));
        SpokenAnswer::Decided
    }

    fn confirm_step(&self, turn_id: &TurnId, _: StepVerb, heard: &[PlanId]) -> SpokenAnswer {
        if *self.another_step.lock() || self.open.lock().as_ref() != Some(turn_id) {
            return SpokenAnswer::AnotherStep;
        }
        self.decide_open(turn_id, UserDecision::AllowOnce, heard)
    }

    fn pending(&self) -> Vec<PermissionRequest> {
        self.pending.lock().clone()
    }

    fn close_turn(&self, turn_id: &TurnId) {
        let mut open = self.open.lock();
        if open.as_ref() == Some(turn_id) {
            *open = None;
            // As the gate, which drops the turn's cards.
            self.pending.lock().clear();
        }
    }
}
