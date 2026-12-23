//! The language model through the core's port, `ModelsFolder`
//! (ADR-0071): a manifest with a language model and its vision projector,
//! all of them fake (addresses under `example.invalid`, digests of zeros),
//! lists them as the language and the vision part, and a full disk is
//! refused with the reason `models.state` shows.

#![expect(clippy::unwrap_used, reason = "tests panic on unexpected errors")]

use std::sync::Arc;

use jarvis_models::{FreeSpace, Manifest, ModelsFolder};
use jarvis_protocol::{ModelFailure, ModelPart, ModelStore};
use tokio_util::sync::CancellationToken;

const GIB: u64 = 1024 * 1024 * 1024;

/// A fixture `models.lock`: nothing here is a real model.
const FIXTURE: &str = r#"
version = 1

[[models]]
id = "fake-language-8gb"
description = "A fake language model, for tests only"
license = "MIT"
homepage = "https://example.invalid/fake"
app = "language"

[[models.files]]
name = "fake-language.gguf"
url = "https://example.invalid/fake-language.gguf"
size = 6442450944
sha256 = "0000000000000000000000000000000000000000000000000000000000000000"

[[models]]
id = "fake-vision-8gb"
description = "A fake vision projector, for tests only"
license = "MIT"
homepage = "https://example.invalid/fake"
app = "vision"

[[models.files]]
name = "fake-mmproj.gguf"
url = "https://example.invalid/fake-mmproj.gguf"
size = 1073741824
sha256 = "1111111111111111111111111111111111111111111111111111111111111111"
"#;

fn folder(free: FreeSpace) -> (ModelsFolder, tempfile::TempDir) {
    let dest = tempfile::tempdir().unwrap();
    let manifest = Manifest::from_toml(FIXTURE).unwrap();
    (
        ModelsFolder::new(manifest, dest.path()).with_free_space(free),
        dest,
    )
}

#[tokio::test]
async fn the_language_model_and_its_projector_are_needed_as_their_parts() {
    let (store, _dest) = folder(Arc::new(|_| Some(100 * GIB)));

    let needed = store.needed().await.unwrap();

    let found: Vec<_> = needed
        .iter()
        .map(|model| {
            (
                model.model_id.as_str(),
                model.part,
                model.size.get(),
                model.installed,
            )
        })
        .collect();
    assert_eq!(
        found,
        [
            ("fake-language-8gb", ModelPart::Language, 6 * GIB, false),
            ("fake-vision-8gb", ModelPart::Vision, GIB, false),
        ]
    );
}

#[tokio::test]
async fn a_full_disk_is_refused_with_a_reason_the_user_can_read() {
    // 2 GB free for a 6 GB model.
    let (store, dest) = folder(Arc::new(|_| Some(2 * GIB)));

    let err = store
        .install("fake-language-8gb", &|_| {}, CancellationToken::new())
        .await
        .unwrap_err();

    assert_eq!(err.failure, ModelFailure::DiskFull);
    assert!(
        err.reason.contains("not enough free disk space"),
        "{}",
        err.reason
    );
    assert!(err.reason.contains("6.2 GB needed"), "{}", err.reason);
    assert!(err.reason.contains("2.0 GB free"), "{}", err.reason);
    assert!(!dest.path().join("fake-language-8gb").exists());
}

#[tokio::test]
async fn a_missing_models_folder_is_not_created_and_refuses_a_download() {
    let temp = tempfile::tempdir().unwrap();
    let missing = temp
        .path()
        .join("absent-disk")
        .join("Jarvis")
        .join("models");
    let manifest = Manifest::from_toml(FIXTURE).unwrap();
    let store = ModelsFolder::new(manifest, &missing);

    let err = store.needed().await.unwrap_err();
    assert_eq!(err.failure, ModelFailure::Folder);
    assert!(!missing.exists(), "the store created the missing folder");

    let err = store
        .install("fake-language-8gb", &|_| {}, CancellationToken::new())
        .await
        .unwrap_err();
    assert_eq!(err.failure, ModelFailure::Folder);
    assert!(!missing.exists(), "a download created the missing folder");
}
