//! The GGUF file the user brings (`profile.add`, JAR-265): a path on their
//! disk, resolved to its canonical form and checked to be a GGUF model by its
//! header, then kept where it is. The reading blocks, so the caller runs it
//! on the blocking pool.

use std::io::Read;
use std::path::Path;

use jarvis_protocol::{CommandError, ModelProfile};

/// The versions of the GGUF format llama.cpp reads (`gguf.h`: 2 and 3; the
/// first, 1, is refused by ggml).
const GGUF_VERSIONS: [u32; 2] = [2, 3];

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
pub(crate) fn checked(path: &str) -> Result<ModelProfile, CommandError> {
    if !Path::new(path).is_absolute() {
        return Err(refused("the model path must be absolute"));
    }
    // The canonical path, case as the disk has it, is what is checked,
    // recorded and launched (AGENTS.md: a path is compared canonical).
    let Ok(file) = soft_canonicalize::soft_canonicalize(path) else {
        return Err(refused("the model path cannot be resolved"));
    };
    if !file.is_file() {
        return Err(refused("the model path is not a file"));
    }
    let mut header = [0_u8; 8];
    let read = std::fs::File::open(&file).and_then(|mut open| {
        // A shorter file is no GGUF: it is not an I/O failure.
        let mut filled = 0;
        while filled < header.len() {
            match open.read(&mut header[filled..])? {
                0 => break,
                n => filled += n,
            }
        }
        Ok(filled)
    });
    let filled = match read {
        Ok(filled) => filled,
        Err(err) => {
            tracing::warn!(error = %err, "cannot read the model the user brought");
            return Err(refused("the model file cannot be read"));
        }
    };
    let (magic, version) = header.split_at(4);
    let version = <[u8; 4]>::try_from(version).map_or(0, u32::from_le_bytes);
    if filled < header.len() || magic != b"GGUF" || !GGUF_VERSIONS.contains(&version) {
        return Err(CommandError::NotAGguf {
            path: path.to_owned(),
        });
    }
    Ok(ModelProfile::custom(&file.to_string_lossy()))
}

fn refused(reason: &str) -> CommandError {
    CommandError::InvalidArgument {
        reason: reason.to_owned(),
    }
}
