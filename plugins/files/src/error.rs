//! Why a file operation was not done.

use std::io;
use std::path::{Path, PathBuf};

use bytesize::ByteSize;
use serde_json::json;

/// A refused or failed operation, as the model reads it.
#[derive(Debug, thiserror::Error)]
pub enum FilesError {
    /// The system did not list its drives.
    #[error("the drives could not be read: {0}")]
    Drives(#[source] Box<dyn std::error::Error + Send + Sync>),
    /// Not an absolute path free of `..`.
    #[error("{0:?} is not an absolute path without '..'")]
    NotAbsolute(String),
    /// A canonical path is never a link: it appeared after the check.
    #[error("{0:?} is a symbolic link")]
    Link(PathBuf),
    /// Nothing at the path; `near` holds the closest paths of the nearest
    /// folder that exists, for the model to try again.
    #[error("{} does not exist{}", path.display(), near_list(near))]
    Missing {
        /// The path asked for.
        path: PathBuf,
        /// The closest existing paths, best first.
        near: Vec<String>,
    },
    /// A folder, a device or a pipe where a file is needed.
    #[error("{0:?} is not a regular file")]
    NotAFile(PathBuf),
    /// Over the limit of what is read or written.
    #[error("{path:?} is too large: {} at most", ByteSize(*max))]
    TooLarge {
        /// The file.
        path: PathBuf,
        /// The limit, in bytes.
        max: u64,
    },
    /// An image of a kind the model is not given.
    #[error("{}", image_kind_not_shown(.path, .kind))]
    NotShown {
        /// The file.
        path: PathBuf,
        /// Its kind, a MIME type.
        kind: &'static str,
    },
    /// An image that would take too much memory once decoded.
    #[error("{0:?} is an image with too many pixels to be opened")]
    TooManyPixels(PathBuf),
    /// An image that cannot be decoded.
    #[error("{path:?} is a damaged image: {source}")]
    Damaged {
        /// The file.
        path: PathBuf,
        /// What is wrong with it.
        source: image::ImageError,
    },
    /// Bytes that are not UTF-8 text, nor an image `files.read` shows.
    #[error("{0:?} is not UTF-8 text")]
    NotText(PathBuf),
    /// A document its reader cannot read.
    #[error("{path:?} could not be read as a document: {reason}")]
    Document {
        /// The file.
        path: PathBuf,
        /// What the reader found.
        reason: String,
    },
    /// An Office package that cannot be read.
    #[error(transparent)]
    Package(#[from] jarvis_ooxml::Error),
    /// Nobody waits for the call any more.
    #[error("cancelled")]
    Cancelled,
    /// A long file would lose more than half of its text.
    #[error("{}", not_written(.0, "the file is long, and would lose more than half of its text"))]
    LosesText(PathBuf),
    /// A text to write under the name of an image or of a document.
    #[error("{}", not_written(.0, "a file of this kind is not plain text: it would not open"))]
    NotPlainText(PathBuf),
    /// The passage to replace is not in the file.
    #[error("{}", not_written(.0, "the passage is not in the file"))]
    NoPassage(PathBuf),
    /// The passage to replace could be one of several.
    #[error("{}", not_written(.0, "the passage is in the file more than once"))]
    ManyPassages(PathBuf),
    /// The file is marked read-only.
    #[error("{0:?} is read-only")]
    ReadOnly(PathBuf),
    /// Nothing is ever overwritten by a rename or a move.
    #[error("{0:?} already exists")]
    Exists(PathBuf),
    /// A rename takes a bare name, never a path.
    #[error("{0:?} is not a file name")]
    NotAName(String),
    /// Two renames of one call name the same file.
    #[error("{0:?} is named twice")]
    Twice(String),
    /// Nothing to search for or to rename.
    #[error("{0} is empty")]
    Empty(&'static str),
    /// The system refused.
    #[error("{path:?}: {source}")]
    Io {
        /// The path the system was asked about.
        path: PathBuf,
        /// The system's reason.
        source: io::Error,
    },
    /// The folder holds something, and the gate saw an empty one: nothing is
    /// deleted.
    #[error("{}", not_empty(.0))]
    NotEmpty(PathBuf),
    /// The user approved a folder with its content, and something else is
    /// there now: nothing is deleted.
    #[error("{0:?} was not deleted: it is no longer the folder the user approved")]
    NoLongerAFolder(PathBuf),
    /// The recycle bin does not take the folder or the file, which is still
    /// there.
    #[error("{path:?} is still there, unchanged: the recycle bin did not take it ({source})")]
    NoBin {
        /// The folder or the file, still there.
        path: PathBuf,
        /// The system's reason.
        source: io::Error,
    },
    /// The recycle bin did not keep the previous version of a file, which was
    /// put back.
    #[error("{path:?} is unchanged: the recycle bin did not keep its previous version ({reason})")]
    NotKept {
        /// The file, as it was.
        path: PathBuf,
        /// What the bin did.
        reason: String,
    },
    /// The new version of a file took no place, and the previous one could
    /// not leave the recycle bin.
    #[error("{path:?} was not written, and its previous version is in the recycle bin: {source}")]
    LeftInBin {
        /// The file's path.
        path: PathBuf,
        /// Why the new version was not put there.
        source: Box<FilesError>,
    },
    /// The plugin's journal is not one this build can read.
    #[error("{path:?} is not a readable journal: {reason}")]
    Unreadable {
        /// The file.
        path: PathBuf,
        /// What is wrong with it.
        reason: String,
    },
    /// A batch stopped part way.
    #[error("{done} renamed, then {source}")]
    Partly {
        /// How many renames were done.
        done: usize,
        /// Why the next one was not.
        source: Box<FilesError>,
    },
}

fn image_kind_not_shown(path: &Path, kind: &str) -> String {
    json!({
        "reason": "an image of this kind cannot be opened",
        "path": path.to_string_lossy(),
        "kind": kind,
        "openedKinds": ["image/png", "image/jpeg", "image/webp", "image/bmp"],
    })
    .to_string()
}

fn not_written(path: &Path, reason: &str) -> String {
    json!({ "written": false, "reason": reason, "path": path.to_string_lossy() }).to_string()
}

fn not_empty(path: &Path) -> String {
    json!({ "deleted": false, "reason": "not_empty", "path": path.to_string_lossy() }).to_string()
}

/// `near` as the model reads it after the error.
fn near_list(near: &[String]) -> String {
    if near.is_empty() {
        return String::new();
    }
    format!(". Closest: {}", near.join(", "))
}

impl FilesError {
    pub(crate) fn io(path: impl Into<PathBuf>) -> impl FnOnce(io::Error) -> Self {
        let path = path.into();
        move |source| Self::Io { path, source }
    }
}
