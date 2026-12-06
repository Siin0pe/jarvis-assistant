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
use jarvis_voice::{
    AudioOutput, OutputError, Speaker, SpeakerError, SpeakerSettings, Speech, TtsEngine, TtsError,
};
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use tokio_util::sync::CancellationToken;

use super::answers::Answer;

/// One synthesis, as the queue asked for it: two short sentences joined
/// count as one.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SentenceTiming {
    /// Characters of the text synthesized.
    pub chars: usize,
    /// Time inside the engine, in seconds.
    pub synthesis_seconds: f64,
    /// Length of the speech it gave, in seconds.
    pub audio_seconds: f64,
}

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
    pub speech: Speech,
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

/// What the timed engine and the output saw of the current answer.
#[derive(Debug, Default)]
struct Log {
    syntheses: Vec<SentenceTiming>,
    failure: Option<TtsError>,
    /// When each sentence's first sample went to the output, and when its
    /// last did.
    plays: Vec<(Instant, Instant)>,
    heard: Vec<Speech>,
}

type SharedLog = Arc<Mutex<Log>>;

/// The engine under test, timed.
struct Timed {
    inner: Box<dyn TtsEngine>,
    log: SharedLog,
}

impl TtsEngine for Timed {
    fn synthesize(&mut self, text: &str, lang: Lang) -> Result<Speech, TtsError> {
        let started = Instant::now();
        let speech = self.inner.synthesize(text, lang);
        let synthesis_seconds = started.elapsed().as_secs_f64();
        let mut log = self.log.lock();
        match &speech {
            Ok(speech) => log.syntheses.push(SentenceTiming {
                chars: text.chars().count(),
                synthesis_seconds,
                audio_seconds: seconds_of(speech),
            }),
            Err(error) => {
                log.failure.get_or_insert_with(|| error.clone());
            }
        }
        speech
    }
}

/// A loudspeaker without a device: takes as long as the speech lasts.
struct RealTime {
    log: SharedLog,
}

impl AudioOutput for RealTime {
    fn play(&mut self, speech: &Speech, stop: &CancellationToken) -> Result<(), OutputError> {
        let started = Instant::now();
        let deadline = started + Duration::from_secs_f64(seconds_of(speech));
        // Checks `stop` every 10 ms of audio, as the port asks.
        loop {
            let now = Instant::now();
            if now >= deadline || stop.is_cancelled() {
                break;
            }
            std::thread::sleep((deadline - now).min(Duration::from_millis(10)));
        }
        let ended = Instant::now();
        let mut log = self.log.lock();
        log.plays.push((started, ended));
        log.heard.push(speech.clone());
        Ok(())
    }
}

