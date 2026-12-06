//! Voices that run through sherpa-onnx's offline TTS, behind the queue's
//! [`TtsEngine`]: the bench's own adapter. The one Jarvis ships, with its
//! warm-up and its voices, is JAR-99.
//!
//! Neither voice needs a phonemizer (JAR-86: no GPL phonemizer):
//!
//! - Kyutai's Pocket TTS reads text through a `SentencePiece` vocabulary and
//!   speaks with the voice of a short reference recording.
//! - Supertone's Supertonic 3 reads Unicode characters and speaks with one
//!   of its built-in voices.
//! - A VITS voice reads characters (Coqui's CSS10 voices) or phonemes from
//!   a pronunciation lexicon (`lexicon.txt`), never from espeak-ng.
//! - A Kokoro voice reads phonemes from Misaki's pronunciation lexicon
//!   (`lexicon-us-en.txt`): sherpa-onnx 2.0.3 skips a word it does not
//!   find there, with no phonemizer behind it (JAR-123).

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use jarvis_protocol::Lang;
use jarvis_voice::{Speech, TtsEngine, TtsError};
use sherpa_onnx::{
    GenerationConfig, OfflineTts, OfflineTtsConfig, OfflineTtsKokoroModelConfig,
    OfflineTtsModelConfig, OfflineTtsPocketModelConfig, OfflineTtsSupertonicModelConfig,
    OfflineTtsVitsModelConfig, Wave,
};

use crate::replay::EngineInfo;

/// Which model, and how to speak each language with it.
#[derive(Debug, Clone, PartialEq)]
pub enum Model {
    /// Pocket TTS int8 (sherpa-onnx's `pocket-tts-int8` archive).
    Pocket {
        /// The reference recording of each language's voice.
        voices: Vec<(Lang, PathBuf)>,
        /// Seconds of the reference recording used, from its start: each
        /// sentence starts by reading them (sherpa-onnx's default is 10).
        reference_seconds: f32,
    },
    /// Supertonic 3 int8 (sherpa-onnx's `supertonic-3-tts-int8` archive).
    Supertonic {
        /// The built-in voice (speaker id) of each language.
        voices: Vec<(Lang, u32)>,
    },
    /// A VITS voice: the folder's only `.onnx` file, its `tokens.txt`, and
    /// its `lexicon.txt` when it reads phonemes. One language per voice.
    Vits {
        /// The language the voice speaks, and its speaker id.
        voice: (Lang, u32),
    },
    /// A Kokoro voice (v1.0 and its distills): the folder's only `.onnx`
    /// file, its `tokens.txt`, `voices.bin` and the lexicon of its language.
    /// English only: Kokoro's other languages need espeak-ng.
    Kokoro {
        /// The speaker id of the English voice.
        speaker: u32,
        /// Lexicons read after the folder's own, for the words it lacks.
        extra_lexicons: Vec<PathBuf>,
    },
}

/// What a sherpa-onnx voice needs.
#[derive(Debug, Clone, PartialEq)]
pub struct SherpaSettings {
    /// Folder of the model.
    pub model_dir: PathBuf,
    /// The model and its voices.
    pub model: Model,
    /// Inference threads.
    pub threads: u32,
    /// Steps of the model's sampler: fewer is faster, more is cleaner
    /// (sherpa-onnx's default is 5).
    pub steps: u32,
}

