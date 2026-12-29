//! Why a file operation was not done.

use std::io;
use std::path::PathBuf;

use bytesize::ByteSize;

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
    #[error(
        "you do not see {path:?}: it is an image of the kind {kind}, and only PNG, JPEG, WebP and \
         BMP can be opened. The user can save it as one of them"
    )]
    NotShown {
        /// The file.
        path: PathBuf,
        /// Its kind, a MIME type.
        kind: &'static str,
    },
    /// An image that would take too much memory once decoded.
    #[error(
        "{0:?} is an image with too many pixels to be opened. The user can save a smaller copy of \
         it"
    )]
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
    /// A long file would lose more than half of its text.
    #[error(
        "nothing was written: {0:?} is long, and would lose more than half of its text. You may \
         have read only a part of it. Do not delete it: tell the user, and offer to write the new \
         text in another file"
    )]
    LosesText(PathBuf),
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
    #[error(
        "{0:?} was not deleted: it holds files, and it was empty when its deletion was \
         checked. Call files.delete on it again, alone, so that the user is asked"
    )]
    NotEmpty(PathBuf),
    /// The user approved a folder with its content, and something else is
    /// there now: nothing is deleted.
    #[error("{0:?} was not deleted: it is no longer the folder the user approved")]
    NoLongerAFolder(PathBuf),
    /// The recycle bin does not take the folder, which is still there.
    #[error(
        "{path:?} is still there: it holds files and the recycle bin did not take it ({source})"
    )]
    NoBin {
        /// The folder, still there.
        path: PathBuf,
        /// The system's reason.
        source: io::Error,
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
