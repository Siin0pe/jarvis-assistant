//! Mock implementations of the traits, behind the `mock` feature.
//!
//! They let the voice, HUD and plugin projects work before the real core.

use std::collections::VecDeque;
use std::time::Duration;

use async_trait::async_trait;
use futures::stream::{self, BoxStream, StreamExt};
use parking_lot::Mutex;
use tokio::sync::{mpsc, watch};
use tokio_util::sync::CancellationToken;

use crate::chat::{ChatError, ChatEvent, ChatRequest};
use crate::ids::{ModelProfileId, PluginId, TurnId};
use crate::model::{ModelHealth, ModelProfile};
use crate::settings::{AudioDevice, CoreSettings};
use crate::traits::{
    AnswerStream, ChatModel, Engine, EngineError, EngineEvent, ModelEndpoint, ModelError,
    ModelServer, PluginEngineSpec, PluginNoticeMessage, TurnContext, VoiceError, VoiceLink,
};
use crate::turn::TurnStatus;
use crate::voice::{Lang, ListenState, VoiceEvent, VoiceInfo, VoiceLevels, VoiceMode};

pub mod feed;
pub mod history;
mod memory;
pub mod models;
pub mod outcomes;
pub mod scenarios;
mod stores;

pub use memory::MockMemoryStore;
pub use models::MockModelStore;
pub use stores::{MockProfileStore, MockSessionStore, MockSettingsStore};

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

/// Records what the core asks the voice chain, and emits events on demand.
#[derive(Debug)]
pub struct MockVoiceLink {
    spoken: Mutex<Vec<(TurnId, String, Lang)>>,
    refused: Mutex<Option<u32>>,
    stops: Mutex<u32>,
    ended: Mutex<Vec<TurnId>>,
    settings: Mutex<Option<CoreSettings>>,
    levels: Mutex<bool>,
    level_sender: watch::Sender<VoiceLevels>,
    mode: Mutex<VoiceMode>,
    listen: Mutex<ListenState>,
    ptt: Mutex<bool>,
    sender: mpsc::UnboundedSender<VoiceEvent>,
    receiver: Mutex<Option<mpsc::UnboundedReceiver<VoiceEvent>>>,
}

impl Default for MockVoiceLink {
    fn default() -> Self {
        #[expect(
            clippy::disallowed_methods,
            reason = "mirrors VoiceLink::take_events, unbounded on purpose (ADR-0029)"
        )]
        let (sender, receiver) = mpsc::unbounded_channel();
        Self {
            spoken: Mutex::default(),
            refused: Mutex::default(),
            stops: Mutex::default(),
            ended: Mutex::default(),
            settings: Mutex::default(),
            levels: Mutex::default(),
            level_sender: watch::Sender::new(VoiceLevels::default()),
            mode: Mutex::new(VoiceMode::Listen),
            listen: Mutex::new(ListenState::Idle),
            ptt: Mutex::default(),
            sender,
            receiver: Mutex::new(Some(receiver)),
        }
    }
}

impl MockVoiceLink {
    /// Sends an event to the core, as the voice chain would. Returns
    /// whether the core still listens: a test may have dropped the receiver
    /// on purpose.
    pub fn emit(&self, event: VoiceEvent) -> bool {
        self.sender.send(event).is_ok()
    }

    /// Sentences spoken so far, with their turn and language.
    #[must_use]
    pub fn spoken(&self) -> Vec<(TurnId, String, Lang)> {
        self.spoken.lock().clone()
    }

    /// Makes every `speak` fail, as a voice chain without a device would,
    /// and counts the refused sentences.
    pub fn refuse_speech(&self) {
        *self.refused.lock() = Some(0);
    }

    /// Sentences refused since [`refuse_speech`](Self::refuse_speech).
    #[must_use]
    pub fn refused(&self) -> u32 {
        self.refused.lock().unwrap_or(0)
    }

    /// Settings last applied by the core.
    #[must_use]
    pub fn settings(&self) -> Option<CoreSettings> {
        self.settings.lock().clone()
    }

