//! One running turn: relays the engine's events to the bus, keeps the turn
//! up to date in the session, sends the answer to the voice sentence by
//! sentence (spec §6.2, steps 3 to 7), says a plan's announcement before its
//! step runs, and announces a wait that lasts or a slow tool's. Every
//! turn ends with `turn.ended`, even when its task panics.

use std::pin::Pin;
use std::sync::Arc;
use std::time::{Duration, Instant};

use futures::StreamExt;
use futures::stream::BoxStream;
use jarvis_protocol::{
    EngineEvent, Event, EventEnvelope, Lang, LatencyStats, NoticeId, NoticeLevel, TokenUsage,
    ToolCall, ToolResult, TurnId, TurnStatus, VoiceLink,
};
use parking_lot::Mutex;
use tokio::sync::broadcast::{self, error::RecvError};
use tokio::task::JoinHandle;
use tokio::time::Sleep;
use tokio_util::sync::CancellationToken;
use tracing::Instrument;

use super::answer::{AnswerText, utf16_len};
use super::speech::SpeechFilter;
use super::state::Shared;
use super::wait::{self, Due, WaitAnnouncer};
use crate::clock;
use crate::events::{Delivery, EventBus};
use crate::listen::ListenController;
use crate::plugins_tool::SpokenTool;
use crate::quiet_tool::{self, Quiet};
use crate::sentence::SentenceSplitter;
use crate::ui_show;

/// Where a turn is recorded: the session (which queues it for the store
/// when it ends) and the bus.
#[derive(Debug, Clone)]
pub(super) struct TurnLog {
    pub(super) bus: EventBus,
    pub(super) shared: Arc<Mutex<Shared>>,
    pub(super) turn_id: TurnId,
    pub(super) started: Instant,
    /// Told of the turn's end: the automatic pause counts again, and the
    /// follow-up window opens.
    pub(super) listen: Arc<ListenController>,
}

/// What a turn task needs.
pub(super) struct Relay {
    pub(super) log: TurnLog,
    pub(super) voice: Arc<dyn VoiceLink>,
    pub(super) lang: Lang,
    /// The turn's token: once cancelled, nothing more is spoken.
    pub(super) cancel: CancellationToken,
    /// Cancelled by `speech.stop`: the wait is no longer said aloud.
    pub(super) hush: CancellationToken,
    /// When the turn started, on tokio's clock: the wait counts from there.
    pub(super) started: tokio::time::Instant,
    /// The plugins' tools: the voice says each by its label.
    pub(super) tools: Arc<[SpokenTool]>,
}

/// The bus, subscribed before the engine started: the relay learns there of
/// each plan announced by the permission gate, which never goes through the
/// engine's stream. Followed for the whole turn, since a step can be
/// announced at any point; each envelope received is a copy.
pub(super) type Seen = broadcast::Receiver<EventEnvelope>;

/// What woke the relay up.
enum Wake {
    /// The engine's next event; `None` when its stream ended.
    Engine(Option<EngineEvent>),
    /// The next announcement of the wait is due.
    Due,
    /// An event on the bus.
    Seen(Result<EventEnvelope, RecvError>),
}

/// What a turn has said aloud so far.
#[derive(Debug, Default)]
struct TurnSpeech {
    filter: SpeechFilter,
    /// The voice refused a sentence: the rest of the turn goes on in text,
    /// with one warning rather than one per sentence.
    voice_failed: bool,
    /// The voice took a sentence of this turn: it is told when the turn
    /// ends (`end_turn`), so it sends `tts.ended` after the last sound.
    spoke: bool,
    /// Where the last sentence handed to the voice ends in the answer.
    reached: u32,
}

impl Relay {
    /// Runs the turn in a task, and returns the task that ends with it.
    ///
    /// A guard task waits for the relay. If the relay panics (a bug), tokio
    /// reports it in the `JoinError` (`is_panic`): the guard cancels the
    /// engine and still publishes `turn.ended { failed }`, so the HUD never
    /// waits for a turn that is gone. Both tasks run in `span`, the turn's.
    pub(super) fn spawn(
        self,
        stream: BoxStream<'static, EngineEvent>,
        seen: Seen,
        span: tracing::Span,
    ) -> JoinHandle<()> {
        let log = self.log.clone();
        let cancel = self.cancel.clone();
        let relay = tokio::spawn(self.run(stream, seen).instrument(span.clone()));
        tokio::spawn(
            async move {
                match relay.await {
                    Ok(()) => {}
                    Err(err) if err.is_panic() => {
                        tracing::error!(error = %err, "the turn's task panicked");
                        cancel.cancel();
                        log.end(
                            TurnStatus::Failed,
                            None,
                            Some("the turn stopped on an internal error".to_owned()),
                            None,
                        )
                        .await;
                    }
                    // Only `abort` cancels a task, and nothing aborts it.
                    Err(err) => tracing::error!(error = %err, "the turn's task was cancelled"),
                }
            }
            .instrument(span),
        )
    }

