//! A streaming transducer (Nemotron 3.5 ASR Streaming, Zipformer) run by
//! sherpa-onnx's online recognizer, on one microphone stream.
//!
//! Only this module calls sherpa-onnx; its children compute without it
//! (docs/rules/code.md, « Split by dependency too »): `replay` keeps the audio to
//! give again after an end of utterance, `text` cleans a hypothesis, and
//! `fake` holds the tests' fakes.

#[cfg(test)]
mod fake;
mod replay;
mod text;

use std::fmt;
use std::path::Path;
use std::time::Duration;

use jarvis_protocol::Lang;
use sherpa_onnx::{OnlineRecognizer, OnlineRecognizerConfig, OnlineStream};

use self::replay::{Replay, Utterance};
use self::text::clean_text;
use super::model::{BLANK_PENALTY, STT_MODEL_ID, TransducerFiles, TransducerSettings};
use super::ports::{ShortStep, SttEngine, SttError, Transcript};
use crate::priority::{ThreadPriority, raise_voice_thread};
use crate::vad::{SAMPLE_RATE, samples_in};

/// Audio given to the stream at once: 20 ms, much less than a chunk of the
/// model, so that at most one chunk is decoded between two checks of the
/// end of utterance, and the tail ends where the end was found.
const FEED_SAMPLES: usize = SAMPLE_RATE as usize / 50;

/// Silence around a short take transcribed on its own: before it, between
/// its copies, and after them, so the model's last chunk closes on silence.
const SHORT_LEAD: Duration = Duration::from_millis(300);
const SHORT_GAP: Duration = Duration::from_millis(200);
const SHORT_TAIL: Duration = Duration::from_millis(1_500);

/// How many copies of a short take the model hears, one try each until a
/// word comes out: a word said twice is heard where a single one gives
/// nothing.
const SHORT_COPIES: [usize; 2] = [2, 3];

/// A streaming transducer: partial transcripts as the audio comes, a final
/// one at each end of utterance found by the model's endpoint rules.
///
/// sherpa-onnx's online recognizer cannot move between threads: create the
/// transducer on the thread that will feed it. ONNX Runtime starts its own
/// threads when the model loads, and on Linux they inherit the loading
/// thread's priority, so raise that thread first.
pub struct StreamingTransducer {
    recognizer: OnlineRecognizer,
    stream: OnlineStream,
    settings: TransducerSettings,
    /// The last partial text given, to give only changes.
    last_partial: String,
    /// The audio to give again after an end of utterance.
    replay: Replay,
    /// The short take being transcribed on its own, if any.
    short: Option<ShortTranscription>,
}

/// A short take transcribed on its own, a chunk per
/// [`step_short`](SttEngine::step_short).
struct ShortTranscription {
    /// The take, for the next try.
    take: Vec<f32>,
    /// The settings in the user's language.
    settings: TransducerSettings,
    /// Which try of [`SHORT_COPIES`] the stream holds.
    attempt: usize,
    /// The current try's stream, all its audio given.
    stream: OnlineStream,
}

impl fmt::Debug for StreamingTransducer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("StreamingTransducer")
            .field("settings", &self.settings)
            .finish_non_exhaustive()
    }
}

/// sherpa-onnx path argument.
fn utf8(path: &Path) -> Result<String, SttError> {
    if !path.is_file() {
        return Err(SttError::ModelNotFound {
            path: path.to_owned(),
        });
    }
    path.to_str()
        .map(str::to_owned)
        .ok_or_else(|| SttError::PathNotUtf8 {
            path: path.to_owned(),
        })
}

impl StreamingTransducer {
    /// Loads Jarvis's model, [`STT_MODEL_ID`] in `models_dir`, with the
    /// settings of the bench ([`TransducerSettings::NEMOTRON`]). Blocks
    /// while the model loads: 17.5 s on the reference machine under the
    /// load of other builds.
    ///
    /// Call it on the listening thread, which reads the microphone
    /// ([`AudioCapture::read`](crate::AudioCapture::read) resamples there),
    /// detects speech and feeds this engine: it first raises that thread
    /// above other programs with `priority` ([ADR-0034], [ADR-0035]), so
    /// the threads ONNX Runtime starts while the model loads inherit it on
    /// Linux. Without the priority the recognizer fell behind under load
    /// (RTF 1.59). A refusal is logged, never fatal. The microphone's
    /// callback thread belongs to cpal and stays as it is: it only copies
    /// samples into a ring, and cpal's `realtime` feature would put it in
    /// a real-time class, which ADR-0034 rules out.
    ///
    /// The raise lasts as long as the thread, even when the model then
    /// fails to load: call it on a thread of its own, never on a pool
    /// thread such as tokio's `spawn_blocking`, which would go on running
    /// other work above other programs.
    ///
    /// No warm-up follows: 3 s of silence decoded after loading gained 0.06
    /// to 0.1 s on the first partial text at rest, and nothing on the
    /// sentence, for 3.3 s of processor time at each load.
    ///
    /// # Errors
    ///
    /// As [`TransducerFiles::in_dir`] and [`StreamingTransducer::open`].
    ///
    /// [ADR-0034]: https://github.com/Siin0pe/jarvis-assistant/blob/main/docs/decisions/ADR-0034-voice-models.md
    /// [ADR-0035]: https://github.com/Siin0pe/jarvis-assistant/blob/main/docs/decisions/ADR-0035-speech-engine-voices-and-priority.md
    pub fn load(models_dir: &Path, priority: &dyn ThreadPriority) -> Result<Self, SttError> {
        let files = TransducerFiles::in_dir(&models_dir.join(STT_MODEL_ID))?;
        raise_voice_thread(priority);
        Self::open(&files, &TransducerSettings::NEMOTRON)
    }

