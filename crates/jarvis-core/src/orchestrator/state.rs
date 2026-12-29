//! What the orchestrator and its turn tasks share: the session and the
//! settings a turn needs. Held behind a `parking_lot` mutex, never across an
//! `.await` (ADR-0018). An ended turn that changes is recorded here, under
//! that lock, so an older version can never be queued after a newer one.

use std::sync::Arc;

use jarvis_protocol::{
    LatencyStats, ModelHealth, ModelProfile, ModelProfileId, NoticeId, PlanId, Session, TokenUsage,
    ToolCall, ToolResult, Turn, TurnContext, TurnId, TurnStatus, UserInput,
};

use uuid::Uuid;

use super::config::OrchestratorConfig;
use super::said::{Said, Speech};
use crate::clock::Clock;
use crate::sessions::{OpenSession, SessionManager};

/// The shared state.
#[derive(Debug)]
pub(super) struct Shared {
    pub(super) session: OpenSession,
    pub(super) config: OrchestratorConfig,
    /// The last state relayed from the model server; `None` before any.
    pub(super) model: Option<ModelHealth>,
    /// The user cut the microphone (`voice.mute`): never recorded, a
    /// start opens it.
    pub(super) muted: bool,
    /// When the user stopped asking, for the first word of the turn.
    heard: Option<FirstWord>,
    /// The last turn's request, when more speech may still go on with it.
    pub(super) open_request: Option<OpenRequest>,
    /// The wait notice the running turn shows, kept here so the close of the
    /// turn closes it first (ADR-0118, ADR-0165).
    pub(super) wait_notice: Option<NoticeId>,
    /// The text of the running answer not yet let out (a word that may be a
    /// tool's name), written if the turn is interrupted.
    pub(super) held: String,
    /// When the current turn wrote its first token, kept by turn id so the
    /// orchestrator records it when closing an interrupted turn itself.
    first_token: Option<(TurnId, jarvis_protocol::Millis)>,
    /// The sentences the voice took of the last turn it was given.
    pub(super) said: Said,
    /// The last measures of the turns, for the telemetry (`telemetry.tick`).
    measures: Measures,
    clock: Arc<dyn Clock>,
    sessions: Arc<SessionManager>,
}

/// What the telemetry shows of the last turns (spec §6.7, EF-13): each
/// value as last measured, `None` until it is.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct TurnMeasures {
    /// Generation speed: llama-server's `timings.predicted_per_second`, live
    /// from the engine's `Speed`, then the last timed answer's from its
    /// `Done { usage }`.
    pub tokens_per_second: Option<f32>,
    /// First token of the last answer that wrote one, from its turn's start,
    /// set as soon as it comes.
    pub first_token_ms: Option<jarvis_protocol::Millis>,
    /// First word heard of the last turn spoken (`tts.started`, ENF-01),
    /// the value `turn.ended` carries or, when the voice speaks after the
    /// turn ended, the one recorded in the turn then.
    pub first_word_ms: Option<jarvis_protocol::Millis>,
    /// Tokens the open session holds in the active profile's context: the
    /// prompt and the answer of its last model request (`usage`). 0 for a
    /// session that has sent nothing to that profile's model yet: a profile
    /// switch starts the count again.
    pub context_used_tokens: u32,
    /// The active profile's context size, in tokens: read with the context
    /// used, so both are the same profile's.
    pub context_max_tokens: u32,
}

/// The measures kept between turns.
#[derive(Debug, Default)]
struct Measures {
    tokens_per_second: Option<f32>,
    first_token_ms: Option<jarvis_protocol::Millis>,
    first_word_ms: Option<jarvis_protocol::Millis>,
    /// The open session's, with the profile whose model counted them;
    /// reset with the session.
    context: Option<(ModelProfileId, u32)>,
}

/// The first word heard of the current turn (ENF-01).
#[derive(Debug)]
struct FirstWord {
    turn_id: TurnId,
    /// End of speech for a spoken request, the turn's start otherwise
    /// (epoch milliseconds).
    since_ms: jarvis_protocol::Timestamp,
    after_ms: Option<jarvis_protocol::Millis>,
}

