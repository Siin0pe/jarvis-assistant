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
//! name = "Coqui CSS10"
//! lang = "fr"
//! engine = "vits"
//! speaker = 0
//! ```

use jarvis_protocol::Lang;
use serde::{Deserialize, Serialize};

/// How a model speaks: the language it reads and the engine that runs it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Voice {
    /// The name the settings show, as « Estelle » (`voice.list`, JAR-171):
    /// written in the manifest, never made from the model's id.
    pub name: String,
    /// The language the voice reads. A voice reads one language.
    pub lang: Lang,
    /// The engine that runs the model.
    pub engine: VoiceEngine,
    /// The speaker id in the model: 0 for a model with a single speaker.
    pub speaker: u32,
}

/// The engines that run a voice. Only the ones that read text without a
/// GPL phonemizer (ADR-0032, ADR-0042).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum VoiceEngine {
    /// A VITS model that reads characters, or phonemes from a lexicon
    /// (`lexicon.txt`), never through espeak-ng: its folder holds one
    /// `.onnx` file and `tokens.txt`.
    Vits,
    /// Kyutai's Pocket TTS, which reads text through its own tokenizer:
    /// its folder holds `model.safetensors`, `tokenizer.json` and one
    /// predefined voice state, `<voice>.safetensors` (ADR-0042). `jarvis-voice`
    /// runs it through Kyutai's own model code, vendored in `vendor/`
    /// (JAR-128).
    Pocket,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_voice_is_read_with_its_language() {
        let voice: Voice =
            toml::from_str("name = \"Ann\"\nlang = \"en\"\nengine = \"vits\"\nspeaker = 3\n")
                .unwrap();
        assert_eq!(
            voice,
            Voice {
                name: "Ann".to_owned(),
                lang: Lang::En,
                engine: VoiceEngine::Vits,
                speaker: 3
            }
        );
    }

    #[test]
    fn a_pocket_voice_is_read() {
        let voice: Voice =
            toml::from_str("name = \"E\"\nlang = \"fr\"\nengine = \"pocket\"\nspeaker = 0\n")
                .unwrap();
        assert_eq!(voice.engine, VoiceEngine::Pocket);
    }

    #[test]
    fn a_voice_jarvis_cannot_read_is_refused() {
        for voice in [
            // Unknown language, engine or field; a missing speaker or name.
            "name = \"A\"\nlang = \"de\"\nengine = \"vits\"\nspeaker = 0",
            "name = \"A\"\nlang = \"fr\"\nengine = \"piper\"\nspeaker = 0",
            "name = \"A\"\nlang = \"fr\"\nengine = \"vits\"\nspeaker = 0\ndefault = true",
            "name = \"A\"\nlang = \"fr\"\nengine = \"vits\"",
            "name = \"A\"\nlang = \"fr\"\nengine = \"vits\"\nspeaker = -1",
            "lang = \"fr\"\nengine = \"vits\"\nspeaker = 0",
        ] {
            assert!(toml::from_str::<Voice>(voice).is_err(), "{voice}");
        }
    }
}
