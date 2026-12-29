//! The partial text of the request being spoken: what the user sees while
//! the utterance goes on. It is never logged.

use std::time::Instant;

use jarvis_protocol::VoiceEvent;

use super::Hearing;
use super::over_voice::{AfterEcho, after_echo};
use crate::echo::{Heard, after_words};

impl Hearing {
    /// Emits `voice.partial` when the text the user sees changed: only
    /// while the gate is open, Jarvis is silent or was cut, and the echo
    /// filter judges the text the user's. Empty when the shown utterance is
    /// abandoned or the echo takes it.
    pub(super) fn emit_partial(&mut self, requests: bool, now: Instant, out: &mut Vec<VoiceEvent>) {
        if !requests || (self.sounding.is_some() && !self.barged) {
            self.clear_partial(out);
            return;
        }
        let text = self.endpointer.heard();
        match self.user_partial(&text, now) {
            Some(text) if self.partial.as_deref() != Some(text.as_str()) => {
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

    /// The user's words in `text`, without Jarvis's echo, when the echo
    /// filter judges them the user's; `None` otherwise.
    fn user_partial(&self, text: &str, now: Instant) -> Option<String> {
        let lang = self.said_lang;
        let skip = if self.echo_words == 0 {
            if self.filter.judge(text, lang, now) != Heard::User {
                return None;
            }
            0
        } else if self.barged {
            self.echo_words
        } else if let AfterEcho::User(skip) =
            after_echo(&self.filter, self.echo_words, text, lang, now)
        {
            skip
        } else {
            return None;
        };
        let kept = self
            .filter
            .without_echo(after_words(text, skip, lang), lang, now);
        (!kept.trim().is_empty()).then_some(kept)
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