    /// Relays the engine's stream until its `Done`, then publishes
    /// `turn.ended`.
    async fn run(self, mut stream: BoxStream<'static, EngineEvent>, mut seen: Seen) {
        let mut sentences = SentenceSplitter::new();
        let mut speech = TurnSpeech {
            filter: SpeechFilter::new(Arc::clone(&self.tools), self.lang),
            ..TurnSpeech::default()
        };
        let mut first_token_ms = None;
        let mut answer = AnswerText::default();
        let mut wait = WaitAnnouncer::new(self.started);
        // The spoken announcement on screen, closed when the answer comes.
        let mut notice = None;
        // One timer for the turn, moved to each new deadline.
        let timer = tokio::time::sleep(wait::SILENT_AFTER);
        tokio::pin!(timer);
        let log = &self.log;
        loop {
            let event = match self
                .wake(&mut stream, &wait, timer.as_mut(), &mut seen)
                .await
            {
                Wake::Engine(Some(event)) => event,
                Wake::Engine(None) => break,
                Wake::Due => {
                    match wait.next() {
                        Some((_, Due::Silent)) => self.show_working(&mut wait),
                        Some((_, Due::Spoken)) => {
                            notice = self.announce(&mut wait, wait::spoken_text(self.lang));
                        }
                        None => {}
                    }
                    continue;
                }
                Wake::Seen(envelope) => {
                    self.on_seen(&mut wait, &mut speech, envelope).await;
                    continue;
                }
            };
            match event {
                EngineEvent::TextDelta(text) => {
                    let text = answer.text(text);
                    wait.text(tokio::time::Instant::now());
                    self.close(&mut notice);
                    let ready = sentences.feed(&text);
                    // The sentences ready end before what the splitter holds.
                    let end = answer
                        .length()
                        .saturating_sub(utf16_len(sentences.pending()));
                    log.delta(text, &mut first_token_ms);
                    for sentence in ready {
                        self.speak(&mut speech, &sentence, end).await;
                    }
                }
                EngineEvent::Speed(speed) => log.shared.lock().timed(speed),
                EngineEvent::ToolSlow(text) => notice = notice.or(self.announce(&mut wait, &text)),
                EngineEvent::ToolUse(call) => {
                    answer.acted();
                    self.on_tool_use(&mut wait, call).await;
                }
                EngineEvent::ToolRefused(call) => {
                    answer.acted();
                    // Kept in the turn so the history and a snapshot show it
                    // refused; it never started, so no `tool.call`.
                    log.shared.lock().record_call(&log.turn_id, call);
                }
                EngineEvent::ToolProgress {
                    call_id,
                    message,
                    progress,
                    total,
                } => log.publish(Event::ToolProgress {
                    call_id,
                    message,
                    progress,
                    total,
                }),
                EngineEvent::ToolResult { result, duration } => {
                    self.on_tool_result(result, duration);
                }
                EngineEvent::Done {
                    status,
                    error,
                    usage,
                } => {
                    // An interrupted answer stops where it is: its last words
                    // are not spoken.
                    if status != TurnStatus::Interrupted
                        && let Some(rest) = sentences.flush()
                    {
                        self.speak(&mut speech, &rest, answer.length()).await;
                    }
                    self.end_speech(&speech).await;
                    self.close(&mut notice);
                    log.end(status, first_token_ms, error, usage).await;
                    return;
                }
            }
        }
        // The engine broke its contract: the stream ended without `Done`.
        self.end_speech(&speech).await;
        self.close(&mut notice);
        log.end(
            TurnStatus::Failed,
            first_token_ms,
            Some("the engine stopped without ending the turn".to_owned()),
            None,
        )
        .await;
    }

    /// Shows and records a call the engine runs: `ui.show` opens its view,
    /// `listen.pause` pauses listening as « pause » does, the turn left to
    /// end with its phrase, and `turn.stop` cuts the voice as « stop » does.
    async fn on_tool_use(&self, wait: &mut WaitAnnouncer, call: ToolCall) {
        let log = &self.log;
        self.show_working(wait);
        let view = ui_show::is_ui_show(&call).then(|| ui_show::view(&call));
        let quiet = quiet_tool::quiet(&call);
        log.shared.lock().record_call(&log.turn_id, call.clone());
        log.publish(Event::ToolCall { call });
        // A bad view (`Some(Err(_))`) opens nothing: the loop's result
        // already tells the model why.
        if let Some(Ok(view)) = view {
            log.publish(Event::UiShow { view });
        }
        match quiet {
            Some(Quiet::Pause) => {
                log.listen.pause().await;
            }
            Some(Quiet::Stop) => self.voice.stop().await,
            None => {}
        }
    }

