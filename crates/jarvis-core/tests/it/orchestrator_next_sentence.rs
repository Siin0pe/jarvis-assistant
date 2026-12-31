//! A sentence said just after a request is a request of its own, whatever its
//! words: the last one is stopped, and its words are never sent again.

#![expect(
    clippy::unwrap_used,
    reason = "test support code outside #[test] functions"
)]

use crate::support::orchestrator as support;

use std::sync::Arc;

use jarvis_core::{Orchestrator, SessionManager};
use jarvis_protocol::mock::{MockSessionStore, MockVoiceLink};
use jarvis_protocol::{Event, EventEnvelope, Lang, TurnId, TurnStatus};
use support::{
    DrivenEngine, FakeCards, ManualClock, done, said, setup_engine_clocked, until, wake,
};
use tokio::sync::broadcast;

const FIRST: &str = "Mets un minuteur de dix minutes";

struct Rig {
    orchestrator: Arc<Orchestrator>,
    events: broadcast::Receiver<EventEnvelope>,
    voice: Arc<MockVoiceLink>,
    engine: Arc<DrivenEngine>,
}

impl Rig {
    /// Awake, with a turn running for [`FIRST`].
    async fn started() -> (Self, TurnId) {
        let bus = jarvis_core::EventBus::new();
        let mut events = bus.subscribe();
        let voice = Arc::new(MockVoiceLink::default());
        let engine = Arc::new(DrivenEngine::default());
        let orchestrator = setup_engine_clocked(
            engine.clone(),
            voice.clone(),
            bus,
            true,
            Arc::new(SessionManager::new(Arc::new(MockSessionStore::new()))),
            Arc::new(FakeCards::default()),
            Arc::new(ManualClock::new()),
        );
        // Its task goes on once the handle is dropped, until the orchestrator is.
        drop(orchestrator.listen().unwrap());
        wake(&orchestrator, &mut events).await;
        let mut rig = Self {
            orchestrator,
            events,
            voice,
            engine,
        };
        let (turn_id, _) = rig.says(FIRST).await;
        (rig, turn_id)
    }

    /// Says `text`, and gives the turn it starts with its request.
    async fn says(&mut self, text: &str) -> (TurnId, String) {
        self.voice.emit(said(text, Lang::Fr));
        let seen = until(&mut self.events, |envelope| {
            matches!(envelope.event, Event::TurnStarted { .. })
        })
        .await;
        let started = seen.last().unwrap();
        let Event::TurnStarted { input, .. } = &started.event else {
            unreachable!("the last event is the one waited for");
        };
        (started.turn_id.clone().unwrap(), input.text().to_owned())
    }

    async fn ends(&mut self) {
        self.engine.send(done(TurnStatus::Done));
        until(&mut self.events, |envelope| {
            matches!(envelope.event, Event::TurnEnded { .. })
        })
        .await;
    }

    fn status(&self, turn: &TurnId) -> TurnStatus {
        let session = self.orchestrator.session();
        session.turns.iter().find(|t| &t.id == turn).unwrap().status
    }
}

#[tokio::test]
async fn a_sentence_said_before_any_answer_is_a_request_of_its_own() {
    for next in [
        "dans la cuisine",
        "Non, plutôt dans vingt minutes",
        "Attends, cinq minutes",
    ] {
        let (mut rig, first) = Rig::started().await;
        assert_eq!(rig.says(next).await.1, next);
        assert_eq!(rig.status(&first), TurnStatus::Interrupted);
        // The model reads both, each as it was said.
        assert_eq!(rig.engine.history(), [FIRST]);
    }
}

#[tokio::test]
async fn a_sentence_outside_the_window_starts_nothing_while_a_turn_runs() {
    // The request that follows « Jarvis », then the 3 heard without it: the
    // last one closes the window, and its turn still runs.
    let (mut rig, _) = Rig::started().await;
    for _ in 0..3 {
        rig.ends().await;
        rig.says(FIRST).await;
    }
    let turns = rig.orchestrator.session().turns.len();
    rig.voice.emit(said("dans la cuisine", Lang::Fr));
    // The short intent request judges it in a task of its own.
    for _ in 0..100 {
        tokio::task::yield_now().await;
    }
    assert_eq!(rig.orchestrator.session().turns.len(), turns);
}
