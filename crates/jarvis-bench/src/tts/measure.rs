//! Speaks answers through the sentence queue ([`Speaker`]) to an output
//! that plays in real time, and times what a listener would hear.
//!
//! The engine is wrapped so each synthesis is timed; the output takes as
//! long as its audio lasts, as a loudspeaker does, so a sentence that is not
//! ready when the previous one ends leaves a gap. All the sentences of an
//! answer are given at once: the language model's own pace is not part of
//! this measure.

use std::sync::Arc;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use jarvis_protocol::{Lang, TurnId, VoiceEvent};
use jarvis_voice::{Speaker, SpeakerError, SpeakerSettings, Speech, TtsEngine, TtsError};
use serde::{Deserialize, Serialize};

use super::answers::Answer;
pub use super::playback::SentenceTiming;
use super::playback::{Heard, Log, RealTime, SharedLog, Timed};
use crate::clock::{Clock, SystemClock};

/// What a listener heard of one answer.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AnswerResult {
    /// The answer's language.
    pub lang: Lang,
    /// The answer's first sentence, to find it in the report.
    pub first_sentence: String,
    /// From `speak()` of the first sentence to its first sample handed to
    /// the output, in seconds.
    pub first_sound_seconds: f64,
    /// Silence between two sentences, one per pair, in seconds: 0 when the
    /// next one was ready in time.
    pub gaps_seconds: Vec<f64>,
    /// The syntheses, in order.
    pub syntheses: Vec<SentenceTiming>,
}

/// An answer measured, and the speech heard.
#[derive(Debug, Clone, PartialEq)]
pub struct Spoken {
    /// The measures.
    pub result: AnswerResult,
    /// Every sample handed to the output, in order.
    pub speech: Option<Speech>,
}

/// Why a measure failed.
#[derive(Debug, thiserror::Error)]
pub enum MeasureError {
    /// The queue did not start or stopped.
    #[error("speech queue")]
    Speaker(#[from] SpeakerError),
    /// The engine failed on a sentence of an answer: a bench measures every
    /// sentence or none.
    #[error("answer {answer}: {error}")]
    Synthesis {
        /// The answer, counted from 0.
        answer: usize,
        /// The first failure.
        error: TtsError,
    },
    /// An answer was not heard to its end in time.
    #[error("answer {answer} did not end within {timeout:?}")]
    Timeout {
        /// The answer, counted from 0.
        answer: usize,
        /// How long the bench waited.
        timeout: Duration,
    },
    /// The voice gave no audio for any sentence of an answer.
    #[error("answer {answer}: the voice gave no audio")]
    Silent {
        /// The answer, counted from 0.
        answer: usize,
    },
    /// The voice changed its sample rate within an answer.
    #[error("answer {answer}: speech at {first} Hz, then {other} Hz")]
    SampleRate {
        /// The answer, counted from 0.
        answer: usize,
        /// The rate of the first sentence.
        first: u32,
        /// Another rate.
        other: u32,
    },
}

/// What a voice says to warm up, per language: not measured.
fn warm_up_text(lang: Lang) -> &'static str {
    match lang {
        Lang::Fr => "Bonjour, je suis prêt.",
        Lang::En => "Hello, I am ready.",
    }
}

/// Synthesizes one sentence in each of `langs`, as Jarvis warms its voice
/// before the first answer (JAR-99): the first call of a model pays for
/// allocations that no later sentence pays. Returns the time it took.
///
/// # Errors
///
/// The engine's error, for a language it cannot speak.
pub fn warm_up(engine: &mut dyn TtsEngine, langs: &[Lang]) -> Result<Duration, TtsError> {
    let started = Instant::now();
    for lang in langs {
        engine.synthesize(warm_up_text(*lang), *lang)?;
    }
    Ok(started.elapsed())
}

/// Speaks each answer through a [`Speaker`] holding `engine`, one answer
/// after the other, each as its own turn, and measures it. The speech of
/// the first `keep_speech_of` answers is kept, to listen to; the others'
/// is not copied.
///
/// # Errors
///
/// A [`MeasureError`] when the queue fails, the engine fails on a sentence
/// or gives it no audio, an answer is not heard to its end within
/// `timeout`, or the sample rate changes within an answer.
pub fn speak_all(
    engine: Box<dyn TtsEngine>,
    answers: &[Answer],
    settings: &SpeakerSettings,
    timeout: Duration,
    keep_speech_of: usize,
) -> Result<Vec<Spoken>, MeasureError> {
    let log = SharedLog::default();
    // One clock for the output and the measure, so a playback's timestamps
    // and the answer's start are differences on the same origin.
    let clock: Arc<dyn Clock> = Arc::new(SystemClock::start());
    let (heard, news) = mpsc::channel();
    let ended = heard.clone();
    let speaker = Speaker::start(
        Box::new(Timed {
            inner: engine,
            log: Arc::clone(&log),
            heard,
        }),
        Box::new(RealTime::with_clock(Arc::clone(&log), Arc::clone(&clock))),
        settings,
        move |event| {
            if let VoiceEvent::TtsEnded { turn_id } = event
                && ended.send(Heard::Ended(turn_id)).is_err()
            {
                tracing::debug!("the bench stopped waiting for the end of a turn");
            }
        },
    )?;
    let mut spoken = Vec::with_capacity(answers.len());
    for (index, answer) in answers.iter().enumerate() {
        let turn_id = TurnId::new(format!("answer-{index}"));
        log.lock().keep_speech = index < keep_speech_of;
        let started = clock.now();
        for sentence in &answer.sentences {
            speaker.speak(sentence.clone(), turn_id.clone(), answer.lang)?;
        }
        speaker.end_turn(turn_id.clone())?;
        wait_for_end(&news, &turn_id, index, timeout)?;
        // The turn has ended: both threads of the queue are idle.
        let answer_log = std::mem::take(&mut *log.lock());
        spoken.push(measure(index, answer, started, answer_log)?);
    }
    Ok(spoken)
}

