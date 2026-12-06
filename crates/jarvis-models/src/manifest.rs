//! The model manifest, `models.lock` (spec §6.8): for each model, where to
//! download its files, their size and their SHA-256.

use std::collections::HashSet;
use std::fmt;
use std::fs::File;
use std::io::{self, Read as _};
use std::path::Path;
use std::str::FromStr;

use serde::{Deserialize, Serialize};
use sha2::{Digest as _, Sha256};

use crate::error::{ModelsError, Result, io_error};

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

/// A SHA-256 digest, written as 64 lowercase hexadecimal digits.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Sha256Digest([u8; 32]);

impl Sha256Digest {
    /// The digest's 32 bytes.
    #[must_use]
    pub fn as_bytes(&self) -> &[u8; 32] {
        &self.0
    }
}

impl Sha256Digest {
    /// The digest of what `hasher` was fed.
    pub(crate) fn of(hasher: Sha256) -> Self {
        Self(hasher.finalize().into())
    }
}

/// Hashes the first `len` bytes of the file at `path` (fewer if it is
/// shorter). Blocking: call it off the async runtime.
pub(crate) fn hash_prefix(path: &Path, len: u64) -> io::Result<Sha256> {
    let mut hasher = Sha256::new();
    io::copy(&mut File::open(path)?.take(len), &mut hasher)?;
    Ok(hasher)
}

impl From<[u8; 32]> for Sha256Digest {
    fn from(bytes: [u8; 32]) -> Self {
        Self(bytes)
    }
}

impl FromStr for Sha256Digest {
    type Err = ModelsError;

    fn from_str(text: &str) -> Result<Self> {
        // Lowercase only: one spelling per digest, so a manifest diff shows
        // every change.
        if text.len() != 64 || !text.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')) {
            return Err(ModelsError::Invalid(format!(
                "SHA-256 {text:?} is not 64 lowercase hexadecimal digits"
            )));
        }
        let mut bytes = [0; 32];
        hex::decode_to_slice(text, &mut bytes)
            .map_err(|err| ModelsError::Invalid(format!("SHA-256 {text:?}: {err}")))?;
        Ok(Self(bytes))
    }
}

impl TryFrom<String> for Sha256Digest {
    type Error = ModelsError;

    fn try_from(text: String) -> Result<Self> {
        text.parse()
    }
}

impl From<Sha256Digest> for String {
    fn from(digest: Sha256Digest) -> Self {
        digest.to_string()
    }
}

impl fmt::Display for Sha256Digest {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&hex::encode(self.0))
    }
}

impl fmt::Debug for Sha256Digest {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Sha256Digest({self})")
    }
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
        Ok(())
    }
}

fn invalid(reason: String) -> ModelsError {
    ModelsError::Invalid(reason)
}

/// Names Windows keeps for devices, whatever the extension (`nul.txt`
/// too), compared without case.
const RESERVED_NAMES: [&str; 22] = [
    "con", "prn", "aux", "nul", "com1", "com2", "com3", "com4", "com5", "com6", "com7", "com8",
    "com9", "lpt1", "lpt2", "lpt3", "lpt4", "lpt5", "lpt6", "lpt7", "lpt8", "lpt9",
];

/// The letters a portable name may hold.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Letters {
    /// Lowercase only: a model id, which names a folder.
    Lowercase,
    /// Uppercase too: a file name inside a model's folder.
    AnyCase,
}

/// Whether `name` is a file or folder name on every system: ASCII
/// `letters`, digits, `.`, `_` and `-`, starting with a letter or a digit
/// (no separator, no `..`, no hidden file), not ending with `.` (Windows
/// drops it), and not a device name.
fn portable_name(name: &str, letters: Letters) -> bool {
    let letter = |b: u8| {
        b.is_ascii_lowercase()
            || b.is_ascii_digit()
            || (letters == Letters::AnyCase && b.is_ascii_uppercase())
    };
    let mut bytes = name.bytes();
    let stem = name
        .split_once('.')
        .map_or(name, |(stem, _)| stem)
        .to_ascii_lowercase();
    bytes.next().is_some_and(letter)
        && bytes.all(|b| letter(b) || matches!(b, b'.' | b'_' | b'-'))
        && !name.ends_with('.')
        && !RESERVED_NAMES.contains(&stem.as_str())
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
pub(crate) fn allowed_url(url: &reqwest::Url) -> bool {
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
    let parsed = reqwest::Url::parse(url)
        .map_err(|err| invalid(format!("model {id}: address {url:?}: {err}")))?;
    if allowed_url(&parsed) {
        Ok(())
    } else {
        Err(invalid(format!("model {id}: address {url:?} is not https")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DIGEST: &str = "9e2449e1087496d8d4caba907f23e0bd3f78d91fa552479bb9c23ac09cbb1fd6";

    #[test]
    fn a_digest_reads_back_as_written() {
        let digest: Sha256Digest = DIGEST.parse().unwrap();
        assert_eq!(digest.to_string(), DIGEST);
        assert_eq!(digest.as_bytes()[0], 0x9e);
    }

    #[test]
    fn a_digest_is_refused_unless_64_lowercase_hex_digits() {
        for text in [
            "",
            &DIGEST[1..],
            &format!("{DIGEST}0"),
            &DIGEST.to_uppercase(),
            &DIGEST.replace('9', "g"),
        ] {
            assert!(text.parse::<Sha256Digest>().is_err(), "{text:?} accepted");
        }
    }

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
