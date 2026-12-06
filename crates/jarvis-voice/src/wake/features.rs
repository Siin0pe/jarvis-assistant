//! The windows openWakeWord's three models read, cut from a stream of audio
//! as openWakeWord v0.5.1's `AudioFeatures` cuts them (`utils.py`,
//! `_streaming_features`):
//!
//! - every 80 ms ([`CHUNK`] samples), the melspectrogram model reads those
//!   samples and the [`CONTEXT`] before them, and gives [`MEL_FRAMES_PER_CHUNK`]
//!   frames of [`MEL_BINS`] bands, rescaled `x / 10 + 2`;
//! - the embedding model reads the last [`MEL_WINDOW`] mel frames and gives
//!   one vector of [`EMBEDDING`] values;
//! - the classifier reads the last [`EMBEDDINGS`] vectors, about 1.3 s of
//!   audio, and gives a score.
//!
//! Pure arithmetic on buffers: no model, no allocation once built.

use std::collections::VecDeque;

/// Samples per step: 80 ms at 16 kHz.
pub(super) const CHUNK: usize = 1_280;
/// Samples before a step that the melspectrogram also reads: three hops of
/// 160 samples, so its 400-sample window covers the step's first frames.
pub(super) const CONTEXT: usize = 480;
/// Bands of one mel frame.
pub(super) const MEL_BINS: usize = 32;
/// Mel frames per step: one per 160 samples.
pub(super) const MEL_FRAMES_PER_CHUNK: usize = 8;
/// Mel frames the embedding model reads.
pub(super) const MEL_WINDOW: usize = 76;
/// Values of one embedding vector.
pub(super) const EMBEDDING: usize = 96;
/// Embedding vectors the classifier reads.
pub(super) const EMBEDDINGS: usize = 16;

/// openWakeWord reads 16-bit samples as floats, unscaled: Jarvis's audio is
/// in `[-1, 1]`, so it is brought back to that range, as the training
/// features were (`scripts/wakeword/features.py`, JAR-90).
const PCM_SCALE: f32 = 32_767.0;

/// Cuts a stream into steps of [`CHUNK`] samples, each preceded by the
/// [`CONTEXT`] samples before it (silence at the start of a stream).
#[derive(Debug)]
pub(super) struct Framer {
    /// The current window: [`CONTEXT`] samples, then the step being filled.
    window: Vec<f32>,
}

impl Default for Framer {
    fn default() -> Self {
        let mut window = Vec::with_capacity(CONTEXT + CHUNK);
        window.resize(CONTEXT, 0.0);
        Self { window }
    }
}

impl Framer {
    /// Takes samples from the front of `samples` until a step is complete,
    /// and returns the window to read then, scaled as 16-bit samples. Call
    /// it again with the rest until it returns `None`.
    pub(super) fn next(&mut self, samples: &mut &[f32]) -> Option<&[f32]> {
        if self.window.len() == CONTEXT + CHUNK {
            // The previous step was read: its last samples become the context.
            self.window.copy_within(CHUNK.., 0);
            self.window.truncate(CONTEXT);
        }
        let missing = CONTEXT + CHUNK - self.window.len();
        let take = missing.min(samples.len());
        let (head, rest) = samples.split_at(take);
        self.window.extend(head.iter().map(|s| s * PCM_SCALE));
        *samples = rest;
        (self.window.len() == CONTEXT + CHUNK).then_some(self.window.as_slice())
    }
}

/// The last [`MEL_WINDOW`] mel frames, first filled with ones as in
/// openWakeWord (`np.ones((76, 32))`).
#[derive(Debug)]
pub(super) struct MelFrames(VecDeque<[f32; MEL_BINS]>);

impl Default for MelFrames {
    fn default() -> Self {
        Self(std::iter::repeat_n([1.0; MEL_BINS], MEL_WINDOW).collect())
    }
}

impl MelFrames {
    /// Adds the melspectrogram model's output for one step, raw, and drops
    /// the oldest frames. Returns `false`, keeping nothing, when `raw` is not
    /// a whole number of frames.
    pub(super) fn extend(&mut self, raw: &[f32]) -> bool {
        let (frames, rest) = raw.as_chunks::<MEL_BINS>();
        if !rest.is_empty() {
            return false;
        }
        for frame in frames {
            if self.0.len() == MEL_WINDOW {
                self.0.pop_front();
            }
            // openWakeWord's rescaling, closer to the TensorFlow model's
            // input the embedding was trained on.
            self.0.push_back(frame.map(|v| v / 10.0 + 2.0));
        }
        true
    }

    /// Writes the window, `[76, 32]` flattened, into `out`.
    pub(super) fn write(&self, out: &mut Vec<f32>) {
        out.clear();
        out.extend(self.0.iter().flatten());
    }
}

