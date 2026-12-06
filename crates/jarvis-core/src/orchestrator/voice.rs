//! The voice's events (spec §6.1, §6.2): a spoken request starts a turn,
//! « stop » or a barge-in ends it, and the speech state and the first word
//! heard (ENF-01) come from `tts.started` / `tts.ended`.

use std::sync::{Arc, Weak};

use jarvis_protocol::{Event, UserInput, VoiceEvent};
use tokio::task::JoinHandle;

use super::Orchestrator;
use crate::DirectCommand;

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
            VoiceEvent::Final {
                text,
                lang,
                speech_end_ms,
            } => {
                match DirectCommand::recognize(&text) {
                    // Never sent to the model: it would answer « stop » with
                    // a sentence.
                    Some(DirectCommand::Interrupt) => self.interrupt_current().await,
                    // The other commands still go to the model until they
                    // are run: JAR-106 (pause, end of session), JAR-107
                    // (follow-up window), JAR-114 (repeat, shorter, yes / no).
                    _ => {
                        self.start(UserInput::Voice { text, lang }, Some(speech_end_ms))
                            .await;
                    }
                }
            }
            VoiceEvent::BargeIn => self.interrupt_current().await,
            VoiceEvent::TtsStarted { turn_id } => {
                {
                    // Under the session's lock, as the turn's end records.
                    let mut shared = self.shared.lock();
                    if let Some((session, turn)) = shared.first_word(&turn_id) {
                        self.sessions.record(session, turn);
                    }
                }
                self.bus
                    .publish(Some(turn_id), Event::SpeechState { speaking: true });
            }
            VoiceEvent::TtsEnded { turn_id } => {
                self.bus
                    .publish(Some(turn_id), Event::SpeechState { speaking: false });
            }
            VoiceEvent::Health { health } => {
                self.bus.publish(None, Event::VoiceHealth { health });
            }
            // Listening states (wake word, silence timer) belong to the
            // voice chain's state machine (JAR-16), not to a turn.
            VoiceEvent::Wake | VoiceEvent::SpeechStart => {}
        }
    }
}
