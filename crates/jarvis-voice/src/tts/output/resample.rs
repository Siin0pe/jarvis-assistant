//! Sentences resampled to the device's rate with rubato's FFT resampler,
//! as the microphone is. A sentence may come in parts, as a streaming voice
//! computes it (JAR-128): the resampler keeps its blocks from one part to the
//! next, so a join is not heard, and the sentence's end flushes it to the
//! length the whole sentence gives, its delay trimmed.

use std::borrow::Cow;

use rubato::audioadapter_buffers::direct::InterleavedSlice;
use rubato::{Fft, FixedSync, Resampler as _};

use super::super::ports::OutputError;

/// Input blocks a second, as the microphone's resampler: about 10 ms.
const BLOCKS_PER_SECOND: u32 = 100;

/// Resamples sentences to `to` hertz, keeping the resampler of the last
/// rate: a voice speaks every sentence at the same rate.
pub(super) struct SentenceResampler {
    to: u32,
    stream: Option<Stream>,
}

/// The resampler of one input rate, and the sentence it is in.
struct Stream {
    from: u32,
    fft: Fft<f32>,
    /// Input not yet a whole block.
    pending: Vec<f32>,
    /// One block's output.
    block: Vec<f32>,
    /// Output samples of the resampler's delay still to drop.
    to_skip: usize,
    /// Input samples of the sentence so far.
    taken: usize,
    /// Output samples of the sentence given so far.
    given: usize,
}

fn failed(error: &dyn std::fmt::Display) -> OutputError {
    OutputError::Device(format!("resampling: {error}"))
}

impl SentenceResampler {
    pub(super) fn new(to: u32) -> Self {
        Self { to, stream: None }
    }

    /// A part of the sentence, `samples` at `from` hertz, at the device's
    /// rate: borrowed when the rates are the same. What does not fill a
    /// block yet waits for the next part or the sentence's end.
    pub(super) fn part<'a>(
        &mut self,
        samples: &'a [f32],
        from: u32,
    ) -> Result<Cow<'a, [f32]>, OutputError> {
        if from == self.to || samples.is_empty() {
            return Ok(Cow::Borrowed(samples));
        }
        let to = self.to;
        let stream = match &mut self.stream {
            Some(stream) if stream.from == from => stream,
            other => other.insert(Stream::new(from, to)?),
        };
        let mut out = Vec::with_capacity(samples.len() * to as usize / from as usize + 1);
        stream.push(samples, &mut out)?;
        Ok(Cow::Owned(out))
    }

    /// The end of the sentence: the rest of its audio, so that the sentence
    /// has the length it has resampled whole. The next part starts a new
    /// sentence.
    pub(super) fn end(&mut self) -> Result<Vec<f32>, OutputError> {
        let to = self.to;
        let Some(stream) = self.stream.as_mut() else {
            return Ok(Vec::new());
        };
        let mut out = Vec::new();
        stream.flush(to, &mut out)?;
        stream.reset();
        Ok(out)
    }

    /// Drops what the sentence left, unheard: it was stopped.
    pub(super) fn drop_sentence(&mut self) {
        if let Some(stream) = self.stream.as_mut() {
            stream.reset();
        }
    }
}

impl Stream {
    fn new(from: u32, to: u32) -> Result<Self, OutputError> {
        let fft = Fft::<f32>::new(
            from as usize,
            to as usize,
            (from / BLOCKS_PER_SECOND).max(1) as usize,
            1,
            FixedSync::Both,
        )
        .map_err(|e| failed(&e))?;
        Ok(Self {
            from,
            pending: Vec::with_capacity(fft.input_frames_max()),
            block: vec![0.0; fft.output_frames_max()],
            to_skip: fft.output_delay(),
            taken: 0,
            given: 0,
            fft,
        })
    }

    /// Resamples `input` block by block into `out`; a part of a block waits.
    fn push(&mut self, mut input: &[f32], out: &mut Vec<f32>) -> Result<(), OutputError> {
        self.taken += input.len();
        while !input.is_empty() {
            let needed = self.fft.input_frames_next();
            let take = (needed - self.pending.len()).min(input.len());
            self.pending.extend_from_slice(&input[..take]);
            input = &input[take..];
            if self.pending.len() == needed {
                self.process_block(out)?;
            }
        }
        Ok(())
    }

    fn process_block(&mut self, out: &mut Vec<f32>) -> Result<(), OutputError> {
        let needed = self.pending.len();
        let len = self.block.len();
        let block_in = InterleavedSlice::new(&self.pending, 1, needed).map_err(|e| failed(&e))?;
        let mut block_out =
            InterleavedSlice::new_mut(&mut self.block, 1, len).map_err(|e| failed(&e))?;
        let (_, written) = self
            .fft
            .process_into_buffer(&block_in, &mut block_out, None)
            .map_err(|e| failed(&e))?;
        let skip = self.to_skip.min(written);
        self.to_skip -= skip;
        out.extend_from_slice(&self.block[skip..written]);
        self.given += written - skip;
        self.pending.clear();
        Ok(())
    }

