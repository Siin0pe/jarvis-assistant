//! The GGUF file the user brings (`profile.add`, JAR-265): a path on their
//! disk, resolved to its canonical form and checked to be a GGUF model by its
//! header, then kept where it is. The disk is read through the
//! [`ModelFiles`] port (JAR-312); the rules stay here. The reading blocks,
//! so the caller runs it on the blocking pool.

use std::path::Path;

use jarvis_protocol::{CommandError, ModelFileError, ModelFiles, ModelProfile};

/// The versions of the GGUF format llama.cpp reads (`gguf.h`: 2 and 3; the
/// first, 1, is refused by ggml).
const GGUF_VERSIONS: [u32; 2] = [2, 3];

/// The bytes a GGUF header is read from: the magic `GGUF`, then the version.
const HEADER_LEN: usize = 8;

/// The profile of the GGUF file at `path`, once it is checked: an absolute
/// path to a readable file, resolved through links and `..` to its canonical
/// form (the profile keeps that path, never the one typed), whose header is
/// `GGUF` followed by a version llama.cpp reads. Nothing is copied.
///
/// # Errors
///
/// [`CommandError::NotAGguf`] when the file's header is not a GGUF one, and
/// [`CommandError::InvalidArgument`] when the path is not absolute, does not
/// resolve to a file, or cannot be read.
pub(crate) fn checked(files: &dyn ModelFiles, path: &str) -> Result<ModelProfile, CommandError> {
    if !Path::new(path).is_absolute() {
        return Err(refused("the model path must be absolute"));
    }
    // The canonical path, case as the disk has it, is what is checked,
    // recorded and launched (AGENTS.md: a path is compared canonical).
    let head = files.head(path, HEADER_LEN).map_err(|error| {
        if error == ModelFileError::Unreadable {
            tracing::warn!(%error, "cannot read the model the user brought");
        }
        refused(&error.to_string())
    })?;
    let not_a_gguf = || CommandError::NotAGguf {
        path: path.to_owned(),
    };
    // A shorter file is no GGUF: checked before the header is cut in two.
    let header: [u8; HEADER_LEN] = head
        .bytes
        .get(..HEADER_LEN)
        .and_then(|bytes| bytes.try_into().ok())
        .ok_or_else(not_a_gguf)?;
    let (magic, version) = header.split_at(4);
    let version = <[u8; 4]>::try_from(version).map_or(0, u32::from_le_bytes);
    if magic != b"GGUF" || !GGUF_VERSIONS.contains(&version) {
        return Err(not_a_gguf());
    }
    Ok(ModelProfile::custom(&head.canonical))
}

fn refused(reason: &str) -> CommandError {
    CommandError::InvalidArgument {
        reason: reason.to_owned(),
    }
}
