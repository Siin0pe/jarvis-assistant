//! Where the recognizer is first fed from at a speech start.

use super::Hearing;
use crate::speech::SpeechEvent;

impl Hearing {
    /// Where the recognizer is first fed from, and the speech events to give
    /// it with that audio: `block` is what the detector found in the block
    /// just read. `None` when there is nothing to read.
    pub(super) fn replay(
        &self,
        block: &[SpeechEvent],
        speaking: bool,
    ) -> Option<(u64, Vec<SpeechEvent>)> {
        let first_start = || {
            let at = block
                .iter()
                .position(|event| matches!(event, SpeechEvent::Start { .. }))?;
            Some(block[at..].to_vec())
        };
        // The gate opened in the middle of speech (the push-to-talk key
        // pressed while the user already spoke), or Jarvis started speaking
        // over the user.
        let going_on = || {
            self.speech_start
                .filter(|_| speaking)
                .map(|start| vec![start])
        };
        let events = first_start().or_else(going_on)?;
        match events.first() {
            Some(&SpeechEvent::Start { from, .. }) => Some((from, events)),
            _ => None,
        }
    }
}
