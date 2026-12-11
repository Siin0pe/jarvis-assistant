use std::collections::VecDeque;
use std::time::Duration;

use jarvis_protocol::VoiceEvent;

use super::{SpeechDetector, SpeechDetectorSettings, SpeechEvent};
use crate::history::HistoryError;
use crate::vad::{FRAME_SAMPLES, Frame, Vad};

/// A model that answers from a script, one answer per frame, and records
/// the first sample of each frame it reads.
#[derive(Debug, Default)]
struct Scripted {
    answers: VecDeque<bool>,
    firsts: Vec<f32>,
    resets: usize,
}

impl Scripted {
    fn new(answers: &[bool]) -> Self {
        Self {
            answers: answers.iter().copied().collect(),
            ..Self::default()
        }
    }
}

impl Vad for Scripted {
    fn detect(&mut self, frame: &Frame) -> bool {
        self.firsts.push(frame[0]);
        self.answers.pop_front().unwrap_or(false)
    }

    fn reset(&mut self) {
        self.resets += 1;
    }
}

const FRAME: u64 = FRAME_SAMPLES as u64;

fn settings(history_ms: u64, pre_speech_ms: u64) -> SpeechDetectorSettings {
    SpeechDetectorSettings {
        history: Duration::from_millis(history_ms),
        pre_speech: Duration::from_millis(pre_speech_ms),
    }
}

/// Sample `i` has the value `i`, so a frame's first sample names it.
#[expect(clippy::cast_precision_loss, reason = "small test values")]
fn ramp(range: std::ops::Range<u64>) -> Vec<f32> {
    range.map(|i| i as f32).collect()
}

fn run(detector: &mut SpeechDetector<Scripted>, samples: &[f32]) -> Vec<SpeechEvent> {
    let mut events = Vec::new();
    detector.push(samples, &mut events);
    events
}

#[test]
fn pre_speech_longer_than_the_history_is_refused() {
    let error = SpeechDetector::new(Scripted::default(), &settings(100, 200))
        .expect_err("pre_speech > history");
    assert!(matches!(error, HistoryError::InvalidSettings { .. }));
    let error =
        SpeechDetector::new(Scripted::default(), &settings(0, 0)).expect_err("an empty history");
    assert!(matches!(error, HistoryError::InvalidSettings { .. }));
}

#[test]
fn blocks_of_any_size_become_whole_frames_in_order() {
    let mut detector =
        SpeechDetector::new(Scripted::default(), &settings(1_000, 0)).expect("settings");
    let mut start = 0;
    // 100 ms blocks of a 44.1 kHz capture resampled, a one-sample block,
    // and a block of several frames.
    for size in [1_600, 1_600, 1, 2_047, 3 * FRAME] {
        run(&mut detector, &ramp(start..start + size));
        start += size;
    }
    let expected: Vec<f32> = ramp(0..start / FRAME).iter().map(|i| i * 512.0).collect();
    assert_eq!(detector.vad.firsts, expected);
    assert_eq!(
        detector.pending.len(),
        usize::try_from(start % FRAME).expect("small")
    );
}

#[test]
fn start_and_end_are_reported_once_at_their_frame() {
    // 3 frames of silence, 4 of speech, 2 of silence.
    let script = [false, false, false, true, true, true, true, false, false];
    let mut detector =
        SpeechDetector::new(Scripted::new(&script), &settings(1_000, 64)).expect("settings");
    let events = run(&mut detector, &ramp(0..9 * FRAME));
    assert_eq!(
        events,
        [
            SpeechEvent::Start {
                from: 4 * FRAME - 1_024,
                detected_at: 4 * FRAME
            },
            SpeechEvent::End { at: 8 * FRAME },
        ]
    );
    assert!(!detector.is_speaking());
}

/// The utterance read from the history starts `pre_speech` before the
/// frame where speech was noticed: the beginning of the sentence is
/// kept.
#[test]
fn the_beginning_of_the_sentence_is_read_back() {
    let script = [false, false, false, false, true];
    let mut detector =
        SpeechDetector::new(Scripted::new(&script), &settings(500, 96)).expect("settings");
    let events = run(&mut detector, &ramp(0..5 * FRAME + 100));
    let [SpeechEvent::Start { from, .. }] = events[..] else {
        panic!("{events:?}");
    };
    assert_eq!(from, 5 * FRAME - 1_536);
    let mut utterance = Vec::new();
    let history = detector.history();
    history
        .read(from..history.received(), &mut utterance)
        .expect("kept");
    assert_eq!(utterance, ramp(from..5 * FRAME + 100));
}

