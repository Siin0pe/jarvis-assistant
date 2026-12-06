//! What the orchestrator and its turn tasks share: the session and the
//! settings a turn needs. Held behind a `parking_lot` mutex, never across an
//! `.await` (ADR-0018).

use jarvis_protocol::{
    LatencyStats, ModelHealth, ModelProfile, SessionHead, ToolCall, ToolResult, Turn, TurnContext,
    TurnId, TurnStatus, UserInput,
};
use std::sync::Arc;

use uuid::Uuid;

use super::config::OrchestratorConfig;
use super::ports::Clock;
use crate::clock;
use crate::sessions::OpenSession;

/// The shared state.
#[derive(Debug)]
pub(super) struct Shared {
    pub(super) session: OpenSession,
    pub(super) config: OrchestratorConfig,
    /// The last state relayed from the model server; `None` before any.
    pub(super) model: Option<ModelHealth>,
    /// When the user stopped asking, for the first word of the turn.
    heard: Option<FirstWord>,
    clock: Arc<dyn Clock>,
}

/// The first word heard of the current turn (ENF-01).
#[derive(Debug)]
struct FirstWord {
    turn_id: TurnId,
    /// End of speech for a spoken request, the turn's start otherwise
    /// (epoch milliseconds).
    since_ms: u64,
    after_ms: Option<u32>,
}

impl Shared {
    /// A new session, on `profile`.
    pub(super) fn new(
        config: OrchestratorConfig,
        profile: &ModelProfile,
        clock: Arc<dyn Clock>,
    ) -> Self {
        Self {
            session: OpenSession::new(profile.name.clone(), clock.now_ms()),
            config,
            model: None,
            heard: None,
            clock,
        }
    }

    /// Opens a turn for `input` on `profile`: adds it to the session and
    /// returns what the engine needs to run it. `speech_end_ms` is when a
    /// spoken request ended.
    pub(super) fn begin(
        &mut self,
        input: UserInput,
        profile: ModelProfile,
        speech_end_ms: Option<u64>,
    ) -> TurnContext {
        let lang = match &input {
            UserInput::Voice { lang, .. } => *lang,
            _ => self.config.language,
        };
        let now = self.clock.now_ms();
        let turn = Turn {
            id: TurnId::new(Uuid::now_v7().to_string()),
            session_id: self.session.id().clone(),
            input,
            lang,
            output: String::new(),
            status: TurnStatus::Running,
            tool_calls: Vec::new(),
            tool_results: Vec::new(),
            latency: None,
            started_at_ms: now,
            ended_at_ms: None,
        };
        // The history the engine reads: the turns before this one.
        let history = self.session.history();
        self.session.push(turn.clone(), profile.name.clone(), now);
        self.heard = Some(FirstWord {
            turn_id: turn.id.clone(),
            since_ms: speech_end_ms.unwrap_or(now),
            after_ms: None,
        });
        TurnContext {
            history,
            turn,
            profile,
            extra_context: Vec::new(),
            now_ms: now,
            time_zone: self.config.time_zone.clone(),
            os: self.config.os.clone(),
            thinking: self.config.thinking,
        }
    }

    /// Appends answer text to the turn: kept even when it is interrupted.
    pub(super) fn append(&mut self, turn_id: &TurnId, text: &str) {
        if let Some(turn) = self.session.turn_mut(turn_id) {
            turn.output.push_str(text);
        }
    }

    pub(super) fn record_call(&mut self, turn_id: &TurnId, call: ToolCall) {
        if let Some(turn) = self.session.turn_mut(turn_id) {
            turn.tool_calls.push(call);
        }
    }

    pub(super) fn record_result(&mut self, turn_id: &TurnId, result: ToolResult) {
        if let Some(turn) = self.session.turn_mut(turn_id) {
            turn.tool_results.push(result);
        }
    }

    /// The voice started speaking `turn_id` (`tts.started`): records the
    /// first word, once, in the turn's latency if it has already ended.
    /// Returns the ended turn so changed, to record it again.
    pub(super) fn first_word(&mut self, turn_id: &TurnId) -> Option<(SessionHead, Turn)> {
        let now = self.clock.now_ms();
        let heard = self
            .heard
            .as_mut()
            .filter(|heard| &heard.turn_id == turn_id && heard.after_ms.is_none())?;
        let after_ms = clock::latency_ms(now.saturating_sub(heard.since_ms));
        heard.after_ms = Some(after_ms);
        let latency = self
            .session
            .turn_mut(turn_id)
            .and_then(|turn| turn.latency.as_mut())?;
        latency.first_word_ms = Some(after_ms);
        self.recorded(turn_id)
    }

    /// The first word heard of `turn_id`, when the voice spoke it already.
    pub(super) fn first_word_ms(&self, turn_id: &TurnId) -> Option<u32> {
        self.heard
            .as_ref()
            .filter(|heard| &heard.turn_id == turn_id)
            .and_then(|heard| heard.after_ms)
    }

    /// Whether `turn_id` belongs to this session (`turn.interrupt`).
    pub(super) fn knows(&self, turn_id: &TurnId) -> bool {
        self.session.turn(turn_id).is_some()
    }

    /// Ends the turn with its status and latency, and returns it with its
    /// session, to record. `None` when the turn is not this session's or has
    /// ended already: a bug (a session closes only once its turn ended),
    /// logged, and the turn is not recorded.
    pub(super) fn end(
        &mut self,
        turn_id: &TurnId,
        status: TurnStatus,
        latency: LatencyStats,
    ) -> Option<(SessionHead, Turn)> {
        let now = self.clock.now_ms();
        let Some(turn) = self.session.turn_mut(turn_id) else {
            tracing::error!("the turn that ends is not in the open session: not recorded");
            return None;
        };
        if let Err(err) = turn.end(status, latency, now) {
            tracing::error!(error = %err, "the turn cannot end");
            return None;
        }
        self.session.touch(now);
        self.recorded(turn_id)
    }

    /// Closes the session and opens a new one on `profile` (`listen.stop`,
    /// EF-27): the next request starts a new conversation. A first word
    /// still due belongs to the closed session and is dropped.
    pub(super) fn close(&mut self, profile: &ModelProfile) {
        self.session = OpenSession::new(profile.name.clone(), self.clock.now_ms());
        self.heard = None;
    }

    /// The turn `turn_id` and its session, as the store records them.
    fn recorded(&self, turn_id: &TurnId) -> Option<(SessionHead, Turn)> {
        let turn = self.session.turn(turn_id)?.clone();
        Some((self.session.head().clone(), turn))
    }
}
