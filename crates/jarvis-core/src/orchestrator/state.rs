//! What the orchestrator and its turn tasks share: the session and the
//! settings a turn needs. Held behind a `std` mutex, never
//! across an `.await`.

use std::time::{SystemTime, UNIX_EPOCH};

use jarvis_protocol::{
    LatencyStats, ModelHealth, ModelProfile, Session, SessionId, ToolCall, ToolResult, Turn,
    TurnContext, TurnId, TurnStatus, UserInput,
};
use uuid::Uuid;

use super::config::OrchestratorConfig;

/// The shared state.
#[derive(Debug)]
pub(super) struct Shared {
    pub(super) session: Session,
    pub(super) config: OrchestratorConfig,
    /// The last state relayed from the model server; `None` before any.
    pub(super) model: Option<ModelHealth>,
    /// When the user stopped asking, for the first word of the turn.
    heard: Option<FirstWord>,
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
    pub(super) fn new(config: OrchestratorConfig, profile: &ModelProfile) -> Self {
        let now = now_ms();
        Self {
            session: Session {
                id: SessionId::new(Uuid::now_v7().to_string()),
                turns: Vec::new(),
                profile: profile.name.clone(),
                created_at_ms: now,
                updated_at_ms: now,
            },
            config,
            model: None,
            heard: None,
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
        let now = now_ms();
        let turn = Turn {
            id: TurnId::new(Uuid::now_v7().to_string()),
            session_id: self.session.id.clone(),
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
        self.session.turns.push(turn.clone());
        self.session.updated_at_ms = now;
        self.session.profile = profile.name.clone();
        self.heard = Some(FirstWord {
            turn_id: turn.id.clone(),
            since_ms: speech_end_ms.unwrap_or(now),
            after_ms: None,
        });
        TurnContext {
            session: self.session.clone(),
            turn,
            profile,
            extra_context: Vec::new(),
            now_ms: now,
            time_zone: self.config.time_zone.clone(),
            thinking: self.config.thinking,
        }
    }

    /// Appends answer text to the turn: kept even when it is interrupted.
    pub(super) fn append(&mut self, turn_id: &TurnId, text: &str) {
        if let Some(turn) = self.turn_mut(turn_id) {
            turn.output.push_str(text);
        }
    }

    pub(super) fn record_call(&mut self, turn_id: &TurnId, call: ToolCall) {
        if let Some(turn) = self.turn_mut(turn_id) {
            turn.tool_calls.push(call);
        }
    }

    pub(super) fn record_result(&mut self, turn_id: &TurnId, result: ToolResult) {
        if let Some(turn) = self.turn_mut(turn_id) {
            turn.tool_results.push(result);
        }
    }

    /// The voice started speaking `turn_id` (`tts.started`): records the
    /// first word, once, in the turn's latency if it has already ended.
    pub(super) fn first_word(&mut self, turn_id: &TurnId) {
        let now = now_ms();
        let Some(heard) = self
            .heard
            .as_mut()
            .filter(|heard| &heard.turn_id == turn_id && heard.after_ms.is_none())
        else {
            return;
        };
        let after_ms = u32::try_from(now.saturating_sub(heard.since_ms)).unwrap_or(u32::MAX);
        heard.after_ms = Some(after_ms);
        if let Some(latency) = self
            .turn_mut(turn_id)
            .and_then(|turn| turn.latency.as_mut())
        {
            latency.first_word_ms = Some(after_ms);
        }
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
        self.session.turns.iter().any(|turn| &turn.id == turn_id)
    }

    /// Closes the turn with its status and latency.
    pub(super) fn end(&mut self, turn_id: &TurnId, status: TurnStatus, latency: LatencyStats) {
        let now = now_ms();
        if let Some(turn) = self.turn_mut(turn_id) {
            turn.status = status;
            turn.latency = Some(latency);
            turn.ended_at_ms = Some(now);
        }
        self.session.updated_at_ms = now;
    }

    fn turn_mut(&mut self, turn_id: &TurnId) -> Option<&mut Turn> {
        self.session
            .turns
            .iter_mut()
            .rev()
            .find(|turn| &turn.id == turn_id)
    }
}

/// Wall-clock time in milliseconds since the Unix epoch. A clock set before
/// 1970 reads as the epoch.
fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| {
            u64::try_from(since.as_millis()).unwrap_or(u64::MAX)
        })
}
