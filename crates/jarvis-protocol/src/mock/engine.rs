//! The mock engine: replays a script of events, one every `delay`.

use std::time::Duration;

use async_trait::async_trait;
use futures::stream::{self, BoxStream, StreamExt};
use parking_lot::Mutex;
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

use crate::ids::PluginId;
use crate::traits::{
    Engine, EngineError, EngineEvent, PluginEngineSpec, PluginNoticeMessage, TurnContext,
};
use crate::turn::TurnStatus;

/// Notices the mock engine keeps for a test that has not read them yet:
/// past that, [`MockEngine::notify`] drops one and returns `false`, as the
/// plugin host does (ADR-0029).
pub const MOCK_NOTICES_KEPT: usize = 64;

/// Replays a script of events, one every `delay`, for every turn, and records
/// the plugins registered.
#[derive(Debug)]
pub struct MockEngine {
    script: Vec<EngineEvent>,
    delay: Duration,
    plugins: Mutex<Vec<PluginEngineSpec>>,
    notices: mpsc::Sender<(PluginId, PluginNoticeMessage)>,
    notice_receiver: Mutex<Option<mpsc::Receiver<(PluginId, PluginNoticeMessage)>>>,
}

impl MockEngine {
    /// An engine that replays `script`. A final `Done { status: Done }` is
    /// added when the script does not end with `Done`.
    #[must_use]
    pub fn new(mut script: Vec<EngineEvent>, delay: Duration) -> Self {
        if !matches!(script.last(), Some(EngineEvent::Done { .. })) {
            script.push(EngineEvent::Done {
                status: TurnStatus::Done,
                error: None,
                usage: None,
            });
        }
        let (notices, receiver) = mpsc::channel(MOCK_NOTICES_KEPT);
        Self {
            script,
            delay,
            plugins: Mutex::default(),
            notices,
            notice_receiver: Mutex::new(Some(receiver)),
        }
    }

    /// An engine that answers `text` word by word.
    #[must_use]
    pub fn answering(text: &str, delay: Duration) -> Self {
        let words = text
            .split_inclusive(' ')
            .map(|w| EngineEvent::TextDelta(w.to_owned()))
            .collect();
        Self::new(words, delay)
    }

    /// Sends a plugin notice to the core, as a plugin's MCP server would.
    /// Returns whether the core still listens: a test may have dropped the
    /// receiver on purpose.
    pub fn notify(&self, plugin_id: PluginId, notice: PluginNoticeMessage) -> bool {
        self.notices.try_send((plugin_id, notice)).is_ok()
    }

    /// Plugins currently registered.
    #[must_use]
    pub fn plugins(&self) -> Vec<PluginEngineSpec> {
        self.plugins.lock().clone()
    }
}

#[async_trait]
impl Engine for MockEngine {
    fn run_turn(
        &self,
        _context: TurnContext,
        cancel: CancellationToken,
    ) -> BoxStream<'static, EngineEvent> {
        let delay = self.delay;
        let events = self.script.clone().into_iter();
        stream::unfold(Some(events), move |state| {
            let cancel = cancel.clone();
            async move {
                let mut events = state?;
                tokio::select! {
                    // Cancellation wins when both are ready: no event after a cancel.
                    biased;
                    () = cancel.cancelled() => {
                        Some((EngineEvent::Done { status: TurnStatus::Interrupted, error: None, usage: None }, None))
                    }
                    () = tokio::time::sleep(delay) => {
                        let event = events.next()?;
                        let done = matches!(event, EngineEvent::Done { .. });
                        Some((event, if done { None } else { Some(events) }))
                    }
                }
            }
        })
        .boxed()
    }

    async fn register(&self, plugin: PluginEngineSpec) -> Result<(), EngineError> {
        let mut plugins = self.plugins.lock();
        plugins.retain(|p| p.plugin_id != plugin.plugin_id);
        plugins.push(plugin);
        Ok(())
    }

    async fn unregister(&self, plugin_id: &PluginId) {
        self.plugins.lock().retain(|p| &p.plugin_id != plugin_id);
    }

    fn take_notices(&self) -> Option<mpsc::Receiver<(PluginId, PluginNoticeMessage)>> {
        self.notice_receiver.lock().take()
    }
}
