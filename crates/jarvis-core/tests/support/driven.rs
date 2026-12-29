//! An engine the test drives: each turn streams what the test sends, and
//! ends `Interrupted` as soon as it is cancelled (the `Engine` contract).

use std::sync::atomic::{AtomicBool, Ordering};

use async_trait::async_trait;
use futures::stream::{self, BoxStream, StreamExt};
use jarvis_protocol::{
    Engine, EngineError, EngineEvent, PluginEngineSpec, PluginId, PluginNoticeMessage, TurnContext,
    TurnStatus,
};
use parking_lot::Mutex;
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

/// An engine the test drives: each turn streams what the test sends, and
/// ends with `Done { Interrupted }` as soon as it is cancelled (the
/// `Engine` contract).
#[derive(Default)]
pub(crate) struct DrivenEngine {
    turn: Mutex<Option<mpsc::UnboundedSender<EngineEvent>>>,
    /// The requests of the last turn's history.
    history: Mutex<Vec<String>>,
    /// The last turn's extra context.
    extra_context: Mutex<Vec<String>>,
    /// What the next turn still sends once it is cancelled.
    last_words: Mutex<Option<EngineEvent>>,
    /// The turns never end once cancelled, against the contract.
    pub(crate) deaf: AtomicBool,
}

impl DrivenEngine {
    /// Sends `event` to the running turn.
    pub(crate) fn send(&self, event: EngineEvent) {
        let turn = self.turn.lock();
        turn.as_ref().expect("no turn").send(event).unwrap();
    }

    /// The requests the last turn read as history.
    pub(crate) fn history(&self) -> Vec<String> {
        self.history.lock().clone()
    }

    /// What the core told the last turn beside its request.
    pub(crate) fn extra_context(&self) -> Vec<String> {
        self.extra_context.lock().clone()
    }

    /// The next turn sends `event` once cancelled, before it ends.
    pub(crate) fn last_words(&self, event: EngineEvent) {
        *self.last_words.lock() = Some(event);
    }

    /// Ends the running turn's stream with no `Done`.
    pub(crate) fn hang_up(&self) {
        *self.turn.lock() = None;
    }
}

#[async_trait]
impl Engine for DrivenEngine {
    fn run_turn(
        &self,
        context: TurnContext,
        cancel: CancellationToken,
    ) -> BoxStream<'static, EngineEvent> {
        #[expect(
            clippy::disallowed_methods,
            reason = "a test fake: the test sends a few events of one turn"
        )]
        let (sender, receiver) = mpsc::unbounded_channel();
        *self.turn.lock() = Some(sender);
        *self.history.lock() = (context.history.iter())
            .map(|turn| turn.input.text().to_owned())
            .collect();
        self.extra_context.lock().clone_from(&context.extra_context);
        let last_words = self.last_words.lock().take();
        if self.deaf.load(Ordering::Relaxed) {
            return stream::pending().boxed();
        }
        stream::unfold(Some((receiver, cancel, last_words)), |state| async move {
            let (mut receiver, cancel, mut last_words) = state?;
            tokio::select! {
                biased;
                () = cancel.cancelled() => Some(match last_words.take() {
                    Some(event) => (event, Some((receiver, cancel, None))),
                    None => (done(TurnStatus::Interrupted), None),
                }),
                event = receiver.recv() => {
                    let event = event?;
                    let last = matches!(event, EngineEvent::Done { .. });
                    Some((event, (!last).then_some((receiver, cancel, last_words))))
                }
            }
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

/// The engine's last event, with `status`.
pub(crate) fn done(status: TurnStatus) -> EngineEvent {
    EngineEvent::Done {
        status,
        error: None,
        usage: None,
    }
}
