//! The model manifest, `models.lock` (spec §6.8): for each model, where to
//! download its files, their size and their SHA-256.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use jarvis_protocol::ModelPart;

use crate::digest::Sha256Digest;
use crate::error::{ModelsError, Result};
use crate::voice::Voice;

#[cfg(test)]
mod names;

/// The manifest kept at the root of the repository, built into the crate.
pub const BUNDLED_MANIFEST: &str = include_str!("../../../models.lock");

/// The manifest's format version. Reading does not check it: a test holds
/// [`BUNDLED_MANIFEST`] to it.
pub const MANIFEST_VERSION: u32 = 1;

/// The model manifest: every model Jarvis or its benches can download.
///
/// Read from TOML with [`Manifest::from_toml`], which only types the text.
/// The rules a list must keep (version, names, addresses, sizes, duplicates,
/// voices) are held by this module's tests on [`BUNDLED_MANIFEST`], the only
/// list the application reads.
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
    /// Reads a manifest.
    ///
    /// # Errors
    ///
    /// [`ModelsError::Parse`] when the text is not a manifest: syntax,
    /// missing or unknown field, malformed digest.
    pub fn from_toml(text: &str) -> Result<Self> {
        Ok(toml::from_str(text)?)
    }

    /// The manifest of this repository, [`BUNDLED_MANIFEST`].
    ///
    /// # Errors
    ///
    /// As [`Manifest::from_toml`]; a test keeps the bundled one valid.
    pub fn bundled() -> Result<Self> {
        Self::from_toml(BUNDLED_MANIFEST)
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
}

impl Model {
    /// The folder this model is installed in under `models`:
    /// `<models>/<id>/`, the one layout downloads and readers share.
    #[must_use]
    pub fn dir_in(&self, models: &Path) -> PathBuf {
        models.join(&self.id)
    }
}

/// `https`, or `http` on the loopback interface only (tests, a local
/// mirror): the digest already guards the content, TLS keeps what is
/// downloaded private. A redirect is held to it at run time, since the
/// server chooses its address; the listed addresses, by a test.
#[cfg(any(feature = "download", test))]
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

#[cfg(test)]
mod tests;
