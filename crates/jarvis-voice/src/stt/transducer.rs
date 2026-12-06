//! A streaming transducer (Nemotron 3.5 ASR Streaming, Zipformer) run by
//! sherpa-onnx's online recognizer. Ported from Kobi's `kobi-stt` (same
//! author), to one microphone stream.

use std::collections::VecDeque;
use std::fmt;
use std::path::Path;
use std::time::Duration;

use jarvis_protocol::Lang;
use sherpa_onnx::{OnlineRecognizer, OnlineRecognizerConfig, OnlineStream};

use super::model::{REPLAY_MAX, STT_MODEL_ID, TransducerFiles, TransducerSettings};
use super::ports::{SttEngine, SttError, Transcript};
use crate::priority::{ThreadPriority, raise_voice_thread};
use crate::vad::{SAMPLE_RATE, samples_in};

/// Audio given to the stream at once: 20 ms, much less than a chunk of the
/// model, so that at most one chunk is decoded between two checks of the
/// end of utterance, and the tail ends where the end was found.
const FEED_SAMPLES: usize = SAMPLE_RATE as usize / 50;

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
    /// The last samples received, to replay after an end of utterance.
    tail: VecDeque<f32>,
    /// Samples received since the last reset, replay excluded: only these
    /// may be replayed.
    since_reset: usize,
    /// Samples replayed into the stream since the last reset: the stream
    /// counts them in the utterance's length.
    replayed: usize,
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
    /// load of other builds (JAR-96).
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
    /// sentence, for 3.3 s of processor time at each load (JAR-96).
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
        let recognizer = OnlineRecognizer::create(&config).ok_or_else(|| SttError::Refused {
            path: files.encoder.parent().unwrap_or(&files.encoder).to_owned(),
        })?;
        let stream = new_stream(&recognizer, settings);
        Ok(Self {
            recognizer,
            stream,
            settings: settings.clone(),
            last_partial: String::new(),
            tail: VecDeque::with_capacity(sample_count(REPLAY_MAX)),
            since_reset: 0,
            replayed: 0,
        })
    }

    /// Decodes every chunk ready; returns whether there was one.
    fn decode_ready(&self) -> bool {
        let mut decoded = false;
        while self.recognizer.is_ready(&self.stream) {
            self.recognizer.decode(&self.stream);
            decoded = true;
        }
        decoded
    }

    /// The current text and the language tag the model wrote, if any.
    fn result(&self) -> (String, Option<Lang>) {
        self.recognizer
            .get_result(&self.stream)
            .map_or_else(|| (String::new(), None), |r| clean_text(&r.text))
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
            let had_text = !text.is_empty();
            if had_text {
                out.push(Transcript {
                    text,
                    is_final: true,
                    lang,
                });
            }
            self.recognizer.reset(&self.stream);
            let n = replay_len(
                had_text,
                self.since_reset + self.replayed,
                self.since_reset.min(self.tail.len()),
                &self.settings,
            );
            self.since_reset = 0;
            self.replayed = n;
            self.last_partial.clear();
            if n > 0 {
                let tail = self.tail.make_contiguous();
                self.stream
                    .accept_waveform(SAMPLE_RATE.cast_signed(), &tail[tail.len() - n..]);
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

/// Samples to give again to the fresh stream after an end of utterance:
/// the replay of `settings` for an utterance with or without text, at most
/// the `available` samples received since the last reset, and none after a
/// cut by length (rule 3, continuous speech), which would give words again.
/// `in_stream` counts what the stream held, replay included, as rule 3 does.
fn replay_len(
    had_text: bool,
    in_stream: usize,
    available: usize,
    settings: &TransducerSettings,
) -> usize {
    if in_stream >= sample_count(settings.max_utterance) {
        return 0;
    }
    sample_count(if had_text {
        settings.replay_after_text
    } else {
        settings.replay_without_text
    })
    .min(available)
}

/// Samples in `duration` at 16 kHz.
fn sample_count(duration: Duration) -> usize {
    samples_in(duration, SAMPLE_RATE).unwrap_or(usize::MAX)
}

fn new_stream(recognizer: &OnlineRecognizer, settings: &TransducerSettings) -> OnlineStream {
    let stream = recognizer.create_stream();
    stream.set_option("language", settings.language_option());
    stream
}

impl SttEngine for StreamingTransducer {
    fn accept(&mut self, samples: &[f32]) -> Result<Vec<Transcript>, SttError> {
        // A long block holds several chunks: an end of utterance found after
        // all of them would merge two sentences, and the tail replayed would
        // come from after the end.
        let mut out = Vec::new();
        let capacity = sample_count(REPLAY_MAX);
        for piece in samples.chunks(FEED_SAMPLES) {
            self.stream
                .accept_waveform(SAMPLE_RATE.cast_signed(), piece);
            self.since_reset += piece.len();
            let overflow = (self.tail.len() + piece.len()).saturating_sub(capacity);
            self.tail.drain(..overflow);
            self.tail.extend(piece);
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

    fn reset(&mut self) {
        // A new stream, not `OnlineRecognizer::reset`: that one keeps the
        // audio not decoded yet (sherpa-onnx 2.0.3), which belongs to the
        // utterance dropped.
        self.stream = new_stream(&self.recognizer, &self.settings);
        self.last_partial.clear();
        self.tail.clear();
        self.since_reset = 0;
        self.replayed = 0;
    }
}

/// Removes the model's tags (`<fr-FR>`, `<unk>`) and extra spaces, and
/// returns the language of the last language tag, French or English.
/// Nemotron can write such a tag; its sherpa-onnx 2.0.3 export measured by
/// the bench wrote none (JAR-85).
fn clean_text(raw: &str) -> (String, Option<Lang>) {
    let mut text = String::with_capacity(raw.len());
    let mut lang = None;
    let mut rest = raw;
    while let Some(open) = rest.find('<') {
        text.push_str(&rest[..open]);
        let after = &rest[open + 1..];
        let tag_len = after
            .find(|c: char| !(c.is_ascii_alphanumeric() || c == '-' || c == '_'))
            .unwrap_or(after.len());
        match after[tag_len..].chars().next() {
            // `<fr-FR>`, `<unk>`: a tag of the model.
            Some('>') if tag_len > 0 => {
                match after[..tag_len].split(['-', '_']).next() {
                    Some("fr") => lang = Some(Lang::Fr),
                    Some("en") => lang = Some(Lang::En),
                    _ => {}
                }
                rest = &after[tag_len + 1..];
            }
            // The start of a tag cut at the end of a partial text.
            None => {
                rest = "";
                break;
            }
            // Text, such as « 3 < 5 ».
            _ => {
                text.push('<');
                rest = after;
            }
        }
    }
    text.push_str(rest);
    (text.split_whitespace().collect::<Vec<_>>().join(" "), lang)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::priority::{Priority, PriorityError, Raised};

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
    fn the_replay_is_bounded_by_what_was_received_and_skipped_after_a_cut_by_length() {
        let s = settings();
        let second = SAMPLE_RATE as usize;
        assert_eq!(replay_len(true, 3 * second, 3 * second, &s), second);
        assert_eq!(replay_len(false, 3 * second, 3 * second, &s), second / 2);
        // A short utterance replays only what it received.
        assert_eq!(replay_len(true, second / 4, second / 4, &s), second / 4);
        // Rule 3 counts the replay given to the stream: 3 s replayed plus
        // 17 s received reach the 20 s limit, and nothing is replayed.
        let replay = TransducerSettings {
            replay_after_text: Duration::from_secs(3),
            ..s
        };
        assert_eq!(replay_len(true, 20 * second, 17 * second, &replay), 0);
        assert_eq!(
            replay_len(true, 19 * second, 17 * second, &replay),
            3 * second
        );
    }

    #[test]
    fn tags_are_removed_and_give_the_language() {
        assert_eq!(
            clean_text("<fr-FR> Mets un  minuteur."),
            ("Mets un minuteur.".to_owned(), Some(Lang::Fr))
        );
        assert_eq!(
            clean_text(" What time is it?<en-US>"),
            ("What time is it?".to_owned(), Some(Lang::En))
        );
        assert_eq!(
            clean_text("<de-DE> Guten Tag"),
            ("Guten Tag".to_owned(), None)
        );
        assert_eq!(clean_text("plain text"), ("plain text".to_owned(), None));
        // An unclosed tag is not text.
        assert_eq!(clean_text("oui <fr"), ("oui".to_owned(), None));
        // A tag that is not a language keeps the last language; a lone `<`
        // is text.
        assert_eq!(
            clean_text("<fr-FR> trois <unk> heures"),
            ("trois heures".to_owned(), Some(Lang::Fr))
        );
        assert_eq!(clean_text("3 < 5 > 2"), ("3 < 5 > 2".to_owned(), None));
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

    /// Counts the threads it raised.
    #[derive(Debug, Default)]
    struct CountingPriority(std::sync::atomic::AtomicUsize);

    impl ThreadPriority for CountingPriority {
        fn raise_current(&self) -> Result<Raised, PriorityError> {
            self.0.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            Ok(Raised {
                before: Priority::Nice(0),
                after: Priority::Nice(-10),
            })
        }

        fn current(&self) -> Result<Priority, PriorityError> {
            Ok(Priority::Nice(0))
        }
    }

    #[test]
    fn load_raises_the_thread_once_the_files_are_found_before_the_model_loads() {
        let models = tempfile::tempdir().unwrap();
        let priority = CountingPriority::default();
        let raised = || priority.0.load(std::sync::atomic::Ordering::SeqCst);
        let error = StreamingTransducer::load(models.path(), &priority).unwrap_err();
        assert_eq!(
            error,
            SttError::ModelNotFound {
                path: models.path().join(STT_MODEL_ID)
            }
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
