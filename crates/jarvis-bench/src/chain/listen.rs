//! The listening loop at rest: capture, speech detection and wake word, as
//! Jarvis runs them while nobody talks to it (ENF-02). Each stage's time is
//! measured, so the report can say which one costs what.

use std::time::Duration;

use jarvis_voice::clock::Clock;
use jarvis_voice::{AudioCapture, AudioHistory, CaptureError, SpeechDetector, SpeechEvent, Vad};
use serde::{Deserialize, Serialize};

use super::keyword::Spotter;

/// What listens for the wake word: the keyword spotter, or a fake in
/// tests.
pub trait WakeWord {
    /// Listens to 16 kHz samples: the number of wake words heard in them.
    fn push(&mut self, samples: &[f32]) -> usize;

    /// With [`WakeGate::Speech`], a wake word that gates itself as Jarvis
    /// does (`jarvis_voice::WakeListener`) hears the detector's events and
    /// history of each read, and returns the wake words heard; `None`, the
    /// default, has the loop gate it and call [`push`](Self::push).
    fn hear(&mut self, _events: &[SpeechEvent], _history: &AudioHistory) -> Option<usize> {
        None
    }
}

impl WakeWord for Spotter {
    fn push(&mut self, samples: &[f32]) -> usize {
        Spotter::push(self, samples)
    }
}

/// When the wake word listens.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, clap::ValueEnum)]
#[serde(rename_all = "camelCase")]
pub enum WakeGate {
    /// To every sample: what JAR-42's « mixed » approach describes.
    Always,
    /// Only while the speech detector hears speech (and to the audio kept
    /// before it): a lead to lower the cost at rest, not a decision.
    Speech,
}

/// Time spent in each stage and what they found, over one run.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ListenStats {
    /// Wall time of the run, in seconds.
    pub seconds: f64,
    /// 16 kHz samples read from the capture.
    pub samples: u64,
    /// Microphone frames the capture dropped: the loop fell behind.
    pub dropped: u64,
    /// Time inside `AudioCapture::read` (ring and resampling), in seconds.
    pub capture_seconds: f64,
    /// Time inside the speech detector, in seconds.
    pub detector_seconds: f64,
    /// Time inside the wake word, in seconds.
    pub wake_seconds: f64,
    /// Speech starts the detector reported.
    pub speech_starts: u64,
    /// Wake words heard.
    pub wake_words: u64,
}

impl ListenStats {
    /// Seconds of audio read.
    #[must_use]
    pub fn audio_seconds(&self) -> f64 {
        crate::wav::seconds(usize::try_from(self.samples).unwrap_or(usize::MAX))
    }
}

