//! Errors of the manifest and of the downloads.

use std::io;
use std::path::PathBuf;

use crate::digest::{BadDigest, Sha256Digest};

/// Why reading the manifest or installing a model failed.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum ModelsError {
    /// The manifest is not valid TOML or does not match its type: syntax,
    /// missing or unknown field.
    #[error("invalid manifest: {0}")]
    Parse(#[from] toml::de::Error),
    /// The manifest parses but breaks a rule: an unknown version, a
    /// malformed digest, an unsafe name, a duplicate id.
    #[error("invalid manifest: {0}")]
    Invalid(String),
    /// A model asked for is not in the manifest.
    #[error("unknown model {0}")]
    UnknownModel(String),
    /// A file or folder could not be read, written or created.
    #[error("cannot access {}: {source}", .path.display())]
    Io {
        /// The file or folder.
        path: PathBuf,
        /// The underlying error.
        #[source]
        source: io::Error,
    },
    /// Another download holds the lock of the destination folder.
    #[error("another download is running in {}", .0.display())]
    Busy(PathBuf),
    /// The disk has no room for what a model still needs, plus
    /// `RESERVE`: nothing was downloaded.
    #[error(
        "not enough free disk space in {}: {} needed, {} free",
        .folder.display(),
        size(*.needed),
        size(*.available)
    )]
    NotEnoughSpace {
        /// The folder the model goes to.
        folder: PathBuf,
        /// Bytes still to write, with the reserve.
        needed: u64,
        /// Bytes available on the disk.
        available: u64,
    },
    /// The request failed: connection, TLS, or the body was cut.
    #[cfg(feature = "download")]
    #[error("download of {url} failed: {source}")]
    Http {
        /// The address asked for.
        url: String,
        /// The underlying error, which keeps the client's cause.
        #[source]
        source: crate::download::http_error::HttpError,
    },
    /// The server answered with a status other than 200 or 206.
    #[error("download of {url} failed with HTTP status {status}")]
    HttpStatus {
        /// The address asked for.
        url: String,
        /// The status received.
        status: u16,
    },
    /// The server sent more bytes than the manifest says, or the body ended
    /// before it. A short file is kept, to resume it later.
    #[error("{name}: expected {expected} bytes, got {actual}")]
    SizeMismatch {
        /// The file.
        name: String,
        /// The size in the manifest.
        expected: u64,
        /// The bytes received.
        actual: u64,
    },
    /// The file received is not the one in the manifest. It is deleted.
    #[error("{name}: SHA-256 {actual} does not match the manifest's {expected}")]
    ChecksumMismatch {
        /// The file.
        name: String,
        /// The digest in the manifest.
        expected: Sha256Digest,
        /// The digest of the bytes received.
        actual: Sha256Digest,
    },
    /// An archive cannot be unpacked: unreadable, or an entry that is not a
    /// plain file or folder under one top folder.
    #[error("cannot unpack {name}: {reason}")]
    Archive {
        /// The archive.
        name: String,
        /// What is wrong.
        reason: String,
    },
}

/// A size for a person: gigabytes with one decimal, megabytes above 1 MiB,
/// else bytes.
fn size(bytes: u64) -> String {
    const MIB: u64 = 1024 * 1024;
    const GIB: u64 = 1024 * MIB;
    if bytes >= GIB {
        let tenths = u128::from(bytes) * 10 / u128::from(GIB);
        format!("{}.{} GB", tenths / 10, tenths % 10)
    } else if bytes >= MIB {
        format!("{} MB", bytes / MIB)
    } else {
        format!("{bytes} bytes")
    }
}

/// Result of the operations of this crate.
pub type Result<T, E = ModelsError> = std::result::Result<T, E>;

/// Wraps an I/O error with the path it is about.
pub(crate) fn io_error(path: impl Into<PathBuf>) -> impl FnOnce(io::Error) -> ModelsError {
    let path = path.into();
    move |source| ModelsError::Io { path, source }
}

/// A malformed digest is a manifest that breaks a rule.
impl From<BadDigest> for ModelsError {
    fn from(err: BadDigest) -> Self {
        Self::Invalid(err.to_string())
    }
}
