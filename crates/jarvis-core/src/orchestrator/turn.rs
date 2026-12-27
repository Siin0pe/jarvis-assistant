//! One running turn: relays the engine's events to the bus, keeps the turn
//! up to date in the session, sends the answer to the voice sentence by
//! sentence (spec §6.2, steps 3 to 7), says a plan's announcement before its
//! step runs, and announces a wait that lasts or a slow tool's. Every
//! turn ends with `turn.ended`, even when its task panics.

use std::pin::Pin;
use std::sync::Arc;
use std::time::Duration;

use futures::StreamExt;
use futures::stream::BoxStream;
use jarvis_protocol::{
    EngineEvent, Event, EventEnvelope, Lang, Millis, ToolCall, ToolCallId, ToolResult, TurnStatus,
    VoiceLink,
};
use tokio::sync::broadcast::{self, error::RecvError};
use tokio::task::JoinHandle;
use tokio::time::Sleep;
use tokio_util::sync::CancellationToken;
use tracing::Instrument;

use super::answer::{AnswerText, utf16_len};
use super::pending_wait::PendingWait;
use super::tool_names::{ShownNames, ToolNames};
use super::turn_log::TurnLog;
use super::turn_speech::TurnSpeech;
use super::wait::{self, Due, WaitAnnouncer};
use crate::events::Delivery;
use crate::plugins_tool::SpokenTool;
use crate::quiet_tool::{self, Quiet};
use crate::sentence::SentenceSplitter;
use crate::ui_show;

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
    /// The plugins' tools: the answer names each by its label.
    pub(super) tools: Arc<[SpokenTool]>,
}

/// The bus, subscribed before the engine started: the relay learns there of
/// each plan announced by the permission gate, which never goes through the
/// engine's stream. Followed for the whole turn, since a step can be
/// announced at any point; each envelope received is a copy.
pub(super) type Seen = broadcast::Receiver<EventEnvelope>;

/// What woke the relay up.
enum Wake {
    /// The turn was cancelled (interruption, replacement, or orchestrator drop).
    Cancelled,
    /// The engine's next event; `None` when its stream ended.
    Engine(Option<EngineEvent>),
    /// The next announcement of the wait is due.
    Due,
    /// An event on the bus.
    Seen(Result<EventEnvelope, RecvError>),
}

/// What a turn has written so far.
struct TurnText {
    /// Writes the tools' labels in place of their names, ahead of
    /// everything that reads the answer.
    names: ShownNames,
    answer: AnswerText,
    sentences: SentenceSplitter,
}

