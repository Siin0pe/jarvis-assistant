//! A stop said while Jarvis is silent and a turn thinks: read from the
//! partial text, it ends that turn before the utterance does.

use jarvis_protocol::stop_words::{OverVoice, over_voice};
use jarvis_protocol::{TurnId, VoiceEvent};

use super::whole::opens_on_stop;
use crate::stt::{Block, ms_at};
use crate::wake::Addressing;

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

    /// Where the speech of the recognizer's utterance starts, as it is now:
    /// a new one keeps the turn that runs.
    pub(super) fn follow(&mut self, start: Option<u64>) {
        if self.utterance.as_ref().map(|utterance| utterance.at) != start {
            self.utterance = start.map(|at| Start {
                at,
                over: self.running.clone(),
            });
        }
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
        if !stops_already(partial) {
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

/// Whether `partial` opens on a stop whatever it becomes. Its last word may be
/// half of a longer one (« arrête » of « arrêter », « chut » of « chute »): a
/// stop that ends the text counts only when that word is « stop ».
fn stops_already(partial: &str) -> bool {
    let words = Addressing::keys(partial);
    let Some((last, before)) = words.split_last() else {
        return false;
    };
    opens_on_stop(partial)
        && (over_voice(last) == Some(OverVoice::Cuts) || opens_on_stop(&before.join(" ")))
}
