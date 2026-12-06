//! A streaming transducer (Nemotron 3.5 ASR Streaming, Zipformer) run by
//! sherpa-onnx's online recognizer. Ported from Kobi's `kobi-stt` (same
//! author), to one microphone stream.

use std::collections::VecDeque;
use std::fmt;
use std::path::{Path, PathBuf};
use std::time::Duration;

use jarvis_protocol::Lang;
use sherpa_onnx::{OnlineRecognizer, OnlineRecognizerConfig, OnlineStream};

use super::{SttEngine, SttError, Transcript};
use crate::vad::{SAMPLE_RATE, samples_in};

/// Longest audio given again after an end of utterance: what the tail keeps.
const REPLAY_MAX: Duration = Duration::from_secs(5);

/// Audio given to the stream at once: 20 ms, much less than a chunk of the
/// model, so that at most one chunk is decoded between two checks of the
/// end of utterance, and the tail ends where the end was found.
const FEED_SAMPLES: usize = SAMPLE_RATE as usize / 50;

/// The four files of a transducer exported for sherpa-onnx.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct TransducerFiles {
    /// The encoder, `encoder*.onnx`.
    pub encoder: PathBuf,
    /// The decoder (prediction network), `decoder*.onnx`.
    pub decoder: PathBuf,
    /// The joiner, `joiner*.onnx`.
    pub joiner: PathBuf,
    /// The token table, `tokens.txt`.
    pub tokens: PathBuf,
}

impl TransducerFiles {
    /// Finds the files in a model folder as sherpa-onnx's packages lay them
    /// out: `<part>*.onnx` for each part, the int8 one when the folder has
    /// both precisions, and `tokens.txt`.
    ///
    /// # Errors
    ///
    /// [`SttError::ModelNotFound`] when a part is missing or the folder
    /// cannot be read, [`SttError::PathNotUtf8`] when a file name in it is
    /// not UTF-8, [`SttError::InvalidSettings`] when a part matches several
    /// files of the same precision.
    #[allow(
        clippy::map_err_ignore,
        reason = "reworked by #76 (stt/model.rs), asked to keep the cause of an unreadable folder"
    )]
    pub fn in_dir(dir: &Path) -> Result<Self, SttError> {
        let names: Vec<String> = std::fs::read_dir(dir)
            .map_err(|_| SttError::ModelNotFound {
                path: dir.to_owned(),
            })?
            .map(|entry| {
                let entry = entry.map_err(|_| SttError::ModelNotFound {
                    path: dir.to_owned(),
                })?;
                entry
                    .file_name()
                    .into_string()
                    .map_err(|_| SttError::PathNotUtf8 { path: entry.path() })
            })
            .collect::<Result<_, _>>()?;
        let tokens = dir.join("tokens.txt");
        if !tokens.is_file() {
            return Err(SttError::ModelNotFound { path: tokens });
        }
        Ok(Self {
            encoder: dir.join(pick(&names, "encoder", dir)?),
            decoder: dir.join(pick(&names, "decoder", dir)?),
            joiner: dir.join(pick(&names, "joiner", dir)?),
            tokens,
        })
    }
}

/// The one `<part>*.onnx` file, int8 first.
fn pick<'a>(names: &'a [String], part: &str, dir: &Path) -> Result<&'a str, SttError> {
    let found: Vec<&str> = names
        .iter()
        .map(String::as_str)
        .filter(|name| {
            name.starts_with(part)
                && Path::new(name)
                    .extension()
                    .is_some_and(|ext| ext.eq_ignore_ascii_case("onnx"))
        })
        .collect();
    let int8: Vec<&str> = found
        .iter()
        .copied()
        .filter(|name| name.contains(".int8."))
        .collect();
    let candidates = if int8.is_empty() { found } else { int8 };
    match candidates.as_slice() {
        [one] => Ok(one),
        [] => Err(SttError::ModelNotFound {
            path: dir.join(format!("{part}*.onnx")),
        }),
        _ => Err(SttError::InvalidSettings {
            reason: "the model folder holds several files for one part of the model",
        }),
    }
}