    /// Pads with silence until the whole sentence is out, then cuts it to
    /// its length at the device's rate.
    fn flush(&mut self, to: u32, out: &mut Vec<f32>) -> Result<(), OutputError> {
        let expected =
            usize::try_from((self.taken as u64 * u64::from(to)).div_ceil(u64::from(self.from)))
                .map_err(|e| failed(&e))?;
        let start = out.len();
        while self.given < expected {
            let needed = self.fft.input_frames_next();
            self.pending.resize(needed, 0.0);
            self.process_block(out)?;
        }
        let extra = self.given - expected;
        out.truncate(out.len() - extra.min(out.len() - start));
        Ok(())
    }

    fn reset(&mut self) {
        self.fft.reset();
        self.pending.clear();
        self.to_skip = self.fft.output_delay();
        self.taken = 0;
        self.given = 0;
    }
}

#[cfg(test)]
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    reason = "test signals: small counts and samples in [-1, 1]"
)]
mod tests {
    use std::f64::consts::PI;

    use super::*;

    fn sine(freq: f64, rate: u32, len: usize) -> Vec<f32> {
        (0..len)
            .map(|i| (2.0 * PI * freq * i as f64 / f64::from(rate)).sin() as f32)
            .collect()
    }

    fn rms(x: &[f32]) -> f32 {
        (x.iter().map(|v| v * v).sum::<f32>() / x.len() as f32).sqrt()
    }

    /// `samples` resampled in parts of `part` samples, then ended.
    fn in_parts(
        resampler: &mut SentenceResampler,
        samples: &[f32],
        from: u32,
        part: usize,
    ) -> Vec<f32> {
        let mut out = Vec::new();
        for chunk in samples.chunks(part) {
            out.extend_from_slice(&resampler.part(chunk, from).unwrap());
        }
        out.extend(resampler.end().unwrap());
        out
    }

    #[test]
    fn a_sentence_keeps_its_duration_and_its_level() {
        let mut resampler = SentenceResampler::new(48_000);
        // 1 s of a 440 Hz tone from a 22.05 kHz voice.
        let tone = sine(440.0, 22_050, 22_050);
        let out = in_parts(&mut resampler, &tone, 22_050, tone.len());
        assert_eq!(out.len(), 48_000);
        // Away from the edges, the level of a sine (0.707) is kept.
        let middle = &out[4_800..43_200];
        assert!((rms(middle) - 0.707).abs() < 0.01, "{}", rms(middle));
    }

    /// Pocket TTS gives 80 ms parts at 24 kHz (JAR-128): played in parts,
    /// a sentence is the same audio as played whole, joins included.
    #[test]
    fn a_sentence_in_parts_is_the_sentence_whole() {
        let tone = sine(440.0, 24_000, 24_000);
        let whole = in_parts(
            &mut SentenceResampler::new(48_000),
            &tone,
            24_000,
            tone.len(),
        );
        let mut resampler = SentenceResampler::new(48_000);
        let parts = in_parts(&mut resampler, &tone, 24_000, 1_920);
        assert_eq!(parts.len(), whole.len());
        let worst = parts
            .iter()
            .zip(&whole)
            .map(|(a, b)| (a - b).abs())
            .fold(0.0, f32::max);
        assert!(worst < 1e-4, "{worst}");
        // The next sentence starts afresh: the same audio again.
        assert_eq!(
            in_parts(&mut resampler, &tone, 24_000, 1_000).len(),
            whole.len()
        );
    }

    /// The old whole-sentence path, `process_all`, gives the same length
    /// within a sample (it rounds up once more): a sentence played whole is
    /// not cut or padded by the change.
    #[test]
    fn the_length_is_that_of_process_all() {
        for (from, len) in [(22_050, 22_050), (24_000, 1_234), (44_100, 7)] {
            let tone = sine(300.0, from, len);
            let mut fft = Fft::<f32>::new(
                from as usize,
                48_000,
                (from / BLOCKS_PER_SECOND) as usize,
                1,
                FixedSync::Both,
            )
            .unwrap();
            let input = InterleavedSlice::new(&tone, 1, tone.len()).unwrap();
            let all = fft
                .process_all(&input, tone.len(), None)
                .unwrap()
                .take_data();
            let parts = in_parts(&mut SentenceResampler::new(48_000), &tone, from, 500);
            assert!(
                parts.len().abs_diff(all.len()) <= 1,
                "{from} Hz, {len} samples: {} against {}",
                parts.len(),
                all.len()
            );
        }
    }

    #[test]
    fn a_stopped_sentence_leaves_nothing_behind() {
        let tone = sine(440.0, 24_000, 24_000);
        let mut resampler = SentenceResampler::new(48_000);
        let whole = in_parts(&mut resampler, &tone, 24_000, tone.len());
        // A part, then a stop: the next sentence does not start with it.
        let _part = resampler.part(&tone[..1_000], 24_000).unwrap();
        resampler.drop_sentence();
        assert_eq!(in_parts(&mut resampler, &tone, 24_000, 1_920), whole);
    }

    #[test]
    fn the_same_rate_is_not_copied() {
        let mut resampler = SentenceResampler::new(16_000);
        let samples = vec![0.25; 160];
        assert!(matches!(
            resampler.part(&samples, 16_000).unwrap(),
            Cow::Borrowed(_)
        ));
        assert_eq!(resampler.end().unwrap(), Vec::<f32>::new());
    }
}