    /// Sets the sound levels, as the voice chain would.
    pub fn set_levels(&self, levels: VoiceLevels) {
        self.level_sender.send_replace(levels);
    }

    /// Whether sound levels are reported.
    #[must_use]
    pub fn levels_reported(&self) -> bool {
        *self.levels.lock()
    }

    /// The turns ended with `end_turn`, in order.
    #[must_use]
    pub fn ended(&self) -> Vec<TurnId> {
        self.ended.lock().clone()
    }

    /// Number of `stop` calls.
    #[must_use]
    pub fn stops(&self) -> u32 {
        *self.stops.lock()
    }

    /// Current microphone mode.
    #[must_use]
    pub fn mode(&self) -> VoiceMode {
        *self.mode.lock()
    }

    /// Listening state last set by the core.
    #[must_use]
    pub fn listen_state(&self) -> ListenState {
        *self.listen.lock()
    }

    /// Whether the push-to-talk key is held.
    #[must_use]
    pub fn ptt_pressed(&self) -> bool {
        *self.ptt.lock()
    }
}

#[async_trait]
impl VoiceLink for MockVoiceLink {
    async fn speak(&self, text: String, turn_id: TurnId, lang: Lang) -> Result<(), VoiceError> {
        if let Some(refused) = self.refused.lock().as_mut() {
            *refused += 1;
            return Err(VoiceError::Device("the mock refuses to speak".to_owned()));
        }
        self.spoken.lock().push((turn_id, text, lang));
        Ok(())
    }

    async fn end_turn(&self, turn_id: TurnId) {
        self.ended.lock().push(turn_id);
    }

    async fn stop(&self) {
        *self.stops.lock() += 1;
    }

    async fn set_mode(&self, mode: VoiceMode) -> Result<(), VoiceError> {
        *self.mode.lock() = mode;
        Ok(())
    }

    async fn set_listen_state(&self, state: ListenState) {
        *self.listen.lock() = state;
    }

    async fn push_to_talk(&self, pressed: bool) {
        *self.ptt.lock() = pressed;
    }

    async fn configure(&self, settings: &CoreSettings) -> Result<(), VoiceError> {
        *self.settings.lock() = Some(settings.clone());
        Ok(())
    }

    async fn input_devices(&self) -> Vec<AudioDevice> {
        vec![AudioDevice {
            id: "default".into(),
            name: "Microphone".into(),
            is_default: true,
        }]
    }

    /// The demo's voices, [`outcomes::voices`].
    async fn voices(&self) -> Result<Vec<VoiceInfo>, VoiceError> {
        Ok(outcomes::voices())
    }

    async fn report_levels(&self, enabled: bool) {
        *self.levels.lock() = enabled;
    }

    fn levels(&self) -> watch::Receiver<VoiceLevels> {
        self.level_sender.subscribe()
    }

    fn take_events(&self) -> Option<mpsc::UnboundedReceiver<VoiceEvent>> {
        self.receiver.lock().take()
    }
}

/// A model server whose behavior is set by the test.
///
/// Once started, its endpoint is the profile's `baseUrl`, without a key.
#[derive(Debug)]
pub struct MockModelServer {
    health: watch::Sender<ModelHealth>,
    endpoint: Mutex<Option<ModelEndpoint>>,
    fail_start: Mutex<Option<String>>,
    failing_profiles: Mutex<Vec<ModelProfileId>>,
    starts: Mutex<Vec<ModelProfileId>>,
}

impl Default for MockModelServer {
    fn default() -> Self {
        Self {
            health: watch::Sender::new(ModelHealth::Stopped),
            endpoint: Mutex::default(),
            fail_start: Mutex::default(),
            failing_profiles: Mutex::default(),
            starts: Mutex::default(),
        }
    }
}

impl MockModelServer {
    /// Forces the reported health (slow, degraded, down…) and notifies the
    /// receivers of [`ModelServer::health_updates`].
    pub fn set_health(&self, health: ModelHealth) {
        self.health.send_replace(health);
    }

