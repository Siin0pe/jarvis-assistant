//! A processed microphone: a virtual device whose noise suppressor reshapes
//! the voice before Jarvis reads it (NVIDIA Broadcast, Krisp, Voicemod).
//! The speech detector and the recognizer hear such a voice badly, so the
//! HUD offers the direct microphone (`AudioDevice::processed`).
//!
//! A microphone is processed when its name is a known suppressor's, or when
//! its signal shows a noise gate's signature: between the words, frames of
//! digital silence that no analog microphone gives, while someone speaks.
//! The name alone misses a suppressor Jarvis does not know, and a gate alone
//! misses one that leaves a little noise between the words: either is
//! enough, and neither ever blocks the choice.

use std::collections::BTreeSet;
use std::sync::Arc;

use jarvis_protocol::AudioDevice;
use parking_lot::Mutex;

/// Words of the names under which the known noise suppressors offer their
/// virtual microphone, lower case: « Microphone (NVIDIA Broadcast) »,
/// « Microphone (NVIDIA RTX Voice) », « Microphone (Krisp Microphone) »,
/// « Microphone (Voicemod Virtual Audio Device (WDM)) ».
const SUPPRESSORS: [&str; 4] = ["nvidia broadcast", "rtx voice", "krisp", "voicemod"];

/// Whether `name` is the virtual microphone of a known noise suppressor.
pub(crate) fn processed_by_name(name: &str) -> bool {
    let name = name.to_lowercase();
    SUPPRESSORS.iter().any(|word| name.contains(word))
}

/// One frame of the signature, in milliseconds: the speech detector's 32 ms.
const FRAME_MS: u32 = 32;

/// The frames one verdict reads: 10 s, **proposed** (`docs/rules/numbers.md`),
/// a few sentences with the silences between them.
const WINDOW_FRAMES: u32 = 10_000 / FRAME_MS;

/// A sample at or under this magnitude is digital silence: 1e-6, −120 dBFS,
/// **proposed**, under the self-noise of any analog microphone chain (the
/// quietest 24-bit converters stay near −120 dBFS), so only a gate or a
/// mute writes it.
const DIGITAL_SILENCE: f32 = 1e-6;

/// A frame is gated when nine samples in ten are digital silence.
const GATED_FRAME_PERCENT: u32 = 90;

/// A frame sounds when its RMS reaches −50 dBFS, **proposed**: a voice at
/// arm's length on a laptop microphone, well above a quiet room's noise.
const SOUNDING_RMS: f64 = 0.003_16;

/// The window shows a gate when 30 % of its frames are gated, **proposed**:
/// the pauses of speech, which a gate closes on.
const GATED_WINDOW_PERCENT: u32 = 30;

/// And when 5 % of its frames sound, half a second of voice: a silent or
/// muted microphone is all digital silence too, and is no suppressor.
const SOUNDING_WINDOW_PERCENT: u32 = 5;

/// Reads a microphone's native samples, window by window, for a noise
/// gate's signature. One per capture: a new microphone starts a new one.
#[derive(Debug)]
pub(crate) struct GateSignature {
    frame_samples: u32,
    /// The current frame: its samples so far, those of digital silence, and
    /// the sum of their squares.
    in_frame: u32,
    silent: u32,
    energy: f64,
    /// The current window: its frames so far, gated and sounding.
    frames: u32,
    gated: u32,
    sounding: u32,
    shown: bool,
}

impl GateSignature {
    /// A reader of samples at `sample_rate`.
    pub(crate) fn new(sample_rate: u32) -> Self {
        Self {
            frame_samples: (sample_rate.saturating_mul(FRAME_MS) / 1_000).max(1),
            in_frame: 0,
            silent: 0,
            energy: 0.0,
            frames: 0,
            gated: 0,
            sounding: 0,
            shown: false,
        }
    }

    /// Reads `samples`; `true` the first time a window shows the signature,
    /// then never again for this microphone.
    pub(crate) fn feed(&mut self, samples: &[f32]) -> bool {
        if self.shown {
            return false;
        }
        for &sample in samples {
            if sample.abs() <= DIGITAL_SILENCE {
                self.silent += 1;
            }
            self.energy += f64::from(sample) * f64::from(sample);
            self.in_frame += 1;
            if self.in_frame == self.frame_samples && self.end_frame() {
                self.shown = true;
                return true;
            }
        }
        false
    }

    /// Counts the frame just read; `true` when it ends a window that shows
    /// the signature.
    fn end_frame(&mut self) -> bool {
        if self.silent * 100 >= self.frame_samples * GATED_FRAME_PERCENT {
            self.gated += 1;
        }
        if (self.energy / f64::from(self.frame_samples)).sqrt() >= SOUNDING_RMS {
            self.sounding += 1;
        }
        self.in_frame = 0;
        self.silent = 0;
        self.energy = 0.0;
        self.frames += 1;
        if self.frames < WINDOW_FRAMES {
            return false;
        }
        let shown = self.gated * 100 >= self.frames * GATED_WINDOW_PERCENT
            && self.sounding * 100 >= self.frames * SOUNDING_WINDOW_PERCENT;
        self.frames = 0;
        self.gated = 0;
        self.sounding = 0;
        shown
    }
}