    /// Records a call's result and publishes it with how long the tool ran.
    fn on_tool_result(&self, result: ToolResult, duration: Option<Duration>) {
        let log = &self.log;
        log.shared
            .lock()
            .record_result(&log.turn_id, result.clone());
        log.publish(Event::ToolResult {
            result,
            duration_ms: duration.map(clock::millis),
        });
    }

    /// Waits for the engine's next event, a plan on the bus or the next
    /// announcement of the wait, in that order when several are ready: an
    /// event that came with a deadline wins, and a plan already published
    /// turns the spoken announcement off before it is due.
    async fn wake(
        &self,
        stream: &mut BoxStream<'static, EngineEvent>,
        wait: &WaitAnnouncer,
        mut timer: Pin<&mut Sleep>,
        seen: &mut Seen,
    ) -> Wake {
        let due = wait.next().map(|(at, _)| at);
        if let Some(at) = due
            && timer.deadline() != at
        {
            timer.as_mut().reset(at);
        }
        tokio::select! {
            biased;
            event = stream.next() => Wake::Engine(event),
            envelope = seen.recv() => Wake::Seen(envelope),
            () = timer, if due.is_some() => Wake::Due,
        }
    }

    /// Shows « je m'en occupe » (`turn.working`) unless the orb shows it
    /// already or the turn was cancelled.
    fn show_working(&self, wait: &mut WaitAnnouncer) {
        if wait.working() && !self.cancel.is_cancelled() {
            self.log.publish(Event::TurnWorking);
        }
    }

    /// Says the wait in `text`, once per turn and never over an answer
    /// (`WaitAnnouncer`), unless the turn was cancelled or its speech
    /// stopped; only shown while the answers are not spoken (EF-14).
    /// Returns the notice, to close once the answer comes.
    fn announce(&self, wait: &mut WaitAnnouncer, text: &str) -> Option<NoticeId> {
        if !wait.speak_now() || self.cancel.is_cancelled() || self.hush.is_cancelled() {
            return None;
        }
        let delivery = Delivery::as_answers(self.log.shared.lock().config.settings.voice_output);
        tracing::debug!(turn_id = %self.log.turn_id.as_str(), "the wait is announced");
        Some(self.log.bus.notify_turn(
            Some(self.log.turn_id.clone()),
            NoticeLevel::Info,
            text.to_owned(),
            delivery,
        ))
    }

    /// Closes the spoken announcement still on screen: the answer came, or
    /// the turn ended.
    fn close(&self, notice: &mut Option<NoticeId>) {
        if let Some(id) = notice.take() {
            self.log.publish(Event::NoticeClosed { id });
        }
    }

    /// Follows the bus for a plan of this turn: its announcement is said
    /// under the turn's id, so a « stop » cuts it like the rest, and kept as
    /// heard once the voice takes it (ADR-0106); the spoken wait announcement
    /// is off, and the turn is working. Behind by more than the bus keeps, or
    /// with the bus closed, the wait is not said aloud either (fails closed).
    async fn on_seen(
        &self,
        wait: &mut WaitAnnouncer,
        speech: &mut TurnSpeech,
        seen: Result<EventEnvelope, RecvError>,
    ) {
        match seen {
            Ok(envelope) => {
                if let Event::ToolPlan { plan } = &envelope.event
                    && envelope.turn_id.as_ref() == Some(&self.log.turn_id)
                {
                    wait.hush();
                    self.show_working(wait);
                    if self.speak_own(speech, &plan.announcement).await {
                        let turn_id = &self.log.turn_id;
                        self.log.shared.lock().announced(turn_id, &plan.id);
                    }
                }
            }
            Err(RecvError::Lagged(_) | RecvError::Closed) => wait.hush(),
        }
    }

    /// Speaks a sentence of the model's answer, which ends at `end` in it,
    /// without its Markdown, when the voice is on and the turn goes on.
    async fn speak(&self, speech: &mut TurnSpeech, sentence: &str, end: u32) {
        if !self.can_speak(speech) {
            return;
        }
        let Some(text) = speech.filter.speakable(sentence) else {
            return;
        };
        self.say(speech, text, end).await;
    }

