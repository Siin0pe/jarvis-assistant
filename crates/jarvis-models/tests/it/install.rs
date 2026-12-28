//! Contract tests of the installer's folders against a local HTTP server:
//! a model installed then found, refused corrupted files, a second run
//! refused, what a killed run left, the record of a checked file and a
//! download stopped then resumed.

use crate::support::file_server::{Behaviour, FileServer};
use crate::support::models::{content, digest, file, model, partial_files};

use std::fs;
use std::sync::Arc;

use jarvis_models::{Installer, ModelsError, Outcome, installed};
use jarvis_protocol::InstallProgress;
use parking_lot::Mutex;
use tokio_util::sync::CancellationToken;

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

#[tokio::test]
async fn a_checked_file_is_recorded_and_then_found_installed_without_hashing() {
    let server = FileServer::start().await;
    let bytes = content(6_000);
    let model = model(
        "vad",
        vec![file(
            "vad.onnx",
            server.put("vad.onnx", bytes.clone()),
            &bytes,
        )],
    );
    let dest = tempfile::tempdir().unwrap();
    assert!(!installed(dest.path(), &model).unwrap());
    let installer = Installer::open(dest.path()).unwrap();
    installer.install(&model).await.unwrap();

    assert!(installed(dest.path(), &model).unwrap());
    // The record is trusted: a damage of the same size is not seen…
    let target = dest.path().join("vad/vad.onnx");
    let mut damaged = bytes.clone();
    damaged[0] ^= 0xff;
    fs::write(&target, &damaged).unwrap();
    assert!(installed(dest.path(), &model).unwrap());
    // …but another size is, and so is a missing record.
    fs::write(&target, &damaged[..10]).unwrap();
    assert!(!installed(dest.path(), &model).unwrap());
    fs::write(&target, &bytes).unwrap();
    fs::remove_file(dest.path().join("vad/.vad.onnx.sha256")).unwrap();
    assert!(!installed(dest.path(), &model).unwrap());
}

#[tokio::test]
async fn a_file_installed_before_its_record_is_hashed_once_and_not_downloaded() {
    let server = FileServer::start().await;
    let bytes = content(6_000);
    let model = model(
        "vad",
        vec![file(
            "vad.onnx",
            server.put("vad.onnx", bytes.clone()),
            &bytes,
        )],
    );
    let dest = tempfile::tempdir().unwrap();
    fs::create_dir_all(dest.path().join("vad")).unwrap();
    fs::write(dest.path().join("vad/vad.onnx"), &bytes).unwrap();
    // A record's temporary file left by a crash.
    fs::write(dest.path().join("vad/.record-AbC123"), "").unwrap();
    assert!(!installed(dest.path(), &model).unwrap());

    let installer = Installer::open(dest.path()).unwrap();
    assert_eq!(
        installer.install(&model).await.unwrap(),
        Outcome::AlreadyPresent
    );

    assert!(installed(dest.path(), &model).unwrap());
    assert_eq!(server.ranges(), Vec::<Option<String>>::new());
    assert!(
        !dest.path().join("vad/.record-AbC123").exists(),
        "a temporary record was left"
    );
}

#[tokio::test]
async fn a_stopped_download_keeps_its_bytes_and_the_next_install_resumes_them() {
    let server = FileServer::start().await;
    let bytes = content(20_000);
    let model = model(
        "stt",
        vec![file(
            "stt.onnx",
            server.put("stt.onnx", bytes.clone()),
            &bytes,
        )],
    );
    // The server sends 8,000 bytes, then nothing: only the cancel ends it.
    server.set(Behaviour {
        cut_after: Some(8_000),
        stall: true,
        ..Behaviour::default()
    });
    let dest = tempfile::tempdir().unwrap();
    let installer = Installer::open(dest.path()).unwrap();
    let cancel = CancellationToken::new();
    let reports = Mutex::new(Vec::new());
    let stop = cancel.clone();
    let progress = |now: InstallProgress| {
        reports.lock().push(now.on_disk.get());
        if now.on_disk.get() == 8_000 {
            stop.cancel();
        }
    };

    let outcome = installer
        .install_watched(&model, &progress, &cancel)
        .await
        .unwrap();

    assert_eq!(outcome, Outcome::Stopped);
    assert_eq!(reports.lock().first(), Some(&0));
    assert_eq!(reports.lock().last(), Some(&8_000));
    assert!(!installed(dest.path(), &model).unwrap());
    assert_eq!(partial_files(dest.path()), ["stt.onnx.part"]);

    server.set(Behaviour::default());
    let resumed = Mutex::new(Vec::new());
    let outcome = installer
        .install_watched(
            &model,
            &|now: InstallProgress| resumed.lock().push(now),
            &CancellationToken::new(),
        )
        .await
        .unwrap();
    assert_eq!(outcome, Outcome::Installed);
    let first = resumed.lock().first().copied().unwrap();
    assert_eq!(
        (first.on_disk.get(), first.received.get()),
        (8_000, 0),
        "the bytes kept, none received yet"
    );
    let last = resumed.lock().last().copied().unwrap();
    assert_eq!(
        (last.on_disk.get(), last.received.get()),
        (20_000, 12_000),
        "the bytes kept were not received again"
    );
    assert_eq!(
        server.ranges(),
        [None, Some("bytes=8000-".to_owned())],
        "asked for the rest only"
    );
    assert!(installed(dest.path(), &model).unwrap());
}