/// Why the engine could not start.
#[derive(Debug, thiserror::Error)]
pub enum SherpaError {
    /// A model file is missing.
    #[error("missing model file {0}")]
    MissingFile(PathBuf),
    /// A model folder that exists but cannot be listed: access refused, a
    /// disk error, a file where the folder should be.
    #[error("cannot read the model folder {path}")]
    ReadFolder {
        /// The folder.
        path: PathBuf,
        /// The system's reason.
        #[source]
        source: std::io::Error,
    },
    /// A path is not UTF-8, which sherpa-onnx's C API needs.
    #[error("path is not UTF-8: {0}")]
    Path(PathBuf),
    /// A reference recording cannot be read.
    #[error("cannot read the voice {0}")]
    Voice(PathBuf),
    /// sherpa-onnx refused the model.
    #[error("sherpa-onnx cannot load the model in {0}")]
    Load(PathBuf),
    /// A setting does not fit sherpa-onnx's C API.
    #[error("{0} is out of range")]
    OutOfRange(&'static str),
    /// The folder holds no `.onnx` file, or several.
    #[error("{0} must hold exactly one .onnx file")]
    OnnxFile(PathBuf),
    /// A speaker id the model does not have.
    #[error("speaker {sid} does not exist: the model has {speakers}")]
    Speaker {
        /// The id asked for.
        sid: u32,
        /// Speakers of the model.
        speakers: i32,
    },
}

/// A sherpa-onnx voice, one generation setting per language.
pub struct SherpaTts {
    tts: OfflineTts,
    voices: HashMap<Lang, GenerationConfig>,
}

impl std::fmt::Debug for SherpaTts {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SherpaTts")
            .field("voices", &self.voices.keys().collect::<Vec<_>>())
            .finish_non_exhaustive()
    }
}

impl SherpaTts {
    /// Loads the model and its voices.
    ///
    /// # Errors
    ///
    /// A [`SherpaError`] when a file is missing or unreadable, a setting is
    /// out of range, or sherpa-onnx refuses the model.
    pub fn load(settings: &SherpaSettings) -> Result<Self, SherpaError> {
        let threads = i32::try_from(settings.threads)
            .map_err(|_out_of_range| SherpaError::OutOfRange("threads"))?;
        let steps = i32::try_from(settings.steps)
            .map_err(|_out_of_range| SherpaError::OutOfRange("the steps"))?;
        let mut model = OfflineTtsModelConfig {
            num_threads: threads,
            ..Default::default()
        };
        let dir = settings.model_dir.as_path();
        let voices = match &settings.model {
            Model::Pocket {
                voices: references,
                reference_seconds,
            } => pocket(&mut model, dir, references, *reference_seconds, steps)?,
            Model::Supertonic { voices: speakers } => supertonic(&mut model, dir, speakers, steps)?,
            Model::Vits { voice } => vits(&mut model, dir, *voice)?,
            Model::Kokoro {
                speaker,
                extra_lexicons,
            } => kokoro(&mut model, dir, *speaker, extra_lexicons)?,
        };
        let tts = OfflineTts::create(&OfflineTtsConfig {
            model,
            ..Default::default()
        })
        .ok_or_else(|| SherpaError::Load(settings.model_dir.clone()))?;
        // A single-speaker model says 0 or 1 speakers: only id 0 exists.
        // Pocket's voices keep the default id 0.
        let count = tts.num_speakers().max(1);
        if let Some(sid) = voices
            .values()
            .map(|config| config.sid)
            .find(|sid| *sid >= count)
        {
            return Err(SherpaError::Speaker {
                sid: sid.unsigned_abs(),
                speakers: count,
            });
        }
        Ok(Self { tts, voices })
    }

    /// What the report says of this engine.
    #[must_use]
    pub fn info(settings: &SherpaSettings) -> EngineInfo {
        let name = match settings.model {
            Model::Pocket { .. } => "pocket-tts",
            Model::Supertonic { .. } => "supertonic",
            Model::Vits { .. } => "vits",
            Model::Kokoro { .. } => "kokoro",
        };
        let folder = settings.model_dir.file_name().map_or_else(
            || name.to_owned(),
            |folder| folder.to_string_lossy().into_owned(),
        );
        let detail = match &settings.model {
            Model::Pocket {
                reference_seconds, ..
            } => format!(
                "{} steps, {reference_seconds} s of reference",
                settings.steps
            ),
            Model::Supertonic { .. } => format!("{} steps", settings.steps),
            Model::Vits { .. } => "VITS".to_owned(),
            Model::Kokoro { extra_lexicons, .. } => {
                format!("Misaki lexicon and {} more", extra_lexicons.len())
            }
        };
        EngineInfo {
            name: name.to_owned(),
            model: format!("{folder}, {detail}"),
            version: format!("sherpa-onnx {}", sherpa_onnx::version()),
            threads: settings.threads,
        }
    }
}