/// Waits for `tts.ended` of `turn_id`, the end of answer `answer`.
fn wait_for_end(
    news: &mpsc::Receiver<Heard>,
    turn_id: &TurnId,
    answer: usize,
    timeout: Duration,
) -> Result<(), MeasureError> {
    let deadline = Instant::now() + timeout;
    loop {
        let left = deadline.saturating_duration_since(Instant::now());
        match news.recv_timeout(left) {
            Ok(Heard::Ended(ended)) if &ended == turn_id => return Ok(()),
            // An earlier turn's end, already waited for: cannot happen, as
            // each answer is waited for, but it is no reason to fail.
            Ok(Heard::Ended(_)) => {}
            Ok(Heard::Failed(error)) => return Err(MeasureError::Synthesis { answer, error }),
            Ok(Heard::Silent) => return Err(MeasureError::Silent { answer }),
            Err(_) => return Err(MeasureError::Timeout { answer, timeout }),
        }
    }
}

/// The sentences heard, one after the other; `None` when none was kept.
fn joined(answer: usize, heard: Vec<Speech>) -> Result<Option<Speech>, MeasureError> {
    let Some(first) = heard.first() else {
        return Ok(None);
    };
    let sample_rate = first.sample_rate;
    if let Some(other) = heard.iter().find(|s| s.sample_rate != sample_rate) {
        return Err(MeasureError::SampleRate {
            answer,
            first: sample_rate,
            other: other.sample_rate,
        });
    }
    let mut samples = Vec::with_capacity(heard.iter().map(|s| s.samples.len()).sum());
    for speech in heard {
        samples.extend(speech.samples);
    }
    Ok(Some(Speech {
        samples,
        sample_rate,
    }))
}

fn measure(
    index: usize,
    answer: &Answer,
    started: Duration,
    log: Log,
) -> Result<Spoken, MeasureError> {
    let first_sound_seconds = log.plays.first().map_or(0.0, |(first, _)| {
        first.saturating_duration_since(started).as_secs_f64()
    });
    let gaps_seconds = log
        .plays
        .windows(2)
        .map(|pair| pair[1].0.saturating_duration_since(pair[0].1).as_secs_f64())
        .collect();
    let speech = joined(index, log.heard)?;
    Ok(Spoken {
        result: AnswerResult {
            lang: answer.lang,
            first_sentence: answer.sentences.first().cloned().unwrap_or_default(),
            first_sound_seconds,
            gaps_seconds,
            syntheses: log.syntheses,
        },
        speech,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tts::fake::FakeVoice;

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
        let spoken = speak_all(Box::new(voice), &answers, &settings(0), PATIENCE, ALL).unwrap();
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

        let alone = speak_all(voice(), &answers, &settings(0), PATIENCE, ALL).unwrap();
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
        let joined = speak_all(voice(), &answers, &settings(20), PATIENCE, ALL).unwrap();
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
        let spoken = speak_all(Box::new(voice), &answers, &settings(0), PATIENCE, ALL).unwrap();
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
        let took = warm_up(&mut voice, &[Lang::Fr, Lang::En]).unwrap();
        // A sleep never ends early, but a busy runner makes it end late
        // (macOS CI: 251 ms for 2 × 30 ms): the time holds both sentences.
        assert!(
            (Duration::from_millis(60)..Duration::from_secs(1)).contains(&took),
            "{took:?}"
        );
        let mut failing = FakeVoice::new(Duration::ZERO, Duration::ZERO, Duration::ZERO)
            .failing_on(warm_up_text(Lang::En));
        assert!(warm_up(&mut failing, &[Lang::Fr, Lang::En]).is_err());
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
        let error = speak_all(Box::new(voice), &answers, &settings(0), PATIENCE, ALL).unwrap_err();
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
        let spoken = speak_all(Box::new(voice), &answers, &settings(0), PATIENCE, 1).unwrap();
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
        )
        .unwrap_err();
        assert!(
            matches!(error, MeasureError::Silent { answer: 0 }),
            "{error:?}"
        );
        assert!(started.elapsed() < Duration::from_secs(3));
    }
}
