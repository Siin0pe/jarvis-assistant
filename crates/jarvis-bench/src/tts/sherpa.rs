//! Voices that run through sherpa-onnx's offline TTS, behind the queue's
//! [`TtsEngine`]: the bench's own adapter. The one Jarvis ships, with its
//! warm-up and its voices, is JAR-99.
//!
//! None of these voices needs a phonemizer (JAR-86: no GPL phonemizer):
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

mod models;
mod settings;

use std::collections::HashMap;

use jarvis_protocol::Lang;
use jarvis_voice::{Speech, TtsEngine, TtsError};
use sherpa_onnx::{GenerationConfig, OfflineTts, OfflineTtsConfig, OfflineTtsModelConfig};

pub use settings::{Model, SherpaError, SherpaSettings};

use crate::replay::EngineInfo;
use models::{kokoro, pocket, supertonic, vits};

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

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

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

    /// A Kokoro voice in `dir`, with `extra` lexicons.
    fn kokoro(dir: &Path, extra: Vec<PathBuf>) -> SherpaSettings {
        SherpaSettings {
            model: Model::Kokoro {
                speaker: 0,
                extra_lexicons: extra,
            },
            ..pocket(dir)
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

    /// A file where the model's folder should be is unreadable, not a model
    /// file the user has to download: the first model file is asked for
    /// before any folder listing.
    #[test]
    fn a_file_where_the_model_folder_should_be_is_not_a_missing_file() {
        let parent = tempfile::tempdir().unwrap();
        let file = parent.path().join("not-a-folder");
        std::fs::write(&file, b"").unwrap();
        match SherpaTts::load(&pocket(&file)) {
            Err(SherpaError::ReadFolder { path, .. }) => assert_eq!(path, file),
            other => panic!("expected an unreadable folder, got {other:?}"),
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
        std::fs::write(dir.path().join("model.int8.onnx"), b"").unwrap();
        // The lexicon is checked before the voices and the tokens.
        match SherpaTts::load(&kokoro(dir.path(), Vec::new())) {
            Err(SherpaError::MissingFile(path)) => {
                assert_eq!(path, dir.path().join("lexicon-us-en.txt"));
            }
            other => panic!("expected the missing lexicon, got {other:?}"),
        }
        std::fs::write(dir.path().join("lexicon-us-en.txt"), b"").unwrap();
        let extra = dir.path().join("suffixes.txt");
        match SherpaTts::load(&kokoro(dir.path(), vec![extra.clone()])) {
            Err(SherpaError::MissingFile(path)) => assert_eq!(path, extra),
            other => panic!("expected the missing extra lexicon, got {other:?}"),
        }
        let comma = dir.path().join("a,b.txt");
        std::fs::write(&comma, b"").unwrap();
        assert!(matches!(
            SherpaTts::load(&kokoro(dir.path(), vec![comma])),
            Err(SherpaError::Comma(_))
        ));
    }

    #[test]
    fn a_kokoro_folder_with_a_comma_is_refused() {
        let parent = tempfile::tempdir().unwrap();
        let dir = parent.path().join("kokoro,int8");
        std::fs::create_dir(&dir).unwrap();
        for name in ["model.int8.onnx", "lexicon-us-en.txt"] {
            std::fs::write(dir.join(name), b"").unwrap();
        }
        match SherpaTts::load(&kokoro(&dir, Vec::new())) {
            Err(SherpaError::Comma(path)) => assert_eq!(path, dir.join("lexicon-us-en.txt")),
            other => panic!("expected the comma refused, got {other:?}"),
        }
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
        let info = SherpaTts::info(&kokoro(
            Path::new("/models/kokoro-7m"),
            vec![PathBuf::from("suffixes.txt")],
        ));
        assert_eq!(info.name, "kokoro");
        assert_eq!(info.model, "kokoro-7m, Misaki lexicon and 1 more");
    }
}
