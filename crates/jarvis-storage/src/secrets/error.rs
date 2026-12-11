//! The credential store's error. A leaf: it names `keyring_core`, and
//! nothing of Jarvis, so the crate's shared error type names no crate that
//! reaches outside its module (docs/rules/code.md, « Edges hold the outside »).

/// The system credential store failed or could not be reached.
#[derive(Debug, thiserror::Error)]
#[error(transparent)]
pub struct SecretError(#[from] pub(crate) keyring_core::Error);
