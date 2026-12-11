use super::*;
use crate::wake::sensitivity::{WakeSensitivity, WakeStage};

/// Scores every whole step of 1,280 samples: 0.99 when the step's mean
/// is above 0.5, 0.1 otherwise; counts what it hears and its resets.
/// The classifier alone unless `verified`.
#[derive(Debug, Default)]
struct StepModel {
    pending: Vec<f32>,
    heard: u64,
    resets: u32,
    verified: bool,
}

impl WakeModel for StepModel {
    fn score(&mut self, samples: &[f32], scores: &mut Vec<f32>) -> Result<(), WakeError> {
        self.heard += samples.len() as u64;
        self.pending.extend_from_slice(samples);
        while self.pending.len() >= 1_280 {
            let step: Vec<f32> = self.pending.drain(..1_280).collect();
            let mean = step.iter().sum::<f32>() / 1_280.0;
            scores.push(if mean > 0.5 { 0.99 } else { 0.1 });
        }
        Ok(())
    }

    fn reset(&mut self) {
        self.pending.clear();
        self.resets += 1;
    }

    fn stage(&self) -> WakeStage {
        if self.verified {
            WakeStage::Verifier
        } else {
            WakeStage::Model
        }
    }
}

fn listener(setting: u8) -> (WakeListener<StepModel>, SharedSensitivity) {
    let sensitivity = SharedSensitivity::new(WakeSensitivity::new(setting));
    (
        WakeListener::new(StepModel::default(), sensitivity.clone()),
        sensitivity,
    )
}

fn history_of(blocks: &[f32]) -> AudioHistory {
    let mut history = AudioHistory::new(16_000 * 10).unwrap();
    history.push(blocks);
    history
}

#[test]
fn hears_nothing_outside_speech() {
    let (mut listener, _) = listener(50);
    let history = history_of(&vec![1.0; 6_400]);
    let found = listener.hear(&[], &history).unwrap();
    assert_eq!(found, None);
    assert_eq!(listener.model.heard, 0, "silence costs no model call");
}

#[test]
fn hears_from_the_audio_kept_before_the_start() {
    let (mut listener, _) = listener(50);
    // Quiet for 2 steps, then loud: the loud step is the third.
    let mut audio = vec![0.0; 2_560];
    audio.extend([1.0; 1_280]);
    let history = history_of(&audio);
    let start = SpeechEvent::Start {
        from: 0,
        detected_at: 3_840,
    };
    let found = listener.hear(&[start], &history).unwrap();
    assert_eq!(
        found,
        Some(WakeDetected {
            at: 3_840,
            score: 0.99
        }),
        "placed at the end of the step that passed"
    );
    assert_eq!(listener.model.heard, 3_840);
}

#[test]
fn fires_once_per_utterance_then_again_after_its_end() {
    let (mut listener, _) = listener(50);
    let mut history = history_of(&[1.0; 1_280]);
    let start = SpeechEvent::Start {
        from: 0,
        detected_at: 1_280,
    };
    assert!(listener.hear(&[start], &history).unwrap().is_some());
    history.push(&[1.0; 1_280]);
    assert_eq!(listener.hear(&[], &history).unwrap(), None, "once");

    history.push(&[0.0; 1_280]);
    let end = SpeechEvent::End { at: 3_840 };
    assert_eq!(listener.hear(&[end], &history).unwrap(), None);
    assert_eq!(listener.model.resets, 1, "each utterance is scored alone");

    history.push(&[1.0; 1_280]);
    let start = SpeechEvent::Start {
        from: 3_840,
        detected_at: 5_120,
    };
    let again = listener.hear(&[start], &history).unwrap();
    assert_eq!(again.map(|w| w.at), Some(5_120));
}

#[test]
fn a_new_utterance_hears_its_whole_pre_speech() {
    let (mut listener, _) = listener(50);
    let mut history = history_of(&[0.0; 2_560]);
    let start = SpeechEvent::Start {
        from: 0,
        detected_at: 2_560,
    };
    let end = SpeechEvent::End { at: 2_560 };
    listener.hear(&[start, end], &history).unwrap();
    assert_eq!(listener.model.heard, 2_560);

    history.push(&[1.0; 1_280]);
    // The next start reaches back into audio the first utterance heard:
    // the model was reset, so it hears it again.
    let start = SpeechEvent::Start {
        from: 1_280,
        detected_at: 3_840,
    };
    listener.hear(&[start], &history).unwrap();
    assert_eq!(listener.model.heard, 2_560 + 2_560);
}

#[test]
fn once_woken_the_model_rests_until_the_end() {
    let (mut listener, _) = listener(50);
    let mut history = history_of(&[1.0; 1_280]);
    let start = SpeechEvent::Start {
        from: 0,
        detected_at: 1_280,
    };
    assert!(listener.hear(&[start], &history).unwrap().is_some());
    history.push(&vec![1.0; 12_800]);
    listener.hear(&[], &history).unwrap();
    assert_eq!(listener.model.heard, 1_280, "the request is not scored");
}