/// A stop asked before the run costs nothing, even on a full disk: the call
/// stops before `check_space`, hashing, records or any partial file
/// (AGENTS.md, « A cancelled task checks its token before every side
/// effect »). Without that first check the disk refusal below turns
/// the stop into `NotEnoughSpace`.
#[tokio::test]
async fn an_install_with_a_cancelled_token_downloads_nothing() {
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
    let installer = Installer::open(dest.path())
        .unwrap()
        .with_free_space(Arc::new(|_| Some(0)));
    let cancel = CancellationToken::new();
    cancel.cancel();
    let reports = Mutex::new(Vec::new());

    let outcome = installer
        .install_watched(
            &model,
            &|now: InstallProgress| reports.lock().push(now.on_disk),
            &cancel,
        )
        .await
        .unwrap();

    assert_eq!(outcome, Outcome::Stopped);
    assert!(server.ranges().is_empty(), "a byte was asked for");
    assert!(reports.lock().is_empty(), "progress was reported");
    assert!(
        !dest.path().join(".partial").exists(),
        "a partial folder was created"
    );
    assert!(
        !dest.path().join("vad").exists(),
        "a model folder was created"
    );
}

/// A pause that arrives between two files starts nothing for the next one:
/// the file already done and its record stay, no request is made for the
/// file after it, and no partial file is created for it (AGENTS.md, « A
/// cancelled task checks its token before every side effect »).
#[tokio::test]
async fn a_pause_between_two_files_starts_no_work_on_the_next_one() {
    let server = FileServer::start().await;
    let first = content(10_000);
    let second = content(6_000);
    let model = model(
        "vad",
        vec![
            file(
                "first.onnx",
                server.put("first.onnx", first.clone()),
                &first,
            ),
            file(
                "second.onnx",
                server.put("second.onnx", second.clone()),
                &second,
            ),
        ],
    );
    let dest = tempfile::tempdir().unwrap();
    // The first file is already installed: its check reports it complete and
    // the test cancels there, so the loop reaches the next file with the
    // token cancelled — the case the check between files guards.
    let dir = dest.path().join("vad");
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("first.onnx"), &first).unwrap();
    fs::write(dir.join(".first.onnx.sha256"), digest(&first).to_string()).unwrap();
    let installer = Installer::open(dest.path()).unwrap();
    let cancel = CancellationToken::new();
    let stop = cancel.clone();
    let reports = Mutex::new(Vec::new());
    let progress = |now: InstallProgress| {
        reports.lock().push(now.on_disk.get());
        if now.on_disk.get() == first.len() as u64 {
            stop.cancel();
        }
    };

    let outcome = installer
        .install_watched(&model, &progress, &cancel)
        .await
        .unwrap();

    assert_eq!(outcome, Outcome::Stopped);
    assert!(dest.path().join("vad/first.onnx").exists());
    assert!(!dest.path().join("vad/second.onnx").exists());
    assert!(
        server.ranges().is_empty(),
        "the file after the pause was asked for"
    );
    assert!(
        !dest.path().join(".partial/vad/second.onnx.part").exists(),
        "a partial file was created for the file after the pause"
    );
    assert_eq!(
        reports.lock().last().copied(),
        Some(first.len() as u64),
        "the file after the pause reported progress"
    );
}

