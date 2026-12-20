//! What the listening thread does when a command opens or closes its gate:
//! an utterance under way when it opens starts for the core then, and the
//! push-to-talk key released ends the utterance where the audio stops.

use std::time::Instant;

use jarvis_protocol::{VoiceEvent, VoiceMode};

use super::Thread;
use crate::clock::epoch_ms;
use crate::service::events;

impl Thread {
    /// The gate was open (`was_open`) before the command applied at `now`.
    pub(super) fn gate_moved(&mut self, was_open: bool, now: Instant) {
        if !was_open && self.gate.open() && self.detector.is_speaking() {
            // The shortcut or the key opened the gate during an utterance:
            // it starts for the core in the window they open.
            self.send(VoiceEvent::SpeechStart);
        }
        if was_open && !self.gate.open() && self.gate.mode == VoiceMode::Ptt {
            // The key released ends the utterance where the audio stops; a
            // gate closed otherwise drops it at the next block.
            if self.detector.finish().is_some() {
                tracing::debug!("utterance cut by the key");
            }
            if let Some(hearing) = self.hearing.as_mut() {
                let mut heard = Vec::new();
                hearing.finish(&self.detector, epoch_ms(), now, &mut heard);
                for event in heard {
                    events::send(&self.events, event);
                }
            }
        }
    }
}
