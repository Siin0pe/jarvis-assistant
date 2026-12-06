//! Contract tests of the installer's folders against a local HTTP server:
//! a model installed then found, refused corrupted files, a second run
//! refused, what a killed run left.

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

use file_server::FileServer;
use jarvis_models::{Installer, ModelsError, Outcome};
use models::{content, digest, file, model, partial_files};

#[tokio::test]
async fn a_file_is_installed_then_found_present() {
    let server = FileServer::start().await;
    let bytes = content(10_000);
    let model = model(
        "vad",
        vec![file(
            "vad.onnx",
            server.put("vad.onnx", bytes.clone()),
            &bytes,
        )],
    );
    let dest = tempfile::tempdir().unwrap();
    let installer = Installer::open(dest.path()).unwrap();

    assert_eq!(installer.install(&model).await.unwrap(), Outcome::Installed);
    assert_eq!(fs::read(dest.path().join("vad/vad.onnx")).unwrap(), bytes);
    assert_eq!(partial_files(dest.path()), Vec::<String>::new());

    assert_eq!(
        installer.install(&model).await.unwrap(),
        Outcome::AlreadyPresent
    );
    assert_eq!(server.ranges().len(), 1, "the second run downloaded again");
}

#[tokio::test]
async fn a_corrupted_download_is_refused_and_deleted() {
    let server = FileServer::start().await;
    let expected = content(4_096);
    let mut corrupted = expected.clone();
    corrupted[2_000] ^= 0xff;
    let model = model(
        "vad",
        vec![file(
            "vad.onnx",
            server.put("vad.onnx", corrupted),
            &expected,
        )],
    );
    let dest = tempfile::tempdir().unwrap();
    let installer = Installer::open(dest.path()).unwrap();

    let err = installer.install(&model).await.unwrap_err();

    assert!(
        matches!(&err, ModelsError::ChecksumMismatch { name, expected: want, .. }
            if name == "vad.onnx" && *want == digest(&expected)),
        "{err:?}"
    );
    assert!(!dest.path().join("vad/vad.onnx").exists());
    assert!(
        partial_files(dest.path()).is_empty(),
        "a corrupted file was kept"
    );
}

#[tokio::test]
async fn folders_left_by_a_killed_run_are_deleted_at_open() {
    let dest = tempfile::tempdir().unwrap();
    for leftover in [".unpack-abc/model", ".old-def/model"] {
        fs::create_dir_all(dest.path().join(leftover)).unwrap();
    }
    fs::create_dir_all(dest.path().join("vad")).unwrap();

    let _installer = Installer::open(dest.path()).unwrap();

    assert!(!dest.path().join(".unpack-abc").exists());
    assert!(!dest.path().join(".old-def").exists());
    assert!(
        dest.path().join("vad").exists(),
        "a model folder was deleted"
    );
}

#[tokio::test]
async fn an_installed_file_corrupted_on_disk_is_replaced() {
    let server = FileServer::start().await;
    let bytes = content(8_000);
    let model = model(
        "vad",
        vec![file(
            "vad.onnx",
            server.put("vad.onnx", bytes.clone()),
            &bytes,
        )],
    );
    let dest = tempfile::tempdir().unwrap();
    let installer = Installer::open(dest.path()).unwrap();
    installer.install(&model).await.unwrap();
    let target = dest.path().join("vad/vad.onnx");
    let mut damaged = bytes.clone();
    damaged[0] ^= 0xff;
    fs::write(&target, damaged).unwrap();

    assert_eq!(installer.install(&model).await.unwrap(), Outcome::Installed);
    assert_eq!(fs::read(&target).unwrap(), bytes);
}

#[tokio::test]
async fn a_second_run_on_the_same_folder_is_refused() {
    let dest = tempfile::tempdir().unwrap();
    let _first = Installer::open(dest.path()).unwrap();

    let err = Installer::open(dest.path()).unwrap_err();

    assert!(matches!(err, ModelsError::Busy(path) if path == dest.path()));
}
