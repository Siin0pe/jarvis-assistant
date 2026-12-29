//! The speech recognition model Jarvis runs: its id in `models.lock`, the
//! files sherpa-onnx loads, and the settings the transcription bench chose
//! for it ([stt-bench.md]).
//!
//! [stt-bench.md]: https://github.com/Siin0pe/jarvis-assistant/blob/main/docs/research/stt-bench.md

use std::path::{Path, PathBuf};
use std::time::Duration;

use jarvis_protocol::Lang;

use super::ports::SttError;

/// The model of `models.lock` Jarvis transcribes with: Nemotron 3.5 ASR
/// Streaming 0.6B, 1.12 s chunks, int8, the only model of the bench
/// accurate in French and English that keeps up with real time on the
/// reference machine. It lives in `<models>/<id>/`.
pub const STT_MODEL_ID: &str = "nemotron-3.5-asr-streaming-1120ms-int8";

/// Penalty subtracted from the blank's logit at each greedy choice of
/// Nemotron's decoder (sherpa-onnx's `blank_penalty`, 0 by default): a name
/// outside the model's vocabulary is then written instead of skipped
/// (ADR-0080, `docs/research/wake-by-transcript.md`).
pub const BLANK_PENALTY: f32 = 2.0;

/// Hypotheses Nemotron's beam search keeps at each step when the name is
/// boosted (sherpa-onnx's `max_active_paths`, 4 by default in its C API).
pub const BEAM_PATHS: i32 = 4;

/// Score added to the log-probability of each piece of « Jarvis » the beam
/// search writes (sherpa-onnx's `hotwords_score`, 1.5 by default in its C
/// API), taken back when the name is left unfinished (ADR-0094).
pub const NAME_BOOST_SCORE: f32 = 1.5;

