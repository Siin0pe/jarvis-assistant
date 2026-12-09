//! The speech measure on a stepped clock: the first sound, the gaps and each
//! synthesis's time are exact, whatever the machine's load (JAR-129,
//! ADR-0068).

use std::sync::Arc;
use std::time::Duration;

use jarvis_voice::TtsEngine;
use jarvis_voice::clock::{Clock, SteppedClock};

use super::*;
use crate::tts::fake::FakeVoice;

/// How long a test lets an answer take on the clock.
const PATIENCE: Duration = Duration::from_secs(10);
/// One step of the driver: the output checks its stop every 10 ms.
const STEP: Duration = Duration::from_millis(10);
/// The most virtual time a measure may take before the test fails, rather
/// than at nextest's limit.
const LIMIT: Duration = Duration::from_secs(15);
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

/// A sentence of 60 characters costs 300 ms and sounds 600 ms; « Oui. » costs
/// 20 ms and sounds 40 ms.
fn slow_per_char() -> FakeVoice {
    FakeVoice::new(
        Duration::ZERO,
        Duration::from_millis(5),
        Duration::from_millis(10),
    )
}

/// Asserts a duration the measure gave in seconds is exactly `millis`.
fn assert_ms(seconds: f64, millis: f64) {
    assert!(
        (seconds * 1_000.0 - millis).abs() < 1e-6,
        "{seconds} s, expected {millis} ms"
    );
}

/// Runs `work` on a thread registered with `clock`, waits for the `workers`
/// threads it starts (itself included) to register, then steps the clock
/// until it ends. A test drives the clock only once every thread is known:
/// time must not pass before a thread has set its deadline (JAR-129).
fn on_stepped<T, F>(clock: &Arc<SteppedClock>, workers: usize, work: F) -> T
where
    T: Send + 'static,
    F: FnOnce() -> T + Send + 'static,
{
    let worker_clock = Arc::clone(clock);
    let worker = std::thread::spawn(move || {
        let _worker = worker_clock.worker();
        work()
    });
    clock.wait_for_workers(workers);
    let mut elapsed = Duration::ZERO;
    while !worker.is_finished() {
        assert!(
            elapsed < LIMIT,
            "the measure did not end after {elapsed:?} of stepped time"
        );
        clock.advance(STEP);
        elapsed += STEP;
    }
    worker.join().expect("the measure ends")
}

/// [`speak_all`] on `clock`, with the voice `voice` makes, costing and
/// sounding on that same clock. The queue adds its two threads to the
/// worker's own, so the driver waits for three (JAR-129).
fn speak_on(
    clock: &Arc<SteppedClock>,
    voice: impl FnOnce() -> FakeVoice + Send + 'static,
    answers: Vec<Answer>,
    settings: SpeakerSettings,
) -> Result<Vec<Spoken>, MeasureError> {
    let work_clock: Arc<dyn Clock> = Arc::clone(clock) as Arc<dyn Clock>;
    on_stepped(clock, 3, move || {
        let engine: Box<dyn TtsEngine> = Box::new(voice().with_clock(Arc::clone(&work_clock)));
        speak_all(engine, &answers, &settings, PATIENCE, ALL, &work_clock)
    })
}

#[test]
fn first_sound_is_the_first_synthesis_and_gaps_close_when_synthesis_is_faster() {
    // 80 ms per sentence, half a second of speech each: the next sentence
    // is ready long before the previous one ends.
    let clock = Arc::new(SteppedClock::new());
    let voice = || {
        FakeVoice::new(Duration::from_millis(80), Duration::ZERO, Duration::ZERO)
            .with_fixed_audio(Duration::from_millis(500))
    };
    let answers = vec![answer(
        Lang::Fr,
        &["Première phrase.", "Deuxième phrase.", "Troisième."],
    )];
    let spoken = speak_on(&clock, voice, answers, settings(0)).unwrap();
    let result = &spoken[0].result;
    // The first synthesis ends at 80 ms; the sentences follow each other
    // without a gap, synthesized faster than they play.
    assert_ms(result.first_sound_seconds, 80.0);
    assert_eq!(result.gaps_seconds, vec![0.0, 0.0]);
    assert_eq!(result.syntheses.len(), 3);
    for timing in &result.syntheses {
        assert_ms(timing.synthesis_seconds, 80.0);
        assert!((timing.audio_seconds - 0.5).abs() < 1e-9);
    }
    assert_eq!(result.syntheses[2].chars, "Troisième.".chars().count());
    assert_eq!(spoken[0].speech.as_ref().unwrap().samples.len(), 3 * 12_000);
    assert_eq!(spoken[0].speech.as_ref().unwrap().sample_rate, 24_000);
}

#[test]
fn a_short_sentence_alone_leaves_a_gap_that_joining_it_removes() {
    // 5 ms of synthesis and 10 ms of speech per character: « Oui. » (4
    // characters) is ready at 20 ms and lasts 40 ms, while the next
    // sentence (60 characters) takes 300 ms to synthesize, from 20 ms to
    // 320 ms: a gap of 320 - 60 = 260 ms.
    let long = "Il fait douze degrés à Paris, avec un ciel couvert ce matin.";
    assert_eq!(long.chars().count(), 60);
    let answers = [answer(Lang::Fr, &["Oui.", long])];

    let alone = speak_on(
        &Arc::new(SteppedClock::new()),
        slow_per_char,
        answers.to_vec(),
        settings(0),
    )
    .unwrap();
    let alone = &alone[0].result;
    assert_ms(alone.first_sound_seconds, 20.0);
    assert_eq!(alone.gaps_seconds.len(), 1);
    assert_ms(alone.gaps_seconds[0], 260.0);

    // Joined: one synthesis of 65 characters (325 ms), no gap.
    let joined = speak_on(
        &Arc::new(SteppedClock::new()),
        slow_per_char,
        answers.to_vec(),
        settings(20),
    )
    .unwrap();
    let joined = &joined[0].result;
    assert_eq!(joined.syntheses.len(), 1);
    assert_eq!(joined.syntheses[0].chars, 65);
    assert_ms(joined.first_sound_seconds, 325.0);
    assert_eq!(joined.gaps_seconds, Vec::<f64>::new());
}

