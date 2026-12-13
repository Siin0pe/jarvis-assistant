//! The model manifest, `models.lock` (spec §6.8): for each model, where to
//! download its files, their size and their SHA-256.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use jarvis_protocol::ModelPart;

use crate::digest::Sha256Digest;
use crate::error::{ModelsError, Result, io_error};
use crate::voice::Voice;

mod names;

use names::{Letters, portable_name};

/// The manifest kept at the root of the repository, built into the crate.
pub const BUNDLED_MANIFEST: &str = include_str!("../../../models.lock");

/// The only manifest format this crate reads.
pub const MANIFEST_VERSION: u32 = 1;

/// The model manifest: every model Jarvis or its benches can download.
///
/// Read from TOML with [`Manifest::from_toml`], which refuses an unknown
/// field, an unknown version, a malformed digest and an unsafe name.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Manifest {
    /// Format version, [`MANIFEST_VERSION`].
    pub version: u32,
    /// The models, in the manifest's order.
    #[serde(default)]
    pub models: Vec<Model>,
}

/// One model: a folder `<models>/<id>/` made of one or more files.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Model {
    /// The model's folder name: lowercase letters, digits, `.`, `_` and `-`.
    pub id: String,
    /// What the model is and what uses it.
    pub description: String,
    /// The model's license, as its publisher states it.
    pub license: String,
    /// The model's home page, where the license can be checked.
    pub homepage: String,
    /// The files to download. An archive is the model's only file.
    pub files: Vec<ModelFile>,
    /// The voice of speech synthesis this model is, if Jarvis speaks with
    /// it (`[models.voice]`): always with the part `voice`, so every voice
    /// the settings list is one the application installs itself. A model a
    /// bench only measures has none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub voice: Option<Voice>,
    /// What this model is for in Jarvis, when the application installs it
    /// itself, at first start or when its SHA-256 changes (`app`):
    /// `listening`, `voice` (with a `[models.voice]` table), `language` or
    /// `vision`. A model only the benches use has none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub app: Option<ModelPart>,
}

/// One file to download.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ModelFile {
    /// The file's name in the model's folder, or the archive's name.
    pub name: String,
    /// Where to download it: `https`, or `http` on the loopback interface
    /// only (tests, a local mirror).
    pub url: String,
    /// Its size in bytes.
    pub size: u64,
    /// Its SHA-256.
    pub sha256: Sha256Digest,
    /// How to unpack it; absent for a file used as is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unpack: Option<Unpack>,
}

/// How an archive is unpacked into its model's folder.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Unpack {
    /// A tar archive compressed with bzip2, holding one top folder (as
    /// sherpa-onnx publishes its models). The top folder's content becomes
    /// the model's folder.
    TarBz2,
}

impl Manifest {
    /// Reads and checks a manifest.
    ///
    /// # Errors
    ///
    /// [`ModelsError::Parse`] when the text is not a manifest (syntax,
    /// missing or unknown field, malformed digest), [`ModelsError::Invalid`]
    /// when it breaks a rule: another version, an unsafe id or name, a
    /// duplicate, an address that is not `https`, an empty file, or an
    /// archive next to other files.
    pub fn from_toml(text: &str) -> Result<Self> {
        let manifest: Self = toml::from_str(text)?;
        manifest.validate()?;
        Ok(manifest)
    }

    /// The manifest of this repository, [`BUNDLED_MANIFEST`].
    ///
    /// # Errors
    ///
    /// As [`Manifest::from_toml`]; a test keeps the bundled one valid.
    pub fn bundled() -> Result<Self> {
        Self::from_toml(BUNDLED_MANIFEST)
    }

    /// Reads and checks the manifest at `path`.
    ///
    /// Blocking: it reads the file and the whole manifest before it answers,
    /// so an async caller runs it on a blocking thread.
    ///
    /// # Errors
    ///
    /// [`ModelsError::Io`] when the file cannot be read, else as
    /// [`Manifest::from_toml`].
    pub fn load(path: &Path) -> Result<Self> {
        let text = std::fs::read_to_string(path).map_err(io_error(path))?;
        Self::from_toml(&text)
    }