    /// Loads a transducer.
    ///
    /// # Errors
    ///
    /// [`SttError::InvalidSettings`] when a setting is out of its range,
    /// [`SttError::ModelNotFound`] when a file is missing,
    /// [`SttError::PathNotUtf8`] when a path is not UTF-8, and
    /// [`SttError::Refused`] when sherpa-onnx refuses the model.
    pub fn open(files: &TransducerFiles, settings: &TransducerSettings) -> Result<Self, SttError> {
        let config = recognizer_config(files, settings)?;
        let recognizer = OnlineRecognizer::create(&config).ok_or_else(|| SttError::Refused {
            path: files.encoder.parent().unwrap_or(&files.encoder).to_owned(),
        })?;
        let stream = new_stream(&recognizer, settings);
        Ok(Self {
            recognizer,
            stream,
            settings: settings.clone(),
            last_partial: String::new(),
            replay: Replay::new(),
            short: None,
        })
    }

    /// Decodes every chunk ready; returns whether there was one.
    fn decode_ready(&self) -> bool {
        decode_ready(&self.recognizer, &self.stream)
    }

    /// The current text and the language tag the model wrote, if any.
    fn result(&self) -> (String, Option<Lang>) {
        result(&self.recognizer, &self.stream)
    }

    /// Decodes what is ready and returns the transcripts it gives.
    fn drain(&mut self) -> Vec<Transcript> {
        // The text and the endpoint change only when a chunk is decoded:
        // reading the result after every 20 ms frame (a JSON string through
        // the C API) cost more than the model on this processor.
        if !self.decode_ready() {
            return Vec::new();
        }
        let (text, lang) = self.result();
        let mut out = Vec::new();
        if self.recognizer.is_endpoint(&self.stream) {
            let utterance = if text.is_empty() {
                Utterance::Empty
            } else {
                out.push(Transcript {
                    text,
                    is_final: true,
                    lang,
                });
                Utterance::WithText
            };
            self.recognizer.reset(&self.stream);
            self.last_partial.clear();
            let again = self.replay.after_end(utterance, &self.settings);
            if !again.is_empty() {
                self.stream
                    .accept_waveform(SAMPLE_RATE.cast_signed(), again);
                self.decode_ready();
            }
        } else if text != self.last_partial {
            self.last_partial.clone_from(&text);
            if !text.is_empty() {
                out.push(Transcript {
                    text,
                    is_final: false,
                    lang,
                });
            }
        }
        out
    }
}

/// Decodes what is ready in `stream`; whether anything was.
fn decode_ready(recognizer: &OnlineRecognizer, stream: &OnlineStream) -> bool {
    let mut decoded = false;
    while recognizer.is_ready(stream) {
        recognizer.decode(stream);
        decoded = true;
    }
    decoded
}

/// The current text of `stream` and the language tag the model wrote, if
/// any.
fn result(recognizer: &OnlineRecognizer, stream: &OnlineStream) -> (String, Option<Lang>) {
    recognizer
        .get_result(stream)
        .map_or_else(|| (String::new(), None), |r| clean_text(&r.text))
}

fn new_stream(recognizer: &OnlineRecognizer, settings: &TransducerSettings) -> OnlineStream {
    let stream = recognizer.create_stream();
    stream.set_option("language", settings.language_option());
    stream
}

