//! The SHA-256 digest of a model file, as the manifest writes it. A leaf:
//! it reports a malformed digest with its own error, so the crate's errors
//! can carry digests without the two modules importing each other.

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

/// A SHA-256 digest, written as 64 lowercase hexadecimal digits.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Sha256Digest([u8; 32]);

/// A digest that is not 64 lowercase hexadecimal digits.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("SHA-256 {0:?} is not 64 lowercase hexadecimal digits")]
pub struct BadDigest(String);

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
    type Err = BadDigest;

    fn from_str(text: &str) -> Result<Self, BadDigest> {
        // Lowercase only: one spelling per digest, so a manifest diff shows
        // every change.
        let bad = || BadDigest(text.to_owned());
        if text.len() != 64 || !text.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')) {
            return Err(bad());
        }
        let mut bytes = [0; 32];
        hex::decode_to_slice(text, &mut bytes).map_err(|_checked_above| bad())?;
        Ok(Self(bytes))
    }
}

impl TryFrom<String> for Sha256Digest {
    type Error = BadDigest;

    fn try_from(text: String) -> Result<Self, BadDigest> {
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

#[cfg(test)]
mod tests {
    use super::{BadDigest, Sha256Digest};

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
            assert_eq!(
                text.parse::<Sha256Digest>(),
                Err(BadDigest(text.to_owned())),
                "{text:?} accepted"
            );
        }
    }
}