/// The microphones whose signal showed a gate's signature since Jarvis
/// started, by `AudioDevice::id`: the listening thread adds the one it
/// captures, `audio.devices` reads them. Clones share the set.
#[derive(Debug, Clone, Default)]
pub(crate) struct GatedMicrophones {
    ids: Arc<Mutex<BTreeSet<String>>>,
}

impl GatedMicrophones {
    /// Records that `device` showed the signature.
    pub(crate) fn add(&self, device: &AudioDevice) {
        tracing::info!(device = %device.name, "microphone gated by a noise suppressor");
        self.ids.lock().insert(device.id.clone());
    }

    /// Whether the microphone `id` showed the signature.
    pub(crate) fn contains(&self, id: &str) -> bool {
        self.ids.lock().contains(id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: u32 = 48_000;

    /// Samples in `ms` at 48 kHz.
    const fn samples(ms: usize) -> usize {
        ms * 48
    }

    /// `ms` of a 200 Hz tone at `amplitude` over a noise floor at `floor`:
    /// a voice in a room, as a microphone gives it.
    fn tone(ms: usize, amplitude: f32, floor: f32) -> Vec<f32> {
        const STEP: f32 = std::f32::consts::TAU * 200.0 / 48_000.0;
        let mut seed = 0x2545_f491_u32;
        let mut phase = 0.0_f32;
        (0..samples(ms))
            .map(|_| {
                seed ^= seed << 13;
                seed ^= seed >> 17;
                seed ^= seed << 5;
                let high = u16::try_from(seed >> 16).unwrap_or(0);
                let noise = (f32::from(high) / f32::from(u16::MAX)).mul_add(2.0, -1.0);
                phase = (phase + STEP) % std::f32::consts::TAU;
                amplitude.mul_add(phase.sin(), floor * noise)
            })
            .collect()
    }

    /// Speech in bursts of 600 ms, 400 ms apart, for 12 s: `pause` fills
    /// the gaps.
    fn speech(pause: impl Fn(usize) -> Vec<f32>) -> Vec<f32> {
        let mut signal = Vec::new();
        for _ in 0..12 {
            signal.extend(tone(600, 0.1, 0.000_3));
            signal.extend(pause(400));
        }
        signal
    }

    fn gated() -> Vec<f32> {
        speech(|ms| vec![0.0; samples(ms)])
    }

    #[test]
    fn the_known_suppressors_are_found_by_their_name() {
        for name in [
            "Microphone (NVIDIA Broadcast)",
            "Microphone (NVIDIA RTX Voice)",
            "Microphone (Krisp Microphone)",
            "Microphone (Voicemod Virtual Audio Device (WDM))",
        ] {
            assert!(processed_by_name(name), "{name}");
        }
        for name in ["Microphone (Realtek(R) Audio)", "Yeti Stereo Microphone"] {
            assert!(!processed_by_name(name), "{name}");
        }
    }

    #[test]
    fn a_voice_gated_to_digital_silence_shows_the_signature() {
        let mut signature = GateSignature::new(RATE);
        assert!(signature.feed(&gated()));
        assert!(!signature.feed(&gated()), "the verdict is given once");
    }

    #[test]
    fn a_voice_over_a_room_noise_shows_none() {
        let mut signature = GateSignature::new(RATE);
        assert!(!signature.feed(&speech(|ms| tone(ms, 0.0, 0.000_3))));
    }

    #[test]
    fn a_voice_over_a_quiet_24_bit_converter_shows_none() {
        // −110 dBFS of self-noise, among the quietest converters: still
        // above digital silence on nearly every sample.
        let mut signature = GateSignature::new(RATE);
        assert!(!signature.feed(&speech(|ms| tone(ms, 0.0, 0.000_005))));
    }

    #[test]
    fn a_silent_microphone_shows_none() {
        let mut signature = GateSignature::new(RATE);
        assert!(!signature.feed(&vec![0.0; samples(12_000)]));
    }

    #[test]
    fn the_signature_is_read_across_reads_of_any_size() {
        let mut signature = GateSignature::new(RATE);
        let shown = gated()
            .chunks(437)
            .filter(|chunk| signature.feed(chunk))
            .count();
        assert_eq!(shown, 1);
    }

    #[test]
    fn the_gated_set_is_shared_by_its_clones() {
        let gated = GatedMicrophones::default();
        let reader = gated.clone();
        gated.add(&AudioDevice {
            id: "wasapi:{broadcast}".to_owned(),
            name: "Microphone (NVIDIA Broadcast)".to_owned(),
            is_default: true,
            processed: true,
        });
        assert!(reader.contains("wasapi:{broadcast}"));
        assert!(!reader.contains("wasapi:{realtek}"));
    }
}
