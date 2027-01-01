//! The echo canceller: WebRTC's AEC3 ([`sonora`]) between the microphone and
//! speech detection, run only while Jarvis speaks.

use std::time::Duration;

use sonora::{AudioProcessing, Config, StreamConfig};

use super::reference::ReferenceReader;
use crate::vad::{SAMPLE_RATE, samples_in};

/// Samples in one block: 10 ms at 16 kHz, the frame AEC3 works on.
const BLOCK_SAMPLES: usize = SAMPLE_RATE as usize / 100;

/// How late AEC3 gives back what it is given, in samples: two of its
/// internal blocks of 64 (sonora 0.3, `aec3_gives_the_microphone_back_two_blocks_late`).
/// The canceller drops that much of AEC3's first output, which is older than
/// the microphone it was given, and takes it back when it stops, so the
/// stream keeps every sample once and in place.
const AEC3_LATENCY: usize = 128;

/// Settings of the [`EchoCanceller`].
///
/// No default on purpose: the value is in the numbers table of `docs/rules/numbers.md`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CancellerSettings {
    /// How long the canceller keeps running once the reference ran dry:
    /// the loudspeaker's buffer, the room's reverberation and the delay
    /// between the two streams still carry Jarvis's voice to the
    /// microphone.
    pub tail: Duration,
}

/// Removes Jarvis's own voice from the microphone (spec §6.1), with what
/// the loudspeaker plays as the reference ([`EchoReference`]).
///
/// [`process`](Self::process) sits between [`AudioCapture::read`] and
/// [`SpeechDetector::push`]. At rest, with nothing played, the microphone
/// passes as it is, block for block, and AEC3 does not run (ENF-02); from
/// the first reference sample until [`CancellerSettings::tail`] after the last
/// one, the microphone goes through AEC3 in blocks of 10 ms. AEC3 estimates
/// the delay between the reference and its echo itself (up to 608 ms,
/// its delay estimator's reach, ADR-0244) and keeps what it learned of the room from
/// one answer to the next.
///
/// [`EchoReference`]: crate::EchoReference
/// [`AudioCapture::read`]: crate::AudioCapture::read
/// [`SpeechDetector::push`]: crate::SpeechDetector::push
pub struct EchoCanceller {
    reference: ReferenceReader,
    aec: Box<AudioProcessing>,
    enabled: bool,
    tail: u64,
    /// Samples since the last reference sample; `None` at rest.
    since_reference: Option<u64>,
    /// Microphone samples waiting for a whole block; empty at rest.
    pending: Vec<f32>,
    /// Samples of AEC3's next output to drop: [`AEC3_LATENCY`] when it
    /// starts running.
    stale: usize,
    far: [f32; BLOCK_SAMPLES],
    near: [f32; BLOCK_SAMPLES],
}

impl std::fmt::Debug for EchoCanceller {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("EchoCanceller")
            .field("enabled", &self.enabled)
            .field("tail", &self.tail)
            .field("since_reference", &self.since_reference)
            .finish_non_exhaustive()
    }
}

impl EchoCanceller {
    /// A canceller reading `reference`, on (`CoreSettings::echo_cancellation`
    /// turns it off).
    #[must_use]
    pub fn new(reference: ReferenceReader, settings: &CancellerSettings) -> Self {
        // Echo cancellation only: no noise suppression nor gain control, so
        // speech detection and recognition hear the microphone's level. AEC3
        // runs its own high-pass filter.
        let config = Config {
            echo_canceller: Some(sonora::config::EchoCanceller::default()),
            ..Config::default()
        };
        let stream = StreamConfig::new(SAMPLE_RATE, 1);
        let aec = AudioProcessing::builder()
            .config(config)
            .capture_config(stream)
            .render_config(stream)
            .build();
        Self {
            reference,
            aec: Box::new(aec),
            enabled: true,
            // A tail past u64 samples is never reached: forever.
            tail: samples_in(settings.tail, SAMPLE_RATE).map_or(u64::MAX, |n| n as u64),
            since_reference: None,
            pending: Vec::new(),
            stale: 0,
            far: [0.0; BLOCK_SAMPLES],
            near: [0.0; BLOCK_SAMPLES],
        }
    }

    /// Turns the canceller on or off (`CoreSettings::echo_cancellation`, for
    /// hardware it does not suit). Off, the microphone passes as it is and
    /// the reference is thrown away.
    pub fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    /// The microphone stopped or starts again (muted, another microphone,
    /// one lost): what Jarvis played meanwhile was never heard by it, so the
    /// reference waiting is dropped, with the microphone samples waiting for
    /// a block, and the canceller is at rest. AEC3 keeps what it learned of
    /// the room.
    pub fn restart(&mut self) {
        self.reference.discard();
        self.since_reference = None;
        self.pending.clear();
        self.stale = 0;
    }

