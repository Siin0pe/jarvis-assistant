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
                // A stop is handled here, never sent to the model: it would
                // answer « stop » with a sentence. The other direct commands
                // are recognized but not run yet, so they still go to the
                // model: pause and end of session with the listening states
                // (JAR-106), closing the follow-up window with its timer
                // (JAR-107), repeat, shorter and yes / no (JAR-114).
                if DirectCommand::recognize(&text) == Some(DirectCommand::Interrupt) {
                    self.interrupt_current().await;
                } else {
                    self.start(UserInput::Voice { text, lang }, Some(speech_end_ms))
                        .await;
                }
            }
            VoiceEvent::BargeIn => self.interrupt_current().await,
            VoiceEvent::TtsStarted { turn_id } => {
                self.shared.lock().first_word(&turn_id);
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
