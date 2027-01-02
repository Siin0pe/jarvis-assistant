//! The model manifest of Jarvis, `models.lock` (spec §6.6, §6.8), and
//! verified downloads of the models it lists.
//!
//! Each model is a folder `<models>/<id>/` made of files, or of one
//! `.tar.bz2` archive unpacked there. A file is checked against its size
//! and SHA-256 before it goes into place, and a download cut short resumes
//! where it stopped. The `jarvis-models` binary is the development tool
//! that fills `<data>/models/` (or any folder) for the benches and the CI;
//! the application installs the models it needs (an `app` part in the
//! manifest) through [`ModelsFolder`], the core's `ModelStore`. A model that is a
//! voice of speech synthesis says so, with its language
//! ([`Model::voice`]): `jarvis-voice` builds its catalogue of voices from it.
//!
//! The downloads sit behind the default feature `download`; without it the
//! crate only reads the manifest.
//!
//! # Example
//!
//! ```
//! use jarvis_models::Manifest;
//!
//! let manifest = Manifest::from_toml(r#"
//!     version = 1
//!
//!     [[models]]
//!     id = "silero-vad-v5"
//!     description = "Silero VAD v5"
//!     license = "MIT"
//!     homepage = "https://github.com/snakers4/silero-vad"
//!
//!     [[models.files]]
//!     name = "silero_vad.onnx"
//!     url = "https://example.com/silero_vad.onnx"
//!     size = 2313101
//!     sha256 = "0000000000000000000000000000000000000000000000000000000000000000"
//! "#)?;
//! assert_eq!(manifest.model("silero-vad-v5")?.files.len(), 1);
//! assert!(Manifest::from_toml("version = 'one'").is_err());
//! # Ok::<(), jarvis_models::ModelsError>(())
//! ```

#![forbid(unsafe_code)]
pub mod brought;
pub mod catalogue;
pub mod digest;
#[cfg(feature = "download")]
mod download;
pub mod error;
#[cfg(feature = "download")]
pub mod install;
mod installed;
#[cfg(feature = "download")]
mod leftovers;
pub mod manifest;
mod record;
#[cfg(feature = "download")]
pub mod relocate;
#[cfg(feature = "download")]
pub mod space;
#[cfg(feature = "download")]
pub mod store;
#[cfg(feature = "download")]
mod unpack;
pub mod voice;
mod voice_models;

pub use brought::DiskModelFiles;
pub use digest::{BadDigest, Sha256Digest};
#[cfg(feature = "download")]
pub use download::http_error::HttpError;
pub use error::{ModelsError, Result};
#[cfg(feature = "download")]
pub use install::{Installer, Outcome, Timeouts};
pub use installed::installed;
pub use manifest::{BUNDLED_MANIFEST, MANIFEST_VERSION, Manifest, Model, ModelFile, Unpack};
#[cfg(feature = "download")]
pub use relocate::{
    CheckedDestination, CurrentFolder, DefaultFolder, Destination, DiskModelsLocation,
    check_destination,
};
#[cfg(feature = "download")]
pub use space::{FreeSpace, RESERVE, system_free_space};
#[cfg(feature = "download")]
pub use store::ModelsFolder;
pub use voice::{Voice, VoiceEngine};
pub use voice_models::ManifestVoiceModels;
