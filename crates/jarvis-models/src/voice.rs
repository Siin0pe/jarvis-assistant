//! The voices of speech synthesis the manifest lists (JAR-99): a model
//! Jarvis speaks with says so in a `[models.voice]` table, with its
//! language. `jarvis-voice` builds its catalog of voices from them, so a
//! new voice is a manifest entry, never code.
//!
//! ```toml
//! [[models]]
//! id = "vits-coqui-fr-css10"
//! # …
//!
//! [models.voice]
//! lang = "fr"
//! engine = "vits"
//! speaker = 0
//! ```

use jarvis_protocol::Lang;
use serde::{Deserialize, Serialize};

use crate::manifest::{Manifest, Model};

/// How a model speaks: the language it reads and the engine that runs it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Voice {
    /// The language the voice reads. A voice reads one language.
    pub lang: Lang,
    /// The engine that runs the model.
    pub engine: VoiceEngine,
    /// The speaker id in the model: 0 for a model with a single speaker.
    pub speaker: u32,
}

/// The sherpa-onnx engines `jarvis-voice` runs a voice with. Only the ones
/// that read text without a GPL phonemizer (ADR-0032).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum VoiceEngine {
    /// A VITS model that reads characters, or phonemes from a lexicon
    /// (`lexicon.txt`), never through espeak-ng: its folder holds one
    /// `.onnx` file and `tokens.txt`.
    Vits,
}

impl Manifest {
    /// The models that are voices, with their voice, in the manifest's
    /// order.
    pub fn voices(&self) -> impl Iterator<Item = (&Model, &Voice)> {
        self.models
            .iter()
            .filter_map(|model| model.voice.as_ref().map(|voice| (model, voice)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MODEL: &str = r#"
        version = 1

        [[models]]
        id = "voice"
        description = "a voice"
        license = "MIT"
        homepage = "https://example.com"

        [[models.files]]
        name = "voice.tar.bz2"
        url = "https://example.com/voice.tar.bz2"
        size = 1
        sha256 = "9e2449e1087496d8d4caba907f23e0bd3f78d91fa552479bb9c23ac09cbb1fd6"
        unpack = "tar_bz2"
    "#;

    #[test]
    fn a_voice_is_read_with_its_language() {
        let manifest = Manifest::from_toml(&format!(
            "{MODEL}\n[models.voice]\nlang = \"en\"\nengine = \"vits\"\nspeaker = 3\n"
        ))
        .unwrap();
        let voices: Vec<_> = manifest.voices().collect();
        assert_eq!(voices.len(), 1);
        assert_eq!(voices[0].0.id, "voice");
        assert_eq!(
            *voices[0].1,
            Voice {
                lang: Lang::En,
                engine: VoiceEngine::Vits,
                speaker: 3
            }
        );
        assert_eq!(Manifest::from_toml(MODEL).unwrap().voices().count(), 0);
    }

    #[test]
    fn a_voice_jarvis_cannot_read_is_refused() {
        for voice in [
            // Unknown language, engine or field; a missing speaker.
            "lang = \"de\"\nengine = \"vits\"\nspeaker = 0",
            "lang = \"fr\"\nengine = \"piper\"\nspeaker = 0",
            "lang = \"fr\"\nengine = \"vits\"\nspeaker = 0\ndefault = true",
            "lang = \"fr\"\nengine = \"vits\"",
            "lang = \"fr\"\nengine = \"vits\"\nspeaker = -1",
        ] {
            let text = format!("{MODEL}\n[models.voice]\n{voice}\n");
            assert!(Manifest::from_toml(&text).is_err(), "{voice}");
        }
    }

    #[test]
    fn the_bundled_manifest_has_a_french_voice_and_no_english_one() {
        // ADR-0032: Coqui VITS CSS10 speaks French; the English voice waits
        // for the human's decision, so no model claims it.
        let manifest = Manifest::bundled().unwrap();
        let voices: Vec<_> = manifest
            .voices()
            .map(|(model, voice)| (model.id.as_str(), voice.lang))
            .collect();
        assert_eq!(voices, [("vits-coqui-fr-css10", Lang::Fr)]);
    }
}
