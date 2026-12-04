//! One running turn: relays the engine's events to the bus, keeps the turn
//! up to date in the session, and sends the answer to the voice sentence by
//! sentence (spec §6.2, steps 3 to 7).

use std::sync::{Arc, Mutex, PoisonError};
use std::time::Instant;

use futures::StreamExt;
use futures::stream::BoxStream;
use jarvis_protocol::{EngineEvent, Event, Lang, LatencyStats, TurnId, TurnStatus, VoiceLink};
use tokio_util::sync::CancellationToken;

use super::speech::SpeechFilter;
use super::state::Shared;
use crate::events::EventBus;
use crate::sentence::SentenceSplitter;
use crate::ui_show;

/// What a turn task needs.
pub(super) struct Relay {
    pub(super) bus: EventBus,
    pub(super) voice: Arc<dyn VoiceLink>,
    pub(super) shared: Arc<Mutex<Shared>>,
    pub(super) turn_id: TurnId,
    pub(super) lang: Lang,
    /// The turn's token: once cancelled, nothing more is spoken.
    pub(super) cancel: CancellationToken,
    pub(super) started: Instant,
}

impl Relay {
    /// Relays the engine's stream until its `Done`, then publishes
    /// `turn.ended`.
    pub(super) async fn run(self, mut stream: BoxStream<'static, EngineEvent>) {
        let mut sentences = SentenceSplitter::new();
        let mut speech = SpeechFilter::default();
        let mut first_token_ms = None;
        while let Some(event) = stream.next().await {
            match event {
                EngineEvent::TextDelta(text) => {
                    first_token_ms.get_or_insert_with(|| self.elapsed_ms());
                    self.shared().append(&self.turn_id, &text);
                    let ready = sentences.feed(&text);
                    self.publish(Event::TurnDelta { text });
                    for sentence in ready {
                        self.speak(&mut speech, &sentence).await;
                    }
                }
                EngineEvent::ToolUse(call) => {
                    // A bad view opens nothing: the loop's result already
                    // tells the model why.
                    let view = ui_show::is_ui_show(&call)
                        .then(|| ui_show::view(&call).ok())
                        .flatten();
                    self.shared().record_call(&self.turn_id, call.clone());
                    self.publish(Event::ToolCall { call });
                    if let Some(view) = view {
                        self.publish(Event::UiShow { view });
                    }
                }
                EngineEvent::ToolProgress {
                    call_id,
                    message,
                    progress,
                    total,
                } => self.publish(Event::ToolProgress {
                    call_id,
                    message,
                    progress,
                    total,
                }),
                EngineEvent::ToolResult(result) => {
                    self.shared().record_result(&self.turn_id, result.clone());
                    self.publish(Event::ToolResult { result });
                }
                EngineEvent::Done { status, error, .. } => {
                    // An interrupted answer stops where it is: its last words
                    // are not spoken.
                    if status != TurnStatus::Interrupted
                        && let Some(rest) = sentences.flush()
                    {
                        self.speak(&mut speech, &rest).await;
                    }
                    self.end(status, first_token_ms, error);
                    return;
                }
            }
        }
        // The engine broke its contract: the stream ended without `Done`.
        self.end(
            TurnStatus::Failed,
            first_token_ms,
            Some("the engine stopped without ending the turn".to_owned()),
        );
    }

    fn end(&self, status: TurnStatus, first_token_ms: Option<u32>, error: Option<String>) {
        let latency = LatencyStats {
            first_token_ms,
            // Set by `tts.started`; a first word heard after the end is
            // added to the session's turn.
            first_word_ms: self.shared().first_word_ms(&self.turn_id),
            total_ms: self.elapsed_ms(),
        };
        self.shared().end(&self.turn_id, status, latency);
        self.publish(Event::TurnEnded {
            status,
            latency,
            error,
        });
    }

    /// Speaks a sentence, without its Markdown, when the voice is on and
    /// the turn goes on. Once cancelled, the sentences still in hand (several
    /// can come from one delta) are dropped: speech stays stopped. A voice
    /// failure is logged: the turn goes on in text.
    async fn speak(&self, speech: &mut SpeechFilter, sentence: &str) {
        if self.cancel.is_cancelled() || !self.shared().config.voice_output {
            return;
        }
        let Some(text) = speech.speakable(sentence) else {
            return;
        };
        if let Err(err) = self
            .voice
            .speak(text, self.turn_id.clone(), self.lang)
            .await
        {
            tracing::warn!(turn_id = %self.turn_id.as_str(), error = %err, "cannot speak a sentence");
        }
    }

    fn publish(&self, event: Event) {
        self.bus.publish(Some(self.turn_id.clone()), event);
    }

    fn shared(&self) -> std::sync::MutexGuard<'_, Shared> {
        self.shared.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Milliseconds since the turn started. Saturates after 49 days.
    fn elapsed_ms(&self) -> u32 {
        u32::try_from(self.started.elapsed().as_millis()).unwrap_or(u32::MAX)
    }
}