    /// Whether AEC3 is running: Jarvis is speaking, or spoke less than the
    /// tail ago. Only the tests read it: the listening thread only calls
    /// [`process`](Self::process) and [`restart`](Self::restart).
    #[cfg(test)]
    #[must_use]
    fn is_active(&self) -> bool {
        self.since_reference.is_some()
    }

    /// Appends `mic` to `out` without Jarvis's voice: 16 kHz mono, as
    /// [`AudioCapture::read`](crate::AudioCapture::read) gives it. At rest
    /// `out` receives `mic` as it is; while active, whole blocks of 10 ms
    /// only, the rest waiting for the next call.
    pub fn process(&mut self, mic: &[f32], out: &mut Vec<f32>) {
        if !self.enabled {
            self.reference.discard();
            self.rest(out);
            out.extend_from_slice(mic);
            return;
        }
        if self.since_reference.is_none() {
            if self.reference.pending() == 0 {
                out.extend_from_slice(mic);
                return;
            }
            tracing::debug!("echo cancellation running");
            self.since_reference = Some(0);
            self.stale = AEC3_LATENCY;
        }
        self.pending.extend_from_slice(mic);
        let mut used = 0;
        while self.pending.len() - used >= BLOCK_SAMPLES {
            let taken = self.reference.take(&mut self.far);
            let since = self.since_reference.unwrap_or(0);
            let since = if taken > 0 {
                (BLOCK_SAMPLES - taken) as u64
            } else {
                since.saturating_add(BLOCK_SAMPLES as u64)
            };
            self.since_reference = Some(since);
            let block = &self.pending[used..used + BLOCK_SAMPLES];
            cancel(&mut self.aec, &self.far, block, &mut self.near);
            out.extend_from_slice(&self.near[self.stale..]);
            self.stale = 0;
            used += BLOCK_SAMPLES;
            if since >= self.tail && self.reference.pending() == 0 {
                tracing::debug!("echo cancellation at rest");
                self.pending.drain(..used);
                used = 0;
                self.rest(out);
                break;
            }
        }
        self.pending.drain(..used);
    }

    /// Back to rest: the samples still inside AEC3 come out, then what
    /// waited for a block passes as it is.
    fn rest(&mut self, out: &mut Vec<f32>) {
        if self.since_reference.take().is_none() {
            return;
        }
        // A silent block pushes AEC3's last samples out.
        self.far.fill(0.0);
        cancel(
            &mut self.aec,
            &self.far,
            &[0.0; BLOCK_SAMPLES],
            &mut self.near,
        );
        out.extend_from_slice(&self.near[self.stale..AEC3_LATENCY]);
        self.stale = 0;
        out.append(&mut self.pending);
    }
}

/// One block through AEC3: `far` is what played, `mic` what the microphone
/// heard, `out` receives `mic` without the echo, or `mic` itself if AEC3
/// refuses the block.
fn cancel(aec: &mut AudioProcessing, far: &[f32], mic: &[f32], out: &mut [f32]) {
    let mut far_out = [0.0; BLOCK_SAMPLES];
    let result = aec
        .process_render_f32(&[far], &mut [&mut far_out])
        .and_then(|()| aec.process_capture_f32(&[mic], &mut [&mut *out]));
    if let Err(error) = result {
        // Only a format error, and the format is fixed: never expected.
        tracing::warn!(%error, "echo cancellation refused a block");
        out.copy_from_slice(mic);
    }
}

#[cfg(test)]
#[expect(clippy::cast_precision_loss, reason = "test signals: small counts")]
mod tests {
    use super::{AEC3_LATENCY, BLOCK_SAMPLES, CancellerSettings, Duration, EchoCanceller, cancel};
    use crate::EchoReference;

    fn canceller(tail: Duration) -> (crate::EchoReference, EchoCanceller) {
        let (writer, reader) = EchoReference::new(Duration::from_secs(1));
        (
            writer,
            EchoCanceller::new(reader, &CancellerSettings { tail }),
        )
    }

    fn ramp(len: usize) -> Vec<f32> {
        (0..len).map(|i| (i as f32 * 0.01).sin() * 0.1).collect()
    }

    #[test]
    fn at_rest_the_microphone_passes_as_it_is() {
        let (_writer, mut echo) = canceller(Duration::from_millis(100));
        let mut out = Vec::new();
        for len in [85, 250, 1, 512] {
            let mic = ramp(len);
            out.clear();
            echo.process(&mic, &mut out);
            assert_eq!(out, mic, "block of {len}");
            assert!(!echo.is_active());
        }
    }

    #[test]
    fn runs_while_jarvis_speaks_and_for_the_tail_after() {
        let (mut writer, mut echo) = canceller(Duration::from_millis(100));
        writer.push(&[0.1; 800]); // 50 ms of speech
        let mut out = Vec::new();
        // 50 ms of speech, then 100 ms of tail: 15 blocks of 10 ms, the
        // last one ending at rest.
        for block in 0..14 {
            echo.process(&ramp(BLOCK_SAMPLES), &mut out);
            assert!(echo.is_active(), "block {block}");
        }
        echo.process(&ramp(BLOCK_SAMPLES), &mut out);
        assert!(!echo.is_active());
        assert_eq!(out.len(), 15 * BLOCK_SAMPLES);
        // Back at rest: block for block again.
        out.clear();
        echo.process(&ramp(85), &mut out);
        assert_eq!(out, ramp(85));
    }

