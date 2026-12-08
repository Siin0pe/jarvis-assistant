//! The voice's events (spec §6.1, §6.2): the wake word wakes Jarvis, a
//! spoken request starts a turn or runs a direct command (`direct.rs`), a
//! barge-in ends the turn, and the speech state and
//! the first word heard (ENF-01, published as `turn.first_word`) come from
//! `tts.started` / `tts.ended`.
//!
//! Out of a conversation that listens, only the wake word counts (EF-25): a
//! transcript is then another voice in the room, dropped. In a conversation,
//! Jarvis listens without the wake word only inside a window, after a wake
//! or after it spoke (JAR-107); « merci » closes it. A barge-in still
//! cuts an answer being spoken, whatever the state (EF-05, §6.1).

use std::sync::{Arc, Weak};

use jarvis_protocol::{Event, VoiceEvent};
use tokio::task::JoinHandle;

use super::Orchestrator;
use jarvis_protocol::WakeSource;

impl Orchestrator {
    /// Starts listening to the voice's events. `None` when they were taken
    /// already: one listener only.
    ///
    /// The task holds the orchestrator weakly (Rust Book, ch. 15.6): it
    /// never keeps it alive, and ends once it is dropped or the voice's
    /// channel closes.
    pub fn listen(self: &Arc<Self>) -> Option<JoinHandle<()>> {
        let mut events = self.voice.take_events()?;
        let orchestrator = Arc::downgrade(self);
        Some(tokio::spawn(async move {
            while let Some(event) = events.recv().await {
                let Some(orchestrator) = Weak::upgrade(&orchestrator) else {
                    return;
                };
                orchestrator.on_voice(event).await;
            }
        }))
    }

    async fn on_voice(&self, event: VoiceEvent) {
        match event {
            VoiceEvent::Wake => {
                self.listen.wake(WakeSource::WakeWord).await;
            }
            VoiceEvent::Final { .. } if !self.listen.hears_final() => {
                // Never the transcript: it is what the user said (ENF-10).
                tracing::debug!(state = ?self.listen.state(), "not listening, voice ignored");
            }
            VoiceEvent::Final {
                text,
                lang,
                speech_end_ms,
            } => {
                self.on_said(text, lang, speech_end_ms).await;
            }
            VoiceEvent::BargeIn => self.interrupt_current().await,
            // A voice test (JAR-171) is no answer: neither its start nor its
            // end touch the listening timers.
            VoiceEvent::TtsStarted { turn_id } if self.shared.lock().samples.contains(&turn_id) => {
                self.bus
                    .publish(None, Event::SpeechState { speaking: true });
            }
            VoiceEvent::TtsEnded { turn_id } if self.shared.lock().samples.remove(&turn_id) => {
                self.bus
                    .publish(None, Event::SpeechState { speaking: false });
            }
            VoiceEvent::TtsStarted { turn_id } => {
                let first_word = self.shared.lock().first_word(&turn_id);
                if let Some(after_ms) = first_word {
                    self.bus
                        .publish(Some(turn_id.clone()), Event::TurnFirstWord { after_ms });
                }
                self.listen.on_tts_started();
                self.bus
                    .publish(Some(turn_id), Event::SpeechState { speaking: true });
            }
            VoiceEvent::TtsEnded { turn_id } => {
                // An answer is an exchange: the automatic pause counts from
                // its end, and Jarvis listens without the wake word for a
                // while.
                self.listen.on_answer_spoken();
                self.bus
                    .publish(Some(turn_id), Event::SpeechState { speaking: false });
            }
            VoiceEvent::Health { health } => {
                self.bus.publish(None, Event::VoiceHealth { health });
            }
            VoiceEvent::SpeechStart => self.listen.on_speech_start(),
        }
    }
}
