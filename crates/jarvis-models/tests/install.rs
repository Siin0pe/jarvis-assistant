//! Contract tests of the installer against a local HTTP server: checked
//! downloads, refused corrupted files, resumed downloads, archives.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "tests panic on unexpected errors"
)]

#[path = "support/file_server.rs"]
mod file_server;

use std::fs;
use std::path::Path;
use std::time::Duration;

use file_server::{Behaviour, FileServer};
use jarvis_models::{
    Installer, Model, ModelFile, ModelsError, Outcome, Sha256Digest, Timeouts, Unpack,
};
use sha2::{Digest, Sha256};

fn digest(bytes: &[u8]) -> Sha256Digest {
    Sha256Digest::from(<[u8; 32]>::from(Sha256::digest(bytes)))
}

/// Bytes that differ along the file, so a resumed download at the wrong
/// offset gives another digest.
fn content(len: usize) -> Vec<u8> {
    (0..len).map(|i| u8::try_from(i % 251).unwrap()).collect()
}

fn model(id: &str, files: Vec<ModelFile>) -> Model {
    Model {
        id: id.to_owned(),
        description: "test model".to_owned(),
        license: "MIT".to_owned(),
        homepage: "https://example.com".to_owned(),
        files,
        voice: None,
    }
}

fn file(name: &str, url: String, bytes: &[u8]) -> ModelFile {
    ModelFile {
        name: name.to_owned(),
        url,
        size: bytes.len() as u64,
        sha256: digest(bytes),
        unpack: None,
    }
}

fn partial_files(dest: &Path) -> Vec<String> {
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

/// An archive entry: its path, and its content or `None` for a link.
type Entry<'a> = (&'a str, Option<&'a [u8]>);

/// A `.tar.bz2` archive of `entries` (path, content); a `None` content is
/// a symbolic link.
fn tar_bz2(entries: &[Entry<'_>]) -> Vec<u8> {
    let encoder = bzip2::write::BzEncoder::new(Vec::new(), bzip2::Compression::fast());
    let mut builder = tar::Builder::new(encoder);
    for (path, data) in entries {
        let mut header = tar::Header::new_gnu();
        if let Some(data) = data {
            header.set_size(data.len() as u64);
            header.set_mode(0o644);
            header.set_cksum();
            builder.append_data(&mut header, path, *data).unwrap();
        } else {
            header.set_entry_type(tar::EntryType::Symlink);
            header.set_size(0);
            builder
                .append_link(&mut header, path, "/etc/passwd")
                .unwrap();
        }
    }
    builder.into_inner().unwrap().finish().unwrap()
}

fn archive_model(server: &FileServer, archive: &[u8]) -> Model {
    let url = server.put("model.tar.bz2", archive.to_vec());
    let mut file = file("model.tar.bz2", url, archive);
    file.unpack = Some(Unpack::TarBz2);
    model("asr", vec![file])
}

#[tokio::test]
async fn an_archive_is_unpacked_without_its_top_folder() {
    let server = FileServer::start().await;
    let archive = tar_bz2(&[
        ("sherpa-model/encoder.onnx", Some(b"encoder")),
        ("sherpa-model/test_wavs/0.wav", Some(b"wave")),
    ]);
    let model = archive_model(&server, &archive);
    let dest = tempfile::tempdir().unwrap();
    let installer = Installer::open(dest.path()).unwrap();

    assert_eq!(installer.install(&model).await.unwrap(), Outcome::Installed);
    assert_eq!(
        fs::read(dest.path().join("asr/encoder.onnx")).unwrap(),
        b"encoder"
    );
    assert_eq!(
        fs::read(dest.path().join("asr/test_wavs/0.wav")).unwrap(),
        b"wave"
    );
    assert!(
        partial_files(dest.path()).is_empty(),
        "the archive was kept"
    );

    assert_eq!(
        installer.install(&model).await.unwrap(),
        Outcome::AlreadyPresent
    );
    assert_eq!(server.ranges().len(), 1);
}

#[tokio::test]
async fn a_new_archive_version_replaces_the_old_folder() {
    let server = FileServer::start().await;
    let dest = tempfile::tempdir().unwrap();
    let installer = Installer::open(dest.path()).unwrap();
    let old = tar_bz2(&[("m/old.onnx", Some(b"old"))]);
    installer
        .install(&archive_model(&server, &old))
        .await
        .unwrap();

    let new = tar_bz2(&[("m/new.onnx", Some(b"new"))]);
    let outcome = installer
        .install(&archive_model(&server, &new))
        .await
        .unwrap();

    assert_eq!(outcome, Outcome::Installed);
    assert!(dest.path().join("asr/new.onnx").exists());
    assert!(
        !dest.path().join("asr/old.onnx").exists(),
        "a file of the old version stayed"
    );
}

#[tokio::test]
async fn an_archive_with_an_unsafe_entry_is_refused() {
    let cases: [&[Entry<'_>]; 2] = [
        &[("m/a.onnx", Some(b"a")), ("m/link", None)],
        &[("m/a.onnx", Some(b"a")), ("other/b.onnx", Some(b"b"))],
    ];
    for entries in cases {
        let server = FileServer::start().await;
        let model = archive_model(&server, &tar_bz2(entries));
        let dest = tempfile::tempdir().unwrap();
        let installer = Installer::open(dest.path()).unwrap();

        let err = installer.install(&model).await.unwrap_err();

        assert!(
            matches!(err, ModelsError::Archive { .. }),
            "{entries:?}: {err:?}"
        );
        assert!(
            !dest.path().join("asr").exists(),
            "{entries:?}: a folder was installed"
        );
    }
}
