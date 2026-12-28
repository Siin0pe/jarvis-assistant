//! A released key against a recognizer that reads whole chunks only.

use jarvis_protocol::Lang;

use super::tests::{T0, fin, settings, start};
use super::{Block, Endpointer};
use crate::stt::{ShortStep, SttEngine, SttError, Transcript};

/// Nemotron's chunk, 1.12 s, in samples.
const CHUNK: usize = 17_920;

/// Reads whole chunks only, as sherpa-onnx does, even at the end of the
/// audio: a word per chunk, final when the audio ends.
#[derive(Default)]
struct WholeChunks {
    samples: usize,
}

impl WholeChunks {
    fn transcripts(&self, is_final: bool) -> Vec<Transcript> {
        let words = ["trois", "minutes"];
        let read = (self.samples / CHUNK).min(words.len());
        vec![Transcript {
            text: words[..read].join(" "),
            is_final,
            lang: Some(Lang::Fr),
        }]
    }
}

impl SttEngine for WholeChunks {
    fn accept(&mut self, samples: &[f32]) -> Result<Vec<Transcript>, SttError> {
        self.samples += samples.len();
        Ok(self.transcripts(false))
    }

    fn finish(&mut self) -> Result<Vec<Transcript>, SttError> {
        let last = self.transcripts(true);
        self.reset();
        Ok(last)
    }

    fn reset(&mut self) {
        self.samples = 0;
    }

    fn set_language(&mut self, _lang: Lang) {}

    fn start_short(&mut self, _take: &[f32], _lang: Lang) {}

    fn step_short(&mut self) -> Result<ShortStep, SttError> {
        Ok(ShortStep::Done(None))
    }

    fn cancel_short(&mut self) {}
}

#[test]
fn a_released_key_keeps_the_words_of_the_chunk_it_cuts() {
    // Cut just after a chunk's start, and just before its end.
    for samples in [CHUNK + 160, 2 * CHUNK - 160] {
        let mut endpointer =
            Endpointer::new(WholeChunks::default(), &settings(), Lang::Fr).unwrap();
        let block = Block {
            samples: &vec![0.1; samples],
            speech: &[start(0).1],
            end: samples as u64,
            read_at_ms: T0 + samples as u64 / 16,
        };
        assert_eq!(endpointer.accept(&block).unwrap(), None);
        assert_eq!(endpointer.heard(), "trois");
        let closed = endpointer
            .finish(samples as u64, T0 + samples as u64 / 16)
            .unwrap();
        // The speech ends where the audio stopped, not after the silence.
        assert_eq!(
            closed,
            Some(fin("trois minutes", Lang::Fr, 0..samples as u64 / 16))
        );
    }
}
