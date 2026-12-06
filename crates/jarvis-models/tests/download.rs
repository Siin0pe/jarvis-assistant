//! Contract tests of the downloads against a local HTTP server: resumed,
//! restarted or refused transfers, redirects, timeouts.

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
use std::time::Duration;

use file_server::{Behaviour, FileServer};
use jarvis_models::{Installer, ModelsError, Outcome, Timeouts};
use models::{content, file, model, partial_files};

#[tokio::test]
async fn a_body_longer_than_the_manifest_is_refused() {
    let server = FileServer::start().await;
    let expected = content(1_000);
    let url = server.put("vad.onnx", content(5_000));
    let model = model("vad", vec![file("vad.onnx", url, &expected)]);
    let dest = tempfile::tempdir().unwrap();
    let installer = Installer::open(dest.path()).unwrap();

    let err = installer.install(&model).await.unwrap_err();

    assert!(
        matches!(err, ModelsError::SizeMismatch { expected: 1_000, actual, .. } if actual > 1_000),
        "{err:?}"
    );
    assert_eq!(partial_files(dest.path()), Vec::<String>::new());
}

#[tokio::test]
async fn a_cut_download_resumes_where_it_stopped() {
    let server = FileServer::start().await;
    let bytes = content(50_000);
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
    server.set(Behaviour {
        cut_after: Some(20_000),
        ..Behaviour::default()
    });

    let err = installer.install(&model).await.unwrap_err();
    assert!(matches!(err, ModelsError::Http { .. }), "{err:?}");
    assert_eq!(partial_files(dest.path()), ["vad.onnx.part"]);
    assert!(!dest.path().join("vad/vad.onnx").exists());

    assert_eq!(installer.install(&model).await.unwrap(), Outcome::Installed);
    assert_eq!(
        server.ranges(),
        [None, Some("bytes=20000-".to_owned())],
        "the second request did not resume"
    );
    assert_eq!(fs::read(dest.path().join("vad/vad.onnx")).unwrap(), bytes);
}

#[tokio::test]
async fn a_server_ignoring_the_range_restarts_the_file() {
    let server = FileServer::start().await;
    let bytes = content(30_000);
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
    server.set(Behaviour {
        cut_after: Some(10_000),
        ignore_range: true,
        ..Behaviour::default()
    });
    installer.install(&model).await.unwrap_err();

    assert_eq!(installer.install(&model).await.unwrap(), Outcome::Installed);
    assert_eq!(fs::read(dest.path().join("vad/vad.onnx")).unwrap(), bytes);
    // The whole file sent once replaced the kept bytes and their hash: no
    // second download from scratch (a stale hash would fail the checksum
    // and hide behind that retry).
    assert_eq!(
        server.ranges(),
        [None, Some("bytes=10000-".to_owned())],
        "one request per run"
    );
}

#[tokio::test]
async fn a_refused_resume_starts_the_file_over() {
    let server = FileServer::start().await;
    let bytes = content(30_000);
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
    server.set(Behaviour {
        cut_after: Some(10_000),
        refuse_range: true,
        ..Behaviour::default()
    });
    installer.install(&model).await.unwrap_err();

    assert_eq!(installer.install(&model).await.unwrap(), Outcome::Installed);
    assert_eq!(
        server.ranges(),
        [None, Some("bytes=10000-".to_owned()), None],
        "no restart without a range after the 416"
    );
    assert_eq!(fs::read(dest.path().join("vad/vad.onnx")).unwrap(), bytes);
}

#[tokio::test]
async fn a_resume_on_stale_bytes_starts_the_file_over() {
    let server = FileServer::start().await;
    let bytes = content(30_000);
    let model = model(
        "vad",
        vec![file(
            "vad.onnx",
            server.put("vad.onnx", bytes.clone()),
            &bytes,
        )],
    );
    let dest = tempfile::tempdir().unwrap();
    // The start of an older version of the file, left by an earlier run.
    let partial = dest.path().join(".partial/vad");
    fs::create_dir_all(&partial).unwrap();
    fs::write(partial.join("vad.onnx.part"), vec![0xaa; 5_000]).unwrap();
    let installer = Installer::open(dest.path()).unwrap();

    assert_eq!(installer.install(&model).await.unwrap(), Outcome::Installed);
    assert_eq!(server.ranges(), [Some("bytes=5000-".to_owned()), None]);
    assert_eq!(fs::read(dest.path().join("vad/vad.onnx")).unwrap(), bytes);
}

#[tokio::test]
async fn a_redirect_to_plain_http_is_refused() {
    let server = FileServer::start().await;
    let bytes = content(100);
    let url = server.redirect("vad.onnx", "http://example.com/vad.onnx");
    let model = model("vad", vec![file("vad.onnx", url, &bytes)]);
    let dest = tempfile::tempdir().unwrap();
    let installer = Installer::open(dest.path()).unwrap();

    let err = installer.install(&model).await.unwrap_err();

    assert!(
        matches!(&err, ModelsError::Http { source, .. } if source.is_redirect()),
        "{err:?}"
    );
}

#[tokio::test]
async fn a_redirect_within_the_rule_is_followed() {
    let server = FileServer::start().await;
    let bytes = content(100);
    let target = server.put("real.onnx", bytes.clone());
    let url = server.redirect("vad.onnx", &target);
    let model = model("vad", vec![file("vad.onnx", url, &bytes)]);
    let dest = tempfile::tempdir().unwrap();
    let installer = Installer::open(dest.path()).unwrap();

    assert_eq!(installer.install(&model).await.unwrap(), Outcome::Installed);
}

#[tokio::test]
async fn a_stalled_download_fails_then_resumes_on_the_next_run() {
    let server = FileServer::start().await;
    let bytes = content(40_000);
    let model = model(
        "vad",
        vec![file(
            "vad.onnx",
            server.put("vad.onnx", bytes.clone()),
            &bytes,
        )],
    );
    let dest = tempfile::tempdir().unwrap();
    let timeouts = Timeouts {
        connect: Duration::from_secs(30),
        idle: Duration::from_millis(300),
    };
    let installer = Installer::open_with(dest.path(), timeouts).unwrap();
    server.set(Behaviour {
        cut_after: Some(15_000),
        stall: true,
        ..Behaviour::default()
    });

    let err = installer.install(&model).await.unwrap_err();

    assert!(
        matches!(&err, ModelsError::Http { url, source } if source.is_timeout() && url.ends_with("/vad.onnx")),
        "{err:?}"
    );
    assert_eq!(
        server.ranges().len(),
        1,
        "a timed out download was tried again"
    );
    assert_eq!(installer.install(&model).await.unwrap(), Outcome::Installed);
    assert_eq!(server.ranges()[1].as_deref(), Some("bytes=15000-"));
    assert_eq!(fs::read(dest.path().join("vad/vad.onnx")).unwrap(), bytes);
}

#[test]
fn the_timeouts_are_the_decided_ones() {
    let timeouts = Timeouts::default();
    assert_eq!(timeouts.connect, Duration::from_secs(30));
    assert_eq!(timeouts.idle, Duration::from_secs(60));
}
