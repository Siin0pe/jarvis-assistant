//! The catalog of voices (JAR-99): the models of `models.lock` that are
//! voices, each with its language, and the choice of one voice per
//! language from `CoreSettings.voices`.
//!
//! The catalog holds no voice of its own: a language is spoken only when
//! the manifest lists a voice for it. A language without one gets
//! [`TtsError::NoVoice`](crate::TtsError::NoVoice) at synthesis, never
//! another language's voice.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use jarvis_models::{Manifest, VoiceEngine};
use jarvis_protocol::Lang;

/// One voice of the catalog.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CatalogVoice {
    /// Its id: the model's id in `models.lock`, the value of
    /// `CoreSettings.voices`.
    pub id: String,
    /// The language it reads.
    pub lang: Lang,
    /// The engine that runs it.
    pub engine: VoiceEngine,
    /// Its speaker id in the model.
    pub speaker: u32,
    /// The model's folder, `<models>/<id>/`.
    pub dir: PathBuf,
}

/// The voices Jarvis can speak with, in the manifest's order: the first
/// voice of a language is its default.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VoiceCatalog {
    voices: Vec<CatalogVoice>,
}

/// Why voices could not be chosen or loaded.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum VoiceSetupError {
    /// No voice of the catalog has this id.
    #[error("unknown voice {id:?}")]
    UnknownVoice {
        /// The id asked for.
        id: String,
    },
    /// The voice asked for a language reads another one.
    #[error("voice {id:?} reads {speaks:?}, not {lang:?}")]
    WrongLanguage {
        /// The voice.
        id: String,
        /// The language it was chosen for.
        lang: Lang,
        /// The language it reads.
        speaks: Lang,
    },
    /// A file of the model is missing: the model is not downloaded.
    #[error("missing model file {}", .0.display())]
    MissingFile(PathBuf),
    /// A model folder that exists but cannot be listed: access refused, a
    /// disk error, a file where the folder should be. The cause is kept, so
    /// the user does not look for a missing model.
    #[error("cannot read the model folder {}: {reason}", .path.display())]
    ReadFolder {
        /// The folder.
        path: PathBuf,
        /// The system's reason.
        reason: String,
    },
    /// A path is not UTF-8, which sherpa-onnx's C API and Pocket TTS's
    /// model code need.
    #[error("path is not UTF-8: {}", .0.display())]
    Path(PathBuf),
    /// The model's folder holds no `.onnx` file, or several.
    #[error("{} must hold exactly one .onnx file", .0.display())]
    OnnxFile(PathBuf),
    /// sherpa-onnx refused the model.
    #[error("sherpa-onnx cannot load the voice {id:?}")]
    Load {
        /// The voice.
        id: String,
    },
    /// A Pocket TTS voice's folder holds no voice state, or several: the
    /// `.safetensors` file of the voice besides `model.safetensors`.
    #[error("{} must hold exactly one voice state (.safetensors) besides model.safetensors", .0.display())]
    VoiceState(PathBuf),
    /// Pocket TTS's model code refused the voice's files (ADR-0042).
    #[error("cannot load the voice {id:?}: {reason}")]
    Model {
        /// The voice.
        id: String,
        /// The model code's reason.
        reason: String,
    },
    /// The model has no such speaker.
    #[error("voice {id:?} has no speaker {speaker}: the model has {speakers}")]
    Speaker {
        /// The voice.
        id: String,
        /// The speaker id of the manifest.
        speaker: u32,
        /// The model's speakers.
        speakers: i32,
    },
    /// The engine of the voice is not one this build runs.
    #[error("voice {id:?} needs an engine this build does not run")]
    Engine {
        /// The voice.
        id: String,
    },
    /// A setting does not fit sherpa-onnx's C API.
    #[error("{0} is out of range")]
    OutOfRange(&'static str),
    /// The voice failed its warm-up sentence.
    #[error("voice {id:?} failed its warm-up: {reason}")]
    WarmUp {
        /// The voice.
        id: String,
        /// The engine's error.
        reason: String,
    },
    /// The loading thread could not start, or panicked.
    #[error("cannot run the voice loading thread")]
    Thread,
}

impl VoiceCatalog {
    /// The voices of `manifest`, each in its folder under `models_dir`.
    #[must_use]
    pub fn from_manifest(manifest: &Manifest, models_dir: &Path) -> Self {
        Self {
            voices: manifest
                .voices()
                .map(|(model, voice)| CatalogVoice {
                    id: model.id.clone(),
                    lang: voice.lang,
                    engine: voice.engine,
                    speaker: voice.speaker,
                    dir: model.dir_in(models_dir),
                })
                .collect(),
        }
    }

    /// A catalog of these voices, in this order: a voice declared outside
    /// `models.lock`, such as a test's.
    #[must_use]
    pub fn new(voices: Vec<CatalogVoice>) -> Self {
        Self { voices }
    }

