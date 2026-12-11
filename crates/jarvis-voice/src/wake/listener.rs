//! The wake word at rest: it hears only speech, as the speech detector finds
//! it, and the audio kept before each start, so between utterances it costs
//! nothing (ENF-02, spec §6.1).

use std::ops::Range;

use super::ports::{WakeError, WakeModel};
use super::sensitivity::SharedSensitivity;
use crate::history::AudioHistory;
use crate::speech::SpeechEvent;
use crate::vad::SAMPLE_RATE;

/// One 80 ms step, in samples: the position of a score.
const STEP: u64 = super::features::CHUNK as u64;

/// « Jarvis » was heard.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WakeDetected {
    /// End of the 80 ms step whose score passed, in samples at
    /// [`SAMPLE_RATE`] since the speech detector started, as
    /// [`AudioHistory`] counts them: the request follows it.
    pub at: u64,
    /// The score that passed: the classifier's, or the verifier's where it
    /// judged ([`WakeModel::stage`]).
    pub score: f32,
}

/// Runs a [`WakeModel`] on the utterances a
/// [`SpeechDetector`](crate::SpeechDetector) finds.
///
/// After each block of audio given to the detector, [`hear`](Self::hear)
/// takes the block's speech events and the detector's history. From a speech
/// start, the model hears the audio from the start's `from` (the
/// `pre_speech` kept before it, where « Jarvis » may begin), then every
/// sample until the speech ends; then it is reset, so each utterance is
/// scored on its own. Outside speech it hears nothing. It fires at most once
/// per utterance, and stops scoring once it has.
#[derive(Debug)]
pub struct WakeListener<M> {
    model: M,
    sensitivity: SharedSensitivity,
    /// Whether an utterance is being heard.
    speaking: bool,
    /// Where the model's audio stands in the current utterance: every
    /// sample from `stream_from` to it was heard.
    heard_until: u64,
    /// Where the model's current stream began, to place its scores.
    stream_from: u64,
    /// Whether the wake word fired in this utterance, or the rest of it must
    /// not be scored (the wake word was off when it began).
    fired: bool,
    audio: Vec<f32>,
    scores: Vec<f32>,
}

impl<M: WakeModel> WakeListener<M> {
    /// A listener running `model`, judged with the sensitivity `sensitivity`
    /// holds at each score: `configure` changes it while it listens.
    pub fn new(model: M, sensitivity: SharedSensitivity) -> Self {
        Self {
            model,
            sensitivity,
            speaking: false,
            heard_until: 0,
            stream_from: 0,
            fired: false,
            audio: Vec::new(),
            scores: Vec::new(),
        }
    }

    /// Hears the speech of the block just given to the detector: `events`
    /// are the events it found in that block, `history` its history once the
    /// block is in.
    ///
    /// # Errors
    ///
    /// The model's error, or [`WakeError::History`] when the audio to hear
    /// is no longer in the history: the history must hold `pre_speech` and
    /// one block at least.
    pub fn hear(
        &mut self,
        events: &[SpeechEvent],
        history: &AudioHistory,
    ) -> Result<Option<WakeDetected>, WakeError> {
        let mut detected = None;
        for event in events {
            match *event {
                SpeechEvent::Start { from, .. } => {
                    if !self.speaking {
                        self.speaking = true;
                        // The model was reset at the previous end: it hears
                        // this utterance's whole `pre_speech`, even audio the
                        // previous one heard, or a short « Jarvis » right
                        // after another word would have too little lead to
                        // be scored.
                        self.stream_from = from.max(history.oldest());
                        self.heard_until = self.stream_from;
                    }
                }
                SpeechEvent::End { at } => {
                    if self.speaking {
                        let heard = self.feed(self.heard_until..at, history);
                        // Ended even on an error, so the next utterance is
                        // heard.
                        self.reset();
                        detected = detected.or(heard?);
                    }
                }
            }
        }
        if self.speaking {
            match self.feed(self.heard_until..history.received(), history) {
                Ok(heard) => detected = detected.or(heard),
                Err(error) => {
                    self.reset();
                    return Err(error);
                }
            }
        }
        Ok(detected)
    }

    /// Forgets the utterance under way, if any: at its end, or when the
    /// detector was reset.
    pub fn reset(&mut self) {
        self.speaking = false;
        self.fired = false;
        self.model.reset();
    }

    fn feed(
        &mut self,
        range: Range<u64>,
        history: &AudioHistory,
    ) -> Result<Option<WakeDetected>, WakeError> {
        if range.is_empty() {
            return Ok(None);
        }
        if self.fired {
            // Already woken: the rest of the utterance is the request, and
            // the model is reset at its end. Scoring it would cost three
            // models every 80 ms for nothing.
            self.heard_until = range.end;
            return Ok(None);
        }
        let sensitivity = self.sensitivity.get();
        let stage = self.model.stage();
        if sensitivity.margin(stage).is_none() {
            // Nothing can wake Jarvis: `wake_word` is off. The model hears
            // nothing, so the user's voice stays out of the classifier and the
            // verifier while it is off, and the listening thread keeps its
            // cores (ENF-02). The rest of this utterance is skipped, so a
            // sensitivity turned back on applies to the next utterance, which
            // the model hears whole.
            self.fired = true;
            self.heard_until = range.end;
            return Ok(None);
        }
        self.audio.clear();
        history.read(range.clone(), &mut self.audio)?;
        self.heard_until = range.end;
        self.scores.clear();
        self.model.score(&self.audio, &mut self.scores)?;
        // The scores are those of the last steps completed in this stream.
        let completed = (self.heard_until - self.stream_from) / STEP;
        let first_step = completed.saturating_sub(self.scores.len() as u64);
        let found = self
            .scores
            .iter()
            .zip(first_step + 1..)
            .find(|(score, _)| sensitivity.wakes(stage, **score))
            .map(|(&score, step)| WakeDetected {
                at: self.stream_from + step * STEP,
                score,
            });
        if let Some(found) = found {
            self.fired = true;
            tracing::debug!(
                score = found.score,
                at_ms = found.at * 1_000 / u64::from(SAMPLE_RATE),
                "wake word heard"
            );
        }
        Ok(found)
    }
}

#[cfg(test)]
mod tests;
