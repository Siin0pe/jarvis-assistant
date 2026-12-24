//! While a turn is being ended, the voice's events are still followed: its
//! end can take as long as the engine takes to stop.

#![expect(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "test support code outside #[test] functions"
)]

#[path = "support/fakes.rs"]
mod fakes;
#[path = "support/orchestrator.rs"]
mod support;

use std::sync::Arc;
use std::time::Duration;

use futures::StreamExt;
use futures::stream::{self, BoxStream};
use jarvis_core::{EventBus, SessionManager};
use jarvis_protocol::mock::{MockSessionStore, MockVoiceLink};
use jarvis_protocol::{
    Command, Engine, EngineError, EngineEvent, Event, PluginEngineSpec, PluginId,
    PluginNoticeMessage, TurnContext, TurnStatus, VoiceEvent,
};
use support::{FakeCards, ask, done, setup_engine_with_cards, until};
use tokio::sync::{Notify, mpsc};
use tokio_util::sync::CancellationToken;

/// An engine whose turn, once cancelled, ends only when the test lets it.
#[derive(Default)]
struct SlowToStop(Arc<Notify>);

#[async_trait::async_trait]
impl Engine for SlowToStop {
    fn run_turn(
        &self,
        _context: TurnContext,
        cancel: CancellationToken,
    ) -> BoxStream<'static, EngineEvent> {
        let stopped = Arc::clone(&self.0);
        stream::once(async move {
            cancel.cancelled().await;
            stopped.notified().await;
            done(TurnStatus::Interrupted)
        })
        .boxed()
    }

    async fn register(&self, _plugin: PluginEngineSpec) -> Result<(), EngineError> {
        Ok(())
    }

    async fn unregister(&self, _plugin_id: &PluginId) {}

    fn take_notices(&self) -> Option<mpsc::Receiver<(PluginId, PluginNoticeMessage)>> {
        None
    }
}

#[tokio::test]
async fn the_voice_is_followed_while_a_turn_is_being_ended() {
    let bus = EventBus::new();
    let mut events = bus.subscribe();
    let voice = Arc::new(MockVoiceLink::default());
    let engine = Arc::new(SlowToStop::default());
    let orchestrator = setup_engine_with_cards(
        engine.clone(),
        voice.clone(),
        bus,
        true,
        Arc::new(SessionManager::new(Arc::new(MockSessionStore::new()))),
        Arc::new(FakeCards::default()),
    );
    let _listener = orchestrator.listen().unwrap();
    let turn_id = orchestrator.submit(ask("résume")).await.unwrap();
    let interrupt = orchestrator.try_handle(Command::TurnInterrupt {
        turn_id: turn_id.clone(),
    });
    let followed = async {
        while voice.stops() == 0 {
            tokio::task::yield_now().await;
        }
        voice.emit(VoiceEvent::TtsEnded { turn_id });
        let silent = until(&mut events, |envelope| {
            matches!(envelope.event, Event::SpeechState { speaking: false })
        });
        let followed = tokio::time::timeout(Duration::from_secs(5), silent)
            .await
            .is_ok();
        engine.0.notify_one();
        followed
    };
    let (interrupted, followed) = tokio::join!(interrupt, followed);
    interrupted.unwrap();
    assert!(followed, "the voice's events waited for the turn's end");
}