#[test]
fn audio_gone_from_the_history_ends_the_utterance() {
    let (mut listener, _) = listener(50);
    let history = history_of(&[0.0; 1_280]);
    let start = SpeechEvent::Start {
        from: 0,
        detected_at: 1_280,
    };
    listener.hear(&[start], &history).unwrap();

    // A history that kept only its last 1,280 samples: the rest of the
    // utterance is gone.
    let mut short = AudioHistory::new(1_280).unwrap();
    short.push(&vec![1.0; 12_800]);
    let end = SpeechEvent::End { at: 12_800 };
    assert!(matches!(
        listener.hear(&[end], &short),
        Err(WakeError::History(_))
    ));

    // The next utterance is heard all the same.
    short.push(&[1.0; 1_280]);
    let start = SpeechEvent::Start {
        from: 12_800,
        detected_at: 14_080,
    };
    let found = listener.hear(&[start], &short).unwrap();
    assert_eq!(found.map(|w| w.at), Some(14_080));
}

#[test]
fn the_sensitivity_applies_to_the_next_score() {
    let (mut listener, sensitivity) = listener(30);
    let mut history = history_of(&[1.0; 1_280]);
    let start = SpeechEvent::Start {
        from: 0,
        detected_at: 1_280,
    };
    // At 30, a score must pass 0.998: 0.99 does not.
    assert_eq!(listener.hear(&[start], &history).unwrap(), None);
    sensitivity.set(WakeSensitivity::new(50));
    history.push(&[1.0; 1_280]);
    let found = listener.hear(&[], &history).unwrap();
    assert_eq!(found.map(|w| w.at), Some(2_560), "no restart needed");
}

#[test]
fn a_reset_ends_the_utterance() {
    let (mut listener, _) = listener(50);
    let mut history = history_of(&[0.0; 1_000]);
    let start = SpeechEvent::Start {
        from: 0,
        detected_at: 1_000,
    };
    listener.hear(&[start], &history).unwrap();
    listener.reset();
    assert_eq!(listener.model.resets, 1);
    history.push(&[1.0; 1_280]);
    listener.hear(&[], &history).unwrap();
    assert_eq!(listener.model.heard, 1_000, "nothing heard after the reset");
}

#[test]
fn the_threshold_is_the_one_of_the_model_s_stage() {
    // 0.99 passes the classifier's 0.98 at 50, not the verifier's 0.995.
    let history = history_of(&[1.0; 1_280]);
    let start = SpeechEvent::Start {
        from: 0,
        detected_at: 1_280,
    };
    let (mut alone, _) = listener(50);
    assert!(alone.hear(&[start], &history).unwrap().is_some());
    let (mut verified, _) = listener(50);
    verified.model.verified = true;
    assert_eq!(verified.hear(&[start], &history).unwrap(), None);
}

#[test]
fn with_nothing_able_to_wake_jarvis_no_model_runs() {
    // `wake_word` off: the sensitivity is 0, so nothing can wake Jarvis.
    // No model may hear the utterance either: the user's voice stays out
    // of the classifier and the verifier, and the listening thread keeps
    // its cores (ENF-02).
    let (mut listener, _) = listener(0);
    let mut history = history_of(&[1.0; 2_560]);
    let start = SpeechEvent::Start {
        from: 0,
        detected_at: 2_560,
    };
    assert_eq!(listener.hear(&[start], &history).unwrap(), None);
    history.push(&[1.0; 1_280]);
    assert_eq!(listener.hear(&[], &history).unwrap(), None);
    assert_eq!(listener.model.heard, 0, "nothing can wake: no model runs");
}

#[test]
fn a_wake_word_turned_on_again_is_scored_from_the_next_utterance() {
    let (mut listener, sensitivity) = listener(0);
    let mut history = history_of(&[0.0; 1_280]);
    let start = SpeechEvent::Start {
        from: 0,
        detected_at: 1_280,
    };
    assert_eq!(listener.hear(&[start], &history).unwrap(), None);
    assert_eq!(listener.model.heard, 0);

    // Turned back on in the middle of the utterance: its rest is not
    // scored, since the model missed its beginning.
    sensitivity.set(WakeSensitivity::new(50));
    history.push(&[1.0; 1_280]);
    assert_eq!(listener.hear(&[], &history).unwrap(), None);
    assert_eq!(
        listener.model.heard, 0,
        "the rest of the utterance is skipped"
    );

    // The next utterance is heard whole, and fires.
    history.push(&[0.0; 1_280]);
    let end = SpeechEvent::End { at: 3_840 };
    listener.hear(&[end], &history).unwrap();
    history.push(&[1.0; 1_280]);
    let start = SpeechEvent::Start {
        from: 3_840,
        detected_at: 5_120,
    };
    let found = listener.hear(&[start], &history).unwrap();
    assert_eq!(found.map(|w| w.at), Some(5_120));
    assert!(listener.model.heard > 0, "the next utterance is scored");
}
