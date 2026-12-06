//! The SHA-256 digest of a model file, as the manifest writes it.

use std::fmt;
#[cfg(feature = "download")]
use std::fs::File;
#[cfg(feature = "download")]
use std::io::{self, Read as _};
#[cfg(feature = "download")]
use std::path::Path;
use std::str::FromStr;

use serde::{Deserialize, Serialize};
#[cfg(feature = "download")]
use sha2::{Digest as _, Sha256};

use crate::error::{ModelsError, Result};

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

#[cfg(feature = "download")]
impl Sha256Digest {
    /// The digest of what `hasher` was fed.
    pub(crate) fn of(hasher: Sha256) -> Self {
        Self(hasher.finalize().into())
    }
}

/// Hashes the first `len` bytes of the file at `path` (fewer if it is
/// shorter). Blocking: call it off the async runtime.
#[cfg(feature = "download")]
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