    #[test]
    fn a_restart_drops_the_speech_the_microphone_never_heard() {
        let (mut writer, mut echo) = canceller(Duration::from_millis(100));
        // Jarvis spoke while the microphone was closed.
        writer.push(&vec![0.1; 16_000]);
        echo.restart();
        let mut out = Vec::new();
        let mic = ramp(512);
        echo.process(&mic, &mut out);
        assert_eq!(out, mic);
        assert!(!echo.is_active());
    }

    #[test]
    fn while_active_only_whole_blocks_come_out() {
        let (mut writer, mut echo) = canceller(Duration::from_secs(1));
        writer.push(&[0.1; 1_600]);
        let mut out = Vec::new();
        // The first block less what AEC3 still holds.
        echo.process(&ramp(250), &mut out);
        assert_eq!(out.len(), BLOCK_SAMPLES - AEC3_LATENCY);
        echo.process(&ramp(70), &mut out);
        assert_eq!(out.len(), 2 * BLOCK_SAMPLES - AEC3_LATENCY);
    }

    /// Sonora's AEC3 gives a block back two blocks of 64 late: the
    /// canceller compensates exactly that.
    #[test]
    fn aec3_gives_the_microphone_back_two_blocks_late() {
        let (_writer, echo) = canceller(Duration::ZERO);
        let mut aec = echo.aec;
        let mic = noise(16_000);
        let mut out = vec![0.0; mic.len()];
        let far = [0.0; BLOCK_SAMPLES];
        for (m, o) in mic.chunks(BLOCK_SAMPLES).zip(out.chunks_mut(BLOCK_SAMPLES)) {
            cancel(&mut aec, &far, m, o);
        }
        let best = (0..2 * AEC3_LATENCY)
            .max_by(|&a, &b| correlation(&mic, &out, a).total_cmp(&correlation(&mic, &out, b)))
            .unwrap();
        assert_eq!(best, AEC3_LATENCY);
        assert!(correlation(&mic, &out, best) > 0.9);
    }

    /// Every microphone sample comes out once, in place, across a start and
    /// an end of AEC3: with nothing to cancel, the output is the input.
    #[test]
    fn the_stream_keeps_every_sample_in_place() {
        let (mut writer, mut echo) = canceller(Duration::from_millis(50));
        let mic = noise(16_000);
        let mut out = mic[..4_000].to_vec();
        writer.push(&[0.0; 1_600]);
        for block in mic[4_000..].chunks(250) {
            echo.process(block, &mut out);
        }
        assert!(!echo.is_active());
        assert_eq!(out.len(), mic.len());
        // AEC3's filters change the waveform a little; a shift of a single
        // sample would leave white noise uncorrelated.
        let kept = correlation(&mic[4_000..], &out[4_000..], 0);
        assert!(kept > 0.9, "correlation {kept}");
    }

    fn noise(len: usize) -> Vec<f32> {
        let mut state: u32 = 0x1234_5678;
        (0..len)
            .map(|_| {
                state ^= state << 13;
                state ^= state >> 17;
                state ^= state << 5;
                (state as f32 / u32::MAX as f32 - 0.5) * 0.3
            })
            .collect()
    }

    /// Normalized correlation of `a` with `b` shifted `lag` samples later.
    fn correlation(a: &[f32], b: &[f32], lag: usize) -> f32 {
        let a = &a[..b.len() - lag];
        let b = &b[lag..];
        let product: f32 = a.iter().zip(b).map(|(x, y)| x * y).sum();
        let energy = |x: &[f32]| x.iter().map(|v| v * v).sum::<f32>();
        product / (energy(a) * energy(b)).sqrt()
    }

    #[test]
    fn off_it_passes_the_microphone_and_drops_the_reference() {
        let (mut writer, mut echo) = canceller(Duration::from_millis(100));
        writer.push(&[0.1; 1_600]);
        let mut out = Vec::new();
        echo.process(&ramp(250), &mut out);
        assert!(echo.is_active());
        echo.set_enabled(false);
        let mut off = Vec::new();
        echo.process(&ramp(85), &mut off);
        // What AEC3 still held, then the 90 samples that waited for a
        // block, then the new ones as they are.
        let mut expected = ramp(250)[BLOCK_SAMPLES..].to_vec();
        expected.extend(ramp(85));
        assert_eq!(off.len(), AEC3_LATENCY + expected.len());
        assert_eq!(off[AEC3_LATENCY..], expected);
        assert!(!echo.is_active());
        // Back on: the reference played meanwhile was thrown away.
        echo.set_enabled(true);
        off.clear();
        echo.process(&ramp(85), &mut off);
        assert_eq!(off, ramp(85));
    }
}
