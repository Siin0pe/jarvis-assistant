//! Contract tests of archived models against a local HTTP server:
//! unpacked without their top folder, replaced by a new version, refused
//! with an unsafe entry.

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
use jarvis_models::{Installer, Model, ModelsError, Outcome, Unpack};
use models::{file, model, partial_files};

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