impl TtsEngine for SherpaTts {
    fn synthesize(&mut self, text: &str, lang: Lang) -> Result<Speech, TtsError> {
        let config = self.voices.get(&lang).ok_or(TtsError::NoVoice { lang })?;
        // sherpa-onnx panics on a NUL in the text (`CString::new(..).unwrap()`).
        if text.contains('\0') {
            return Err(TtsError::Synthesis(
                "the sentence holds a NUL character".to_owned(),
            ));
        }
        // No progress callback: sherpa-onnx 2.0.3 calls it only once the
        // whole sentence is generated (AGENTS.md), so it streams nothing.
        let audio = self
            .tts
            .generate_with_config(text, config, None::<fn(&[f32], f32) -> bool>)
            .ok_or_else(|| TtsError::Synthesis("the engine gave no audio".to_owned()))?;
        let sample_rate = u32::try_from(audio.sample_rate())
            .map_err(|_negative| TtsError::Synthesis("negative sample rate".to_owned()))?;
        Ok(Speech {
            samples: audio.samples().to_vec(),
            sample_rate,
        })
    }
}

/// The path of `name` in the model's folder, as sherpa-onnx takes it.
fn model_file(dir: &Path, name: &str) -> Result<Option<String>, SherpaError> {
    let path = dir.join(name);
    if !path.is_file() {
        return Err(SherpaError::MissingFile(path));
    }
    utf8(&path).map(Some)
}

fn speaker_id(sid: u32) -> Result<i32, SherpaError> {
    i32::try_from(sid).map_err(|_out_of_range| SherpaError::OutOfRange("the speaker id"))
}

/// Pocket TTS's files, and a reference recording per language.
fn pocket(
    model: &mut OfflineTtsModelConfig,
    dir: &Path,
    references: &[(Lang, PathBuf)],
    reference_seconds: f32,
    steps: i32,
) -> Result<HashMap<Lang, GenerationConfig>, SherpaError> {
    model.pocket = OfflineTtsPocketModelConfig {
        lm_flow: model_file(dir, "lm_flow.int8.onnx")?,
        lm_main: model_file(dir, "lm_main.int8.onnx")?,
        encoder: model_file(dir, "encoder.onnx")?,
        decoder: model_file(dir, "decoder.int8.onnx")?,
        text_conditioner: model_file(dir, "text_conditioner.onnx")?,
        vocab_json: model_file(dir, "vocab.json")?,
        token_scores_json: model_file(dir, "token_scores.json")?,
        // One embedding per voice, computed once: the encoder does not run
        // again for every sentence.
        voice_embedding_cache_capacity: i32::try_from(references.len())
            .map_err(|_out_of_range| SherpaError::OutOfRange("the number of voices"))?,
    };
    let mut voices = HashMap::new();
    for (lang, path) in references {
        let wave = Wave::read(&utf8(path)?).ok_or_else(|| SherpaError::Voice(path.clone()))?;
        let extra = HashMap::from([(
            "max_reference_audio_len".to_owned(),
            reference_seconds.into(),
        )]);
        voices.insert(
            *lang,
            GenerationConfig {
                reference_audio: Some(wave.samples().to_vec()),
                reference_sample_rate: wave.sample_rate(),
                num_steps: steps,
                extra: Some(extra),
                ..Default::default()
            },
        );
    }
    Ok(voices)
}

/// Supertonic's files, and a speaker id per language.
fn supertonic(
    model: &mut OfflineTtsModelConfig,
    dir: &Path,
    speakers: &[(Lang, u32)],
    steps: i32,
) -> Result<HashMap<Lang, GenerationConfig>, SherpaError> {
    model.supertonic = OfflineTtsSupertonicModelConfig {
        duration_predictor: model_file(dir, "duration_predictor.int8.onnx")?,
        text_encoder: model_file(dir, "text_encoder.int8.onnx")?,
        vector_estimator: model_file(dir, "vector_estimator.int8.onnx")?,
        vocoder: model_file(dir, "vocoder.int8.onnx")?,
        tts_json: model_file(dir, "tts.json")?,
        unicode_indexer: model_file(dir, "unicode_indexer.bin")?,
        voice_style: model_file(dir, "voice.bin")?,
    };
    let mut voices = HashMap::new();
    for (lang, sid) in speakers {
        let code = match lang {
            Lang::Fr => "fr",
            Lang::En => "en",
        };
        voices.insert(
            *lang,
            GenerationConfig {
                sid: speaker_id(*sid)?,
                num_steps: steps,
                extra: Some(HashMap::from([("lang".to_owned(), code.into())])),
                ..Default::default()
            },
        );
    }
    Ok(voices)
}

