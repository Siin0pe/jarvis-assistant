//! sherpa-onnx's offline TTS as the voice loader. Only VITS voices so far:
//! they read characters, or phonemes from a lexicon, never through a GPL
//! phonemizer (ADR-0032).

use std::path::{Path, PathBuf};

use jarvis_models::VoiceEngine;
use sherpa_onnx::{
    GenerationConfig, OfflineTts, OfflineTtsConfig, OfflineTtsModelConfig,
    OfflineTtsVitsModelConfig,
};

use super::ports::{VoiceLoader, VoiceModel};
use crate::tts::ports::{Speech, TtsError};
use crate::tts::voices::{CatalogVoice, VoiceSetupError};

/// How sherpa-onnx runs the voices.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SherpaSettings {
    /// Inference threads of each voice: 2 (ADR-0032), no default here.
    pub threads: u32,
}

pub(super) struct SherpaLoader {
    threads: i32,
}

impl SherpaLoader {
    pub(super) fn new(settings: &SherpaSettings) -> Result<Self, VoiceSetupError> {
        Ok(Self {
            threads: i32::try_from(settings.threads)
                .map_err(|_out_of_range| VoiceSetupError::OutOfRange("the thread count"))?,
        })
    }
}

impl VoiceLoader for SherpaLoader {
    fn load(&self, voice: &CatalogVoice) -> Result<Box<dyn VoiceModel>, VoiceSetupError> {
        let model = match voice.engine {
            VoiceEngine::Vits => OfflineTtsModelConfig {
                num_threads: self.threads,
                vits: vits(&voice.dir)?,
                ..Default::default()
            },
            _ => {
                return Err(VoiceSetupError::Engine {
                    id: voice.id.clone(),
                });
            }
        };
        let tts = OfflineTts::create(&OfflineTtsConfig {
            model,
            ..Default::default()
        })
        .ok_or_else(|| VoiceSetupError::Load {
            id: voice.id.clone(),
        })?;
        let sid = i32::try_from(voice.speaker)
            .map_err(|_out_of_range| VoiceSetupError::OutOfRange("the speaker id"))?;
        // A single-speaker model says 0 or 1 speakers: only id 0 exists.
        let speakers = tts.num_speakers().max(1);
        if sid >= speakers {
            return Err(VoiceSetupError::Speaker {
                id: voice.id.clone(),
                speaker: voice.speaker,
                speakers,
            });
        }
        Ok(Box::new(SherpaVoice {
            tts,
            config: GenerationConfig {
                sid,
                ..Default::default()
            },
        }))
    }
}

/// A VITS model, its tokens, and its lexicon if it has one.
fn vits(dir: &Path) -> Result<OfflineTtsVitsModelConfig, VoiceSetupError> {
    let tokens = dir.join("tokens.txt");
    let lexicon = dir.join("lexicon.txt");
    let onnx = only_onnx(dir)?;
    if !tokens.is_file() {
        return Err(VoiceSetupError::MissingFile(tokens));
    }
    Ok(OfflineTtsVitsModelConfig {
        model: Some(utf8(&onnx)?),
        tokens: Some(utf8(&tokens)?),
        lexicon: if lexicon.is_file() {
            Some(utf8(&lexicon)?)
        } else {
            None
        },
        ..Default::default()
    })
}

/// The only `.onnx` file of `dir`.
fn only_onnx(dir: &Path) -> Result<PathBuf, VoiceSetupError> {
    let unreadable = |err: std::io::Error| folder_error(dir, &err);
    let mut onnx = Vec::new();
    for entry in std::fs::read_dir(dir).map_err(unreadable)? {
        let path = entry.map_err(unreadable)?.path();
        if path.extension().is_some_and(|ext| ext == "onnx") {
            onnx.push(path);
        }
    }
    match <[PathBuf; 1]>::try_from(onnx) {
        Ok([path]) => Ok(path),
        Err(_) => Err(VoiceSetupError::OnnxFile(dir.to_path_buf())),
    }
}

/// Why `dir` cannot be listed: missing, or another reason the error keeps.
pub(super) fn folder_error(dir: &Path, err: &std::io::Error) -> VoiceSetupError {
    if err.kind() == std::io::ErrorKind::NotFound {
        VoiceSetupError::MissingFile(dir.to_path_buf())
    } else {
        VoiceSetupError::ReadFolder {
            path: dir.to_path_buf(),
            reason: err.to_string(),
        }
    }
}

/// `path` as the UTF-8 string sherpa-onnx's C API takes, and Pocket TTS's
/// model code.
pub(super) fn utf8(path: &Path) -> Result<String, VoiceSetupError> {
    path.to_str()
        .map(str::to_owned)
        .ok_or_else(|| VoiceSetupError::Path(path.to_path_buf()))
}

struct SherpaVoice {
    tts: OfflineTts,
    config: GenerationConfig,
}

impl VoiceModel for SherpaVoice {
    fn synthesize(&self, text: &str) -> Result<Speech, TtsError> {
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
            .generate_with_config(text, &self.config, None::<fn(&[f32], f32) -> bool>)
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
    use super::*;
    use jarvis_protocol::Lang;

    fn voice(dir: &Path) -> CatalogVoice {
        CatalogVoice {
            id: "voice".to_owned(),
            lang: Lang::Fr,
            engine: VoiceEngine::Vits,
            speaker: 0,
            dir: dir.to_path_buf(),
        }
    }

    fn load(dir: &Path) -> Result<Box<dyn VoiceModel>, VoiceSetupError> {
        SherpaLoader::new(&SherpaSettings { threads: 2 })
            .unwrap()
            .load(&voice(dir))
    }

    #[test]
    fn a_model_not_downloaded_names_what_is_missing() {
        let dir = tempfile::tempdir().unwrap();
        let absent = dir.path().join("absent");
        assert!(matches!(load(&absent), Err(VoiceSetupError::MissingFile(path)) if path == absent));
        assert!(matches!(
            load(dir.path()),
            Err(VoiceSetupError::OnnxFile(_))
        ));
        for name in ["a.onnx", "b.onnx"] {
            std::fs::write(dir.path().join(name), b"").unwrap();
        }
        assert!(matches!(
            load(dir.path()),
            Err(VoiceSetupError::OnnxFile(_))
        ));
        std::fs::remove_file(dir.path().join("b.onnx")).unwrap();
        assert!(matches!(
            load(dir.path()),
            Err(VoiceSetupError::MissingFile(path)) if path == dir.path().join("tokens.txt")
        ));
    }

    #[test]
    fn a_thread_count_past_the_c_api_is_refused() {
        assert!(matches!(
            SherpaLoader::new(&SherpaSettings { threads: u32::MAX }),
            Err(VoiceSetupError::OutOfRange(_))
        ));
    }

    #[test]
    fn a_model_folder_that_cannot_be_listed_keeps_its_cause() {
        // A file where the folder should be: listing it fails, and not
        // because it is missing. The user is told why, not to download it.
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("not-a-folder");
        std::fs::write(&file, b"").unwrap();
        assert!(
            matches!(only_onnx(&file), Err(VoiceSetupError::ReadFolder { path, .. }) if path == file)
        );
        let absent = dir.path().join("absent");
        assert!(
            matches!(only_onnx(&absent), Err(VoiceSetupError::MissingFile(path)) if path == absent)
        );
    }
}
