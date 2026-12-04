//! What the orchestrator and its turn tasks share: the session and the
//! settings a turn needs. Held behind a `std` mutex, never
//! across an `.await`.

use std::time::{SystemTime, UNIX_EPOCH};

use jarvis_protocol::{
    LatencyStats, Session, SessionId, ToolCall, ToolResult, Turn, TurnContext, TurnId, TurnStatus,
    UserInput,
};
use uuid::Uuid;

use super::config::OrchestratorConfig;

/// The shared state.
#[derive(Debug)]
pub(super) struct Shared {
    pub(super) session: Session,
    pub(super) config: OrchestratorConfig,
}

impl Shared {
    /// A new session, for `config`.
    pub(super) fn new(config: OrchestratorConfig) -> Self {
        let now = now_ms();
        Self {
            session: Session {
                id: SessionId::new(Uuid::now_v7().to_string()),
                turns: Vec::new(),
                profile: config.profile.name.clone(),
                created_at_ms: now,
                updated_at_ms: now,
            },
            config,
        }
    }

    /// Opens a turn for `input`: adds it to the session and returns what
    /// the engine needs to run it.
    pub(super) fn begin(&mut self, input: UserInput) -> TurnContext {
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
        TurnContext {
            session: self.session.clone(),
            turn,
            profile: self.config.profile.clone(),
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
