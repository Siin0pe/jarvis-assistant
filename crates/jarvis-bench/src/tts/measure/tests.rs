//! The speech measure on a stepped clock (ADR-0068, ADR-0194): every time
//! is exact, whatever the machine's load.

use std::sync::Arc;
use std::sync::mpsc;
use std::time::Duration;

use jarvis_voice::clock::{Clock, SteppedClock};
use parking_lot::Mutex;

use super::{
    Answer, Lang, MeasureError, POLL, Spoken, TtsEngine, TtsError, speak_all, warm_up, warm_up_text,
};
use crate::replay::ManualClock;
use crate::tts::fake::FakeVoice;

/// The measure's thread, and the speech queue's two.
const WORKERS: usize = 3;

const PATIENCE: Duration = Duration::from_secs(10);
/// Keeps the speech of every answer.
const ALL: usize = usize::MAX;

fn answer(lang: Lang, sentences: &[&str]) -> Answer {
    Answer {
        lang,
        sentences: sentences.iter().map(|s| (*s).to_owned()).collect(),
    }
}

/// Asserts a measure in seconds, to the rounding of its conversion.
fn assert_seconds(value: f64, expected: f64, what: &str) {
    assert!(
        (value - expected).abs() < 1e-6,
        "{what}: {value} s, expected {expected} s"
    );
}

/// Runs [`speak_all`] with `voice` on its own thread and steps the clock
/// until it returns; also returns the clock's position then.
fn measure_stepped(
    voice: FakeVoice,
    answers: &[Answer],
    keep_speech_of: usize,
) -> (Result<Vec<Spoken>, MeasureError>, Duration) {
    let clock = Arc::new(SteppedClock::new());
    let port: Arc<dyn Clock> = Arc::clone(&clock) as Arc<dyn Clock>;
    let engine: Box<dyn TtsEngine> = Box::new(voice.with_clock(Arc::clone(&port)));
    let result = Mutex::new(None);
    let (ready, registered) = mpsc::channel();
    std::thread::scope(|scope| {
        scope.spawn(|| {
            let _worker = clock.worker();
            ready.send(()).expect("the test drives the clock");
            let spoken = speak_all(engine, answers, PATIENCE, keep_speech_of, &port);
            *result.lock() = Some(spoken);
        });
        registered.recv().expect("the measure started");
        clock.wait_for_workers(WORKERS);
        loop {
            clock.advance(POLL);
            if let Some(spoken) = result.lock().take() {
                break (spoken, clock.now());
            }
            assert!(
                clock.now() <= PATIENCE * 2,
                "the measure did not return by {:?}",
                clock.now()
            );
        }
    })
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
    let spoken = measure_stepped(voice, &answers, ALL).0.unwrap();
    let result = &spoken[0].result;
    assert_seconds(result.first_sound_seconds, 0.080, "first sound");
    assert_eq!(result.gaps_seconds.len(), 2);
    for gap in &result.gaps_seconds {
        assert_seconds(*gap, 0.0, "gap");
    }
    assert_eq!(result.syntheses.len(), 3);
    for timing in &result.syntheses {
        assert_seconds(timing.synthesis_seconds, 0.080, "synthesis");
        assert!((timing.audio_seconds - 0.5).abs() < 1e-9);
    }
    assert_eq!(result.syntheses[2].chars, "Troisième.".chars().count());
    assert_eq!(spoken[0].speech.as_ref().unwrap().samples.len(), 3 * 12_000);
    assert_eq!(spoken[0].speech.as_ref().unwrap().sample_rate, 24_000);
}

#[test]
fn a_short_sentence_alone_leaves_a_gap() {
    // 5 ms of synthesis and 10 ms of speech per character: « Oui. »
    // (4 characters) is ready at 20 ms and lasts 40 ms, while the next
    // sentence (60 characters) takes 300 ms to synthesize, from 20 ms
    // to 320 ms: a gap of 320 - 60 = 260 ms.
    let long = "Il fait douze degrés à Paris, avec un ciel couvert ce matin.";
    assert_eq!(long.chars().count(), 60);
    let voice = FakeVoice::new(
        Duration::ZERO,
        Duration::from_millis(5),
        Duration::from_millis(10),
    );
    let answers = [answer(Lang::Fr, &["Oui.", long])];

    let spoken = measure_stepped(voice, &answers, ALL).0.unwrap();
    let result = &spoken[0].result;
    assert_seconds(result.first_sound_seconds, 0.020, "first sound");
    assert_eq!(result.gaps_seconds.len(), 1);
    assert_seconds(result.gaps_seconds[0], 0.260, "gap after « Oui. »");
}

#[test]
fn answers_are_measured_one_by_one() {
    let voice = FakeVoice::new(Duration::from_millis(10), Duration::ZERO, Duration::ZERO)
        .with_fixed_audio(Duration::from_millis(50));
    let answers = [
        answer(Lang::Fr, &["Oui.", "C'est fait."]),
        answer(Lang::En, &["Done."]),
    ];
    let spoken = measure_stepped(voice, &answers, ALL).0.unwrap();
    assert_eq!(spoken.len(), 2);
    assert_eq!(spoken[0].result.syntheses.len(), 2);
    assert_eq!(spoken[0].result.first_sentence, "Oui.");
    assert_eq!(spoken[1].result.syntheses.len(), 1);
    assert_eq!(spoken[1].result.lang, Lang::En);
    assert_seconds(spoken[1].result.first_sound_seconds, 0.010, "second answer");
}

#[test]
fn warming_up_speaks_once_per_language() {
    let clock = Arc::new(ManualClock::new());
    let mut voice = FakeVoice::new(Duration::from_millis(30), Duration::ZERO, Duration::ZERO)
        .with_clock(Arc::clone(&clock) as Arc<dyn Clock>);
    let took = warm_up(&mut voice, &[Lang::Fr, Lang::En], clock.as_ref()).unwrap();
    assert_eq!(took, Duration::from_millis(60));
    let mut failing = FakeVoice::new(Duration::ZERO, Duration::ZERO, Duration::ZERO)
        .failing_on(warm_up_text(Lang::En))
        .with_clock(Arc::clone(&clock) as Arc<dyn Clock>);
    assert!(warm_up(&mut failing, &[Lang::Fr, Lang::En], clock.as_ref()).is_err());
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
    let error = measure_stepped(voice, &answers, ALL).0.unwrap_err();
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
    let spoken = measure_stepped(voice, &answers, 1).0.unwrap();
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
    let (outcome, took) = measure_stepped(failing, &[answer(Lang::En, &["Yes."])], ALL);
    let error = outcome.unwrap_err();
    assert!(
        matches!(error, MeasureError::Synthesis { answer: 0, .. }),
        "{error:?}"
    );
    assert!(took <= POLL, "{took:?}");
    let silent = FakeVoice::new(Duration::ZERO, Duration::ZERO, Duration::ZERO);
    let (outcome, took) = measure_stepped(silent, &[answer(Lang::En, &["Yes.", "Done."])], ALL);
    let error = outcome.unwrap_err();
    assert!(
        matches!(error, MeasureError::Silent { answer: 0 }),
        "{error:?}"
    );
    assert!(took <= POLL, "{took:?}");
}
