//! The files of a voice's folder, as the engine adapters read them: why a
//! folder cannot be listed, and a path as the model code takes it. Shared
//! by sherpa-onnx's voices and Pocket TTS's, so neither adapter owns the
//! rule the other needs.

use std::path::Path;

use crate::tts::voices::VoiceSetupError;

/// Why `dir` cannot be listed: missing, or another reason the error keeps,
/// so the user does not look for a missing model.
pub(super) fn folder_error(dir: &Path, err: &std::io::Error) -> VoiceSetupError {
    if err.kind() == std::io::ErrorKind::NotFound {
        VoiceSetupError::MissingFile(dir.to_path_buf())
    } else {
        VoiceSetupError::ReadFolder {
            path: dir.to_path_buf(),
            reason: err.to_string(),
        }
    }
}

/// `path` as the UTF-8 string sherpa-onnx's C API takes, and Pocket TTS's
/// model code.
pub(super) fn utf8(path: &Path) -> Result<String, VoiceSetupError> {
    path.to_str()
        .map(str::to_owned)
        .ok_or_else(|| VoiceSetupError::Path(path.to_path_buf()))
}