#[test]
fn answers_are_measured_one_by_one() {
    let clock = Arc::new(SteppedClock::new());
    let voice = || {
        FakeVoice::new(Duration::from_millis(10), Duration::ZERO, Duration::ZERO)
            .with_fixed_audio(Duration::from_millis(50))
    };
    let answers = vec![
        answer(Lang::Fr, &["Oui.", "C'est fait."]),
        answer(Lang::En, &["Done."]),
    ];
    let spoken = speak_on(&clock, voice, answers, settings(0)).unwrap();
    assert_eq!(spoken.len(), 2);
    assert_eq!(spoken[0].result.syntheses.len(), 2);
    assert_eq!(spoken[0].result.first_sentence, "Oui.");
    assert_eq!(spoken[1].result.syntheses.len(), 1);
    assert_eq!(spoken[1].result.lang, Lang::En);
    // Each answer's first synthesis costs the same 10 ms.
    assert_ms(spoken[1].result.first_sound_seconds, 10.0);
}

#[test]
fn warming_up_speaks_once_per_language() {
    let clock = Arc::new(SteppedClock::new());
    let voice_clock: Arc<dyn Clock> = Arc::clone(&clock) as Arc<dyn Clock>;
    let mut voice = FakeVoice::new(Duration::from_millis(30), Duration::ZERO, Duration::ZERO)
        .with_clock(voice_clock);
    let warm_clock = Arc::clone(&clock);
    let took = on_stepped(&clock, 1, move || {
        warm_up(&mut voice, &[Lang::Fr, Lang::En], warm_clock.as_ref())
    })
    .unwrap();
    assert_eq!(took, Duration::from_millis(60));
    let mut failing = FakeVoice::new(Duration::ZERO, Duration::ZERO, Duration::ZERO)
        .failing_on(warm_up_text(Lang::En))
        .with_clock(Arc::clone(&clock) as Arc<dyn Clock>);
    let warm_clock = Arc::clone(&clock);
    let failed = on_stepped(&clock, 1, move || {
        warm_up(&mut failing, &[Lang::Fr, Lang::En], warm_clock.as_ref()).is_err()
    });
    assert!(failed);
}

#[test]
fn a_failed_sentence_fails_the_measure() {
    let clock = Arc::new(SteppedClock::new());
    let voice = || {
        FakeVoice::new(Duration::ZERO, Duration::ZERO, Duration::ZERO)
            .with_fixed_audio(Duration::from_millis(20))
            .failing_on("Yes.")
    };
    let answers = vec![
        answer(Lang::Fr, &["Oui."]),
        answer(Lang::En, &["Yes.", "Done."]),
    ];
    let error = speak_on(&clock, voice, answers, settings(0)).unwrap_err();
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
    let clock = Arc::new(SteppedClock::new());
    let voice = || FakeVoice::new(Duration::ZERO, Duration::ZERO, Duration::from_millis(1));
    let work_clock: Arc<dyn Clock> = Arc::clone(&clock) as Arc<dyn Clock>;
    let answers = vec![answer(Lang::Fr, &["Oui."]), answer(Lang::En, &["Yes."])];
    let spoken = on_stepped(&clock, 3, move || {
        let engine: Box<dyn TtsEngine> = Box::new(voice().with_clock(Arc::clone(&work_clock)));
        speak_all(engine, &answers, &settings(0), PATIENCE, 1, &work_clock)
    })
    .unwrap();
    assert!(spoken[0].speech.is_some());
    assert!(spoken[1].speech.is_none());
}

/// The queue never starts a turn none of whose sentences sounds, so its end
/// never comes: the bench must not wait for it.
#[test]
fn an_answer_that_never_sounds_fails_at_once() {
    let clock = Arc::new(SteppedClock::new());
    let answers = vec![answer(Lang::En, &["Yes."])];
    let failing = speak_on(
        &clock,
        || {
            FakeVoice::new(Duration::ZERO, Duration::ZERO, Duration::ZERO)
                .with_fixed_audio(Duration::from_millis(20))
                .failing_on("Yes.")
        },
        answers.clone(),
        settings(0),
    )
    .unwrap_err();
    assert!(
        matches!(failing, MeasureError::Synthesis { answer: 0, .. }),
        "{failing:?}"
    );
    // A silent voice fails too, before the answer could be waited for.
    let silent = speak_on(
        &Arc::new(SteppedClock::new()),
        || FakeVoice::new(Duration::ZERO, Duration::ZERO, Duration::ZERO),
        answers.clone(),
        settings(0),
    )
    .unwrap_err();
    assert!(
        matches!(silent, MeasureError::Silent { answer: 0 }),
        "{silent:?}"
    );
    // Joined short sentences make fewer syntheses than sentences.
    let silent = speak_on(
        &Arc::new(SteppedClock::new()),
        || FakeVoice::new(Duration::ZERO, Duration::ZERO, Duration::ZERO),
        answers,
        settings(20),
    )
    .unwrap_err();
    assert!(
        matches!(silent, MeasureError::Silent { answer: 0 }),
        "{silent:?}"
    );
    // It gave up at once: a poll of the clock, not the answer's 10 s.
    assert!(clock.now() < Duration::from_secs(1), "{:?}", clock.now());
}
