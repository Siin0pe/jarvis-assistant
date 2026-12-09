//! The speech measure on real time: the voice's threads block on channels
//! as well as on the clock, so a stepped clock cannot drive them yet
//! (JAR-129, ADR-0068). These tests are in the `real-time` nextest group.

use std::sync::Arc;
use std::time::{Duration, Instant};

use jarvis_voice::clock::{Clock, SystemClock};

use super::*;
use crate::tts::fake::FakeVoice;

/// A system clock for the measure, as the bench gives it.
fn clock() -> Arc<dyn Clock> {
    Arc::new(SystemClock::start())
}

const PATIENCE: Duration = Duration::from_secs(10);
/// Keeps the speech of every answer.
const ALL: usize = usize::MAX;

fn answer(lang: Lang, sentences: &[&str]) -> Answer {
    Answer {
        lang,
        sentences: sentences.iter().map(|s| (*s).to_owned()).collect(),
    }
}

fn settings(min_sentence_chars: usize) -> SpeakerSettings {
    SpeakerSettings { min_sentence_chars }
}

/// Asserts `value` lies in `[low, low + slack]`: the measure includes
/// the known cost, plus what a loaded test machine adds (151 ms seen on
/// macOS CI, JAR-127). 250 ms keeps the one bug value near a bound out:
/// a short sentence joined when alone comes at 0.325 s, past 0.270 s.
fn assert_near(value: f64, low: f64, what: &str) {
    let slack = 0.25;
    assert!(
        (low..=low + slack).contains(&value),
        "{what}: {value:.3} s, expected {low:.3} to {:.3} s",
        low + slack
    );
}

#[test]
fn first_sound_is_the_first_synthesis_and_gaps_close_when_synthesis_is_faster() {
    // 80 ms per sentence, half a second of speech each: the next
    // sentence is ready long before the previous one ends.
    let voice = FakeVoice::new(Duration::from_millis(80), Duration::ZERO, Duration::ZERO)
        .with_fixed_audio(Duration::from_millis(500));
    let answers = [answer(
        Lang::Fr,
        &["Première phrase.", "Deuxième phrase.", "Troisième."],
    )];
    let spoken = speak_all(
        Box::new(voice),
        &answers,
        &settings(0),
        PATIENCE,
        ALL,
        &clock(),
    )
    .unwrap();
    let result = &spoken[0].result;
    assert_near(result.first_sound_seconds, 0.080, "first sound");
    assert_eq!(result.gaps_seconds.len(), 2);
    for gap in &result.gaps_seconds {
        assert_near(*gap, 0.0, "gap");
    }
    assert_eq!(result.syntheses.len(), 3);
    for timing in &result.syntheses {
        assert_near(timing.synthesis_seconds, 0.080, "synthesis");
        assert!((timing.audio_seconds - 0.5).abs() < 1e-9);
    }
    assert_eq!(result.syntheses[2].chars, "Troisième.".chars().count());
    assert_eq!(spoken[0].speech.as_ref().unwrap().samples.len(), 3 * 12_000);
    assert_eq!(spoken[0].speech.as_ref().unwrap().sample_rate, 24_000);
}

#[test]
fn a_short_sentence_alone_leaves_a_gap_that_joining_it_removes() {
    // 5 ms of synthesis and 10 ms of speech per character: « Oui. »
    // (4 characters) is ready at 20 ms and lasts 40 ms, while the next
    // sentence (60 characters) takes 300 ms to synthesize, from 20 ms
    // to 320 ms: a gap of 320 - 60 = 260 ms.
    let long = "Il fait douze degrés à Paris, avec un ciel couvert ce matin.";
    assert_eq!(long.chars().count(), 60);
    let voice = || {
        Box::new(FakeVoice::new(
            Duration::ZERO,
            Duration::from_millis(5),
            Duration::from_millis(10),
        ))
    };
    let answers = [answer(Lang::Fr, &["Oui.", long])];

    let alone = speak_all(voice(), &answers, &settings(0), PATIENCE, ALL, &clock()).unwrap();
    let alone = &alone[0].result;
    assert_near(alone.first_sound_seconds, 0.020, "first sound, alone");
    assert_eq!(alone.gaps_seconds.len(), 1);
    // The gap shrinks by as much as the playback of « Oui. » ends
    // late, and grows with the late end of the long synthesis. It is
    // a difference of two sleeps, so only its order of size is
    // checked: 0.411 s was measured against a 0.410 s upper bound on
    // macOS CI (JAR-211).
    let gap = alone.gaps_seconds[0];
    assert!(
        (0.150..=1.0).contains(&gap),
        "gap after « Oui. »: {gap:.3} s"
    );

    // Joined: one synthesis of 65 characters (325 ms), no gap.
    let joined = speak_all(voice(), &answers, &settings(20), PATIENCE, ALL, &clock()).unwrap();
    let joined = &joined[0].result;
    assert_eq!(joined.syntheses.len(), 1);
    assert_eq!(joined.syntheses[0].chars, 65);
    // Not joined, the first sound would come at 0.020 s: only the lower
    // bound tells the two apart. Above it, a sleep ending late on a
    // loaded runner adds time (0.476 s on macOS CI, JAR-127), so only
    // the order of size is checked.
    let first = joined.first_sound_seconds;
    assert!(
        (0.325..1.0).contains(&first),
        "first sound, joined: {first:.3} s"
    );
    assert_eq!(joined.gaps_seconds, Vec::<f64>::new());
}

