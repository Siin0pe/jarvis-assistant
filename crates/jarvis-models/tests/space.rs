//! The installer checks the disk's free space before it downloads
//! (JAR-253, ADR-0071): a model that cannot fit is refused with nothing
//! fetched, what an earlier run kept is not asked for again, and a disk
//! whose space is unknown does not stop an install.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "tests panic on unexpected errors"
)]

#[path = "support/file_server.rs"]
mod file_server;
#[path = "support/models.rs"]
mod models;

use std::fs;
use std::sync::Arc;

use file_server::FileServer;
use jarvis_models::{FreeSpace, Installer, ModelsError, Outcome, RESERVE};
use models::{content, file, model, partial_files};

/// A disk with `bytes` free.
fn free(bytes: u64) -> FreeSpace {
    Arc::new(move |_| Some(bytes))
}

#[tokio::test]
async fn a_model_that_does_not_fit_is_refused_before_any_download() {
    let server = FileServer::start().await;
    let bytes = content(10_000);
    let model = model(
        "lm",
        vec![file(
            "lm.gguf",
            server.put("lm.gguf", bytes.clone()),
            &bytes,
        )],
    );
    let dest = tempfile::tempdir().unwrap();
    // One byte short of the model and the reserve.
    let installer = Installer::open(dest.path())
        .unwrap()
        .with_free_space(free(10_000 + RESERVE - 1));

    let err = installer.install(&model).await.unwrap_err();

    match &err {
        ModelsError::NotEnoughSpace {
            folder,
            needed,
            available,
        } => {
            assert_eq!(folder, dest.path());
            assert_eq!(
                (*needed, *available),
                (10_000 + RESERVE, 10_000 + RESERVE - 1)
            );
        }
        other => panic!("{other:?}"),
    }
    let text = err.to_string();
    assert!(text.contains("not enough free disk space"), "{text}");
    assert!(text.contains(&dest.path().display().to_string()), "{text}");
    assert!(server.ranges().is_empty(), "a byte was asked for");
    assert!(!dest.path().join("lm").exists());
    assert_eq!(partial_files(dest.path()), Vec::<String>::new());
}

#[tokio::test]
async fn a_model_that_just_fits_is_installed() {
    let server = FileServer::start().await;
    let bytes = content(10_000);
    let model = model(
        "lm",
        vec![file(
            "lm.gguf",
            server.put("lm.gguf", bytes.clone()),
            &bytes,
        )],
    );
    let dest = tempfile::tempdir().unwrap();
    let installer = Installer::open(dest.path())
        .unwrap()
        .with_free_space(free(10_000 + RESERVE));

    assert_eq!(installer.install(&model).await.unwrap(), Outcome::Installed);
    assert_eq!(fs::read(dest.path().join("lm/lm.gguf")).unwrap(), bytes);
}

#[tokio::test]
async fn the_bytes_an_earlier_run_kept_are_not_asked_of_the_disk_again() {
    let server = FileServer::start().await;
    let bytes = content(10_000);
    let model = model(
        "lm",
        vec![file(
            "lm.gguf",
            server.put("lm.gguf", bytes.clone()),
            &bytes,
        )],
    );
    let dest = tempfile::tempdir().unwrap();
    let partial = dest.path().join(".partial/lm");
    fs::create_dir_all(&partial).unwrap();
    fs::write(partial.join("lm.gguf.part"), &bytes[..6_000]).unwrap();
    // Room for the 4,000 bytes left and the reserve, not for 10,000.
    let installer = Installer::open(dest.path())
        .unwrap()
        .with_free_space(free(4_000 + RESERVE));

    assert_eq!(installer.install(&model).await.unwrap(), Outcome::Installed);
    assert_eq!(fs::read(dest.path().join("lm/lm.gguf")).unwrap(), bytes);
}

#[tokio::test]
async fn a_model_already_in_place_needs_no_room() {
    let server = FileServer::start().await;
    let bytes = content(10_000);
    let model = model(
        "lm",
        vec![file(
            "lm.gguf",
            server.put("lm.gguf", bytes.clone()),
            &bytes,
        )],
    );
    let dest = tempfile::tempdir().unwrap();
    Installer::open(dest.path())
        .unwrap()
        .install(&model)
        .await
        .unwrap();
    // The disk is full now: a model that is installed is not refused.
    let installer = Installer::open(dest.path())
        .unwrap()
        .with_free_space(free(0));

    assert_eq!(
        installer.install(&model).await.unwrap(),
        Outcome::AlreadyPresent
    );
}

#[tokio::test]
async fn a_disk_whose_free_space_is_unknown_does_not_stop_the_install() {
    let server = FileServer::start().await;
    let bytes = content(10_000);
    let model = model(
        "lm",
        vec![file(
            "lm.gguf",
            server.put("lm.gguf", bytes.clone()),
            &bytes,
        )],
    );
    let dest = tempfile::tempdir().unwrap();
    let installer = Installer::open(dest.path())
        .unwrap()
        .with_free_space(Arc::new(|_| None));

    assert_eq!(installer.install(&model).await.unwrap(), Outcome::Installed);
}
