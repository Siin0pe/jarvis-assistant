//! One running turn: relays the engine's events to the bus, keeps the turn
//! up to date in the session, and sends the answer to the voice sentence by
//! sentence (spec §6.2, steps 3 to 7). Every turn ends with `turn.ended`,
//! even when its task panics.

use std::sync::Arc;
use std::time::Instant;

use futures::StreamExt;
use futures::stream::BoxStream;
use jarvis_protocol::{EngineEvent, Event, Lang, LatencyStats, TurnId, TurnStatus, VoiceLink};
use parking_lot::Mutex;
use tokio::task::JoinHandle;
use tokio_util::sync::CancellationToken;
use tracing::Instrument;

use super::speech::SpeechFilter;
use super::state::Shared;
use crate::clock;
use crate::events::EventBus;
use crate::sentence::SentenceSplitter;
use crate::ui_show;

/// Where a turn is recorded: the session and the bus.
#[derive(Debug, Clone)]
pub(super) struct TurnLog {
    pub(super) bus: EventBus,
    pub(super) shared: Arc<Mutex<Shared>>,
    pub(super) turn_id: TurnId,
    pub(super) started: Instant,
}

/// What a turn task needs.
pub(super) struct Relay {
    pub(super) log: TurnLog,
    pub(super) voice: Arc<dyn VoiceLink>,
    pub(super) lang: Lang,
    /// The turn's token: once cancelled, nothing more is spoken.
    pub(super) cancel: CancellationToken,
}

/// What a turn has said aloud so far.
#[derive(Debug, Default)]
struct TurnSpeech {
    filter: SpeechFilter,
    /// The voice refused a sentence: the rest of the turn goes on in text,
    /// with one warning rather than one per sentence.
    voice_failed: bool,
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
        span: tracing::Span,
    ) -> JoinHandle<()> {
        let log = self.log.clone();
        let cancel = self.cancel.clone();
        let relay = tokio::spawn(self.run(stream).instrument(span.clone()));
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
                        );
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
    async fn run(self, mut stream: BoxStream<'static, EngineEvent>) {
        let mut sentences = SentenceSplitter::new();
        let mut speech = TurnSpeech::default();
        let mut first_token_ms = None;
        let log = &self.log;
        while let Some(event) = stream.next().await {
            match event {
                EngineEvent::TextDelta(text) => {
                    first_token_ms.get_or_insert_with(|| log.elapsed_ms());
                    log.shared.lock().append(&log.turn_id, &text);
                    let ready = sentences.feed(&text);
                    log.publish(Event::TurnDelta { text });
                    for sentence in ready {
                        self.speak(&mut speech, &sentence).await;
                    }
                }
                EngineEvent::ToolUse(call) => {
                    let view = ui_show::is_ui_show(&call).then(|| ui_show::view(&call));
                    log.shared.lock().record_call(&log.turn_id, call.clone());
                    log.publish(Event::ToolCall { call });
                    // A bad view (`Some(Err(_))`) opens nothing: the loop's
                    // result already tells the model why.
                    if let Some(Ok(view)) = view {
                        log.publish(Event::UiShow { view });
                    }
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
                EngineEvent::ToolResult(result) => {
                    log.shared
                        .lock()
                        .record_result(&log.turn_id, result.clone());
                    log.publish(Event::ToolResult { result });
                }
                EngineEvent::Done { status, error, .. } => {
                    // An interrupted answer stops where it is: its last words
                    // are not spoken.
                    if status != TurnStatus::Interrupted
                        && let Some(rest) = sentences.flush()
                    {
                        self.speak(&mut speech, &rest).await;
                    }
                    log.end(status, first_token_ms, error);
                    return;
                }
            }
        }
        // The engine broke its contract: the stream ended without `Done`.
        log.end(
            TurnStatus::Failed,
            first_token_ms,
            Some("the engine stopped without ending the turn".to_owned()),
        );
    }

    /// Speaks a sentence, without its Markdown, when the voice is on and
    /// the turn goes on. Once cancelled, the sentences still in hand (several
    /// can come from one delta) are dropped: speech stays stopped. A voice
    /// failure is logged once: the rest of the turn goes on in text.
    async fn speak(&self, speech: &mut TurnSpeech, sentence: &str) {
        if self.cancel.is_cancelled()
            || speech.voice_failed
            || !self.log.shared.lock().config.voice_output
        {
            return;
        }
        let Some(text) = speech.filter.speakable(sentence) else {
            return;
        };
        let turn_id = &self.log.turn_id;
        if let Err(err) = self.voice.speak(text, turn_id.clone(), self.lang).await {
            speech.voice_failed = true;
            tracing::warn!(
                turn_id = %turn_id.as_str(),
                error = %err,
                "cannot speak: the rest of the answer is only shown"
            );
        }
    }
}

impl TurnLog {
    /// Closes the turn in the session and publishes `turn.ended`.
    fn end(&self, status: TurnStatus, first_token_ms: Option<u32>, error: Option<String>) {
        let latency = LatencyStats {
            first_token_ms,
            // Set by `tts.started`; a first word heard after the end is
            // added to the session's turn.
            first_word_ms: self.shared.lock().first_word_ms(&self.turn_id),
            total_ms: self.elapsed_ms(),
        };
        self.shared.lock().end(&self.turn_id, status, latency);
        self.publish(Event::TurnEnded {
            status,
            latency,
            error,
        });
    }

    fn publish(&self, event: Event) {
        self.bus.publish(Some(self.turn_id.clone()), event);
    }

    /// Milliseconds since the turn started. Saturates after 49 days.
    fn elapsed_ms(&self) -> u32 {
        clock::latency_ms(clock::millis(self.started.elapsed()))
    }
}