/// A spoken request its user may still be saying (ADR-0133).
#[derive(Debug)]
pub(super) struct OpenRequest {
    pub(super) turn_id: TurnId,
    /// When its answer's first text or its card came, `None` before.
    pub(super) answered_at_ms: Option<jarvis_protocol::Timestamp>,
    /// How many utterances went on with its first one.
    pub(super) rests: u8,
    /// Its turn called a tool as it was being stopped, or may have: the
    /// closed turn records no call (ADR-0165).
    pub(super) acted: bool,
    /// What its turn reads of the card it closed (`card_left`).
    pub(super) card: Option<String>,
}

impl Shared {
    /// A new session, on `profile`.
    pub(super) fn new(
        config: OrchestratorConfig,
        profile: &ModelProfile,
        clock: Arc<dyn Clock>,
        sessions: Arc<SessionManager>,
    ) -> Self {
        Self {
            session: OpenSession::new(profile.name.clone(), clock.now()),
            config,
            model: None,
            muted: false,
            heard: None,
            open_request: None,
            wait_notice: None,
            held: String::new(),
            first_token: None,
            said: Said::default(),
            measures: Measures::default(),
            clock,
            sessions,
        }
    }

    /// Opens a turn for `input` on `profile`: adds it to the session and
    /// returns what the engine needs to run it. `speech_end_ms` is when a
    /// spoken request ended.
    pub(super) fn begin(
        &mut self,
        input: UserInput,
        profile: ModelProfile,
        speech_end_ms: Option<jarvis_protocol::Timestamp>,
    ) -> TurnContext {
        let lang = match &input {
            UserInput::Voice { lang, .. } => *lang,
            UserInput::Text { .. } | UserInput::Action { .. } | UserInput::Notice { .. } => {
                self.config.settings.language
            }
        };
        let now = self.clock.now();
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
        let history = self.session.context();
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
            thinking: self.config.settings.thinking,
            action: None,
        }
    }

    /// `plan_id`, a plan of `turn_id`, asks the user on a card from now on.
    /// Ignored once the turn is closed: what is kept is the next one's.
    pub(super) fn opens_card(&mut self, turn_id: &TurnId, plan_id: &PlanId) {
        if self.is_open(turn_id) {
            self.said.opens_card(turn_id, plan_id, self.clock.now());
            // What the user says from now on answers it; what they were
            // already saying may still go on with their request.
            self.answers_request();
        }
    }

    /// The voice ended `speech_id`: what it was.
    pub(super) fn question_ended(&mut self, speech_id: &TurnId) -> Speech {
        self.said.question_ended(speech_id, self.clock.now())
    }

    /// The voice is stopped: a question it says is not heard whole.
    pub(super) fn question_cut(&mut self) {
        self.said.question_cut(self.clock.now());
    }

    /// The voice said nothing of `speech_id`: what it was.
    pub(super) fn question_never_sounded(&mut self, speech_id: &TurnId) -> Speech {
        self.said
            .question_never_sounded(speech_id, self.clock.now())
    }

    /// Whether `turn_id` is the open, running turn of the current session.
    pub(super) fn is_open(&self, turn_id: &TurnId) -> bool {
        self.session.running() == Some(turn_id)
    }

    /// Appends answer text to the turn while it is still open: kept even when
    /// it is interrupted, and ignored once closed.
    pub(super) fn append(&mut self, turn_id: &TurnId, text: &str) {
        if !self.is_open(turn_id) {
            return;
        }
        if let Some(turn) = self.session.turn_mut(turn_id) {
            turn.output.push_str(text);
        }
    }

    pub(super) fn record_call(&mut self, turn_id: &TurnId, call: ToolCall) {
        if !self.is_open(turn_id) {
            return;
        }
        if let Some(turn) = self.session.turn_mut(turn_id) {
            turn.tool_calls.push(call);
        }
    }

    pub(super) fn record_result(&mut self, turn_id: &TurnId, result: ToolResult) {
        if !self.is_open(turn_id) {
            return;
        }
        if let Some(turn) = self.session.turn_mut(turn_id) {
            turn.tool_results.push(result);
        }
    }

    /// The voice started speaking `turn_id` (`tts.started`): records the
    /// first word, once, in the turn's latency if it has already ended,
    /// and records the ended turn again. Returns the measure when this call
    /// took it, `None` when it was taken already or the turn is not heard.
    pub(super) fn first_word(&mut self, turn_id: &TurnId) -> Option<jarvis_protocol::Millis> {
        let now = self.clock.now();
        let heard = self
            .heard
            .as_mut()
            .filter(|heard| &heard.turn_id == turn_id && heard.after_ms.is_none())?;
        let after_ms = now.since(heard.since_ms);
        heard.after_ms = Some(after_ms);
        self.measures.first_word_ms = Some(after_ms);
        // Still running: its end reads the first word (`first_word_ms`).
        if let Some(latency) = self
            .session
            .turn_mut(turn_id)
            .and_then(|turn| turn.latency.as_mut())
        {
            latency.first_word_ms = Some(after_ms);
            self.record(turn_id);
        }
        Some(after_ms)
    }

    /// The voice takes the next sentence of `turn_id`, which ends at `end`
    /// in its answer. Ignored once `turn_id` is closed, returning `false`.
    pub(super) fn said(&mut self, turn_id: &TurnId, end: u32) -> bool {
        let open = self.is_open(turn_id);
        if open {
            self.said.takes(turn_id, end);
        }
        open
    }

    /// The first word heard of `turn_id`, when the voice spoke it already.
    pub(super) fn first_word_ms(&self, turn_id: &TurnId) -> Option<jarvis_protocol::Millis> {
        self.heard
            .as_ref()
            .filter(|heard| &heard.turn_id == turn_id)
            .and_then(|heard| heard.after_ms)
    }

    /// The speed of the answer being written for `turn_id`; ignored once the
    /// turn has closed.
    pub(super) fn timed(&mut self, turn_id: &TurnId, tokens_per_second: f32) {
        if self.is_open(turn_id) {
            self.measures.tokens_per_second = Some(tokens_per_second);
        }
    }

    /// The first token of `turn_id`'s answer, `after_ms` into its turn;
    /// recorded once per turn and ignored once the turn has closed.
    pub(super) fn first_token(&mut self, turn_id: &TurnId, after_ms: jarvis_protocol::Millis) {
        if !self.is_open(turn_id) {
            return;
        }
        if self
            .first_token
            .as_ref()
            .is_some_and(|(id, _)| id == turn_id)
        {
            return;
        }
        self.first_token = Some((turn_id.clone(), after_ms));
        self.measures.first_token_ms = Some(after_ms);
        self.answers_request();
    }

    /// The open request has its answer from now on, a text or a card.
    fn answers_request(&mut self) {
        let now = self.clock.now();
        if let Some(open) = &mut self.open_request {
            open.answered_at_ms.get_or_insert(now);
        }
    }

    /// The first token latency recorded for `turn_id`, if any.
    pub(super) fn first_token_ms(&self, turn_id: &TurnId) -> Option<jarvis_protocol::Millis> {
        self.first_token
            .as_ref()
            .filter(|(id, _)| id == turn_id)
            .map(|(_, after_ms)| *after_ms)
    }

    /// The engine's token counts at the end of `turn_id`: the speed of its
    /// answer when the model timed it, and the context the session holds in
    /// the model of the profile the turn ran on. Ignored once closed.
    pub(super) fn measured(&mut self, turn_id: &TurnId, usage: Option<TokenUsage>) {
        if !self.is_open(turn_id) {
            return;
        }
        let Some(usage) = usage else {
            return;
        };
        if let Some(speed) = usage.tokens_per_second {
            self.measures.tokens_per_second = Some(speed);
        }
        let tokens = usage.prompt_tokens.saturating_add(usage.completion_tokens);
        self.measures.context = Some((self.session.head().profile.clone(), tokens));
    }

    /// The last measures, for the telemetry, the context as held in
    /// `profile`'s model.
    pub(super) fn measures(&self, profile: &ModelProfile) -> TurnMeasures {
        TurnMeasures {
            tokens_per_second: self.measures.tokens_per_second,
            first_token_ms: self.measures.first_token_ms,
            first_word_ms: self.measures.first_word_ms,
            context_used_tokens: self
                .measures
                .context
                .as_ref()
                .filter(|(counted_by, _)| *counted_by == profile.name)
                .map_or(0, |(_, tokens)| *tokens),
            context_max_tokens: profile.ctx_size,
        }
    }

    /// The status of `turn_id`; `None` when this session holds no such turn.
    pub(super) fn status_of(&self, turn_id: &TurnId) -> Option<TurnStatus> {
        self.session.turn(turn_id).map(|turn| turn.status)
    }

    /// Whether `turn_id` belongs to this session (`turn.interrupt`).
    pub(super) fn knows(&self, turn_id: &TurnId) -> bool {
        self.session.turn(turn_id).is_some()
    }

    /// Now, in milliseconds since the Unix epoch: the injected clock's.
    pub(super) fn now(&self) -> jarvis_protocol::Timestamp {
        self.clock.now()
    }

    /// Ends `turn_id` with its status and latency, and records it. Returns
    /// `true` if this call closed the turn, or `false` when it has already
    /// ended (or belongs to a closed session), so only one caller closes a
    /// turn (ADR-0165).
    pub(super) fn end(
        &mut self,
        turn_id: &TurnId,
        status: TurnStatus,
        latency: LatencyStats,
    ) -> bool {
        if !self.is_open(turn_id) {
            return false;
        }
        let now = self.clock.now();
        let Some(turn) = self.session.turn_mut(turn_id) else {
            return false;
        };
        if let Err(err) = turn.end(status, latency, now) {
            tracing::error!(error = %err, "the turn cannot end");
            return false;
        }
        self.session.touch(now);
        self.record(turn_id);
        true
    }

    /// Closes the session and opens a new one on `profile` (`listen.stop`,
    /// EF-27): the next request starts a new conversation. A first word
    /// still due belongs to the closed session and is dropped. Gives the
    /// closed session back: its requests go to the memory (ADR-0039), and
    /// `history.delete` reopens it when the store cannot delete it.
    pub(super) fn take(&mut self, profile: &ModelProfile) -> OpenSession {
        self.reopen(OpenSession::new(profile.name.clone(), self.clock.now()))
    }

    /// Opens `session` in place of the open one, which it gives back, as it
    /// was when [`take`](Self::take) closed it.
    pub(super) fn reopen(&mut self, session: OpenSession) -> OpenSession {
        self.heard = None;
        self.first_token = None;
        // A new conversation holds nothing in the model's context yet.
        self.measures.context = None;
        std::mem::replace(&mut self.session, session)
    }

    /// Closes the session and opens the recorded `session` again
    /// (`history.resume`, EF-15): the next request continues it, its turns
    /// read as history. A first word still due belongs to the closed
    /// session and is dropped. Gives the closed session back, for its
    /// memory.
    pub(super) fn resume(&mut self, session: Session) -> OpenSession {
        self.reopen(OpenSession::resumed(session))
    }

    /// The user left what a plugin waited for (« stop », a pause): the next
    /// request is not held to it, after a restart either. A running turn is
    /// recorded at its end.
    pub(super) fn forget_awaited(&mut self) {
        for turn_id in self.session.forget_awaited() {
            if self
                .session
                .turn(&turn_id)
                .is_some_and(|turn| turn.status.is_final())
            {
                self.record(&turn_id);
            }
        }
    }

    /// Queues the turn `turn_id` and its session for the store: one
    /// pointer, the turn is not copied.
    fn record(&self, turn_id: &TurnId) {
        if let Some(turn) = self.session.turn(turn_id) {
            self.sessions
                .record(self.session.head().clone(), Arc::clone(turn));
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicU64, Ordering};

    use jarvis_protocol::mock::MockSessionStore;
    use jarvis_protocol::{
        CoreSettings, Lang, ModelProfile, ModelProfileId, ProfileOrigin, UserInput,
    };

    use super::*;

    #[derive(Debug)]
    struct TestClock(AtomicU64);

    impl Clock for TestClock {
        fn now(&self) -> jarvis_protocol::Timestamp {
            jarvis_protocol::Timestamp::new(self.0.load(Ordering::SeqCst))
        }
    }

    fn profile(name: &str) -> ModelProfile {
        ModelProfile {
            name: ModelProfileId::new(name),
            origin: ProfileOrigin::Manual,
            base_url: jarvis_protocol::LOCAL_MODEL_SERVER.to_owned(),
            model: "model.gguf".to_owned(),
            mmproj: None,
            ctx_size: jarvis_protocol::CATALOGUE_CONTEXT,
            local: true,
        }
    }

    fn shared() -> Shared {
        Shared::new(
            OrchestratorConfig {
                settings: CoreSettings::default(),
                time_zone: "Europe/Paris".to_owned(),
                os: "freebsd".to_owned(),
            },
            &profile("standard"),
            Arc::new(TestClock(AtomicU64::new(1_000))),
            Arc::new(SessionManager::new(Arc::new(MockSessionStore::new()))),
        )
    }

    #[test]
    fn the_first_word_is_taken_once_per_turn_and_only_for_that_turn() {
        let mut shared = shared();
        let context = shared.begin(
            UserInput::Text {
                attachments: None,
                text: "Bonjour".to_owned(),
            },
            profile("standard"),
            None,
        );
        let turn = context.turn.id;
        assert_eq!(
            shared.first_word(&turn),
            Some(jarvis_protocol::Millis::new(0))
        );
        assert_eq!(shared.first_word(&turn), None, "already taken");
        assert_eq!(
            shared.first_word_ms(&turn),
            Some(jarvis_protocol::Millis::new(0))
        );
        assert_eq!(shared.first_word(&TurnId::new("another")), None);
    }

    #[test]
    fn a_spoken_turn_keeps_its_language_and_a_typed_one_the_settings() {
        let mut shared = shared();
        let spoken = shared.begin(
            UserInput::Voice {
                text: "Bonjour".to_owned(),
                lang: Lang::En,
            },
            profile("standard"),
            None,
        );
        assert_eq!(spoken.turn.lang, Lang::En);
        let typed = shared.begin(
            UserInput::Text {
                attachments: None,
                text: "Bonjour".to_owned(),
            },
            profile("standard"),
            None,
        );
        assert_eq!(typed.turn.lang, CoreSettings::default().language);
    }

    #[tokio::test]
    async fn timed_and_first_token_ignore_closed_turns() {
        let mut shared = shared();
        let profile = profile("standard");
        let first = shared
            .begin(
                UserInput::Text {
                    attachments: None,
                    text: "un".to_owned(),
                },
                profile.clone(),
                None,
            )
            .turn
            .id;
        shared.first_token(&first, jarvis_protocol::Millis::new(40));
        shared.timed(&first, 12.0);
        assert!(shared.end(&first, TurnStatus::Interrupted, LatencyStats::default()));
        // A second end for the same turn is ignored.
        assert!(!shared.end(&first, TurnStatus::Done, LatencyStats::default()));

        let second = shared
            .begin(
                UserInput::Text {
                    attachments: None,
                    text: "deux".to_owned(),
                },
                profile.clone(),
                None,
            )
            .turn
            .id;
        shared.first_token(&second, jarvis_protocol::Millis::new(80));
        shared.timed(&second, 30.0);

        // Late writes and measures from the closed first turn change nothing.
        shared.first_token(&first, jarvis_protocol::Millis::new(999));
        shared.timed(&first, 1.0);
        shared.measured(
            &first,
            Some(TokenUsage {
                prompt_tokens: 9_999,
                completion_tokens: 9_999,
                tokens_per_second: Some(1.0),
            }),
        );
        shared.append(&first, "trop tard");

        let measures = shared.measures(&profile);
        assert_eq!(
            measures.first_token_ms,
            Some(jarvis_protocol::Millis::new(80))
        );
        assert_eq!(measures.tokens_per_second, Some(30.0));
        assert_eq!(measures.context_used_tokens, 0);
        assert_eq!(shared.session.turn(&first).unwrap().output, "");
    }
}
