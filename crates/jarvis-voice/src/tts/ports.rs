//! What the sentence queue needs from outside: a voice engine and an audio
//! output.

use jarvis_protocol::Lang;
use tokio_util::sync::CancellationToken;

/// Speech of one sentence: mono samples in `[-1, 1]`.
#[derive(Debug, Clone, PartialEq)]
pub struct Speech {
    /// The samples.
    pub samples: Vec<f32>,
    /// Their rate, in hertz.
    pub sample_rate: u32,
}

/// Why a sentence could not be synthesized.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum TtsError {
    /// No voice is set for this language.
    #[error("no voice for {lang:?}")]
    NoVoice {
        /// The language asked for.
        lang: Lang,
    },
    /// The engine failed. The message never quotes the sentence: it is the
    /// answer's content, which logs never hold (ENF-10).
    #[error("speech synthesis failed: {0}")]
    Synthesis(String),
}

/// A voice engine: text to speech, one sentence at a time (spec §6.1).
///
/// The [`Speaker`](crate::Speaker) calls it on a thread of its own, so a call may block for
/// as long as the synthesis takes.
pub trait TtsEngine: Send {
    /// Synthesizes one sentence with the voice of `lang`.
    ///
    /// # Errors
    ///
    /// A [`TtsError`] when no voice speaks `lang` or the engine fails.
    fn synthesize(&mut self, text: &str, lang: Lang) -> Result<Speech, TtsError>;

    /// Synthesizes one sentence with the voice of `lang`, giving its speech
    /// to `part` as it is computed, in order: the first part can
    /// play while the rest is generated. It returns once the sentence is
    /// whole, soon after `stop` is cancelled, or soon after `part` returns
    /// `false` (nobody listens any more).
    ///
    /// The default gives the whole sentence as one part: an engine that
    /// cannot stream, such as sherpa-onnx's (AGENTS.md).
    ///
    /// # Errors
    ///
    /// As [`synthesize`](Self::synthesize). A stopped sentence is not an
    /// error.
    fn synthesize_parts(
        &mut self,
        text: &str,
        lang: Lang,
        stop: &CancellationToken,
        part: &mut (dyn FnMut(Speech) -> bool + Send),
    ) -> Result<(), TtsError> {
        let speech = self.synthesize(text, lang)?;
        if !stop.is_cancelled() {
            part(speech);
        }
        Ok(())
    }
}

/// Why the audio output could not play.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum OutputError {
    /// The device is missing or failed.
    #[error("audio output: {0}")]
    Device(String),
}

/// Where speech is heard: the loudspeaker, or a fake in tests.
pub trait AudioOutput: Send {
    /// Plays `speech`, blocking until its last sample is handed to the
    /// device, or until `stop` is cancelled. The device's own buffer may still
    /// be sounding when it returns: that is what lets the next sentence
    /// follow without a gap. It checks `stop` at least every
    /// 10 ms of audio: speech stops within 100 ms of `tts.stop()` (§6.1).
    ///
    /// # Errors
    ///
    /// An [`OutputError`] when the device fails.
    fn play(&mut self, speech: &Speech, stop: &CancellationToken) -> Result<(), OutputError>;

    /// Plays one part of a sentence, as [`play`](Self::play) does: the
    /// parts of a sentence follow each other, then
    /// [`end_sentence`](Self::end_sentence) ends it. An output
    /// that processes audio in blocks, such as a resampler, keeps its state
    /// from one part to the next, so the joins are not heard.
    ///
    /// The default plays each part as a sentence of its own.
    ///
    /// # Errors
    ///
    /// An [`OutputError`] when the device fails.
    fn play_part(&mut self, speech: &Speech, stop: &CancellationToken) -> Result<(), OutputError> {
        self.play(speech, stop)
    }

    /// Ends the sentence whose parts [`play_part`](Self::play_part) played:
    /// what an output still holds of it is played. The default holds
    /// nothing.
    ///
    /// # Errors
    ///
    /// An [`OutputError`] when the device fails.
    fn end_sentence(&mut self, _stop: &CancellationToken) -> Result<(), OutputError> {
        Ok(())
    }

    /// The speech is over, no sentence follows: waits until the last sample
    /// handed to the device left the output's own buffer, or until `stop` is
    /// cancelled, 200 ms at most. The default holds nothing.
    ///
    /// # Errors
    ///
    /// An [`OutputError`] when the device fails.
    fn finish(&mut self, _stop: &CancellationToken) -> Result<(), OutputError> {
        Ok(())
    }
}

/// A boxed output plays as the output it holds: the voice service wraps
/// whichever output it is given in an [`EchoTap`](crate::EchoTap).
impl<O: AudioOutput + ?Sized> AudioOutput for Box<O> {
    fn play(&mut self, speech: &Speech, stop: &CancellationToken) -> Result<(), OutputError> {
        (**self).play(speech, stop)
    }

    fn play_part(&mut self, speech: &Speech, stop: &CancellationToken) -> Result<(), OutputError> {
        (**self).play_part(speech, stop)
    }