/// A stream of its own for a short take, so the one under way keeps its
/// audio: in the user's language, `copies` copies of the take between
/// silences, all its audio given.
fn short_stream(
    recognizer: &OnlineRecognizer,
    settings: &TransducerSettings,
    take: &[f32],
    copies: usize,
) -> OnlineStream {
    // One silence, the longest; the shorter ones are its start.
    let zeros = vec![0.0; samples_in(SHORT_TAIL, SAMPLE_RATE).unwrap_or(0)];
    let silence = |duration| &zeros[..samples_in(duration, SAMPLE_RATE).unwrap_or(0)];
    let rate = SAMPLE_RATE.cast_signed();
    let stream = new_stream(recognizer, settings);
    stream.accept_waveform(rate, silence(SHORT_LEAD));
    for _ in 0..copies {
        stream.accept_waveform(rate, take);
        stream.accept_waveform(rate, silence(SHORT_GAP));
    }
    stream.accept_waveform(rate, silence(SHORT_TAIL));
    stream.input_finished();
    stream
}

impl SttEngine for StreamingTransducer {
    fn accept(&mut self, samples: &[f32]) -> Result<Vec<Transcript>, SttError> {
        // A long block holds several chunks: an end of utterance found after
        // all of them would merge two sentences, and the tail replayed would
        // come from after the end.
        let mut out = Vec::new();
        for piece in samples.chunks(FEED_SAMPLES) {
            self.stream
                .accept_waveform(SAMPLE_RATE.cast_signed(), piece);
            self.replay.push(piece);
            out.extend(self.drain());
        }
        Ok(out)
    }

    fn finish(&mut self) -> Result<Vec<Transcript>, SttError> {
        self.stream.input_finished();
        self.decode_ready();
        let (text, lang) = self.result();
        let out = if text.is_empty() {
            Vec::new()
        } else {
            vec![Transcript {
                text,
                is_final: true,
                lang,
            }]
        };
        self.reset();
        Ok(out)
    }

    fn set_language(&mut self, lang: Lang) {
        self.settings.lang = Some(lang);
        self.stream
            .set_option("language", self.settings.language_option());
    }

    fn start_short(&mut self, take: &[f32], lang: Lang) {
        let settings = TransducerSettings {
            lang: Some(lang),
            ..self.settings.clone()
        };
        let stream = short_stream(&self.recognizer, &settings, take, SHORT_COPIES[0]);
        self.short = Some(ShortTranscription {
            take: take.to_vec(),
            settings,
            attempt: 0,
            stream,
        });
    }

    fn step_short(&mut self) -> Result<ShortStep, SttError> {
        let Some(short) = &mut self.short else {
            return Ok(ShortStep::Done(None));
        };
        // One chunk at most: the listening thread decodes one of the
        // stream's at the same pace. The text is read in the step
        // that decodes the last one.
        if self.recognizer.is_ready(&short.stream) {
            self.recognizer.decode(&short.stream);
            if self.recognizer.is_ready(&short.stream) {
                return Ok(ShortStep::Pending);
            }
        }
        let (text, lang) = result(&self.recognizer, &short.stream);
        if !text.is_empty() {
            self.short = None;
            return Ok(ShortStep::Done(Some(Transcript {
                text,
                is_final: true,
                lang,
            })));
        }
        short.attempt += 1;
        let Some(&copies) = SHORT_COPIES.get(short.attempt) else {
            self.short = None;
            return Ok(ShortStep::Done(None));
        };
        short.stream = short_stream(&self.recognizer, &short.settings, &short.take, copies);
        // The next try's first chunk, in this step.
        if self.recognizer.is_ready(&short.stream) {
            self.recognizer.decode(&short.stream);
        }
        Ok(ShortStep::Pending)
    }

    fn cancel_short(&mut self) {
        self.short = None;
    }

    fn reset(&mut self) {
        // A new stream, not `OnlineRecognizer::reset`: that one keeps the
        // audio not decoded yet (sherpa-onnx 2.0.3), which belongs to the
        // utterance dropped.
        self.stream = new_stream(&self.recognizer, &self.settings);
        self.last_partial.clear();
        self.replay.clear();
        self.short = None;
    }
}

