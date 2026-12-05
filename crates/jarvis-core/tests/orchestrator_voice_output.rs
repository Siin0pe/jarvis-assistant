//! The assistant's voice cut and restored (`voice.output`, EF-14) during an
//! answer, and a voice that refuses to speak: the answer goes on in text.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "test support code outside #[test] functions"
)]

#[path = "support/fakes.rs"]
mod fakes;
#[path = "support/orchestrator.rs"]
mod support;

use std::sync::{Arc, Mutex};

use fakes::{FakeTools, says};
use futures::stream::{self, BoxStream, StreamExt};
use jarvis_protocol::{
    Engine, EngineError, EngineEvent, Event, EventEnvelope, PluginEngineSpec, PluginId,
    PluginNoticeMessage, TurnContext, TurnStatus,
};
use support::{ask, setup, setup_engine_with_voice, until_ended};
use tokio::sync::broadcast;
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

/// An engine whose turn plays what the test sends it, when it sends it.
#[derive(Default)]
struct Fed {
    events: Mutex<Option<mpsc::UnboundedReceiver<EngineEvent>>>,
}

impl Fed {
    /// The engine, and where its one turn's events go.
    fn new() -> (Arc<Self>, mpsc::UnboundedSender<EngineEvent>) {
        let (sender, receiver) = mpsc::unbounded_channel();
        let engine = Self {
            events: Mutex::new(Some(receiver)),
        };
        (Arc::new(engine), sender)
    }
}

#[async_trait::async_trait]
impl Engine for Fed {
    fn run_turn(
        &self,
        _context: TurnContext,
        _cancel: CancellationToken,
    ) -> BoxStream<'static, EngineEvent> {
        let receiver = self.events.lock().unwrap().take().expect("one turn only");
        stream::unfold(receiver, |mut receiver| async move {
            receiver.recv().await.map(|event| (event, receiver))
        })
        .boxed()
    }

    async fn register(&self, _plugin: PluginEngineSpec) -> Result<(), EngineError> {
        Ok(())
    }

    async fn unregister(&self, _plugin_id: &PluginId) {}

    fn take_notices(&self) -> Option<mpsc::UnboundedReceiver<(PluginId, PluginNoticeMessage)>> {
        None
    }
}

/// Sends `text` and waits until the bus relayed it. The relay publishes a
/// delta before it speaks the sentences the delta completes: once the next
/// delta is seen, those are handled.
async fn feed(
    sender: &mpsc::UnboundedSender<EngineEvent>,
    events: &mut broadcast::Receiver<EventEnvelope>,
    text: &str,
) {
    sender.send(EngineEvent::TextDelta(text.into())).unwrap();
    support::until(
        events,
        |envelope| matches!(&envelope.event, Event::TurnDelta { text: delta } if delta == text),
    )
    .await;
}

#[tokio::test]
async fn the_voice_back_on_during_an_answer_speaks_only_what_comes_next() {
    let (engine, sender) = Fed::new();
    let (orchestrator, mut events, voice) = setup_engine_with_voice(engine, false);
    let turn_id = orchestrator.submit(ask("météo")).await;

    // The first sentence is complete once the second one starts, and
    // handled once the delta after it is seen.
    feed(&sender, &mut events, "Il fait beau. ").await;
    feed(&sender, &mut events, "Demain").await;
    feed(&sender, &mut events, " matin").await;
    orchestrator.set_voice_output(true).await;
    feed(&sender, &mut events, ", il pleut. Après-demain").await;
    sender
        .send(EngineEvent::Done {
            status: TurnStatus::Done,
            error: None,
            usage: None,
        })
        .unwrap();
    until_ended(&mut events, &turn_id).await;

    // The sentence shown while the voice was off is never read.
    let spoken: Vec<String> = voice
        .spoken()
        .into_iter()
        .map(|(_, text, _)| text)
        .collect();
    assert_eq!(spoken, ["Demain matin, il pleut.", "Après-demain"]);
}

#[tokio::test]
async fn a_voice_that_refuses_a_sentence_is_not_asked_again_in_the_turn() {
    let mut s = setup(
        vec![says(&["Un. Deux. Trois."]), says(&["Quatre. Cinq."])],
        FakeTools::new(&[]),
        true,
    );
    s.voice.refuse_speech();
    let first = s.orchestrator.submit(ask("compte")).await;
    let events = until_ended(&mut s.events, &first).await;
    // One refusal, then the answer goes on in text.
    assert_eq!(s.voice.refused(), 1);
    assert!(matches!(
        events.last().unwrap().event,
        Event::TurnEnded {
            status: TurnStatus::Done,
            ..
        }
    ));

    // The next turn tries the voice again.
    let second = s.orchestrator.submit(ask("encore")).await;
    until_ended(&mut s.events, &second).await;
    assert_eq!(s.voice.refused(), 2);
}
