//! A recording read by a speech detector, frame by frame: what it said
//! after each frame, and how long each frame took.

use std::time::Duration;

use jarvis_voice::{FRAME_SAMPLES, SAMPLE_RATE, Vad};

use crate::replay::{Clock, Pace};

/// Length of one frame, in seconds: 32 ms (spec §6.1).
#[expect(
    clippy::cast_precision_loss,
    reason = "512 and 16,000 are exact in an f64"
)]
pub const FRAME_SECONDS: f64 = FRAME_SAMPLES as f64 / SAMPLE_RATE as f64;

/// What a detector said over one recording.
#[derive(Debug, Clone, PartialEq)]
pub struct Timeline {
    /// Speech going on once each frame was read, hysteresis applied.
    pub speech: Vec<bool>,
    /// Time each frame took the detector, on the bench's clock.
    pub compute: Vec<Duration>,
}

/// One stretch of speech, as the detector reported it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Segment {
    /// When the detector said speech had started: the end of the frame it
    /// said so after, in seconds from the start of the recording.
    pub start: f64,
    /// When it said speech had ended (the end of the first frame read as
    /// silence), `None` when speech was still going on at the end.
    pub end: Option<f64>,
}

impl Timeline {
    /// Length of the audio read, in seconds.
    #[must_use]
    #[expect(
        clippy::cast_precision_loss,
        reason = "frame counts stay far below 2^52"
    )]
    pub fn seconds(&self) -> f64 {
        self.speech.len() as f64 * FRAME_SECONDS
    }

    /// The stretches of speech, in order.
    #[must_use]
    pub fn segments(&self) -> Vec<Segment> {
        let mut segments = Vec::new();
        let mut open: Option<f64> = None;
        for (index, &speech) in self.speech.iter().enumerate() {
            let at = frame_end(index);
            match (open, speech) {
                (None, true) => open = Some(at),
                (Some(start), false) => {
                    segments.push(Segment {
                        start,
                        end: Some(at),
                    });
                    open = None;
                }
                _ => {}
            }
        }
        if let Some(start) = open {
            segments.push(Segment { start, end: None });
        }
        segments
    }
}

/// End of frame `index`, in seconds: when the detector's answer for it is
/// known.
#[expect(
    clippy::cast_precision_loss,
    reason = "frame counts stay far below 2^52"
)]
fn frame_end(index: usize) -> f64 {
    (index + 1) as f64 * FRAME_SECONDS
}

/// Reads `samples` (16 kHz mono) into `vad`, one [`Frame`](jarvis_voice::Frame) at a time, from a
/// fresh stream. A last frame shorter than 32 ms is not read.
///
/// With [`Pace::Paced`], each frame is given once its audio would have
/// been recorded, as a microphone would; [`Pace::Unpaced`] gives the next
/// frame as soon as the detector returns.
pub fn detect(vad: &mut dyn Vad, samples: &[f32], pace: Pace, clock: &dyn Clock) -> Timeline {
    vad.reset();
    let frames = samples.as_chunks::<FRAME_SAMPLES>().0;
    let mut timeline = Timeline {
        speech: Vec::with_capacity(frames.len()),
        compute: Vec::with_capacity(frames.len()),
    };
    let origin = clock.now();
    for (index, frame) in frames.iter().enumerate() {
        if let Pace::Paced { speed } = pace {
            let recorded = Duration::from_secs_f64(frame_end(index) / speed);
            clock.sleep_until(origin + recorded);
        }
        let before = clock.now();
        let speech = vad.detect(frame);
        timeline.compute.push(clock.now().saturating_sub(before));
        timeline.speech.push(speech);
    }
    timeline
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use jarvis_voice::Frame;

    use super::*;
    use crate::replay::ManualClock;

    /// A detector that says a script, frame by frame.
    #[derive(Debug, Clone)]
    struct ScriptedVad {
        script: Vec<bool>,
        next: usize,
        cost: Option<(Arc<ManualClock>, Duration)>,
    }

    impl ScriptedVad {
        /// Says `script[i]` for frame `i`, then silence.
        #[must_use]
        fn new(script: Vec<bool>) -> Self {
            Self {
                script,
                next: 0,
                cost: None,
            }
        }

        /// Advances `clock` by `cost` at each frame: a detector that takes
        /// that long.
        #[must_use]
        fn costing(mut self, clock: Arc<ManualClock>, cost: Duration) -> Self {
            self.cost = Some((clock, cost));
            self
        }
    }

    impl Vad for ScriptedVad {
        fn detect(&mut self, _frame: &Frame) -> bool {
            if let Some((clock, cost)) = &self.cost {
                clock.advance(*cost);
            }
            let speech = self.script.get(self.next).copied().unwrap_or(false);
            self.next += 1;
            speech
        }

        fn reset(&mut self) {
            self.next = 0;
        }
    }

    #[test]
    fn segments_start_and_end_at_the_frame_they_are_said_after() {
        let timeline = Timeline {
            speech: vec![false, true, true, false, false, true],
            compute: vec![Duration::ZERO; 6],
        };
        let segments = timeline.segments();
        assert_eq!(segments.len(), 2);
        assert!((segments[0].start - 0.064).abs() < 1e-9);
        assert!((segments[0].end.expect("ended") - 0.128).abs() < 1e-9);
        assert!((segments[1].start - 0.192).abs() < 1e-9);
        assert_eq!(segments[1].end, None);
        assert!((timeline.seconds() - 0.192).abs() < 1e-9);
    }

    #[test]
    fn detect_reads_whole_frames_from_a_fresh_stream_and_times_them() {
        let clock = Arc::new(ManualClock::new());
        let mut vad = ScriptedVad::new(vec![false, true, true])
            .costing(Arc::clone(&clock), Duration::from_millis(3));
        // Read once, so `detect` must reset it to say the script again.
        vad.detect(&[0.0; FRAME_SAMPLES]);
        // 2.5 frames: the half frame is not read.
        let samples = vec![0.0; FRAME_SAMPLES * 5 / 2];
        let timeline = detect(&mut vad, &samples, Pace::Unpaced, clock.as_ref());
        assert_eq!(timeline.speech, [false, true]);
        assert_eq!(timeline.compute, [Duration::from_millis(3); 2]);
    }

    #[test]
    fn a_paced_detect_waits_for_each_frame_to_be_recorded() {
        let clock = Arc::new(ManualClock::new());
        let mut vad = ScriptedVad::new(vec![true; 4]);
        let samples = vec![0.0; FRAME_SAMPLES * 4];
        detect(
            &mut vad,
            &samples,
            Pace::Paced { speed: 2.0 },
            clock.as_ref(),
        );
        // Four frames of 32 ms at twice real time: 64 ms.
        assert_eq!(clock.now(), Duration::from_millis(64));
    }
}
