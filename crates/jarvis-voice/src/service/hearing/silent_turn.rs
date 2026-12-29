//! A stop said while Jarvis is silent and a turn thinks: read from the
//! partial text, it ends that turn before the utterance does.

use jarvis_protocol::{TurnId, VoiceEvent};

use super::whole::opens_on_stop;
use crate::stt::{Block, ms_at};

/// The turn the core runs, and the one the utterance under way started over.
#[derive(Debug, Default)]
pub(super) struct SilentTurn {
    /// The last turn started. A turn that never sounds may end without the
    /// listening thread being told: the core checks the id.
    running: Option<TurnId>,
    utterance: Option<Start>,
}

/// An utterance's speech start.
#[derive(Debug)]
struct Start {
    /// Its position in the history.
    at: u64,
    /// The turn that ran then, until the stop it opens on is told.
    over: Option<TurnId>,
}

impl SilentTurn {
    pub(super) fn turn_started(&mut self, turn_id: TurnId) {
        self.running = Some(turn_id);
    }

    /// A speech starts at `at`: the utterance's first, unless one is already
    /// under way.
    pub(super) fn utterance_starts(&mut self, at: u64) {
        if self.utterance.is_none() {
            self.utterance = Some(Start {
                at,
                over: self.running.clone(),
            });
        }
    }

    pub(super) fn utterance_over(&mut self) {
        self.utterance = None;
    }

    pub(super) fn turn_ended(&mut self, turn_id: &TurnId) {
        if self.running.as_ref() == Some(turn_id) {
            self.running = None;
        }
    }

    /// `voice.stop_heard` when `partial`, the user's words shown so far,
    /// opens on a stop: once per utterance. `end` and `read_at_ms` are the
    /// block's, the clock of its speech.
    pub(super) fn stop_heard(
        &mut self,
        partial: &str,
        end: u64,
        read_at_ms: u64,
    ) -> Option<VoiceEvent> {
        if !opens_on_stop(partial) {
            return None;
        }
        let start = self.utterance.as_mut()?;
        let turn_id = start.over.take()?;
        let clock = Block {
            samples: &[],
            speech: &[],
            end,
            read_at_ms,
        };
        Some(VoiceEvent::StopHeard {
            turn_id,
            speech_start_ms: ms_at(start.at, &clock),
        })
    }
}
