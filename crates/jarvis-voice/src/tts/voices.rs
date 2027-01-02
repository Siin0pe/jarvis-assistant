//! The catalogue of voices: the models of `models.lock` that are
//! voices, each with its language, and the choice of one voice per
//! language from `CoreSettings.voices`.
//!
//! The catalogue holds no voice of its own: a language is spoken only when
//! the manifest lists a voice for it. A language without one gets
//! [`TtsError::NoVoice`](crate::TtsError::NoVoice) at synthesis, never
//! another language's voice.

use std::collections::BTreeMap;
use std::path::PathBuf;

use jarvis_protocol::{Lang, VoiceEngine, VoiceModelSpec};

/// One voice of the catalogue.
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
    /// A path is not UTF-8, which Pocket TTS's model code needs.
    #[error("path is not UTF-8: {}", .0.display())]
    Path(PathBuf),
    /// A Pocket TTS voice's folder holds no voice state, or several: the
    /// `.safetensors` file of the voice besides `model.safetensors`.
    #[error("{} must hold exactly one voice state (.safetensors) besides model.safetensors", .0.display())]
    VoiceState(PathBuf),
    /// Pocket TTS's model code refused the voice's files (ADR-0244).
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
    /// The voices resolved by a [`VoiceModels`](jarvis_protocol::VoiceModels) port.
    #[must_use]
    pub fn from_specs(specs: Vec<VoiceModelSpec>) -> Self {
        Self {
            voices: specs
                .into_iter()
                .map(|spec| CatalogVoice {
                    id: spec.id,
                    lang: spec.lang,
                    engine: spec.engine,
                    speaker: spec.speaker,
                    dir: spec.dir,
                })
                .collect(),
        }
    }

    /// A catalogue of these voices, in this order: a voice declared outside
    /// `models.lock`, such as a test's.
    #[must_use]
    pub fn new(voices: Vec<CatalogVoice>) -> Self {
        Self { voices }
    }

    fn voice(&self, id: &str) -> Option<&CatalogVoice> {
        self.voices.iter().find(|voice| voice.id == id)
    }

    /// The voice of each language: the one `choices` names, else the
    /// language's first voice. A choice that names no voice of the catalogue
    /// (a voice `models.lock` does not list, kept in `config.toml`) gets
    /// the language's first voice too: the user hears the default voice,
    /// never silence. A language the catalogue has no voice for is left out.
    ///
    /// # Errors
    ///
    /// [`VoiceSetupError::WrongLanguage`] when a choice reads another
    /// language.
    pub fn choose(
        &self,
        choices: &BTreeMap<Lang, String>,
    ) -> Result<BTreeMap<Lang, &CatalogVoice>, VoiceSetupError> {
        let mut chosen = BTreeMap::new();
        for (lang, id) in choices {
            let Some(voice) = self.voice(id) else {
                tracing::warn!(?lang, voice = %id, "voice not in the catalog: the default one speaks");
                continue;
            };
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
    use super::{
        BTreeMap, CatalogVoice, Lang, PathBuf, VoiceCatalog, VoiceEngine, VoiceSetupError,
    };

    fn voice(id: &str, lang: Lang) -> CatalogVoice {
        CatalogVoice {
            id: id.to_owned(),
            lang,
            engine: VoiceEngine::Pocket,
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
    fn the_bundled_catalog_speaks_pocket_in_each_language() {
        use std::path::Path;

        use jarvis_models::ManifestVoiceModels;
        use jarvis_protocol::VoiceModels as _;

        // ADR-0244: Pocket TTS is each language's default voice.
        let specs = ManifestVoiceModels::bundled("/models").voices().unwrap();
        let catalog = VoiceCatalog::from_specs(specs);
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
        assert!(
            chosen
                .values()
                .all(|voice| voice.engine == VoiceEngine::Pocket)
        );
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
    fn a_voice_the_catalog_does_not_list_gives_the_default_voice() {
        let unknown =
            BTreeMap::from([(Lang::Fr, "nope".to_owned()), (Lang::En, "en-a".to_owned())]);
        let catalog = catalog();
        let chosen = catalog.choose(&unknown).unwrap();
        assert_eq!(
            ids(&chosen),
            [(Lang::Fr, "fr-a".to_owned()), (Lang::En, "en-a".to_owned())]
        );
    }

    #[test]
    fn a_voice_of_another_language_is_refused() {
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
