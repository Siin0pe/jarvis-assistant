//! Where a barge-in goes once [`Hearing`] has judged it: to the listening
//! thread at once, which silences Jarvis without the core, or with the
//! block's events for a caller that has no voice to stop.

use jarvis_protocol::VoiceEvent;

use super::Hearing;

impl Hearing {
    /// Gives each barge-in to `cut` as soon as it is judged, ahead of the
    /// second pass of its request, instead of appending `voice.bargein` to
    /// the block's events.
    pub(in crate::service) fn cut_with(&mut self, cut: Box<dyn FnMut()>) {
        self.cut = Some(cut);
    }

    pub(super) fn barge_in(&mut self, out: &mut Vec<VoiceEvent>) {
        self.barged = true;
        tracing::debug!("the user speaks over Jarvis");
        match self.cut.as_mut() {
            Some(cut) => cut(),
            None => out.push(VoiceEvent::BargeIn),
        }
    }
}