/// The last [`EMBEDDINGS`] embedding vectors.
#[derive(Debug, Default)]
pub(super) struct Embeddings(VecDeque<[f32; EMBEDDING]>);

impl Embeddings {
    /// Adds one vector, dropping the oldest past [`EMBEDDINGS`].
    pub(super) fn push(&mut self, vector: &[f32; EMBEDDING]) {
        if self.0.len() == EMBEDDINGS {
            self.0.pop_front();
        }
        self.0.push_back(*vector);
    }

    /// Writes the window, `[16, 96]` flattened, into `out` once it is full:
    /// openWakeWord's classifiers are trained on whole windows only.
    pub(super) fn write(&self, out: &mut Vec<f32>) -> bool {
        out.clear();
        if self.0.len() < EMBEDDINGS {
            return false;
        }
        out.extend(self.0.iter().flatten());
        true
    }

    /// Forgets every vector.
    pub(super) fn clear(&mut self) {
        self.0.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[expect(clippy::cast_precision_loss, reason = "small test indices")]
    fn ramp(len: usize) -> Vec<f32> {
        (0..len).map(|i| i as f32 / PCM_SCALE).collect()
    }

    #[test]
    fn one_window_per_80_ms_with_the_samples_before_it() {
        let samples = ramp(3_000);
        let mut framer = Framer::default();
        let mut rest = &samples[..1_000];
        assert!(framer.next(&mut rest).is_none(), "less than 80 ms");
        assert_eq!(rest.len(), 0);

        let mut rest = &samples[1_000..];
        let first = framer.next(&mut rest).map(<[f32]>::to_vec);
        let first = first.unwrap_or_default();
        assert_eq!(first.len(), CONTEXT + CHUNK);
        assert!(first[..CONTEXT].iter().all(|&s| s == 0.0), "silence first");
        assert!(
            (first[CONTEXT + CHUNK - 1] - 1_279.0).abs() < 1e-3,
            "16-bit scale"
        );

        let second = framer.next(&mut rest).map(<[f32]>::to_vec);
        let second = second.unwrap_or_default();
        assert!(
            (second[0] - 800.0).abs() < 1e-3,
            "the previous step's last 480"
        );
        assert!((second[CONTEXT] - 1_280.0).abs() < 1e-3);
        assert!(framer.next(&mut rest).is_none(), "440 samples left");
        assert_eq!(rest.len(), 0);
    }

    #[test]
    fn the_steps_do_not_depend_on_the_block_size() {
        let samples = ramp(CHUNK * 5);
        let windows = |block: usize| {
            let mut framer = Framer::default();
            let mut out = Vec::new();
            for chunk in samples.chunks(block) {
                let mut rest = chunk;
                while let Some(window) = framer.next(&mut rest) {
                    out.push(window.to_vec());
                }
            }
            out
        };
        assert_eq!(windows(CHUNK * 5).len(), 5);
        assert_eq!(windows(512), windows(CHUNK * 5));
        assert_eq!(windows(1), windows(CHUNK * 5));
    }

    #[test]
    #[expect(clippy::cast_precision_loss, reason = "small test indices")]
    fn mel_frames_keep_the_last_76_rescaled() {
        let mut mel = MelFrames::default();
        let mut window = Vec::new();
        mel.write(&mut window);
        assert!(
            window.iter().all(|&v| (v - 1.0).abs() < f32::EPSILON),
            "ones at first"
        );

        let raw: Vec<f32> = (0..80).flat_map(|i| [i as f32 * 10.0; MEL_BINS]).collect();
        assert!(mel.extend(&raw));
        mel.write(&mut window);
        assert_eq!(window.len(), MEL_WINDOW * MEL_BINS);
        assert!((window[0] - 6.0).abs() < 1e-6, "frame 4: 40 / 10 + 2");
        assert!((window[window.len() - 1] - 81.0).abs() < 1e-6, "frame 79");
        assert!(!mel.extend(&[0.0; MEL_BINS + 1]), "not whole frames");
    }

    #[test]
    #[expect(clippy::cast_precision_loss, reason = "small test indices")]
    fn embeddings_give_a_window_once_full() {
        let mut embeddings = Embeddings::default();
        let mut window = Vec::new();
        for i in 0..EMBEDDINGS - 1 {
            embeddings.push(&[i as f32; EMBEDDING]);
            assert!(!embeddings.write(&mut window));
        }
        embeddings.push(&[15.0; EMBEDDING]);
        embeddings.push(&[16.0; EMBEDDING]);
        assert!(embeddings.write(&mut window));
        assert_eq!(window.len(), EMBEDDINGS * EMBEDDING);
        assert!((window[0] - 1.0).abs() < f32::EPSILON, "the oldest went");
        assert!((window[window.len() - 1] - 16.0).abs() < f32::EPSILON);
        embeddings.clear();
        assert!(!embeddings.write(&mut window));
    }
}