    /// The model with this id.
    ///
    /// # Errors
    ///
    /// [`ModelsError::UnknownModel`] when no model has this id.
    pub fn model(&self, id: &str) -> Result<&Model> {
        self.models
            .iter()
            .find(|model| model.id == id)
            .ok_or_else(|| ModelsError::UnknownModel(id.to_owned()))
    }

    /// The models the application installs itself (an `app` part),
    /// in the manifest's order.
    pub fn needed(&self) -> impl Iterator<Item = (&Model, ModelPart)> {
        self.models
            .iter()
            .filter_map(|model| model.app.map(|part| (model, part)))
    }

    /// The models that are voices (a `[models.voice]` table), with
    /// their voice, in the manifest's order.
    pub fn voices(&self) -> impl Iterator<Item = (&Model, &Voice)> {
        self.models
            .iter()
            .filter_map(|model| model.voice.as_ref().map(|voice| (model, voice)))
    }

    /// Checks what the types cannot express.
    fn validate(&self) -> Result<()> {
        if self.version != MANIFEST_VERSION {
            return Err(invalid(format!(
                "version {} is not {MANIFEST_VERSION}",
                self.version
            )));
        }
        let mut ids = HashSet::new();
        for model in &self.models {
            check_id(&model.id)?;
            if !ids.insert(model.id.as_str()) {
                return Err(invalid(format!("model {} is listed twice", model.id)));
            }
            model.validate()?;
        }
        Ok(())
    }
}

impl Model {
    /// The folder this model is installed in under `models`:
    /// `<models>/<id>/`, the one layout downloads and readers share.
    #[must_use]
    pub fn dir_in(&self, models: &Path) -> PathBuf {
        models.join(&self.id)
    }

    fn validate(&self) -> Result<()> {
        let id = &self.id;
        if self.files.is_empty() {
            return Err(invalid(format!("model {id} has no file")));
        }
        if self.files.len() > 1 && self.files.iter().any(|file| file.unpack.is_some()) {
            // An archive becomes the whole model folder: another file would
            // be lost when it is unpacked.
            return Err(invalid(format!(
                "model {id}: an archive must be the model's only file"
            )));
        }
        // A voice the settings list is one the application installs: a
        // voice it never downloads would be shown and never usable.
        if (self.app == Some(ModelPart::Voice)) != self.voice.is_some() {
            return Err(invalid(format!(
                "model {id}: the part voice goes with a [models.voice] table, and only it"
            )));
        }
        let mut names = HashSet::new();
        for file in &self.files {
            check_name(id, &file.name)?;
            // Without case: `Tokens.txt` and `tokens.txt` are one file on
            // Windows and macOS.
            if !names.insert(file.name.to_ascii_lowercase()) {
                return Err(invalid(format!(
                    "model {id}: {} is listed twice",
                    file.name
                )));
            }
            check_url(id, &file.url)?;
            if file.size == 0 {
                return Err(invalid(format!("model {id}: {} is empty", file.name)));
            }
        }
        if self
            .voice
            .as_ref()
            .is_some_and(|voice| voice.name.trim().is_empty())
        {
            return Err(invalid(format!("model {id}: the voice has no name")));
        }
        Ok(())
    }
}

fn invalid(reason: String) -> ModelsError {
    ModelsError::Invalid(reason)
}

/// A model id is its folder's name: lowercase.
fn check_id(id: &str) -> Result<()> {
    if portable_name(id, Letters::Lowercase) {
        Ok(())
    } else {
        Err(invalid(format!(
            "model id {id:?} is not a portable lowercase folder name"
        )))
    }
}

/// A file name stays in its model's folder.
fn check_name(id: &str, name: &str) -> Result<()> {
    if portable_name(name, Letters::AnyCase) {
        Ok(())
    } else {
        Err(invalid(format!(
            "model {id}: file name {name:?} is not a portable file name"
        )))
    }
}

