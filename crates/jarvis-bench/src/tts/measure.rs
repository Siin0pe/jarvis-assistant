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
use std::time::Duration;

use jarvis_protocol::{Lang, TurnId, VoiceEvent};
use jarvis_voice::{Speaker, SpeakerError, SpeakerSettings, Speech, TtsEngine, TtsError};
use serde::{Deserialize, Serialize};

use super::answers::Answer;
pub use super::playback::SentenceTiming;
use super::playback::{Heard, Log, RealTime, SharedLog, Timed};
use jarvis_voice::clock::Clock;

/// How often a waiting measure checks for the end of an answer, on the
/// clock it was given (JAR-129).
const POLL: Duration = Duration::from_millis(10);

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
/// allocations that no later sentence pays. Returns the time it took, on
/// `clock`: the system's in the bench, a stepped one in a test (JAR-129).
///
/// # Errors
///
/// The engine's error, for a language it cannot speak.
pub fn warm_up(
    engine: &mut dyn TtsEngine,
    langs: &[Lang],
    clock: &dyn Clock,
) -> Result<Duration, TtsError> {
    let started = clock.now();
    for lang in langs {
        engine.synthesize(warm_up_text(*lang), *lang)?;
    }
    Ok(clock.now().saturating_sub(started))
}

/// Speaks each answer through a [`Speaker`] holding `engine`, one answer
/// after the other, each as its own turn, and measures it. The speech of
/// the first `keep_speech_of` answers is kept, to listen to; the others'
/// is not copied. Every wait and every measure is on `clock`: the system's
/// in the bench, a stepped one in a test (JAR-129).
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
    clock: &Arc<dyn Clock>,
) -> Result<Vec<Spoken>, MeasureError> {
    let log = SharedLog::default();
    // Unbounded: the queue's playback thread must never wait for the bench,
    // and it sends one message per failed or silent sentence and one per
    // turn's end.
    let (heard, news) = mpsc::channel();
    let ended = heard.clone();
    let speaker = Speaker::start(
        Box::new(Timed {
            inner: engine,
            log: Arc::clone(&log),
            heard,
            clock: Arc::clone(clock),
        }),
        Box::new(RealTime::with_clock(Arc::clone(&log), Arc::clone(clock))),
        settings,
        Arc::clone(clock),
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
        wait_for_end(&news, &turn_id, index, timeout, clock.as_ref())?;
        // The turn has ended: both threads of the queue are idle.
        let answer_log = std::mem::take(&mut *log.lock());
        spoken.push(measure(index, answer, started, answer_log)?);
    }
    Ok(spoken)
}

/// Waits for `tts.ended` of `turn_id`, the end of answer `answer`, on
/// `clock`: a stepped clock moves only when the test advances it, so the
/// wait checks the queue between two short sleeps (JAR-129).
fn wait_for_end(
    news: &mpsc::Receiver<Heard>,
    turn_id: &TurnId,
    answer: usize,
    timeout: Duration,
    clock: &dyn Clock,
) -> Result<(), MeasureError> {
    let deadline = clock.now().saturating_add(timeout);
    loop {
        match news.try_recv() {
            Ok(Heard::Ended(ended)) if &ended == turn_id => return Ok(()),
            // An earlier turn's end, already waited for: cannot happen, as
            // each answer is waited for, but it is no reason to fail; nor is
            // an empty queue, which the loop polls again.
            Ok(Heard::Ended(_)) | Err(mpsc::TryRecvError::Empty) => {}
            Ok(Heard::Failed(error)) => return Err(MeasureError::Synthesis { answer, error }),
            Ok(Heard::Silent) => return Err(MeasureError::Silent { answer }),
            // The queue's playback thread ended: no event will come.
            Err(mpsc::TryRecvError::Disconnected) => {
                return Err(MeasureError::Speaker(SpeakerError::Stopped));
            }
        }
        if clock.now() >= deadline {
            return Err(MeasureError::Timeout { answer, timeout });
        }
        clock.sleep(POLL);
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
        first.saturating_sub(started).as_secs_f64()
    });
    let gaps_seconds = log
        .plays
        .windows(2)
        .map(|pair| pair[1].0.saturating_sub(pair[0].1).as_secs_f64())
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
mod tests;
