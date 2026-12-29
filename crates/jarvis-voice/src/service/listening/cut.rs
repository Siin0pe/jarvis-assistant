//! The recognizer of the listening thread, and what a barge-in it judges
//! does: the thread stops the voice itself, so a core busy elsewhere never
//! delays the silence (spec §6.1).

use jarvis_protocol::VoiceEvent;

use super::Thread;
use crate::service::events;
use crate::service::hearing::Hearing;
use crate::service::ports::LoadRecognizer;
use crate::tts::Speaker;

impl Thread {
    /// Loads the recognizer, or says why it cannot, for `voice.health`.
    pub(super) fn hearing(&self, load: LoadRecognizer) -> Result<Hearing, String> {
        let failed = |error: &dyn std::fmt::Display| {
            tracing::warn!(%error, "no speech recognition");
            format!("speech recognition: {error}")
        };
        let engine = load().map_err(|error| failed(&error))?;
        let mut hearing = Hearing::on(engine, self.lang).map_err(|error| failed(&error))?;
        let speaker = self.speaker.clone();
        let events = self.events.clone();
        hearing.cut_with(Box::new(move || {
            cut(speaker.as_deref(), |event| events::send(&events, event));
        }));
        Ok(hearing)
    }
}

/// Sends `voice.bargein`, then stops the voice, neither of which waits. The
/// event first: the `tts.ended` the stop brings must reach the core after
/// it, or the core would take the answer for one spoken to its end.
fn cut(speaker: Option<&Speaker>, mut to_core: impl FnMut(VoiceEvent)) {
    to_core(VoiceEvent::BargeIn);
    if let Some(speaker) = speaker {
        speaker.stop();
    }
}

#[cfg(test)]
mod tests {
    use super::{VoiceEvent, cut};

    #[test]
    fn a_barge_in_without_a_voice_is_still_told_to_the_core() {
        let mut told = Vec::new();

        cut(None, |event| told.push(event));

        assert_eq!(told, [VoiceEvent::BargeIn]);
    }
}