#[tokio::test]
async fn a_file_already_installed_for_another_model_is_reused_without_downloading() {
    let server = FileServer::start().await;
    let shared = content(12_000);
    let voice_a = content(1_000);
    let voice_b = content(1_200);
    let shared_url = server.put("model.safetensors", shared.clone());
    let model_a = model(
        "voice-a",
        vec![
            file("model.safetensors", shared_url.clone(), &shared),
            file(
                "a.safetensors",
                server.put("a.safetensors", voice_a.clone()),
                &voice_a,
            ),
        ],
    );
    let model_b = model(
        "voice-b",
        vec![
            file("model.safetensors", shared_url.clone(), &shared),
            file(
                "b.safetensors",
                server.put("b.safetensors", voice_b.clone()),
                &voice_b,
            ),
        ],
    );
    let dest = tempfile::tempdir().unwrap();
    let installer = Installer::open(dest.path()).unwrap();

    assert_eq!(
        installer.install(&model_a).await.unwrap(),
        Outcome::Installed
    );
    assert_eq!(server.ranges().len(), 2, "model_a fetched its two files");

    let reports = Mutex::new(Vec::new());
    let outcome = installer
        .install_watched(
            &model_b,
            &|now: InstallProgress| reports.lock().push(now),
            &CancellationToken::new(),
        )
        .await
        .unwrap();
    assert_eq!(outcome, Outcome::Installed);
    assert_eq!(
        server.ranges().len(),
        3,
        "shared model.safetensors was reused without downloading again"
    );
    assert!(installed(dest.path(), &model_b).unwrap());
    let last = reports.lock().last().copied().unwrap();
    assert_eq!(last.on_disk.get(), (shared.len() + voice_b.len()) as u64);
    assert_eq!(
        last.received.get(),
        voice_b.len() as u64,
        "only voice_b came over the network"
    );

    // Removing the first model leaves the reused file intact for the second.
    fs::remove_dir_all(dest.path().join("voice-a")).unwrap();
    assert_eq!(
        fs::read(dest.path().join("voice-b/model.safetensors")).unwrap(),
        shared
    );

    // A corrupted sibling is never reused: model_c downloads a clean copy.
    let mut damaged = shared.clone();
    damaged[0] ^= 0xff;
    fs::write(dest.path().join("voice-b/model.safetensors"), &damaged).unwrap();
    let model_c = model(
        "voice-c",
        vec![file("model.safetensors", shared_url, &shared)],
    );
    assert_eq!(
        installer.install(&model_c).await.unwrap(),
        Outcome::Installed
    );
    assert_eq!(server.ranges().len(), 4, "corrupted sibling was skipped");
    assert_eq!(
        fs::read(dest.path().join("voice-c/model.safetensors")).unwrap(),
        shared
    );
}

#[tokio::test]
async fn a_temporary_file_left_by_a_killed_move_is_deleted_at_open() {
    let dest = tempfile::tempdir().unwrap();
    let dir = dest.path().join("vad");
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join(".jarvis-models-abc.part"), b"cut").unwrap();
    fs::write(dir.join("vad.onnx"), b"kept").unwrap();

    let _installer = Installer::open(dest.path()).unwrap();

    assert!(!dir.join(".jarvis-models-abc.part").exists());
    assert!(dir.join("vad.onnx").exists());
}

#[tokio::test]
async fn a_file_a_sibling_model_holds_needs_no_room() {
    let server = FileServer::start().await;
    let bytes = content(8_000);
    let shared = || {
        file(
            "shared.bin",
            server.put("shared.bin", bytes.clone()),
            &bytes,
        )
    };
    let (first, second) = (
        model("voice-a", vec![shared()]),
        model("voice-b", vec![shared()]),
    );
    let dest = tempfile::tempdir().unwrap();
    Installer::open(dest.path())
        .unwrap()
        .install(&first)
        .await
        .unwrap();
    // No room at all, not even the reserve.
    let installer = Installer::open(dest.path())
        .unwrap()
        .with_free_space(Arc::new(|_| Some(0)));

    installer.install(&second).await.unwrap();

    assert!(
        same_file::is_same_file(
            dest.path().join("voice-a/shared.bin"),
            dest.path().join("voice-b/shared.bin")
        )
        .unwrap()
    );
    assert_eq!(server.ranges().len(), 1, "downloaded again");
}
