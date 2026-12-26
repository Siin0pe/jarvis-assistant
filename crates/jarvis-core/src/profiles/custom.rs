//! The GGUF file the user brings (`profile.add`): a path on their
//! disk, resolved to its canonical form and checked to be a GGUF model by its
//! header, in one file, then kept where it is. A file larger than the card
//! holds is accepted and flagged so the HUD can warn that it will run slower.
//! The disk is read through the [`ModelFiles`] port; the rules stay here. The
//! reading blocks, so the caller runs it on the blocking pool.

use std::path::Path;

use jarvis_protocol::{CommandError, ModelFileError, ModelFiles, ModelProfile};

use crate::orchestrator::AddedProfile;

/// The versions of the GGUF format llama.cpp reads (`gguf.h`: 2 and 3; the
/// first, 1, is refused by ggml).
const GGUF_VERSIONS: [u32; 2] = [2, 3];

/// The bytes a GGUF header is read from: the magic `GGUF`, then the version.
const HEADER_LEN: usize = 8;

/// The profile of the GGUF file at `path`, once it is checked: an absolute
/// path to a readable file, resolved through links and `..` to its canonical
/// form (the profile keeps that path, never the one typed), whose header is
/// `GGUF` followed by a version llama.cpp reads, and that is not one part of
/// a split model. When `max_mib` is known and the file's size rounded up
/// exceeds it, `exceeds_card` is `true` so the user is warned instead of
/// refused. Nothing is copied.
///
/// # Errors
///
/// [`CommandError::NotAGguf`] when the file's header is not a GGUF one,
/// [`CommandError::SplitGguf`] when it is one part of a split model, and
/// [`CommandError::InvalidArgument`] when the path is not absolute, does not
/// resolve to a file, or cannot be read.
pub(crate) fn checked(
    files: &dyn ModelFiles,
    path: &str,
    max_mib: Option<jarvis_protocol::Mib>,
) -> Result<AddedProfile, CommandError> {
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
    if split_part(&head.canonical) {
        return Err(CommandError::SplitGguf {
            path: path.to_owned(),
        });
    }
    // Rounded up: a file a few bytes past the threshold exceeds it.
    let exceeds_card = max_mib.is_some_and(|max| head.size.mib_rounded_up() > max);
    Ok(AddedProfile {
        profile: ModelProfile::custom(&head.canonical),
        exceeds_card,
    })
}

/// Whether the file at `path` is one part of a model split in several
/// files: llama.cpp names the parts `<name>-00001-of-00003.gguf`
/// (`llama_split_path`, `"%s-%05d-of-%05d.gguf"`). A model of one part
/// (`-00001-of-00001`) is whole.
fn split_part(path: &str) -> bool {
    let name = Path::new(path)
        .file_name()
        .map_or_default(|name| name.to_string_lossy().to_ascii_lowercase());
    let Some(stem) = name.strip_suffix(".gguf") else {
        return false;
    };
    let Some((rest, count)) = stem.rsplit_once("-of-") else {
        return false;
    };
    let Some((_, number)) = rest.rsplit_once('-') else {
        return false;
    };
    let five_digits = |text: &str| text.len() == 5 && text.bytes().all(|b| b.is_ascii_digit());
    five_digits(number) && five_digits(count) && count.parse::<u32>().is_ok_and(|parts| parts > 1)
}

fn refused(reason: &str) -> CommandError {
    CommandError::InvalidArgument {
        reason: reason.to_owned(),
    }
}
