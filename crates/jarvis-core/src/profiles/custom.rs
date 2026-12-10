//! The GGUF file the user brings (`profile.add`, JAR-265): an absolute path
//! on their disk, checked to be a GGUF model and kept where it is. The
//! reading blocks, so the caller runs it on the blocking pool.

use std::io::Read;
use std::path::Path;

use jarvis_protocol::{CommandError, ModelProfile};

/// The profile of the GGUF file at `path`, once it is checked: an absolute
/// path to a readable file whose first bytes are `GGUF`. Nothing is copied.
///
/// # Errors
///
/// [`CommandError::NotAGguf`] when the file's first bytes are not `GGUF`,
/// and [`CommandError::InvalidArgument`] when the path is not absolute, is
/// not a file, or cannot be read.
pub(crate) fn checked(path: &str) -> Result<ModelProfile, CommandError> {
    let file = Path::new(path);
    if !file.is_absolute() {
        return Err(CommandError::InvalidArgument {
            reason: "the model path must be absolute".to_owned(),
        });
    }
    if !file.is_file() {
        return Err(CommandError::InvalidArgument {
            reason: "the model path is not a file".to_owned(),
        });
    }
    let mut magic = [0_u8; 4];
    let read = std::fs::File::open(file).and_then(|mut file| file.read_exact(&mut magic));
    if let Err(err) = read {
        tracing::warn!(error = %err, "cannot read the model the user brought");
        return Err(CommandError::InvalidArgument {
            reason: "the model file cannot be read".to_owned(),
        });
    }
    if &magic != b"GGUF" {
        return Err(CommandError::NotAGguf {
            path: path.to_owned(),
        });
    }
    Ok(ModelProfile::custom(path))
}