/// Settings of a [`StreamingTransducer`].
///
/// No default on purpose: the bench (JAR-85) chooses the values.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct TransducerSettings {
    /// Threads of ONNX Runtime for this model.
    pub threads: u16,
    /// Silence after recognized speech that ends the utterance (sherpa-onnx's
    /// rule 2).
    pub end_silence: Duration,
    /// Longest utterance: longer speech is cut (rule 3).
    pub max_utterance: Duration,
    /// Trailing silence that ends an utterance in which nothing was
    /// recognized (rule 1). Kobi used 2.4 s; each end found this way can
    /// replay `replay_without_text`.
    pub silence_without_text: Duration,
    /// Language to transcribe, for a model that takes one (Nemotron); `None`
    /// lets the model detect it.
    pub lang: Option<Lang>,
    /// Audio given again after an end of utterance that gave text. The
    /// reset keeps the audio not decoded yet but starts the encoder afresh
    /// (sherpa-onnx's `OnlineStream::Reset`, 2.0.3), so the next sentence
    /// begins without left context; the replay, appended after the audio
    /// still waiting, gives it back, at the price of decoding up to one
    /// chunk twice. Kobi used 1 s (KOB-342); without it the bench lost words
    /// at sentence starts (JAR-85). At most 5 s.
    pub replay_after_text: Duration,
    /// Audio given again after an end of utterance without text (rule 1),
    /// which can fire just as the next sentence starts; Kobi used 2.5 s, the
    /// bench proposes 1 s (JAR-85). Each replay is decoded again. At most
    /// 5 s.
    pub replay_without_text: Duration,
}

impl TransducerSettings {
    fn check(&self) -> Result<(), SttError> {
        let reason = if self.threads == 0 {
            "threads must be at least 1"
        } else if self.end_silence.is_zero() || self.silence_without_text.is_zero() {
            "end_silence and silence_without_text must be longer than zero"
        } else if self.max_utterance <= self.end_silence {
            "max_utterance must be longer than end_silence"
        } else if self.replay_after_text > REPLAY_MAX || self.replay_without_text > REPLAY_MAX {
            "a replay must last 5 s at most"
        } else {
            return Ok(());
        };
        Err(SttError::InvalidSettings { reason })
    }

    /// The stream option `language` of sherpa-onnx's Nemotron: `auto`,
    /// `fr` or `en`.
    #[must_use]
    pub const fn language_option(&self) -> &'static str {
        match self.lang {
            None => "auto",
            Some(Lang::Fr) => "fr",
            Some(Lang::En) => "en",
        }
    }
}

/// A streaming transducer: partial transcripts as the audio comes, a final
/// one at each end of utterance found by the model's endpoint rules.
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
        self.stream = new_stream(&self.recognizer, &self.settings);
        self.last_partial.clear();
        self.tail.clear();
        self.since_reset = 0;
        self.replayed = 0;
        Ok(out)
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

    #[test]
    fn files_are_found_int8_first() {
        let dir = tempfile::tempdir().unwrap();
        for name in [
            "encoder-epoch-29.onnx",
            "encoder-epoch-29.int8.onnx",
            "decoder.int8.onnx",
            "joiner.onnx",
            "tokens.txt",
            "README.md",
        ] {
            std::fs::write(dir.path().join(name), b"").unwrap();
        }
        let files = TransducerFiles::in_dir(dir.path()).unwrap();
        assert_eq!(files.encoder, dir.path().join("encoder-epoch-29.int8.onnx"));
        assert_eq!(files.decoder, dir.path().join("decoder.int8.onnx"));
        assert_eq!(files.joiner, dir.path().join("joiner.onnx"));

        std::fs::write(dir.path().join("joiner-2.onnx"), b"").unwrap();
        let error = TransducerFiles::in_dir(dir.path()).unwrap_err();
        assert!(matches!(error, SttError::InvalidSettings { .. }), "{error}");
        std::fs::remove_file(dir.path().join("tokens.txt")).unwrap();
        let error = TransducerFiles::in_dir(dir.path()).unwrap_err();
        assert_eq!(
            error,
            SttError::ModelNotFound {
                path: dir.path().join("tokens.txt")
            }
        );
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