impl TurnText {
    /// The text to write ahead of `event`: what a delta lets out, and what
    /// still waits when a call or the end of the turn comes.
    fn lets_out(&mut self, event: &EngineEvent) -> String {
        match event {
            EngineEvent::TextDelta(delta) => self.names.feed(delta),
            EngineEvent::ToolUse(_) | EngineEvent::ToolRefused(_) | EngineEvent::Done { .. } => {
                self.names.flush()
            }
            EngineEvent::Speed(_)
            | EngineEvent::ToolSlow(_)
            | EngineEvent::ToolAwaitsUser(_)
            | EngineEvent::ToolProgress { .. }
            | EngineEvent::ToolResult { .. } => String::new(),
        }
    }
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
        let voice = Arc::clone(&self.voice);
        let relay = tokio::spawn(self.run(stream, seen).instrument(span.clone()));
        tokio::spawn(
            async move {
                match relay.await {
                    Ok(()) => {}
                    Err(err) if err.is_panic() => {
                        tracing::error!(error = %err, "the turn's task panicked");
                        cancel.cancel();
                        // Whatever it said: the voice takes what comes next
                        // for the same speech until it is told.
                        voice.end_turn(log.turn_id.clone()).await;
                        log.end(
                            TurnStatus::Failed,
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
        let names = Arc::new(ToolNames::new(&self.tools, self.lang));
        let mut speech = TurnSpeech::new(Arc::clone(&self.voice), self.lang, Arc::clone(&names));
        let mut text = TurnText {
            names: ShownNames::new(names),
            answer: AnswerText::default(),
            sentences: SentenceSplitter::new(),
        };
        let mut wait = WaitAnnouncer::new(self.started);
        // The spoken wait announcement on screen and in the voice queue,
        // dismissed once its slow step ends, the answer starts, a card opens,
        // or the turn ends (ADR-0118).
        let mut wait_notice: Option<PendingWait> = None;
        let mut last_call: Option<ToolCallId> = None;
        // One timer for the turn, moved to each new deadline.
        let timer = tokio::time::sleep(wait::SILENT_AFTER);
        tokio::pin!(timer);
        loop {
            let event = match self
                .wake(&mut stream, &wait, timer.as_mut(), &mut seen)
                .await
            {
                Wake::Cancelled => {
                    self.dismiss_wait(&mut wait_notice);
                    drop(seen);
                    // Closes the turn when cancelled without `Orchestrator::stop`
                    // (e.g. orchestrator dropped); a no-op if already closed.
                    self.log.end(TurnStatus::Interrupted, None, None).await;
                    // Drain the engine without writing or publishing anything more.
                    while let Some(event) = stream.next().await {
                        if let EngineEvent::ToolUse(call) | EngineEvent::ToolRefused(call) = event {
                            self.log.called_late(&call);
                        }
                    }
                    return;
                }
                Wake::Engine(Some(event)) => event,
                Wake::Engine(None) => break,
                Wake::Due => {
                    self.on_due(&mut wait, &mut speech, &mut wait_notice).await;
                    continue;
                }
                Wake::Seen(envelope) => {
                    self.on_seen(
                        &mut text,
                        &mut wait,
                        &mut speech,
                        &mut wait_notice,
                        envelope,
                    )
                    .await;
                    continue;
                }
            };
            let piece = text.lets_out(&event);
            self.write(&mut text, piece, &mut speech, &mut wait, &mut wait_notice)
                .await;
            if self
                .on_engine(
                    event,
                    &mut text,
                    &mut wait,
                    &mut speech,
                    &mut wait_notice,
                    &mut last_call,
                )
                .await
            {
                return;
            }
        }
        // The engine broke its contract: the stream ended without `Done`.
        if self.cancel.is_cancelled() {
            self.dismiss_wait(&mut wait_notice);
        } else {
            let piece = text.names.flush();
            self.write(&mut text, piece, &mut speech, &mut wait, &mut wait_notice)
                .await;
            self.dismiss_wait(&mut wait_notice);
            speech.end(&self.log).await;
        }
        self.log
            .end(
                TurnStatus::Failed,
                Some("the engine stopped without ending the turn".to_owned()),
                None,
            )
            .await;
    }

    async fn on_due(
        &self,
        wait: &mut WaitAnnouncer,
        speech: &mut TurnSpeech,
        wait_notice: &mut Option<PendingWait>,
    ) {
        match wait.next() {
            Some((_, Due::Silent)) => self.show_working(wait),
            Some((_, Due::Spoken)) => {
                if let Some(pending) = self
                    .announce(wait, speech, wait::spoken_text(self.lang), None)
                    .await
                {
                    *wait_notice = Some(pending);
                }
            }
            None => {}
        }
    }

    /// Handles one engine event after its text has been written; returns
    /// whether the turn ended.
    async fn on_engine(
        &self,
        event: EngineEvent,
        text: &mut TurnText,
        wait: &mut WaitAnnouncer,
        speech: &mut TurnSpeech,
        wait_notice: &mut Option<PendingWait>,
        last_call: &mut Option<ToolCallId>,
    ) -> bool {
        let log = &self.log;
        match event {
            EngineEvent::TextDelta(_) => {}
            EngineEvent::Speed(speed) => log.shared.lock().timed(&log.turn_id, speed),
            EngineEvent::ToolSlow(slow_text) => {
                if wait_notice.is_none() {
                    *wait_notice = self
                        .announce(wait, speech, &slow_text, last_call.take())
                        .await;
                }
            }
            EngineEvent::ToolAwaitsUser(awaited) => {
                wait.hush();
                self.dismiss_wait(wait_notice);
                if !self.cancel.is_cancelled() {
                    *wait_notice = PendingWait::shown(log, awaited, last_call.take());
                }
            }
            EngineEvent::ToolUse(call) => {
                // Kept to dismiss a ToolSlow notice on ToolResult; `call` moves into `on_tool_use`.
                *last_call = Some(call.id.clone());
                text.answer.acted();
                self.on_tool_use(wait, call).await;
            }
            EngineEvent::ToolRefused(call) => {
                text.answer.acted();
                // Kept in the turn so the history and a snapshot show it
                // refused; it never started, so no `tool.call`.
                if self.cancel.is_cancelled() {
                    log.called_late(&call);
                }
                log.shared.lock().record_call(&log.turn_id, call);
            }
            EngineEvent::ToolProgress {
                call_id,
                message,
                progress,
                total,
            } => {
                log.publish_if_open(Event::ToolProgress {
                    call_id,
                    message,
                    progress,
                    total,
                });
            }
            EngineEvent::ToolResult { result, duration } => {
                if wait_notice
                    .as_ref()
                    .is_some_and(|pending| pending.for_call.as_ref() == Some(&result.call_id))
                {
                    self.dismiss_wait(wait_notice);
                }
                self.on_tool_result(result, duration);
            }
            EngineEvent::Done {
                status,
                error,
                usage,
            } => {
                self.dismiss_wait(wait_notice);
                if !self.cancel.is_cancelled() {
                    // An interrupted answer stops where it is: its last words
                    // are not spoken.
                    if status != TurnStatus::Interrupted
                        && let Some(rest) = text.sentences.flush_lines()
                    {
                        speech
                            .speak(&self.log, &self.cancel, &rest, text.answer.length())
                            .await;
                    }
                }
                // Cancelled or not: a stop may lose the race to close a turn
                // that ends `done`, and the HUD then needs to be told what
                // the voice reads of it. Nothing is published once closed.
                speech.end(&self.log).await;
                log.end(status, error, usage).await;
                return true;
            }
        }
        false
    }

    /// Writes `piece` in the answer, shown and recorded, and speaks the
    /// sentences it completes. An empty one (a word still held) is no text
    /// yet: nothing is published, and the first token is still to come.
    async fn write(
        &self,
        text: &mut TurnText,
        piece: String,
        speech: &mut TurnSpeech,
        wait: &mut WaitAnnouncer,
        wait_notice: &mut Option<PendingWait>,
    ) {
        if self.cancel.is_cancelled() {
            return;
        }
        if piece.is_empty() {
            self.log
                .hold(text.answer.clone().text(text.names.waiting()));
            return;
        }
        let piece = text.answer.text(piece);
        wait.text(tokio::time::Instant::now());
        self.dismiss_wait(wait_notice);
        let ready = text.sentences.feed_lines(&piece);
        // The sentences ready end before what the splitter holds.
        let end = text
            .answer
            .length()
            .saturating_sub(utf16_len(text.sentences.pending()));
        let held = text.answer.clone().text(text.names.waiting());
        if !self.log.delta(piece, held) {
            return;
        }
        for sentence in ready {
            speech.speak(&self.log, &self.cancel, &sentence, end).await;
        }
    }

    /// Shows and records a call the engine runs: `ui.show` opens its view,
    /// `listen.pause` pauses listening as « pause » does, the turn left to
    /// end with its phrase, and `turn.stop` cuts the voice as « stop » does.
    async fn on_tool_use(&self, wait: &mut WaitAnnouncer, call: ToolCall) {
        let log = &self.log;
        if self.cancel.is_cancelled() {
            log.called_late(&call);
            return;
        }
        self.show_working(wait);
        // A bad view (`Some(Err(_))`) opens nothing: the loop's result
        // already tells the model why.
        let view = ui_show::is_ui_show(&call)
            .then(|| ui_show::view(&call))
            .and_then(Result::ok);
        let quiet = quiet_tool::quiet(&call);
        if !log.record_call_and_publish(call.clone(), view) {
            log.called_late(&call);
            return;
        }
        if self.cancel.is_cancelled() {
            return;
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
        self.log
            .record_result_and_publish(result, duration.map(Millis::of));
    }

    /// Waits for cancellation, the engine's next event, a plan on the bus or
    /// the next announcement of the wait, in that order when several are
    /// ready: a cancellation stops writing at once, an event that came with a
    /// deadline wins, and a plan already published turns the spoken
    /// announcement off before it is due.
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
            () = self.cancel.cancelled() => Wake::Cancelled,
            event = stream.next() => Wake::Engine(event),
            envelope = seen.recv() => Wake::Seen(envelope),
            () = timer, if due.is_some() => Wake::Due,
        }
    }

    /// Shows « je m'en occupe » (`turn.working`) unless the orb shows it
    /// already or the turn was cancelled.
    fn show_working(&self, wait: &mut WaitAnnouncer) {
        if wait.working() && !self.cancel.is_cancelled() {
            self.log.publish_if_open(Event::TurnWorking);
        }
    }

    /// Says the wait in `text`, once per turn and never over an answer
    /// (`WaitAnnouncer`), unless the turn was cancelled or its speech
    /// stopped; only shown while the answers are not spoken (EF-14). The
    /// returned handle cancels the queued voice sentence and closes the
    /// notice as soon as the step or turn moves on (ADR-0118).
    async fn announce(
        &self,
        wait: &mut WaitAnnouncer,
        speech: &mut TurnSpeech,
        text: &str,
        for_call: Option<ToolCallId>,
    ) -> Option<PendingWait> {
        if !wait.speak_now() || self.cancel.is_cancelled() || self.hush.is_cancelled() {
            return None;
        }
        let delivery = Delivery::as_answers(self.log.shared.lock().config.settings.voice_output);
        tracing::debug!(turn_id = %self.log.turn_id.as_str(), "the wait is announced");
        let notice = self.log.notify_wait(text.to_owned(), delivery)?;
        let still_relevant = CancellationToken::new();
        // Shared handle: PendingWait cancels it when the step moves on; the speaker polls it.
        speech
            .speak_own(&self.log, &self.cancel, text, still_relevant.clone())
            .await;
        Some(PendingWait {
            notice,
            _cancel_on_drop: still_relevant.drop_guard(),
            for_call,
        })
    }

    /// Cancels a wait announcement that has not started playing yet and
    /// closes its notice on screen.
    fn dismiss_wait(&self, wait_notice: &mut Option<PendingWait>) {
        if let Some(pending) = wait_notice.take() {
            // Its guard, dropped with it, cancels the announcement.
            self.log.close_wait(pending.notice);
        }
    }

    /// Follows the bus for a plan of this turn: only a plan asking for the
    /// user's confirmation on a card is spoken aloud (kept as heard for
    /// ADR-0106) and silences the wait announcement; plans
    /// that run without a card show on the HUD silently (ADR-0118). The
    /// card's answer, said or clicked, closes the window it was awaited in.
    async fn on_seen(
        &self,
        text: &mut TurnText,
        wait: &mut WaitAnnouncer,
        speech: &mut TurnSpeech,
        wait_notice: &mut Option<PendingWait>,
        seen: Result<EventEnvelope, RecvError>,
    ) {
        match seen {
            Ok(envelope) => {
                if !self.cancel.is_cancelled()
                    && self.log.is_open()
                    && let Event::ToolPlan { plan } = &envelope.event
                    && envelope.turn_id.as_ref() == Some(&self.log.turn_id)
                {
                    if plan.asks_validation() {
                        let mut shared = self.log.shared.lock();
                        shared.opens_card(&self.log.turn_id, &plan.id);
                    }
                    let piece = text.names.flush();
                    self.write(text, piece, speech, wait, wait_notice).await;
                    self.show_working(wait);
                    if plan.asks_validation() {
                        wait.hush();
                        self.dismiss_wait(wait_notice);
                        // Not said: the card alone asks, from now on. Said,
                        // the end of its speech opens the window.
                        if !speech.ask(&self.log, &self.cancel, plan).await
                            && !self.cancel.is_cancelled()
                        {
                            self.log.listen.on_question().await;
                            // Interrupted meanwhile: the turn asks nothing.
                            if self.cancel.is_cancelled() {
                                self.log.listen.on_question_answered().await;
                            }
                        }
                    }
                } else if matches!(envelope.event, Event::PermissionDecision { .. })
                    && envelope.turn_id.as_ref() == Some(&self.log.turn_id)
                {
                    self.log.listen.on_question_answered().await;
                }
            }
            Err(RecvError::Lagged(_) | RecvError::Closed) => wait.hush(),
        }
    }
}