/// Longest audio given again after an end of utterance: what the tail keeps.
pub(super) const REPLAY_MAX: Duration = Duration::from_secs(5);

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
    /// [`SttError::ModelNotFound`] when the folder or a part is missing,
    /// [`SttError::Io`] when the folder cannot be read,
    /// [`SttError::PathNotUtf8`] when a file name in it is
    /// not UTF-8, [`SttError::InvalidSettings`] when a part matches several
    /// files of the same precision.
    pub fn in_dir(dir: &Path) -> Result<Self, SttError> {
        let unreadable = |source: std::io::Error| {
            if source.kind() == std::io::ErrorKind::NotFound {
                SttError::ModelNotFound {
                    path: dir.to_owned(),
                }
            } else {
                SttError::Io {
                    path: dir.to_owned(),
                    source,
                }
            }
        };
        let names: Vec<String> = std::fs::read_dir(dir)
            .map_err(unreadable)?
            .map(|entry| {
                let entry = entry.map_err(unreadable)?;
                entry
                    .file_name()
                    .into_string()
                    .map_err(|name| SttError::PathNotUtf8 {
                        path: dir.join(name),
                    })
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

/// Settings of a [`StreamingTransducer`](super::StreamingTransducer).
///
/// [`TransducerSettings::NEMOTRON`] holds the values the bench chose for
/// Jarvis's model; the bench sets each one to compare others.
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
    /// recognized (rule 1). Each end found this way can
    /// replay `replay_without_text`.
    pub silence_without_text: Duration,
    /// Language to transcribe, for a model that takes one (Nemotron); `None`
    /// lets the model detect it. Jarvis gives the user's language setting
    /// ([`SttEngine::set_language`](super::SttEngine::set_language)); the
    /// bench compares both.
    pub lang: Option<Lang>,
    /// Audio given again after an end of utterance that gave text. The
    /// reset keeps the audio not decoded yet but starts the encoder afresh
    /// (sherpa-onnx's `OnlineStream::Reset`, 2.0.3), so the next sentence
    /// begins without left context; the replay, appended after the audio
    /// still waiting, gives it back, at the price of decoding up to one
    /// chunk twice. Without it, words are lost at sentence starts
    /// (`docs/research/stt-bench.md`). At most 5 s.
    pub replay_after_text: Duration,
    /// Audio given again after an end of utterance without text (rule 1),
    /// which can fire just as the next sentence starts; the bench proposes
    /// 1 s. Each replay is decoded again. At most
    /// 5 s.
    pub replay_without_text: Duration,
    /// Whether the decoder favours « Jarvis »: a beam search of
    /// [`BEAM_PATHS`] hypotheses with the name's pieces as hotwords
    /// ([`NAME_BOOST_SCORE`], ADR-0094), when the model's table holds them;
    /// otherwise the greedy search. The bench compares both.
    pub name_boost: bool,
}

impl TransducerSettings {
    /// The settings of [`STT_MODEL_ID`] measured by the bench
    /// (`docs/research/stt-bench.md`) and decided by [ADR-0034], point 1:
    ///
    /// - 2 threads: the recognizer runs on every utterance at rest
    ///   (ADR-0080); the bench gave an RTF of 0.91 with 2 threads under a
    ///   load of 4 cores with the voice above it, under real time;
    /// - 800 ms of silence end an utterance (the bench's; a
    ///   longer one gave the final text later for little accuracy);
    /// - utterances cut at 20 s, the speech detector's longest speech
    ///   (ADR-0033);
    /// - 2.4 s of silence end an utterance without text (rule 1, the
    ///   bench's);
    /// - 1 s replayed after an end with text and after one without: without
    ///   them the bench lost words at sentence starts (English WER 2.8 % →
    ///   6.4 %);
    /// - no language of its own: the listening thread gives the engine the
    ///   user's language setting, never the model's guess;
    /// - the name boosted (ADR-0094): a recognizer that writes « Travis »
    ///   for « Jarvis » does not wake Jarvis.
    ///
    /// [ADR-0034]: https://github.com/Siin0pe/jarvis-assistant/blob/main/docs/decisions/ADR-0034-voice-models.md
    pub const NEMOTRON: Self = Self {
        threads: 2,
        end_silence: Duration::from_millis(800),
        max_utterance: Duration::from_secs(20),
        silence_without_text: Duration::from_millis(2_400),
        lang: None,
        replay_after_text: Duration::from_secs(1),
        replay_without_text: Duration::from_secs(1),
        name_boost: true,
    };

    pub(super) fn check(&self) -> Result<(), SttError> {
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
            Some(lang) => lang.code(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{
        Duration, Lang, REPLAY_MAX, STT_MODEL_ID, SttError, TransducerFiles, TransducerSettings,
    };

    #[test]
    fn the_bench_settings_are_valid() {
        assert!(TransducerSettings::NEMOTRON.check().is_ok());
        assert_eq!(TransducerSettings::NEMOTRON.language_option(), "auto");
    }

    #[test]
    fn the_model_is_listed_in_the_manifest() {
        let manifest = jarvis_models::Manifest::bundled().unwrap();
        assert!(
            manifest.model(STT_MODEL_ID).is_ok(),
            "{STT_MODEL_ID} is not in models.lock"
        );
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
        assert!(
            matches!(&error, SttError::ModelNotFound { path } if *path == dir.path().join("tokens.txt")),
            "{error}"
        );
    }

    #[test]
    fn only_a_missing_folder_is_a_missing_model() {
        let dir = tempfile::tempdir().unwrap();
        let missing = dir.path().join("missing");
        let error = TransducerFiles::in_dir(&missing).unwrap_err();
        assert!(
            matches!(&error, SttError::ModelNotFound { path } if *path == missing),
            "{error}"
        );
        // A file where the folder should be: the folder is there but cannot
        // be read, and the system's error stays as the cause.
        let file = dir.path().join("a-file");
        std::fs::write(&file, b"").unwrap();
        let error = TransducerFiles::in_dir(&file).unwrap_err();
        assert!(
            matches!(&error, SttError::Io { path, source } if *path == file && source.kind() != std::io::ErrorKind::NotFound),
            "{error:?}"
        );
        assert!(std::error::Error::source(&error).is_some());
    }

    fn changed(change: impl Fn(&mut TransducerSettings)) -> TransducerSettings {
        let mut settings = TransducerSettings::NEMOTRON;
        change(&mut settings);
        settings
    }

    fn refused(settings: &TransducerSettings) -> String {
        match settings.check() {
            Err(SttError::InvalidSettings { reason }) => reason.to_owned(),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn a_thread_count_of_zero_is_refused() {
        let reason = refused(&changed(|s| s.threads = 0));
        assert!(reason.contains("threads"), "{reason}");
    }

    #[test]
    fn a_zero_end_silence_or_a_zero_silence_without_text_is_refused() {
        let no_end = refused(&changed(|s| s.end_silence = Duration::ZERO));
        assert!(no_end.contains("end_silence"), "{no_end}");
        let no_silence = refused(&changed(|s| s.silence_without_text = Duration::ZERO));
        assert!(no_silence.contains("silence_without_text"), "{no_silence}");
    }

    #[test]
    fn a_max_utterance_not_longer_than_the_end_silence_is_refused() {
        let end_silence = TransducerSettings::NEMOTRON.end_silence;
        let reason = refused(&changed(|s| s.max_utterance = end_silence));
        assert!(reason.contains("max_utterance"), "{reason}");
    }

    #[test]
    fn a_replay_longer_than_five_seconds_is_refused() {
        let longest = REPLAY_MAX + Duration::from_millis(1);
        let with_text = refused(&changed(|s| s.replay_after_text = longest));
        assert!(with_text.contains("replay"), "{with_text}");
        let without_text = refused(&changed(|s| s.replay_without_text = longest));
        assert!(without_text.contains("replay"), "{without_text}");
    }

    #[test]
    fn a_replay_of_exactly_five_seconds_is_allowed() {
        let settings = changed(|s| {
            s.replay_after_text = REPLAY_MAX;
            s.replay_without_text = REPLAY_MAX;
        });
        assert!(settings.check().is_ok());
    }

    #[test]
    fn a_language_given_to_the_model_is_its_stream_option() {
        let french = changed(|s| s.lang = Some(Lang::Fr));
        assert_eq!(french.language_option(), "fr");
        let english = changed(|s| s.lang = Some(Lang::En));
        assert_eq!(english.language_option(), "en");
    }

    #[test]
    fn a_missing_part_names_the_wildcard_the_folder_must_match() {
        for missing in ["encoder.onnx", "decoder.onnx", "joiner.onnx"] {
            let dir = tempfile::tempdir().unwrap();
            for name in ["encoder.onnx", "decoder.onnx", "joiner.onnx", "tokens.txt"] {
                if name != missing {
                    std::fs::write(dir.path().join(name), b"").unwrap();
                }
            }
            let part = missing.split('.').next().unwrap();
            let error = TransducerFiles::in_dir(dir.path()).unwrap_err();
            assert!(
                matches!(&error, SttError::ModelNotFound { path }
                    if *path == dir.path().join(format!("{part}*.onnx"))),
                "{missing}: {error}"
            );
        }
    }

    #[test]
    fn an_onnx_extension_is_matched_in_any_case() {
        let dir = tempfile::tempdir().unwrap();
        for name in ["encoder.ONNX", "decoder.Onnx", "joiner.onnx", "tokens.txt"] {
            std::fs::write(dir.path().join(name), b"").unwrap();
        }
        let files = TransducerFiles::in_dir(dir.path()).unwrap();
        assert_eq!(files.encoder, dir.path().join("encoder.ONNX"));
        assert_eq!(files.decoder, dir.path().join("decoder.Onnx"));
    }

    #[test]
    fn several_files_of_the_int8_precision_are_refused() {
        let dir = tempfile::tempdir().unwrap();
        for name in [
            "encoder-a.int8.onnx",
            "encoder-b.int8.onnx",
            "decoder.onnx",
            "joiner.onnx",
            "tokens.txt",
        ] {
            std::fs::write(dir.path().join(name), b"").unwrap();
        }
        let error = TransducerFiles::in_dir(dir.path()).unwrap_err();
        assert!(matches!(error, SttError::InvalidSettings { .. }), "{error}");
    }

    /// sherpa-onnx takes paths as UTF-8: a file name that is not must be
    /// named as such, not as a missing model.
    // Linux only: macOS refuses to create a file with such a name.
    #[cfg(target_os = "linux")]
    #[test]
    fn a_file_name_that_is_not_utf8_is_refused() {
        use std::os::unix::ffi::OsStringExt as _;

        let dir = tempfile::tempdir().unwrap();
        for name in ["encoder.onnx", "decoder.onnx", "joiner.onnx", "tokens.txt"] {
            std::fs::write(dir.path().join(name), b"").unwrap();
        }
        let mut bytes = b"extra-".to_vec();
        bytes.push(0xff);
        bytes.extend_from_slice(b".onnx");
        std::fs::write(dir.path().join(std::ffi::OsString::from_vec(bytes)), b"").unwrap();
        let error = TransducerFiles::in_dir(dir.path()).unwrap_err();
        assert!(matches!(error, SttError::PathNotUtf8 { .. }), "{error}");
    }
}
