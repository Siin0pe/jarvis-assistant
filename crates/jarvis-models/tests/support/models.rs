//! Helpers shared by the installer's contract tests: a model and its files
//! built from bytes, and the partial files a run leaves.

#![allow(
    dead_code,
    clippy::unwrap_used,
    reason = "test support code, each test file using part of it"
)]

use std::fs;
use std::path::Path;

use jarvis_models::{Model, ModelFile, Sha256Digest};
use sha2::{Digest, Sha256};

pub(crate) fn digest(bytes: &[u8]) -> Sha256Digest {
    Sha256Digest::from(<[u8; 32]>::from(Sha256::digest(bytes)))
}

/// Bytes that differ along the file, so a resumed download at the wrong
/// offset gives another digest.
pub(crate) fn content(len: usize) -> Vec<u8> {
    (0..len).map(|i| u8::try_from(i % 251).unwrap()).collect()
}

pub(crate) fn model(id: &str, files: Vec<ModelFile>) -> Model {
    Model {
        id: id.to_owned(),
        description: "test model".to_owned(),
        license: "MIT".to_owned(),
        homepage: "https://example.com".to_owned(),
        files,
        voice: None,
        app: None,
    }
}

pub(crate) fn file(name: &str, url: String, bytes: &[u8]) -> ModelFile {
    ModelFile {
        name: name.to_owned(),
        url,
        size: bytes.len() as u64,
        sha256: digest(bytes),
        unpack: None,
    }
}

pub(crate) fn partial_files(dest: &Path) -> Vec<String> {
    let mut names = Vec::new();
    if let Ok(models) = fs::read_dir(dest.join(".partial")) {
        for model in models {
            for part in fs::read_dir(model.unwrap().path()).unwrap() {
                names.push(part.unwrap().file_name().to_string_lossy().into_owned());
            }
        }
    }
    names
}
