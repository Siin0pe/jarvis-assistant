//! The partial text of the request being spoken: what the user sees while
//! the utterance goes on. It is never logged.

use jarvis_protocol::VoiceEvent;

use super::Hearing;
use crate::echo::Heard;

impl Hearing {
    /// Emits `voice.partial` when the text the user sees changed: only
    /// while the gate is open, Jarvis is silent or was cut, and the
    /// lone-answer rule does not take the text for his echo. Empty when the
    /// shown utterance is abandoned or the text is not the user's.
    pub(super) fn emit_partial(&mut self, requests: bool, out: &mut Vec<VoiceEvent>) {
        if !requests || (self.sounding.is_some() && !self.barged) {
            self.clear_partial(out);
            return;
        }
        let text = self.endpointer.heard();
        match self.user_partial(text) {
            Some(text) if self.partial.as_deref() != Some(text.as_str()) => {
                // A copy, only when the text changed: kept to compare the next one.
                self.partial = Some(text.clone());
                out.push(VoiceEvent::Partial { text });
            }
            None if self.partial.take().is_some() => {
                out.push(VoiceEvent::Partial {
                    text: String::new(),
                });
            }
            _ => {}
        }
    }

    /// The user's words in `text`, when the lone-answer rule does not take
    /// them for an echo while Jarvis speaks; `None` otherwise.
    fn user_partial(&self, text: String) -> Option<String> {
        match self.filter.judge(&text) {
            Heard::User => (!text.trim().is_empty()).then_some(text),
            Heard::Echo | Heard::Nothing => None,
        }
    }

    /// Forgets the partial shown once the utterance is over; the core clears
    /// it after a `voice.final`, so an empty partial goes out only when no
    /// final was sent.
    pub(super) fn clear_partial_after(&mut self, out: &mut Vec<VoiceEvent>, from: usize) {
        if self.partial.take().is_none() {
            return;
        }
        let sent = out[from..]
            .iter()
            .any(|event| matches!(event, VoiceEvent::Final { .. }));
        if !sent {
            out.push(VoiceEvent::Partial {
                text: String::new(),
            });
        }
    }

    /// Clears the partial shown, telling the core if there was one.
    pub(super) fn clear_partial(&mut self, out: &mut Vec<VoiceEvent>) {
        if self.partial.take().is_some() {
            out.push(VoiceEvent::Partial {
                text: String::new(),
            });
        }
    }
}