    fn voice(&self, id: &str) -> Option<&CatalogVoice> {
        self.voices.iter().find(|voice| voice.id == id)
    }

    /// The voice of each language: the one `choices` names, else the
    /// language's first voice. A language the catalog has no voice for is
    /// left out.
    ///
    /// # Errors
    ///
    /// [`VoiceSetupError::UnknownVoice`] when a choice names no voice of the
    /// catalog, [`VoiceSetupError::WrongLanguage`] when it reads another
    /// language.
    pub fn choose(
        &self,
        choices: &BTreeMap<Lang, String>,
    ) -> Result<BTreeMap<Lang, &CatalogVoice>, VoiceSetupError> {
        let mut chosen = BTreeMap::new();
        for (lang, id) in choices {
            let voice = self
                .voice(id)
                .ok_or_else(|| VoiceSetupError::UnknownVoice { id: id.clone() })?;
            if voice.lang != *lang {
                return Err(VoiceSetupError::WrongLanguage {
                    id: id.clone(),
                    lang: *lang,
                    speaks: voice.lang,
                });
            }
            chosen.insert(*lang, voice);
        }
        for voice in &self.voices {
            chosen.entry(voice.lang).or_insert(voice);
        }
        Ok(chosen)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn voice(id: &str, lang: Lang) -> CatalogVoice {
        CatalogVoice {
            id: id.to_owned(),
            lang,
            engine: VoiceEngine::Vits,
            speaker: 0,
            dir: PathBuf::from(id),
        }
    }

    fn catalog() -> VoiceCatalog {
        VoiceCatalog {
            voices: vec![
                voice("fr-a", Lang::Fr),
                voice("fr-b", Lang::Fr),
                voice("en-a", Lang::En),
            ],
        }
    }

    fn ids(chosen: &BTreeMap<Lang, &CatalogVoice>) -> Vec<(Lang, String)> {
        chosen
            .iter()
            .map(|(lang, voice)| (*lang, voice.id.clone()))
            .collect()
    }

    #[test]
    fn the_bundled_catalog_speaks_pocket_and_keeps_vits_to_choose() {
        // ADR-0042, JAR-128: Pocket TTS is each language's default voice,
        // and VITS CSS10 a French voice to choose.
        let manifest = Manifest::bundled().unwrap();
        let catalog = VoiceCatalog::from_manifest(&manifest, Path::new("/models"));
        let chosen = catalog.choose(&BTreeMap::new()).unwrap();
        assert_eq!(
            ids(&chosen),
            [
                (Lang::Fr, "pocket-tts-fr-estelle".to_owned()),
                (Lang::En, "pocket-tts-en-azelma".to_owned()),
            ]
        );
        assert_eq!(
            chosen[&Lang::Fr].dir,
            Path::new("/models").join("pocket-tts-fr-estelle")
        );
        let vits = BTreeMap::from([(Lang::Fr, "vits-coqui-fr-css10".to_owned())]);
        let chosen = catalog.choose(&vits).unwrap();
        assert_eq!(chosen[&Lang::Fr].engine, VoiceEngine::Vits);
        assert_eq!(chosen[&Lang::En].id, "pocket-tts-en-azelma");
    }

    #[test]
    fn a_language_without_a_choice_gets_its_first_voice() {
        let catalog = catalog();
        let chosen = catalog.choose(&BTreeMap::new()).unwrap();
        assert_eq!(
            ids(&chosen),
            [(Lang::Fr, "fr-a".to_owned()), (Lang::En, "en-a".to_owned())]
        );
        let choices = BTreeMap::from([(Lang::Fr, "fr-b".to_owned())]);
        let chosen = catalog.choose(&choices).unwrap();
        assert_eq!(chosen[&Lang::Fr].id, "fr-b");
        assert_eq!(chosen[&Lang::En].id, "en-a");
    }

    #[test]
    fn an_unknown_voice_or_one_of_another_language_is_refused() {
        let unknown = BTreeMap::from([(Lang::Fr, "nope".to_owned())]);
        let error = catalog().choose(&unknown).unwrap_err();
        assert!(matches!(&error, VoiceSetupError::UnknownVoice { id } if id == "nope"));
        assert_eq!(error.to_string(), "unknown voice \"nope\"");
        let wrong = BTreeMap::from([(Lang::En, "fr-a".to_owned())]);
        assert!(matches!(
            catalog().choose(&wrong),
            Err(VoiceSetupError::WrongLanguage {
                lang: Lang::En,
                speaks: Lang::Fr,
                ..
            })
        ));
    }

    #[test]
    fn a_language_without_a_voice_is_left_out() {
        let catalog = VoiceCatalog::new(vec![voice("fr-a", Lang::Fr)]);
        let chosen = catalog.choose(&BTreeMap::new()).unwrap();
        assert!(!chosen.contains_key(&Lang::En));
    }
}