/// `https`, or `http` on the loopback interface only (tests, a local
/// mirror): the digest already guards the content, TLS keeps what is
/// downloaded private. Redirects are held to the same rule.
pub(crate) fn allowed_url(url: &url::Url) -> bool {
    let loopback = match url.host() {
        Some(url::Host::Ipv4(ip)) => ip.is_loopback(),
        Some(url::Host::Ipv6(ip)) => ip.is_loopback(),
        Some(url::Host::Domain(name)) => name == "localhost",
        None => false,
    };
    match url.scheme() {
        "https" => url.host().is_some(),
        "http" => loopback,
        _ => false,
    }
}

fn check_url(id: &str, url: &str) -> Result<()> {
    let parsed = url::Url::parse(url)
        .map_err(|err| invalid(format!("model {id}: address {url:?}: {err}")))?;
    if allowed_url(&parsed) {
        Ok(())
    } else {
        Err(invalid(format!("model {id}: address {url:?} is not https")))
    }
}

#[cfg(test)]
mod tests {
    use crate::voice::VoiceEngine;
    use jarvis_protocol::Lang;

    use super::*;

    const DIGEST: &str = "9e2449e1087496d8d4caba907f23e0bd3f78d91fa552479bb9c23ac09cbb1fd6";

    #[test]
    fn the_bundled_manifest_is_valid() {
        let manifest = Manifest::bundled().unwrap();
        assert_eq!(manifest.version, MANIFEST_VERSION);
        assert_ne!(manifest.models.len(), 0);
    }

    /// A valid manifest with one model, after replacing `old` with `new`.
    fn manifest_with(old: &str, new: &str) -> Result<Manifest> {
        let text = format!(
            r#"
            version = 1
            [[models]]
            id = "silero-vad-v5"
            description = "VAD"
            license = "MIT"
            homepage = "https://example.com"
            [[models.files]]
            name = "silero_vad.onnx"
            url = "https://example.com/silero_vad.onnx"
            size = 10
            sha256 = "{DIGEST}"
            "#
        );
        assert!(text.contains(old), "{old:?} is not in the manifest");
        Manifest::from_toml(&text.replacen(old, new, 1))
    }

    #[test]
    fn a_valid_manifest_is_read() {
        let manifest = manifest_with("", "").unwrap();
        let file = &manifest.models[0].files[0];
        assert_eq!(file.size, 10);
        assert_eq!(file.unpack, None);
        assert_eq!(file.sha256.to_string(), DIGEST);
    }

    #[test]
    fn a_broken_rule_is_refused() {
        let cases = [
            ("version = 1", "version = 2"),
            ("id = \"silero-vad-v5\"", "id = \"../models\""),
            ("id = \"silero-vad-v5\"", "id = \"Silero\""),
            ("id = \"silero-vad-v5\"", "id = \"\""),
            (
                "name = \"silero_vad.onnx\"",
                "name = \"../silero_vad.onnx\"",
            ),
            ("name = \"silero_vad.onnx\"", "name = \".hidden\""),
            ("name = \"silero_vad.onnx\"", "name = \"model.\""),
            ("name = \"silero_vad.onnx\"", "name = \"NUL.txt\""),
            ("id = \"silero-vad-v5\"", "id = \"com1\""),
            ("id = \"silero-vad-v5\"", "id = \"vad.\""),
            ("name = \"silero_vad.onnx\"", "name = 'a\\b.onnx'"),
            ("https://example.com/silero", "http://example.com/silero"),
            ("https://example.com/silero", "file:///etc/silero"),
            ("https://example.com/silero", "not an address"),
            ("size = 10", "size = 0"),
            ("size = 10", "size = -1"),
            ("sha256 = \"", "sha256 = \"0"),
            ("license = \"MIT\"", "license = \"MIT\"\ncolor = \"red\""),
            ("size = 10", "size = 10\nunpack = \"zip\""),
        ];
        for (old, new) in cases {
            assert!(manifest_with(old, new).is_err(), "{new:?} accepted");
        }
    }

    #[test]
    fn http_is_allowed_on_the_loopback_interface_only() {
        for host in ["127.0.0.1:8080", "localhost", "[::1]:9000"] {
            let url = format!("http://{host}/silero");
            assert!(
                manifest_with("https://example.com/silero", &url).is_ok(),
                "{url}"
            );
        }
    }