/// With `pre_speech` as long as the history and blocks longer than a
/// frame, the start still reaches `pre_speech` back: the history is not
/// ahead of the frame being read.
#[test]
fn pre_speech_is_kept_whatever_the_block_size() {
    // Speech noticed at the 4th frame (ends at 2,048), in the second
    // block of 1,600 samples, and still going at the 6th.
    let script = [false, false, false, true, true, true];
    let mut detector =
        SpeechDetector::new(Scripted::new(&script), &settings(64, 64)).expect("settings");
    let mut events = Vec::new();
    for block in ramp(0..3_200).chunks(1_600) {
        detector.push(block, &mut events);
    }
    assert_eq!(
        events,
        [SpeechEvent::Start {
            from: 4 * FRAME - 1_024,
            detected_at: 4 * FRAME
        }]
    );
}

#[test]
fn a_start_never_reaches_before_the_stream() {
    let mut detector =
        SpeechDetector::new(Scripted::new(&[true]), &settings(1_000, 500)).expect("settings");
    assert_eq!(
        run(&mut detector, &ramp(0..FRAME)),
        [SpeechEvent::Start {
            from: 0,
            detected_at: FRAME
        }]
    );
}

#[test]
fn finish_ends_speech_in_progress_once() {
    let mut detector =
        SpeechDetector::new(Scripted::new(&[true]), &settings(1_000, 0)).expect("settings");
    run(&mut detector, &ramp(0..FRAME + 10));
    assert!(detector.is_speaking());
    assert_eq!(detector.finish(), Some(SpeechEvent::End { at: FRAME + 10 }));
    assert_eq!(detector.finish(), None);
}

/// After `finish`, the model starts from silence and frames keep their
/// positions: the 10 samples left over still count.
#[test]
fn audio_after_finish_starts_from_silence_at_its_position() {
    let mut detector =
        SpeechDetector::new(Scripted::new(&[true, false, true]), &settings(1_000, 0))
            .expect("settings");
    run(&mut detector, &ramp(0..FRAME + 10));
    detector.finish();
    assert_eq!(detector.vad.resets, 1);
    let events = run(&mut detector, &ramp(FRAME + 10..3 * FRAME + 10));
    assert_eq!(
        events,
        [SpeechEvent::Start {
            from: 3 * FRAME + 10,
            detected_at: 3 * FRAME + 10
        }]
    );
    assert_eq!(detector.vad.firsts, [0.0, 522.0, 1_034.0]);
}

#[test]
fn reset_forgets_the_stream_and_the_model() {
    let mut detector =
        SpeechDetector::new(Scripted::new(&[true]), &settings(1_000, 0)).expect("settings");
    run(&mut detector, &ramp(0..FRAME + 10));
    assert_eq!(detector.reset(), Some(SpeechEvent::End { at: FRAME + 10 }));
    assert_eq!(detector.vad.resets, 1, "reset");
    assert!(!detector.is_speaking());
    let history = detector.history();
    assert_eq!(
        (history.oldest(), history.received()),
        (FRAME + 10, FRAME + 10)
    );
    // The 10 samples left over are not joined to the new stream.
    run(&mut detector, &ramp(100..100 + FRAME));
    assert_eq!(detector.vad.firsts, [0.0, 100.0]);
}

#[test]
fn a_start_is_voice_speech_start() {
    let start = SpeechEvent::Start {
        from: 0,
        detected_at: FRAME,
    };
    assert_eq!(start.voice_event(), Some(VoiceEvent::SpeechStart));
    assert_eq!(SpeechEvent::End { at: FRAME }.voice_event(), None);
}

#[test]
fn resetting_a_silent_detector_forgets_the_audio_and_returns_nothing() {
    let mut detector =
        SpeechDetector::new(Scripted::default(), &settings(1_000, 0)).expect("settings");
    run(&mut detector, &ramp(0..FRAME));
    assert!(!detector.is_speaking());
    assert_eq!(detector.reset(), None);
    let history = detector.history();
    assert_eq!((history.oldest(), history.received()), (FRAME, FRAME));
}

#[test]
fn a_history_of_one_millisecond_is_sixteen_samples() {
    let detector = SpeechDetector::new(Scripted::default(), &settings(1, 0)).expect("settings");
    assert_eq!(detector.history().capacity(), 16);
}