/// Listens to `capture` for `duration`, reading it every `period`.
///
/// The detector reads every sample; the wake word reads every sample, or
/// only during speech and the audio kept before it, as `gate` says, never
/// twice the same sample. Allocates only while its buffers grow to the size
/// of one read.
///
/// # Errors
///
/// The capture's error, when its stream stops.
pub fn listen<V: Vad>(
    capture: &mut AudioCapture,
    detector: &mut SpeechDetector<V>,
    wake: &mut dyn WakeWord,
    gate: WakeGate,
    duration: Duration,
    period: Duration,
    clock: &dyn Clock,
) -> Result<ListenStats, CaptureError> {
    let mut stats = ListenStats::default();
    let mut samples = Vec::new();
    let mut events = Vec::new();
    let mut kept = Vec::new();
    // Position in the detector's history up to which the wake word heard
    // the audio: a start close to the previous end keeps audio it heard.
    let mut heard_until = 0;
    let started = clock.now();
    let mut next = started;
    while clock.now().saturating_sub(started) < duration {
        next += period;
        clock.sleep(next.saturating_sub(clock.now()));

        samples.clear();
        let before = clock.now();
        let read = capture.read(&mut samples)?;
        let detecting = clock.now();
        stats.capture_seconds += detecting.saturating_sub(before).as_secs_f64();
        stats.samples += read.samples as u64;
        stats.dropped += read.dropped;

        events.clear();
        let was_speaking = detector.is_speaking();
        detector.push(&samples, &mut events);
        let waking = clock.now();
        stats.detector_seconds += waking.saturating_sub(detecting).as_secs_f64();
        let mut start = None;
        for event in &events {
            if let SpeechEvent::Start { from, .. } = *event {
                stats.speech_starts += 1;
                start = start.or(Some(from));
            }
        }
        if gate == WakeGate::Speech
            && let Some(heard) = wake.hear(&events, detector.history())
        {
            stats.wake_words += heard as u64;
            stats.wake_seconds += clock.now().saturating_sub(waking).as_secs_f64();
            continue;
        }
        let heard: Option<&[f32]> = match (gate, start) {
            (WakeGate::Always, _) => Some(&samples),
            (WakeGate::Speech, _) if was_speaking => Some(&samples),
            // Speech starts here: the wake word also hears the audio kept
            // before it, where « Jarvis » may be.
            (WakeGate::Speech, Some(from)) => {
                kept.clear();
                let history = detector.history();
                match history.read(from.max(heard_until)..history.received(), &mut kept) {
                    Ok(()) => Some(&kept),
                    Err(error) => {
                        tracing::warn!(%error, "audio before the speech is gone");
                        Some(&samples)
                    }
                }
            }
            (WakeGate::Speech, None) => None,
        };
        if let Some(heard) = heard {
            stats.wake_words += wake.push(heard) as u64;
            stats.wake_seconds += clock.now().saturating_sub(waking).as_secs_f64();
            if gate == WakeGate::Speech {
                heard_until = detector.history().received();
            }
        }
    }
    stats.seconds = clock.now().saturating_sub(started).as_secs_f64();
    Ok(stats)
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::time::Duration;

    use jarvis_voice::clock::SystemClock;
    use jarvis_voice::{
        AudioCapture, CaptureSettings, Frame, SpeechDetectorSettings, StreamFormat,
    };

    use super::*;
    use crate::chain::microphone::PacedMicrophone;

    /// Hears speech in every frame louder than 0.1.
    struct Loud;

    impl Vad for Loud {
        fn detect(&mut self, frame: &Frame) -> bool {
            frame.iter().any(|s| s.abs() > 0.1)
        }

        fn reset(&mut self) {}
    }

    /// What the wake word cost per call: a known time to find in the stats.
    const WAKE_COST: Duration = Duration::from_millis(2);

    /// Counts the samples it hears and its calls, and takes [`WAKE_COST`]
    /// per call.
    #[derive(Default)]
    struct Counting {
        samples: u64,
        calls: u32,
        /// Time spent in its calls, as it measured it.
        inside: Duration,
    }

    impl WakeWord for Counting {
        fn push(&mut self, samples: &[f32]) -> usize {
            let entered = std::time::Instant::now();
            self.samples += samples.len() as u64;
            self.calls += 1;
            std::thread::sleep(WAKE_COST);
            self.inside += entered.elapsed();
            0
        }
    }

    fn run(recording: Vec<f32>, gate: WakeGate) -> (ListenStats, Counting) {
        let format = StreamFormat {
            sample_rate: 48_000,
            channels: 1,
        };
        // One system clock for the microphone's pace and the measures: this
        // test checks the real stages' costs (ADR-0068).
        let clock: Arc<dyn Clock> = Arc::new(SystemClock::start());
        let microphone = PacedMicrophone::new(recording, format, Arc::clone(&clock)).unwrap();
        let mut capture = AudioCapture::start(
            &microphone,
            &CaptureSettings {
                device: None,
                buffer: Duration::from_secs(1),
            },
        )
        .unwrap();
        let mut detector = SpeechDetector::new(
            Loud,
            &SpeechDetectorSettings {
                history: Duration::from_secs(2),
                pre_speech: Duration::from_millis(300),
            },
        )
        .unwrap();
        let mut wake = Counting::default();
        let stats = listen(
            &mut capture,
            &mut detector,
            &mut wake,
            gate,
            Duration::from_millis(600),
            Duration::from_millis(32),
            clock.as_ref(),
        )
        .unwrap();
        (stats, wake)
    }

    #[test]
    fn every_sample_is_resampled_detected_and_heard() {
        // Silence at 48 kHz: the capture resamples it to 16 kHz.
        let (stats, wake) = run(vec![0.0; 48_000], WakeGate::Always);
        let audio = stats.audio_seconds();
        // About the run's length, less the resampler's first block.
        assert!(
            (audio - stats.seconds).abs() < 0.1,
            "{audio} s of audio in {} s",
            stats.seconds
        );
        assert_eq!(
            wake.samples, stats.samples,
            "the wake word hears every sample"
        );
        assert_eq!(stats.dropped, 0);
        assert_eq!(stats.speech_starts, 0);
        // Each stage's time is its own: the wake word's is at least its
        // known cost per call (a sleep never ends early, but ends late on a
        // busy runner: 140 ms for 36 ms on macOS CI), and the stages hold
        // no time spent waiting for the next read.
        let cost = (WAKE_COST * wake.calls).as_secs_f64();
        assert!(
            stats.wake_seconds >= cost,
            "{stats:?}, {cost} s of wake word"
        );
        assert!(stats.capture_seconds > 0.0 && stats.detector_seconds > 0.0);
        // The fake's sleeps run late on a loaded runner (285 ms for 0.6 s on
        // macOS CI, JAR-94): the wake word's time is held to what the fake
        // measured inside its calls, which no wait between reads is part
        // of, and the real stages to half the run.
        let inside = wake.inside.as_secs_f64();
        assert!(
            (stats.wake_seconds - inside).abs() < 0.05,
            "{stats:?}, {inside} s inside the wake word"
        );
        let busy = stats.capture_seconds + stats.detector_seconds;
        assert!(busy < stats.seconds / 2.0, "{stats:?}");
    }

    #[test]
    fn the_gated_wake_word_hears_only_speech() {
        let (silent, wake) = run(vec![0.0; 48_000], WakeGate::Speech);
        assert_eq!(wake.samples, 0, "{silent:?}");
        assert!(silent.wake_seconds.abs() < f64::EPSILON);
        // Loud from the start: every sample is speech, the first ones
        // heard once the detector notices it, from the history.
        let (loud, wake) = run(vec![0.5; 48_000], WakeGate::Speech);
        assert_eq!(loud.speech_starts, 1, "{loud:?}");
        assert_eq!(wake.samples, loud.samples, "{loud:?}");
    }

    #[test]
    fn the_gated_wake_word_never_hears_a_sample_twice() {
        // 100 ms of speech, 100 ms of silence, at 48 kHz: each start's
        // 300 ms of `pre_speech` reaches back into speech already heard.
        let bursts: Vec<f32> = (0..9_600)
            .map(|i| if i < 4_800 { 0.5 } else { 0.0 })
            .collect();
        let (stats, wake) = run(bursts, WakeGate::Speech);
        assert!(stats.speech_starts >= 2, "{stats:?}");
        assert!(
            wake.samples <= stats.samples,
            "{} samples heard of {} read",
            wake.samples,
            stats.samples
        );
    }
}