    fn end_sentence(&mut self, stop: &CancellationToken) -> Result<(), OutputError> {
        (**self).end_sentence(stop)
    }

    fn finish(&mut self, stop: &CancellationToken) -> Result<(), OutputError> {
        (**self).finish(stop)
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::Ordering;

    use super::{AudioOutput, CancellationToken, Lang, OutputError, Speech, TtsEngine, TtsError};

    /// An engine that only knows the whole sentence: its `synthesize_parts`
    /// is the trait's default.
    #[derive(Debug)]
    struct WholeSentence {
        speech: Speech,
        synthesized: usize,
    }

    impl TtsEngine for WholeSentence {
        fn synthesize(&mut self, _text: &str, _lang: Lang) -> Result<Speech, TtsError> {
            self.synthesized += 1;
            Ok(self.speech.clone())
        }
    }

    fn speech() -> Speech {
        Speech {
            samples: vec![0.25, -0.25],
            sample_rate: 16_000,
        }
    }

    #[test]
    fn an_engine_that_cannot_stream_gives_the_whole_sentence_as_one_part() {
        let mut engine = WholeSentence {
            speech: speech(),
            synthesized: 0,
        };
        let mut parts = Vec::new();
        let mut part = |speech: Speech| {
            parts.push(speech);
            true
        };
        engine
            .synthesize_parts(
                "Une phrase.",
                Lang::Fr,
                &CancellationToken::new(),
                &mut part,
            )
            .unwrap();
        assert_eq!(parts, [speech()]);
        assert_eq!(engine.synthesized, 1);
    }

    #[test]
    fn a_cancelled_sentence_is_never_given_to_the_parts() {
        let mut engine = WholeSentence {
            speech: speech(),
            synthesized: 0,
        };
        let stop = CancellationToken::new();
        stop.cancel();
        let mut parts = Vec::new();
        let mut part = |speech: Speech| {
            parts.push(speech);
            true
        };
        engine
            .synthesize_parts("Une phrase.", Lang::Fr, &stop, &mut part)
            .unwrap();
        assert_eq!(parts, [] as [Speech; 0]);
        assert_eq!(engine.synthesized, 1, "the sentence was made all the same");
    }

    /// Counts each call of the output's methods apart, to tell the
    /// default `play_part` from a `play` of its own.
    #[derive(Debug, Default)]
    struct Counts {
        played: std::sync::atomic::AtomicUsize,
        parts: std::sync::atomic::AtomicUsize,
        ended: std::sync::atomic::AtomicUsize,
        finished: std::sync::atomic::AtomicUsize,
    }

    #[derive(Debug, Default)]
    struct Recording(std::sync::Arc<Counts>);

    impl AudioOutput for Recording {
        fn play(&mut self, _speech: &Speech, _stop: &CancellationToken) -> Result<(), OutputError> {
            self.0
                .played
                .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            Ok(())
        }

        fn play_part(
            &mut self,
            _speech: &Speech,
            _stop: &CancellationToken,
        ) -> Result<(), OutputError> {
            self.0
                .parts
                .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            Ok(())
        }

        fn end_sentence(&mut self, _stop: &CancellationToken) -> Result<(), OutputError> {
            self.0
                .ended
                .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            Ok(())
        }

        fn finish(&mut self, _stop: &CancellationToken) -> Result<(), OutputError> {
            self.0
                .finished
                .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            Ok(())
        }
    }

    /// An output that overrides nothing but `play`: the defaults of
    /// `play_part` and `end_sentence` are the trait's.
    #[derive(Debug, Default)]
    struct PlaysOnly {
        played: usize,
    }

    impl AudioOutput for PlaysOnly {
        fn play(&mut self, _speech: &Speech, _stop: &CancellationToken) -> Result<(), OutputError> {
            self.played += 1;
            Ok(())
        }
    }

    #[test]
    fn the_default_part_plays_as_a_sentence_and_the_default_end_holds_nothing() {
        let mut output = PlaysOnly::default();
        let stop = CancellationToken::new();
        output.play_part(&speech(), &stop).unwrap();
        output.end_sentence(&stop).unwrap();
        assert_eq!(output.played, 1);
    }

    #[test]
    fn a_boxed_output_forwards_every_call_to_the_output_it_holds() {
        let recording = Recording::default();
        let counts = std::sync::Arc::clone(&recording.0);
        let mut boxed: Box<dyn AudioOutput> = Box::new(recording);
        let stop = CancellationToken::new();
        boxed.play(&speech(), &stop).unwrap();
        boxed.play_part(&speech(), &stop).unwrap();
        boxed.end_sentence(&stop).unwrap();
        boxed.finish(&stop).unwrap();
        assert_eq!(
            (
                counts.played.load(Ordering::Relaxed),
                counts.parts.load(Ordering::Relaxed),
                counts.ended.load(Ordering::Relaxed),
                counts.finished.load(Ordering::Relaxed),
            ),
            (1, 1, 1, 1)
        );
    }
}