    /// Makes the next `start` calls fail with `reason`; `None` restores them.
    pub fn fail_start(&self, reason: Option<String>) {
        *self.fail_start.lock() = reason;
    }

    /// Makes every `start` on `profile` fail, the others succeed.
    pub fn fail_profile(&self, profile: ModelProfileId) {
        self.failing_profiles.lock().push(profile);
    }

    /// The profiles `start` was called with, in order.
    #[must_use]
    pub fn starts(&self) -> Vec<ModelProfileId> {
        self.starts.lock().clone()
    }
}

#[async_trait]
impl ModelServer for MockModelServer {
    async fn start(&self, profile: &ModelProfile) -> Result<(), ModelError> {
        self.starts.lock().push(profile.name.clone());
        let failure = self.fail_start.lock().clone().or_else(|| {
            self.failing_profiles
                .lock()
                .contains(&profile.name)
                .then(|| format!("{} cannot start", profile.name))
        });
        if let Some(reason) = failure {
            *self.endpoint.lock() = None;
            self.set_health(ModelHealth::Down {
                reason: reason.clone(),
            });
            return Err(ModelError::Start(reason));
        }
        *self.endpoint.lock() = Some(ModelEndpoint {
            base_url: profile.base_url.clone(),
            api_key: None,
        });
        self.set_health(ModelHealth::Ready);
        Ok(())
    }

    async fn stop(&self) -> Result<(), ModelError> {
        *self.endpoint.lock() = None;
        self.set_health(ModelHealth::Stopped);
        Ok(())
    }

    async fn health(&self) -> ModelHealth {
        self.health.borrow().clone()
    }

    fn health_updates(&self) -> watch::Receiver<ModelHealth> {
        self.health.subscribe()
    }

    async fn endpoint(&self) -> Option<ModelEndpoint> {
        self.endpoint.lock().clone()
    }
}

/// One scripted answer of [`MockChatModel`].
#[derive(Debug, Clone)]
pub enum MockAnswer {
    /// These events, then the end of the stream.
    Events(Vec<ChatEvent>),
    /// These events, then nothing more: the stream hangs until dropped.
    Hang(Vec<ChatEvent>),
    /// The request fails.
    Fail(ChatError),
}

/// A model that plays its answers in order and records the requests.
#[derive(Debug, Default)]
pub struct MockChatModel {
    answers: Mutex<VecDeque<MockAnswer>>,
    requests: Mutex<Vec<ChatRequest>>,
}

impl MockChatModel {
    /// A model that gives `answers`, one per request.
    #[must_use]
    pub fn new(answers: Vec<MockAnswer>) -> Self {
        Self {
            answers: Mutex::new(answers.into()),
            requests: Mutex::default(),
        }
    }

    /// The requests received so far.
    pub fn requests(&self) -> Vec<ChatRequest> {
        self.requests.lock().clone()
    }
}

#[async_trait]
impl ChatModel for MockChatModel {
    async fn chat(&self, request: &ChatRequest) -> Result<Box<dyn AnswerStream>, ChatError> {
        self.requests.lock().push(request.clone());
        let answer = self.answers.lock().pop_front();
        match answer {
            Some(MockAnswer::Events(events)) => Ok(Box::new(ScriptedAnswer {
                events: events.into(),
                hang: false,
            })),
            Some(MockAnswer::Hang(events)) => Ok(Box::new(ScriptedAnswer {
                events: events.into(),
                hang: true,
            })),
            Some(MockAnswer::Fail(error)) => Err(error),
            None => Err(ChatError::Protocol("no scripted answer left".to_owned())),
        }
    }
}

struct ScriptedAnswer {
    events: VecDeque<ChatEvent>,
    hang: bool,
}

#[async_trait]
impl AnswerStream for ScriptedAnswer {
    async fn next(&mut self) -> Result<Option<ChatEvent>, ChatError> {
        match self.events.pop_front() {
            Some(event) => Ok(Some(event)),
            None if self.hang => std::future::pending().await,
            None => Ok(None),
        }
    }
}