/// Length of `speech`, in seconds.
#[allow(
    clippy::cast_precision_loss,
    reason = "sample counts stay far below 2^52"
)]
fn seconds_of(speech: &Speech) -> f64 {
    if speech.sample_rate == 0 {
        return 0.0;
    }
    speech.samples.len() as f64 / f64::from(speech.sample_rate)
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
/// after the other, each as its own turn, and measures it.
///
/// # Errors
///
/// A [`MeasureError`] when the queue fails, the engine fails on a sentence,
/// an answer is not heard to its end within `timeout`, or the sample rate
/// changes within an answer.
pub fn speak_all(
    engine: Box<dyn TtsEngine>,
    answers: &[Answer],
    settings: &SpeakerSettings,
    timeout: Duration,
) -> Result<Vec<Spoken>, MeasureError> {
    let log = SharedLog::default();
    let (ended, turn_ended) = mpsc::channel();
    let speaker = Speaker::start(
        Box::new(Timed {
            inner: engine,
            log: Arc::clone(&log),
        }),
        Box::new(RealTime {
            log: Arc::clone(&log),
        }),
        settings,
        move |event| {
            if let VoiceEvent::TtsEnded { turn_id } = event
                && ended.send(turn_id).is_err()
            {
                tracing::debug!("the bench stopped waiting for the end of a turn");
            }
        },
    )?;
    let mut spoken = Vec::with_capacity(answers.len());
    for (index, answer) in answers.iter().enumerate() {
        let turn_id = TurnId::new(format!("answer-{index}"));
        let started = Instant::now();
        for sentence in &answer.sentences {
            speaker.speak(sentence.clone(), turn_id.clone(), answer.lang)?;
        }
        speaker.end_turn(turn_id.clone())?;
        wait_for_end(&turn_ended, &turn_id, timeout).map_err(|()| MeasureError::Timeout {
            answer: index,
            timeout,
        })?;
        // The turn has ended: both threads of the queue are idle.
        let answer_log = std::mem::take(&mut *log.lock());
        spoken.push(measure(index, answer, started, answer_log)?);
    }
    Ok(spoken)
}

/// Waits for `tts.ended` of `turn_id`; `Err` when it does not come within
/// `timeout`.
fn wait_for_end(
    turn_ended: &mpsc::Receiver<TurnId>,
    turn_id: &TurnId,
    timeout: Duration,
) -> Result<(), ()> {
    let deadline = Instant::now() + timeout;
    loop {
        let left = deadline.saturating_duration_since(Instant::now());
        match turn_ended.recv_timeout(left) {
            Ok(ended) if &ended == turn_id => return Ok(()),
            // An earlier turn's end, already waited for: cannot happen, as
            // each answer is waited for, but it is no reason to fail.
            Ok(_) => {}
            Err(_) => return Err(()),
        }
    }
}

fn measure(
    index: usize,
    answer: &Answer,
    started: Instant,
    log: Log,
) -> Result<Spoken, MeasureError> {
    if let Some(error) = log.failure {
        return Err(MeasureError::Synthesis {
            answer: index,
            error,
        });
    }
    let first_sound_seconds = log
        .plays
        .first()
        .map_or(0.0, |(first, _)| (*first - started).as_secs_f64());
    let gaps_seconds = log
        .plays
        .windows(2)
        .map(|pair| pair[1].0.saturating_duration_since(pair[0].1).as_secs_f64())
        .collect();
    let mut heard = log.heard.into_iter();
    let mut speech = heard.next().unwrap_or(Speech {
        samples: Vec::new(),
        sample_rate: 0,
    });
    for next in heard {
        if next.sample_rate != speech.sample_rate {
            return Err(MeasureError::SampleRate {
                answer: index,
                first: speech.sample_rate,
                other: next.sample_rate,
            });
        }
        speech.samples.extend_from_slice(&next.samples);
    }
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
    /// the known cost, plus what a loaded test machine adds.
    fn assert_near(value: f64, low: f64, what: &str) {
        let slack = 0.15;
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
        let spoken = speak_all(Box::new(voice), &answers, &settings(0), PATIENCE).unwrap();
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
        assert_eq!(spoken[0].speech.samples.len(), 3 * 12_000);
        assert_eq!(spoken[0].speech.sample_rate, 24_000);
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

        let alone = speak_all(voice(), &answers, &settings(0), PATIENCE).unwrap();
        let alone = &alone[0].result;
        assert_near(alone.first_sound_seconds, 0.020, "first sound, alone");
        assert_eq!(alone.gaps_seconds.len(), 1);
        assert_near(alone.gaps_seconds[0], 0.260, "gap after « Oui. »");

        // Joined: one synthesis of 65 characters (325 ms), no gap.
        let joined = speak_all(voice(), &answers, &settings(20), PATIENCE).unwrap();
        let joined = &joined[0].result;
        assert_eq!(joined.syntheses.len(), 1);
        assert_eq!(joined.syntheses[0].chars, 65);
        assert_near(joined.first_sound_seconds, 0.325, "first sound, joined");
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
        let spoken = speak_all(Box::new(voice), &answers, &settings(0), PATIENCE).unwrap();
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
        assert_near(took.as_secs_f64(), 0.060, "two warm-up sentences");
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
        let error = speak_all(Box::new(voice), &answers, &settings(0), PATIENCE).unwrap_err();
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
}
