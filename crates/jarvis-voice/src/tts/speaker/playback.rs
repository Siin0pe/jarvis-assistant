//! The playback thread of [`super::Speaker`]: sends `tts.started`,
//! `tts.sentence`, `tts.ended`, and `tts.silent` around [`AudioOutput`], and
//! drops any cancellable wait announcement that became stale before its first
//! sample played (ADR-0241).

use jarvis_protocol::{TurnId, VoiceEvent};
use tokio_util::sync::CancellationToken;

use super::super::ports::{AudioOutput, Speech};
use crate::channel::Receiver;

pub(super) enum ToPlayback {
    Speech {
        turn_id: TurnId,
        /// The sentence's index in its turn.
        sentence: u32,
        speech: Speech,
        stop: CancellationToken,
        /// Carried on the first non-empty part of a cancellable announcement.
        still_relevant: Option<CancellationToken>,
    },
    /// The sentence whose parts came before is whole, or was cut: the
    /// output plays what it still holds of it, or drops it once stopped.
    SentenceEnd(CancellationToken),
    EndTurn {
        turn_id: TurnId,
        /// It was silenced: it may end long after, over another turn.
        stopped: bool,
    },
    /// A stop: the turn speaking may have been cut.
    Wake,
}

/// Whether a cancellable announcement's relevance token has been cancelled.
pub(super) fn is_stale(still_relevant: Option<&CancellationToken>) -> bool {
    still_relevant.is_some_and(CancellationToken::is_cancelled)
}

/// The turn whose `tts.started` was sent and not yet its `tts.ended`, with
/// its token.
type Speaking = Option<(TurnId, CancellationToken)>;

fn is_speaking(speaking: &Speaking, turn_id: &TurnId) -> bool {
    speaking
        .as_ref()
        .is_some_and(|(speaking, _)| speaking == turn_id)
}

pub(super) fn play(
    mut output: Box<dyn AudioOutput>,
    from_synthesis: &Receiver<ToPlayback>,
    mut events: impl FnMut(VoiceEvent),
) {
    let mut speaking: Speaking = None;
    // The sentence of the turn speaking whose `tts.sentence` was sent.
    let mut sounding = None;
    // The last turn that started to sound (`tts.started` was sent).
    let mut last_heard: Option<TurnId> = None;
    // A wait announcement dropped before its first sample played: skip any
    // remaining parts of that same sentence.
    let mut dropped: Option<(TurnId, u32)> = None;
    for message in from_synthesis.iter() {
        // A stop ends the turn now, not once the synthesis thread, maybe
        // busy with the next sentence, sends something.
        if speaking
            .as_ref()
            .is_some_and(|(_, stop)| stop.is_cancelled())
        {
            end(&mut speaking, &mut events);
        }
        match message {
            ToPlayback::Wake => {}
            // Late audio of a stopped turn, or nothing to hear
            // (punctuation only): no `tts.started` for it.
            ToPlayback::Speech { speech, stop, .. }
                if stop.is_cancelled() || speech.samples.is_empty() => {}
            ToPlayback::Speech {
                turn_id,
                sentence,
                speech,
                stop,
                still_relevant,
            } => {
                if dropped
                    .as_ref()
                    .is_some_and(|(id, idx)| id == &turn_id && *idx == sentence)
                {
                    continue;
                }
                let started = is_speaking(&speaking, &turn_id) && sounding == Some(sentence);
                if !started && is_stale(still_relevant.as_ref()) {
                    dropped = Some((turn_id, sentence));
                    continue;
                }
                if !is_speaking(&speaking, &turn_id) {
                    end(&mut speaking, &mut events);
                    // Owned copy: `turn_id` is still needed for `TtsSentence`
                    // and `speaking`.
                    last_heard = Some(turn_id.clone());
                    events(VoiceEvent::TtsStarted {
                        turn_id: turn_id.clone(),
                    });
                    sounding = None;
                }
                // A sentence's first part: the others follow it.
                if sounding != Some(sentence) {
                    sounding = Some(sentence);
                    events(VoiceEvent::TtsSentence {
                        turn_id: turn_id.clone(),
                        index: sentence,
                    });
                }
                if let Err(error) = output.play_part(&speech, &stop) {
                    tracing::warn!(turn_id = %turn_id, %error, "cannot play a sentence");
                }
                speaking = Some((turn_id, stop));
            }
            // Also for a sentence stopped or never heard: the output drops
            // what it holds of it.
            ToPlayback::SentenceEnd(stop) => {
                if let Err(error) = output.end_sentence(&stop) {
                    tracing::warn!(%error, "cannot end a sentence");
                }
            }
            ToPlayback::EndTurn { turn_id, stopped } => {
                let spoke = is_speaking(&speaking, &turn_id);
                if stopped && !spoke {
                    if last_heard.as_ref() != Some(&turn_id) {
                        events(VoiceEvent::TtsSilent { turn_id });
                    }
                    continue;
                }
                // Its last sound is over, not only handed to the output: a
                // short answer counts from `tts.ended`.
                if let Some((_, stop)) = &speaking
                    && let Err(error) = output.finish(stop)
                {
                    tracing::warn!(turn_id = %turn_id, %error, "cannot finish the speech");
                }
                // A turn without a sound ends the one before it as a turn
                // that sounds does: its card may wait for an answer now.
                end(&mut speaking, &mut events);
                if !spoke && last_heard.as_ref() != Some(&turn_id) {
                    // The turn it ended may go on: its own end is told too.
                    last_heard = None;
                    events(VoiceEvent::TtsSilent { turn_id });
                }
            }
        }
    }
    end(&mut speaking, &mut events);
}

/// Sends `tts.ended` for the turn speaking, if any.
fn end(speaking: &mut Speaking, events: &mut impl FnMut(VoiceEvent)) {
    if let Some((turn_id, _)) = speaking.take() {
        events(VoiceEvent::TtsEnded { turn_id });
    }
}
