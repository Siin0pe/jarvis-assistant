//! Why a profile cannot be served.

use std::path::PathBuf;

/// Why a profile cannot be served.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ProfileError {
    /// `local` is false: lot 1 has no online model.
    #[error("profile {0} is not local")]
    NotLocal(String),
    /// The base URL is not `http://127.0.0.1:<port>`.
    #[error("base url {0} must be http://127.0.0.1:<port>")]
    BadBaseUrl(String),
    /// A model file is not a plain file name inside the models folder.
    #[error("model file name {0:?} must be a plain file name")]
    BadFileName(String),
    /// The GGUF path the user brought is not an absolute path.
    #[error("model path {0:?} must be an absolute path")]
    BadModelPath(String),
    /// A `models.lock` id is not a plain folder name.
    #[error("model id {0:?} must be a plain folder name")]
    BadModelId(String),
    /// A model file is not in the models folder.
    #[error("model file {} is missing", .0.display())]
    MissingFile(PathBuf),
    /// The context size is zero.
    #[error("context size must be above zero")]
    ZeroContext,
}