/// A VITS model, its tokens and its lexicon if it has one: one language.
fn vits(
    model: &mut OfflineTtsModelConfig,
    dir: &Path,
    (lang, sid): (Lang, u32),
) -> Result<HashMap<Lang, GenerationConfig>, SherpaError> {
    let onnx = only_onnx(dir)?;
    let lexicon = dir.join("lexicon.txt");
    model.vits = OfflineTtsVitsModelConfig {
        model: Some(utf8(&onnx)?),
        tokens: model_file(dir, "tokens.txt")?,
        lexicon: if lexicon.is_file() {
            Some(utf8(&lexicon)?)
        } else {
            None
        },
        ..Default::default()
    };
    let config = GenerationConfig {
        sid: speaker_id(sid)?,
        ..Default::default()
    };
    Ok(HashMap::from([(lang, config)]))
}

/// Kokoro's files and Misaki's English lexicon, then `extra` lexicons:
/// English only.
fn kokoro(
    model: &mut OfflineTtsModelConfig,
    dir: &Path,
    speaker: u32,
    extra: &[PathBuf],
) -> Result<HashMap<Lang, GenerationConfig>, SherpaError> {
    let onnx = only_onnx(dir)?;
    let mut lexicons: Vec<String> = model_file(dir, "lexicon-us-en.txt")?.into_iter().collect();
    for path in extra {
        if !path.is_file() {
            return Err(SherpaError::MissingFile(path.clone()));
        }
        let path = utf8(path)?;
        // sherpa-onnx splits its lexicon setting at commas.
        if path.contains(',') {
            return Err(SherpaError::Path(PathBuf::from(path)));
        }
        lexicons.push(path);
    }
    model.kokoro = OfflineTtsKokoroModelConfig {
        model: Some(utf8(&onnx)?),
        voices: model_file(dir, "voices.bin")?,
        tokens: model_file(dir, "tokens.txt")?,
        lexicon: Some(lexicons.join(",")),
        ..Default::default()
    };
    let config = GenerationConfig {
        sid: speaker_id(speaker)?,
        ..Default::default()
    };
    Ok(HashMap::from([(Lang::En, config)]))
}

/// The only `.onnx` file of `dir`.
fn only_onnx(dir: &Path) -> Result<PathBuf, SherpaError> {
    // Missing, or another reason kept as the source.
    let unreadable = |source: std::io::Error| {
        if source.kind() == std::io::ErrorKind::NotFound {
            SherpaError::MissingFile(dir.to_path_buf())
        } else {
            SherpaError::ReadFolder {
                path: dir.to_path_buf(),
                source,
            }
        }
    };
    let entries = std::fs::read_dir(dir).map_err(unreadable)?;
    let mut onnx = Vec::new();
    for entry in entries {
        let path = entry.map_err(unreadable)?.path();
        if path.extension().is_some_and(|ext| ext == "onnx") {
            onnx.push(path);
        }
    }
    match <[PathBuf; 1]>::try_from(onnx) {
        Ok([path]) => Ok(path),
        Err(_) => Err(SherpaError::OnnxFile(dir.to_path_buf())),
    }
}