    /// Speaks a sentence of Jarvis's own (a plan's announcement) through a
    /// filter of its own: the values it quotes are still read without their
    /// marks and addresses, and a code block the answer opened and never
    /// closed cannot mute it. Whether the voice took it.
    async fn speak_own(&self, speech: &mut TurnSpeech, sentence: &str) -> bool {
        if !self.can_speak(speech) {
            return false;
        }
        let Some(text) = SpeechFilter::default().speakable(sentence) else {
            return false;
        };
        // Not in the answer: it shows no more of it.
        let end = speech.reached;
        self.say(speech, text, end).await;
        !speech.voice_failed
    }

    /// Whether a sentence of this turn may be spoken: the turn goes on, the
    /// voice is on, and it has not refused a sentence already. Once
    /// cancelled, the sentences still in hand (several can come from one
    /// delta) are dropped: speech stays stopped.
    fn can_speak(&self, speech: &TurnSpeech) -> bool {
        !self.cancel.is_cancelled()
            && !speech.voice_failed
            && self.log.shared.lock().config.settings.voice_output
    }

    /// Hands one sentence to the voice, recorded first with where it ends in
    /// the answer, so its `tts.sentence` finds it. A voice failure is logged
    /// once: the rest of the turn goes on in text, the HUD showing it as it comes.
    async fn say(&self, speech: &mut TurnSpeech, text: String, end: u32) {
        let turn_id = &self.log.turn_id;
        speech.reached = speech.reached.max(end);
        self.log.shared.lock().said(turn_id, speech.reached);
        match self.voice.speak(text, turn_id.clone(), self.lang).await {
            Ok(()) => speech.spoke = true,
            Err(err) => {
                speech.voice_failed = true;
                tracing::warn!(
                    turn_id = %turn_id.as_str(),
                    error = %err,
                    "cannot speak: the rest of the answer is only shown"
                );
                self.log.publish(Event::SpeechSentence { end: None });
            }
        }
    }

    /// Tells the voice that the turn has no more sentences, once, when it
    /// took one: its `tts.ended` then follows the turn's last sound. When
    /// the voice is on and took none (the answer had nothing to read), the
    /// HUD is told it reads none of it, so the answer shows whole.
    async fn end_speech(&self, speech: &TurnSpeech) {
        if speech.spoke {
            self.voice.end_turn(self.log.turn_id.clone()).await;
            return;
        }
        let voice_on = self.log.shared.lock().config.settings.voice_output;
        if voice_on && !speech.voice_failed {
            self.log.publish(Event::SpeechSentence { end: None });
        }
    }
}

impl TurnLog {
    /// Closes the turn in the session, records it and the engine's token
    /// counts (`usage`, for the telemetry), and publishes `turn.ended`.
    async fn end(
        &self,
        status: TurnStatus,
        first_token_ms: Option<u32>,
        error: Option<String>,
        usage: Option<TokenUsage>,
    ) {
        let latency = {
            // One lock for the first word and the end (which records): a
            // first word heard meanwhile is either in this latency or
            // recorded after it, never lost nor overtaken.
            let mut shared = self.shared.lock();
            let latency = LatencyStats {
                first_token_ms,
                // Set by `tts.started`; a first word heard after the end is
                // added to the session's turn.
                first_word_ms: shared.first_word_ms(&self.turn_id),
                total_ms: self.elapsed_ms(),
            };
            shared.measured(&self.turn_id, usage);
            shared.end(&self.turn_id, status, latency);
            latency
        };
        self.publish(Event::TurnEnded {
            status,
            latency,
            error,
        });
        self.listen.on_turn_ended().await;
    }

    /// Adds `text` to the turn's answer and publishes it; the first one
    /// sets the turn's first token.
    fn delta(&self, text: String, first_token_ms: &mut Option<u32>) {
        // Appended and published under one lock: a reader of the session and
        // the bus's `seq` together (`Orchestrator::session_at`) sees both or
        // neither.
        let mut shared = self.shared.lock();
        if first_token_ms.is_none() {
            let elapsed = self.elapsed_ms();
            *first_token_ms = Some(elapsed);
            shared.first_token(elapsed);
        }
        shared.append(&self.turn_id, &text);
        self.publish(Event::TurnDelta { text });
    }

    fn publish(&self, event: Event) {
        self.bus.publish(Some(self.turn_id.clone()), event);
    }

    /// Milliseconds since the turn started. Saturates after 49 days.
    fn elapsed_ms(&self) -> u32 {
        clock::latency_ms(clock::millis(self.started.elapsed()))
    }
}