    #[test]
    fn duplicates_and_an_archive_with_other_files_are_refused() {
        let model = "
            [[models]]
            id = \"a\"
            description = \"A\"
            license = \"MIT\"
            homepage = \"https://example.com\"
        ";
        let file = format!(
            "
            [[models.files]]
            name = \"a.onnx\"
            url = \"https://example.com/a.onnx\"
            size = 1
            sha256 = \"{DIGEST}\"
            "
        );
        let archive = format!("{file}unpack = \"tar_bz2\"\n");
        let cases = [
            format!("{model}{file}{model}{file}"),
            format!("{model}{file}{file}"),
            format!("{model}{file}{}", file.replace("a.onnx", "A.onnx")),
            format!("{model}{archive}{}", file.replace("a.onnx", "b.onnx")),
            model.to_owned(),
        ];
        for case in cases {
            let text = format!("version = 1\n{case}");
            assert!(Manifest::from_toml(&text).is_err(), "accepted:\n{text}");
        }
        let ok = format!("version = 1\n{model}{archive}");
        assert_eq!(
            Manifest::from_toml(&ok).unwrap().models[0].files[0].unpack,
            Some(Unpack::TarBz2)
        );
    }

    /// The model of `manifest_with` as a voice named `name`, with `app`
    /// (a line, or nothing).
    fn voice_model(app: &str, name: &str) -> Result<Manifest> {
        let homepage = "homepage = \"https://example.com\"";
        manifest_with(
            homepage,
            &format!(
                "{homepage}\n{app}\n[models.voice]\nname = \"{name}\"\nlang = \"en\"\nengine = \"pocket\"\nspeaker = 3"
            ),
        )
    }

    #[test]
    fn the_voices_are_the_models_with_a_voice_table() {
        let manifest = voice_model("app = \"voice\"", "Ann").unwrap();
        let voices: Vec<_> = manifest
            .voices()
            .map(|(model, voice)| (model.id.as_str(), voice.lang, voice.speaker))
            .collect();
        assert_eq!(voices, [("silero-vad-v5", Lang::En, 3)]);
        assert_eq!(manifest_with("", "").unwrap().voices().count(), 0);
        // The settings show the name: a blank one is refused.
        assert!(voice_model("app = \"voice\"", " ").is_err());
    }

    #[test]
    fn a_voice_is_always_one_the_application_installs() {
        // Listed in the settings, a voice nobody downloads could never be
        // chosen: without the part voice, the manifest is refused.
        assert!(matches!(
            voice_model("", "Ann"),
            Err(ModelsError::Invalid(reason)) if reason.contains("part voice")
        ));
        assert!(voice_model("app = \"language\"", "Ann").is_err());
        let homepage = "homepage = \"https://example.com\"";
        assert!(manifest_with(homepage, &format!("{homepage}\napp = \"voice\"")).is_err());
        assert!(manifest_with(homepage, &format!("{homepage}\napp = \"language\"")).is_ok());
        let manifest = Manifest::bundled().unwrap();
        for (model, _) in manifest.voices() {
            assert_eq!(model.app, Some(ModelPart::Voice), "{}", model.id);
        }
    }

    #[test]
    fn the_bundled_manifest_speaks_pocket_in_each_language() {
        // ADR-0042: Pocket TTS speaks French (estelle) and English
        // (azelma), each language's default.
        let manifest = Manifest::bundled().unwrap();
        let voices: Vec<_> = manifest
            .voices()
            .map(|(model, voice)| (model.id.as_str(), voice.lang, voice.engine))
            .collect();
        assert_eq!(
            voices,
            [
                ("pocket-tts-fr-estelle", Lang::Fr, VoiceEngine::Pocket),
                ("pocket-tts-en-azelma", Lang::En, VoiceEngine::Pocket),
            ]
        );
    }

    #[test]
    fn a_model_is_found_by_id() {
        let manifest = Manifest::bundled().unwrap();
        let first = &manifest.models[0];
        assert_eq!(manifest.model(&first.id).unwrap(), first);
        assert!(matches!(
            manifest.model("no-such-model"),
            Err(ModelsError::UnknownModel(id)) if id == "no-such-model"
        ));
    }
}