#[test]
fn answers_are_measured_one_by_one() {
    let voice = FakeVoice::new(Duration::from_millis(10), Duration::ZERO, Duration::ZERO)
        .with_fixed_audio(Duration::from_millis(50));
    let answers = [
        answer(Lang::Fr, &["Oui.", "C'est fait."]),
        answer(Lang::En, &["Done."]),
    ];
    let spoken = speak_all(
        Box::new(voice),
        &answers,
        &settings(0),
        PATIENCE,
        ALL,
        &clock(),
    )
    .unwrap();
    assert_eq!(spoken.len(), 2);
    assert_eq!(spoken[0].result.syntheses.len(), 2);
    assert_eq!(spoken[0].result.first_sentence, "Oui.");
    assert_eq!(spoken[1].result.syntheses.len(), 1);
    assert_eq!(spoken[1].result.lang, Lang::En);
    assert_near(spoken[1].result.first_sound_seconds, 0.010, "second answer");
}

#[test]
fn warming_up_speaks_once_per_language() {
    let mut voice = FakeVoice::new(Duration::from_millis(30), Duration::ZERO, Duration::ZERO);
    let took = warm_up(&mut voice, &[Lang::Fr, Lang::En], &SystemClock::start()).unwrap();
    // A sleep never ends early, but a busy runner makes it end late
    // (macOS CI: 251 ms for 2 × 30 ms): the time holds both sentences.
    assert!(
        (Duration::from_millis(60)..Duration::from_secs(1)).contains(&took),
        "{took:?}"
    );
    let mut failing = FakeVoice::new(Duration::ZERO, Duration::ZERO, Duration::ZERO)
        .failing_on(warm_up_text(Lang::En));
    assert!(warm_up(&mut failing, &[Lang::Fr, Lang::En], &SystemClock::start()).is_err());
}

#[test]
fn a_failed_sentence_fails_the_measure() {
    let voice = FakeVoice::new(Duration::ZERO, Duration::ZERO, Duration::ZERO)
        .with_fixed_audio(Duration::from_millis(20))
        .failing_on("Yes.");
    let answers = [
        answer(Lang::Fr, &["Oui."]),
        answer(Lang::En, &["Yes.", "Done."]),
    ];
    let error = speak_all(
        Box::new(voice),
        &answers,
        &settings(0),
        PATIENCE,
        ALL,
        &clock(),
    )
    .unwrap_err();
    assert!(
        matches!(
            error,
            MeasureError::Synthesis {
                answer: 1,
                error: TtsError::Synthesis(_)
            }
        ),
        "{error:?}"
    );
}

/// Only the answers asked for keep their speech: the others' is not
/// copied while the bench measures.
#[test]
fn keeps_the_speech_of_the_first_answers_only() {
    let voice = FakeVoice::new(Duration::ZERO, Duration::ZERO, Duration::from_millis(1));
    let answers = [answer(Lang::Fr, &["Oui."]), answer(Lang::En, &["Yes."])];
    let spoken = speak_all(
        Box::new(voice),
        &answers,
        &settings(0),
        PATIENCE,
        1,
        &clock(),
    )
    .unwrap();
    assert!(spoken[0].speech.is_some());
    assert!(spoken[1].speech.is_none());
}

/// The queue never starts a turn none of whose sentences sounds, so
/// its end never comes: the bench must not wait for it.
#[test]
fn an_answer_that_never_sounds_fails_at_once() {
    let failing = FakeVoice::new(Duration::ZERO, Duration::ZERO, Duration::ZERO)
        .with_fixed_audio(Duration::from_millis(20))
        .failing_on("Yes.");
    let started = Instant::now();
    let error = speak_all(
        Box::new(failing),
        &[answer(Lang::En, &["Yes."])],
        &settings(0),
        PATIENCE,
        ALL,
        &clock(),
    )
    .unwrap_err();
    assert!(
        matches!(error, MeasureError::Synthesis { answer: 0, .. }),
        "{error:?}"
    );
    let silent = FakeVoice::new(Duration::ZERO, Duration::ZERO, Duration::ZERO);
    let error = speak_all(
        Box::new(silent),
        &[answer(Lang::En, &["Yes.", "Done."])],
        &settings(0),
        PATIENCE,
        ALL,
        &clock(),
    )
    .unwrap_err();
    assert!(
        matches!(error, MeasureError::Silent { answer: 0 }),
        "{error:?}"
    );
    // Joined short sentences make fewer syntheses than sentences.
    let silent = FakeVoice::new(Duration::ZERO, Duration::ZERO, Duration::ZERO);
    let error = speak_all(
        Box::new(silent),
        &[answer(Lang::En, &["Yes.", "Done."])],
        &settings(20),
        PATIENCE,
        ALL,
        &clock(),
    )
    .unwrap_err();
    assert!(
        matches!(error, MeasureError::Silent { answer: 0 }),
        "{error:?}"
    );
    assert!(started.elapsed() < Duration::from_secs(3));
}