/// `path` as the UTF-8 string sherpa-onnx's C API takes.
fn utf8(path: &Path) -> Result<String, SherpaError> {
    path.to_str()
        .map(str::to_owned)
        .ok_or_else(|| SherpaError::Path(path.to_path_buf()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pocket(dir: &Path) -> SherpaSettings {
        SherpaSettings {
            model_dir: dir.to_path_buf(),
            model: Model::Pocket {
                voices: Vec::new(),
                reference_seconds: 4.0,
            },
            threads: 2,
            steps: 3,
        }
    }

    #[test]
    fn names_the_missing_file() {
        let dir = tempfile::tempdir().unwrap();
        match SherpaTts::load(&pocket(dir.path())) {
            Err(SherpaError::MissingFile(path)) => {
                assert_eq!(path, dir.path().join("lm_flow.int8.onnx"));
            }
            other => panic!("expected a missing file, got {other:?}"),
        }
        let supertonic = SherpaSettings {
            model: Model::Supertonic {
                voices: vec![(Lang::Fr, 1)],
            },
            ..pocket(dir.path())
        };
        match SherpaTts::load(&supertonic) {
            Err(SherpaError::MissingFile(path)) => {
                assert_eq!(path, dir.path().join("duration_predictor.int8.onnx"));
            }
            other => panic!("expected a missing file, got {other:?}"),
        }
    }

    #[test]
    fn a_vits_folder_holds_one_onnx_file() {
        let dir = tempfile::tempdir().unwrap();
        let vits = SherpaSettings {
            model: Model::Vits {
                voice: (Lang::Fr, 0),
            },
            ..pocket(dir.path())
        };
        assert!(matches!(
            SherpaTts::load(&vits),
            Err(SherpaError::OnnxFile(_))
        ));
        for name in ["a.onnx", "b.onnx"] {
            std::fs::write(dir.path().join(name), b"").unwrap();
        }
        assert!(matches!(
            SherpaTts::load(&vits),
            Err(SherpaError::OnnxFile(_))
        ));
        std::fs::remove_file(dir.path().join("b.onnx")).unwrap();
        match SherpaTts::load(&vits) {
            Err(SherpaError::MissingFile(path)) => assert_eq!(path, dir.path().join("tokens.txt")),
            other => panic!("expected the missing tokens, got {other:?}"),
        }
    }

    #[test]
    fn a_kokoro_folder_needs_the_english_lexicon_and_every_extra_one() {
        let dir = tempfile::tempdir().unwrap();
        let mut kokoro = SherpaSettings {
            model: Model::Kokoro {
                speaker: 0,
                extra_lexicons: Vec::new(),
            },
            ..pocket(dir.path())
        };
        std::fs::write(dir.path().join("model.int8.onnx"), b"").unwrap();
        match SherpaTts::load(&kokoro) {
            Err(SherpaError::MissingFile(path)) => {
                assert_eq!(path, dir.path().join("lexicon-us-en.txt"));
            }
            other => panic!("expected the missing lexicon, got {other:?}"),
        }
        std::fs::write(dir.path().join("lexicon-us-en.txt"), b"").unwrap();
        let extra = dir.path().join("suffixes.txt");
        kokoro.model = Model::Kokoro {
            speaker: 0,
            extra_lexicons: vec![extra.clone()],
        };
        match SherpaTts::load(&kokoro) {
            Err(SherpaError::MissingFile(path)) => assert_eq!(path, extra),
            other => panic!("expected the missing extra lexicon, got {other:?}"),
        }
        let comma = dir.path().join("a,b.txt");
        std::fs::write(&comma, b"").unwrap();
        kokoro.model = Model::Kokoro {
            speaker: 0,
            extra_lexicons: vec![comma],
        };
        assert!(matches!(
            SherpaTts::load(&kokoro),
            Err(SherpaError::Path(_))
        ));
    }

    #[test]
    fn the_report_names_the_model_and_its_settings() {
        let info = SherpaTts::info(&pocket(Path::new("/models/pocket-tts-int8")));
        assert_eq!(info.name, "pocket-tts");
        assert_eq!(info.model, "pocket-tts-int8, 3 steps, 4 s of reference");
        assert_eq!(info.threads, 2);
        assert!(info.version.starts_with("sherpa-onnx 2."));
        let supertonic = SherpaSettings {
            model: Model::Supertonic {
                voices: vec![(Lang::Fr, 1)],
            },
            ..pocket(Path::new("/models/supertonic-3"))
        };
        assert_eq!(SherpaTts::info(&supertonic).model, "supertonic-3, 3 steps");
        let kokoro = SherpaSettings {
            model: Model::Kokoro {
                speaker: 3,
                extra_lexicons: vec![PathBuf::from("suffixes.txt")],
            },
            ..pocket(Path::new("/models/kokoro-7m"))
        };
        let info = SherpaTts::info(&kokoro);
        assert_eq!(info.name, "kokoro");
        assert_eq!(info.model, "kokoro-7m, Misaki lexicon and 1 more");
    }
}
