//! The model file the user brings (`profile.add`), as the core reads
//! it: a port, so the disk stays in an adapter (« Ports and
//! adapters »). The core keeps the rules (an absolute path, a GGUF header of
//! a version llama.cpp reads, one file, a size the card holds); the adapter
//! only resolves and reads.

use std::fmt;

/// The start of a file and the canonical path it was read at.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModelFileHead {
    /// The path resolved through links and `..`, case as the disk has it:
    /// what is checked, recorded and launched, never the path typed.
    pub canonical: String,
    /// Its first bytes, fewer when the file is shorter.
    pub bytes: Vec<u8>,
    /// The whole file's size, in bytes.
    pub size: crate::Bytes,
}

/// Why a model file could not be read. The reason is for the user; the
/// path is never in it (a log names the kind only).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, thiserror::Error)]
pub enum ModelFileError {
    /// The path does not resolve.
    #[error("the model path cannot be resolved")]
    Unresolved,
    /// The path resolves to something that is not a file.
    #[error("the model path is not a file")]
    NotAFile,
    /// The file is there but cannot be read.
    #[error("the model file cannot be read")]
    Unreadable,
}

/// Reads the model file the user brings. Blocking: an async caller runs it
/// on the blocking pool.
pub trait ModelFiles: Send + Sync + fmt::Debug {
    /// The file at `path`, resolved to its canonical form, its first `len`
    /// bytes, fewer when the file is shorter (a short file is no I/O
    /// failure), and its size.
    ///
    /// # Errors
    ///
    /// A [`ModelFileError`] when the path does not resolve, is not a file,
    /// or cannot be read.
    fn head(&self, path: &str, len: usize) -> Result<ModelFileHead, ModelFileError>;
}