/// sherpa-onnx's settings for `files` with `settings`, checked first.
fn recognizer_config(
    files: &TransducerFiles,
    settings: &TransducerSettings,
) -> Result<OnlineRecognizerConfig, SttError> {
    settings.check()?;
    let mut config = OnlineRecognizerConfig::default();
    config.model_config.transducer.encoder = Some(utf8(&files.encoder)?);
    config.model_config.transducer.decoder = Some(utf8(&files.decoder)?);
    config.model_config.transducer.joiner = Some(utf8(&files.joiner)?);
    config.model_config.tokens = Some(utf8(&files.tokens)?);
    config.model_config.num_threads = i32::from(settings.threads);
    config.model_config.provider = Some("cpu".to_owned());
    config.decoding_method = Some("greedy_search".to_owned());
    config.enable_endpoint = true;
    config.rule1_min_trailing_silence = settings.silence_without_text.as_secs_f32();
    config.rule2_min_trailing_silence = settings.end_silence.as_secs_f32();
    config.rule3_min_utterance_length = settings.max_utterance.as_secs_f32();
    // Without it Nemotron almost never writes « Jarvis », a name outside
    // its vocabulary: subtracted from the blank's logit before each greedy
    // choice of the NeMo transducer decoder (sherpa-onnx 2.0.3,
    // `online-transducer-greedy-search-nemo-decoder.cc`, passed by
    // `online-recognizer-transducer-nemo-impl.h`, ADR-0080).
    config.blank_penalty = BLANK_PENALTY;
    Ok(config)
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::fake::CountingPriority;
    use super::*;

    fn settings() -> TransducerSettings {
        TransducerSettings {
            threads: 2,
            end_silence: Duration::from_millis(800),
            max_utterance: Duration::from_secs(20),
            silence_without_text: Duration::from_millis(2_400),
            lang: None,
            replay_after_text: Duration::from_secs(1),
            replay_without_text: Duration::from_millis(500),
        }
    }

    #[test]
    fn nemotron_is_given_the_blank_penalty_that_lets_it_write_the_name() {
        let dir = tempfile::tempdir().unwrap();
        for name in ["encoder.onnx", "decoder.onnx", "joiner.onnx", "tokens.txt"] {
            std::fs::write(dir.path().join(name), b"").unwrap();
        }
        let files = TransducerFiles::in_dir(dir.path()).unwrap();
        let config = recognizer_config(&files, &TransducerSettings::NEMOTRON).unwrap();
        assert!(
            (config.blank_penalty - 2.0).abs() < f32::EPSILON,
            "{}",
            config.blank_penalty
        );
        assert_eq!(config.model_config.num_threads, 2);
    }

    #[test]
    fn settings_out_of_range_are_refused_before_the_model_is_read() {
        let files = TransducerFiles {
            encoder: "missing/encoder.onnx".into(),
            decoder: "missing/decoder.onnx".into(),
            joiner: "missing/joiner.onnx".into(),
            tokens: "missing/tokens.txt".into(),
        };
        let cases = [
            TransducerSettings {
                threads: 0,
                ..settings()
            },
            TransducerSettings {
                end_silence: Duration::ZERO,
                ..settings()
            },
            TransducerSettings {
                max_utterance: Duration::from_millis(800),
                ..settings()
            },
            TransducerSettings {
                replay_without_text: Duration::from_millis(5_001),
                ..settings()
            },
        ];
        for case in cases {
            let error = StreamingTransducer::open(&files, &case).unwrap_err();
            assert!(matches!(error, SttError::InvalidSettings { .. }), "{error}");
        }
        let error = StreamingTransducer::open(&files, &settings()).unwrap_err();
        assert!(matches!(error, SttError::ModelNotFound { .. }), "{error}");
    }

    #[test]
    fn load_raises_the_thread_once_the_files_are_found_before_the_model_loads() {
        let models = tempfile::tempdir().unwrap();
        let priority = CountingPriority::default();
        let raised = || priority.raised();
        let error = StreamingTransducer::load(models.path(), &priority).unwrap_err();
        assert!(
            matches!(&error, SttError::ModelNotFound { path } if *path == models.path().join(STT_MODEL_ID)),
            "{error}"
        );
        // No model, no raise: the thread stays as it was.
        assert_eq!(raised(), 0);
        // Files that sherpa-onnx refuses: raised before it read them, so
        // before ONNX Runtime would start its threads.
        let dir = models.path().join(STT_MODEL_ID);
        std::fs::create_dir(&dir).unwrap();
        for name in ["encoder.onnx", "decoder.onnx", "joiner.onnx", "tokens.txt"] {
            std::fs::write(dir.join(name), b"not a model").unwrap();
        }
        let error = StreamingTransducer::load(models.path(), &priority).unwrap_err();
        assert!(matches!(error, SttError::Refused { .. }), "{error}");
        assert_eq!(raised(), 1);
    }

    #[test]
    fn a_file_that_is_not_a_model_is_refused_not_a_crash() {
        let dir = tempfile::tempdir().unwrap();
        for name in ["encoder.onnx", "decoder.onnx", "joiner.onnx", "tokens.txt"] {
            std::fs::write(dir.path().join(name), b"not a model").unwrap();
        }
        let files = TransducerFiles::in_dir(dir.path()).unwrap();
        let error = StreamingTransducer::open(&files, &settings()).unwrap_err();
        assert!(matches!(error, SttError::Refused { .. }), "{error}");
    }
}
