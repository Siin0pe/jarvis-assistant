//! The `ModelsRelocation` adapter over a real folder: a verified copy that
//! leaves the source intact, reused identical files, conflicts, space and
//! permission checks, symbolic links, cancellation and the next start's
//! cleanup (ADR-0243).

#![expect(
    clippy::unwrap_used,
    reason = "test code: a failed unwrap is a failed test"
)]

use crate::support::relocate::{disk_location, write};

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use jarvis_models::{CurrentFolder, DefaultFolder, DiskModelsLocation, FreeSpace};
use jarvis_protocol::{
    ModelsFolderCopy, ModelsFolderFailure, ModelsRelocation, PreviousModelsFolder,
};
use tokio_util::sync::CancellationToken;

fn previous_folder(path: &Path) -> PreviousModelsFolder {
    PreviousModelsFolder::parse(&path.to_string_lossy()).unwrap()
}

fn tree(root: &Path) -> Vec<(String, Vec<u8>)> {
    let mut found = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        for entry in fs::read_dir(&dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                stack.push(path);
            } else {
                let relative = path
                    .strip_prefix(root)
                    .unwrap()
                    .to_string_lossy()
                    .replace('\\', "/");
                found.push((relative, fs::read(&path).unwrap()));
            }
        }
    }
    found.sort();
    found
}

#[tokio::test]
async fn a_move_copies_and_verifies_every_file_except_the_lock() {
    let temp = tempfile::tempdir().unwrap();
    let current = temp.path().join("data").join("models");
    let default = current.clone();
    let chosen = temp.path().join("disk").join("elsewhere");
    write(&current.join("a").join("weights.gguf"), b"weights");
    write(&current.join("a").join(".weights.gguf.sha256"), b"digest");
    write(&current.join(".partial").join("cut.part"), b"cut");
    write(&current.join(".lock"), b"held");
    let location = disk_location(&current, &default, &[]);

    let source = fs::read(current.join("a").join("weights.gguf")).unwrap();
    let info = location.info().await.unwrap();
    assert!(info.present);
    assert_eq!(info.size_bytes, jarvis_protocol::Bytes::new(7 + 6 + 3));

    let checked = location.check(Some(chosen.to_str().unwrap())).await;
    assert_eq!(checked.failure, None);
    assert_eq!(checked.needed_bytes, jarvis_protocol::Bytes::new(7 + 6 + 3));
    let target = chosen.join("Jarvis").join("models");
    assert_eq!(Path::new(&checked.folder), target);

    let copied = location
        .copy(
            Some(chosen.to_str().unwrap()),
            Arc::new(|_: jarvis_protocol::ModelsFolderProgress| {}),
            CancellationToken::new(),
        )
        .await
        .unwrap();
    assert_eq!(
        copied,
        ModelsFolderCopy::Moved {
            folder: checked.folder.clone(),
            copied: true,
        }
    );
    assert_eq!(
        tree(&target),
        vec![
            (".partial/cut.part".to_owned(), b"cut".to_vec()),
            ("a/.weights.gguf.sha256".to_owned(), b"digest".to_vec()),
            ("a/weights.gguf".to_owned(), b"weights".to_vec()),
        ]
    );
    // The source stays intact, its lock included.
    assert_eq!(
        fs::read(current.join("a").join("weights.gguf")).unwrap(),
        source
    );
    assert_eq!(fs::read(current.join(".lock")).unwrap(), b"held");
    assert!(!target.join(".lock").exists(), "the lock was copied");
    // No `.part` temporary file is left behind by the copy.
    assert!(tree(&target).iter().all(|(name, _)| {
        !Path::new(name)
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("part"))
            || name == ".partial/cut.part"
    }));
}

#[tokio::test]
async fn an_identical_file_is_reused_and_a_different_one_is_refused() {
    let temp = tempfile::tempdir().unwrap();
    let current = temp.path().join("data").join("models");
    let default = current.clone();
    let chosen = temp.path().join("disk");
    let target = chosen.join("Jarvis").join("models");
    write(&current.join("same.gguf"), b"same bytes");
    write(&target.join("same.gguf"), b"same bytes");
    let location = disk_location(&current, &default, &[]);

    let copied = location
        .copy(
            Some(chosen.to_str().unwrap()),
            Arc::new(|_: jarvis_protocol::ModelsFolderProgress| {}),
            CancellationToken::new(),
        )
        .await
        .unwrap();
    assert!(matches!(
        copied,
        ModelsFolderCopy::Moved { copied: true, .. }
    ));
    assert_eq!(fs::read(target.join("same.gguf")).unwrap(), b"same bytes");

    write(&current.join("other.gguf"), b"new content");
    write(&target.join("other.gguf"), b"old");
    let location = disk_location(&current, &default, &[]);
    let checked = location.check(Some(chosen.to_str().unwrap())).await;
    assert_eq!(checked.failure, Some(ModelsFolderFailure::Conflict));
    let error = location
        .copy(
            Some(chosen.to_str().unwrap()),
            Arc::new(|_: jarvis_protocol::ModelsFolderProgress| {}),
            CancellationToken::new(),
        )
        .await
        .unwrap_err();
    assert_eq!(error.failure, ModelsFolderFailure::Conflict);
    assert_eq!(fs::read(target.join("other.gguf")).unwrap(), b"old");
    assert_eq!(
        fs::read(current.join("other.gguf")).unwrap(),
        b"new content"
    );
}

#[tokio::test]
async fn a_full_disk_and_a_protected_folder_are_refused_before_copying() {
    let temp = tempfile::tempdir().unwrap();
    let data = temp.path().join("data");
    let current = data.join("Jarvis").join("models");
    let default = current.clone();
    let chosen = temp.path().join("disk");
    write(&current.join("model.gguf"), b"0123456789");
    let full: FreeSpace = Arc::new(|_: &Path| Some(10));
    let location = DiskModelsLocation::new(
        CurrentFolder::new(current.as_path()),
        DefaultFolder::new(default.as_path()),
        vec![data.clone()],
    )
    .with_free_space(full);

    let checked = location.check(Some(chosen.to_str().unwrap())).await;
    assert_eq!(checked.failure, Some(ModelsFolderFailure::DiskFull));
    let error = location
        .copy(
            Some(chosen.to_str().unwrap()),
            Arc::new(|_: jarvis_protocol::ModelsFolderProgress| {}),
            CancellationToken::new(),
        )
        .await
        .unwrap_err();
    assert_eq!(error.failure, ModelsFolderFailure::DiskFull);
    assert!(!chosen.join("Jarvis").join("models").exists());

    let location = disk_location(&current, &default, std::slice::from_ref(&data));
    let inside = data.join("other");
    let checked = location.check(Some(inside.to_str().unwrap())).await;
    assert_eq!(checked.failure, Some(ModelsFolderFailure::Protected));
    let nested_in_current = current.join("x");
    fs::create_dir_all(&nested_in_current).unwrap();
    let checked = location
        .check(Some(nested_in_current.to_str().unwrap()))
        .await;
    assert_eq!(checked.failure, Some(ModelsFolderFailure::Protected));
    let checked = location.check(Some(current.to_str().unwrap())).await;
    assert_eq!(checked.failure, Some(ModelsFolderFailure::Current));
    let checked = location.check(Some("relative")).await;
    assert_eq!(checked.failure, Some(ModelsFolderFailure::Invalid));
    let checked = location.check(None).await;
    assert_eq!(checked.failure, Some(ModelsFolderFailure::Current));

    // When another folder is in use, picking the default folder by path is
    // still refused (returning to the default uses `None`), and a subfolder
    // of the current folder is refused too.
    let other_current = temp.path().join("other").join("Jarvis").join("models");
    write(&other_current.join("model.gguf"), b"0123456789");
    let other_nested = other_current.join("x");
    fs::create_dir_all(&other_nested).unwrap();
    let other_location = disk_location(&other_current, &default, std::slice::from_ref(&data));
    assert_eq!(
        other_location
            .check(Some(other_nested.to_str().unwrap()))
            .await
            .failure,
        Some(ModelsFolderFailure::Protected)
    );
    assert_eq!(
        other_location
            .check(Some(data.to_str().unwrap()))
            .await
            .failure,
        Some(ModelsFolderFailure::Protected)
    );
    assert_eq!(other_location.check(None).await.failure, None);
}

#[tokio::test]
async fn cancelling_stops_the_copy_and_leaves_no_part_file() {
    let temp = tempfile::tempdir().unwrap();
    let current = temp.path().join("data").join("models");
    let default = current.clone();
    let chosen = temp.path().join("disk");
    write(&current.join("big.gguf"), &vec![7_u8; 2 * 1024 * 1024]);
    let location = disk_location(&current, &default, &[]);
    let cancel = CancellationToken::new();
    let trigger = cancel.clone();
    let progress = Arc::new(move |_: jarvis_protocol::ModelsFolderProgress| {
        trigger.cancel();
    });
    let copied = location
        .copy(Some(chosen.to_str().unwrap()), progress, cancel)
        .await
        .unwrap();
    assert_eq!(copied, ModelsFolderCopy::Cancelled);
    let target = chosen.join("Jarvis").join("models");
    assert_eq!(
        fs::read(current.join("big.gguf")).unwrap().len(),
        2 * 1024 * 1024
    );
    if target.exists() {
        assert!(
            tree(&target).is_empty(),
            "a copied file or part stayed: {:?}",
            tree(&target)
        );
    }
}

#[tokio::test]
async fn the_previous_folder_loses_only_the_files_identical_in_the_new_one() {
    let temp = tempfile::tempdir().unwrap();
    let current = temp.path().join("new").join("Jarvis").join("models");
    let previous = temp.path().join("old").join("models");
    write(&current.join("same.gguf"), b"same");
    write(&current.join("changed.gguf"), b"new");
    write(&previous.join("same.gguf"), b"same");
    write(&previous.join("changed.gguf"), b"old");
    write(&previous.join("extra.txt"), b"keep");
    write(&previous.join(".lock"), b"held");
    let location = disk_location(&current, &current, &[]);

    location.cleanup(&previous_folder(&previous)).await.unwrap();
    assert!(!previous.join("same.gguf").exists());
    assert!(previous.join("changed.gguf").exists());
    assert!(previous.join("extra.txt").exists());
    assert!(!previous.join(".lock").exists());
    assert!(current.join("same.gguf").exists());
    assert!(current.join("changed.gguf").exists());

    let empty = temp.path().join("empty-old").join("models");
    write(&empty.join("same.gguf"), b"same");
    write(&empty.join(".lock"), b"");
    location.cleanup(&previous_folder(&empty)).await.unwrap();
    assert!(!empty.exists(), "the emptied previous folder stays");
}

/// A file of the previous folder that is the one in use, by another path.
#[tokio::test]
async fn a_file_that_is_the_one_in_use_is_never_deleted() {
    let temp = tempfile::tempdir().unwrap();
    let current = temp.path().join("new").join("Jarvis").join("models");
    let previous = temp.path().join("old").join("models");
    write(&current.join("model.gguf"), b"weights");
    write(&previous.join("copied.gguf"), b"copied");
    write(&current.join("copied.gguf"), b"copied");
    fs::hard_link(current.join("model.gguf"), previous.join("model.gguf")).unwrap();

    disk_location(&current, &current, &[])
        .cleanup(&previous_folder(&previous))
        .await
        .unwrap();
    assert!(previous.join("model.gguf").exists());
    assert!(!previous.join("copied.gguf").exists());
}

/// `\\localhost\C$\…` is the same disk, and its canonical form does not say it.
#[cfg(windows)]
#[tokio::test]
async fn the_folder_in_use_by_its_network_path_is_refused_and_never_emptied() {
    let temp = tempfile::tempdir().unwrap();
    let chosen = temp.path().join("chosen");
    let current = chosen.join("Jarvis").join("models");
    write(&current.join("model.gguf"), b"weights");
    let local = chosen.to_str().unwrap();
    let (drive, rest) = local.split_once(':').unwrap();
    let share = PathBuf::from(format!(r"\\localhost\{drive}${rest}"));
    if !share.exists() {
        eprintln!("not tried: this account cannot open {drive}$");
        return;
    }
    let location = disk_location(&current, &temp.path().join("default"), &[]);

    let checked = location.check(Some(share.to_str().unwrap())).await;
    assert_eq!(checked.failure, Some(ModelsFolderFailure::Current));
    let below = current.join("below");
    fs::create_dir(&below).unwrap();
    let below = share.join("Jarvis").join("models").join("below");
    let checked = location.check(Some(below.to_str().unwrap())).await;
    assert_eq!(checked.failure, Some(ModelsFolderFailure::Protected));

    let previous = share.join("Jarvis").join("models");
    location.cleanup(&previous_folder(&previous)).await.unwrap();
    assert!(current.join("model.gguf").exists());
}

#[tokio::test]
async fn a_previous_folder_overlapping_the_current_one_is_refused() {
    let temp = tempfile::tempdir().unwrap();
    let current = temp.path().join("new").join("models");
    let previous = current.join("old").join("models");
    write(&current.join("same.gguf"), b"same");
    write(&previous.join("same.gguf"), b"same");
    let location = disk_location(&current, &current, &[]);
    let error = location
        .cleanup(&previous_folder(&previous))
        .await
        .unwrap_err();
    assert_eq!(error.failure, ModelsFolderFailure::Folder);
    assert_eq!(fs::read(previous.join("same.gguf")).unwrap(), b"same");
}

/// Windows marks « Documents » or the desktop so, and anyone writes there.
#[cfg(windows)]
#[tokio::test]
async fn a_folder_windows_marks_read_only_is_taken_when_it_can_be_written() {
    let temp = tempfile::tempdir().unwrap();
    let current = temp.path().join("data").join("models");
    write(&current.join("model.gguf"), b"weights");
    let documents = temp.path().join("Documents");
    fs::create_dir_all(&documents).unwrap();
    let mut marked = fs::metadata(&documents).unwrap().permissions();
    marked.set_readonly(true);
    fs::set_permissions(&documents, marked).unwrap();

    let checked = disk_location(&current, &current, &[])
        .check(Some(documents.to_str().unwrap()))
        .await;

    assert_eq!(checked.failure, None);
}

#[tokio::test]
async fn a_cancelled_copy_takes_back_its_files_and_keeps_those_already_there() {
    let temp = tempfile::tempdir().unwrap();
    let current = temp.path().join("data").join("models");
    write(&current.join("a").join("first.gguf"), b"first");
    write(&current.join("b.gguf"), b"already there");
    write(&current.join("c.gguf"), b"third");
    let location = disk_location(&current, &current, &[]);
    // Stopped once `first.gguf` is placed and `b.gguf` found identical.
    let copy = |chosen: PathBuf, stop_at: u64| {
        let cancel = CancellationToken::new();
        let trigger = cancel.clone();
        let progress = Arc::new(move |now: jarvis_protocol::ModelsFolderProgress| {
            if now.done_bytes.get() >= stop_at {
                trigger.cancel();
            }
        });
        let location = location.clone();
        async move {
            location
                .copy(Some(chosen.to_str().unwrap()), progress, cancel)
                .await
                .unwrap()
        }
    };

    let held = temp.path().join("held");
    write(&held.join("Jarvis/models/b.gguf"), b"already there");
    assert_eq!(copy(held.clone(), 18).await, ModelsFolderCopy::Cancelled);
    assert_eq!(
        tree(&held),
        vec![("Jarvis/models/b.gguf".to_owned(), b"already there".to_vec())]
    );
    assert!(!held.join("Jarvis/models/a").exists());

    // Cancelled at the very end, once the last file is found identical.
    let ended = temp.path().join("ended");
    write(&ended.join("Jarvis/models/c.gguf"), b"third");
    assert_eq!(copy(ended.clone(), 23).await, ModelsFolderCopy::Cancelled);
    assert_eq!(
        tree(&ended),
        vec![("Jarvis/models/c.gguf".to_owned(), b"third".to_vec())]
    );

    // Nothing was there: the chosen folder is left as it was.
    let empty = temp.path().join("empty");
    fs::create_dir_all(&empty).unwrap();
    assert_eq!(copy(empty.clone(), 18).await, ModelsFolderCopy::Cancelled);
    assert_eq!(fs::read_dir(&empty).unwrap().count(), 0);
}

#[tokio::test]
async fn only_the_missing_files_need_room() {
    let temp = tempfile::tempdir().unwrap();
    let current = temp.path().join("data").join("models");
    let chosen = temp.path().join("disk");
    write(&current.join("there.gguf"), b"0123456789");
    write(&current.join("missing.gguf"), b"012");
    write(&chosen.join("Jarvis/models/there.gguf"), b"0123456789");
    let location = DiskModelsLocation::new(
        CurrentFolder::new(current.as_path()),
        DefaultFolder::new(current),
        Vec::new(),
    )
    .with_free_space(Arc::new(|_: &Path| Some(jarvis_models::RESERVE + 3)));

    let checked = location.check(Some(chosen.to_str().unwrap())).await;

    assert_eq!(checked.failure, None);
    assert_eq!(checked.needed_bytes, jarvis_protocol::Bytes::new(3));
}

#[tokio::test]
async fn a_previous_folder_deleted_by_hand_is_done_an_absent_disk_is_not() {
    let temp = tempfile::tempdir().unwrap();
    let current = temp.path().join("new").join("models");
    write(&current.join("model.gguf"), b"weights");
    let location = disk_location(&current, &current, &[]);

    let deleted = temp.path().join("Jarvis").join("models");
    location.cleanup(&previous_folder(&deleted)).await.unwrap();

    let unplugged = temp.path().join("disk").join("Jarvis").join("models");
    let error = location
        .cleanup(&previous_folder(&unplugged))
        .await
        .unwrap_err();
    assert_eq!(error.failure, ModelsFolderFailure::Folder);
}

#[tokio::test]
async fn models_moved_elsewhere_go_back_to_the_default_folder() {
    let temp = tempfile::tempdir().unwrap();
    let data = temp.path().join("data");
    let default = data.join("models");
    let current = temp.path().join("disk").join("Jarvis").join("models");
    write(&current.join("model.gguf"), b"weights");
    let location = disk_location(&current, &default, std::slice::from_ref(&data));
    assert!(!location.info().await.unwrap().is_default);
    let at_default = disk_location(&default, &default, std::slice::from_ref(&data));
    assert!(at_default.info().await.unwrap().is_default);

    let moved = location
        .copy(
            None,
            Arc::new(|_: jarvis_protocol::ModelsFolderProgress| {}),
            CancellationToken::new(),
        )
        .await
        .unwrap();

    assert!(matches!(
        moved,
        ModelsFolderCopy::Moved { copied: true, .. }
    ));
    assert_eq!(fs::read(default.join("model.gguf")).unwrap(), b"weights");
}

#[tokio::test]
async fn the_jarvis_folder_left_empty_goes_with_the_old_models() {
    let temp = tempfile::tempdir().unwrap();
    let current = temp.path().join("new").join("Jarvis").join("models");
    write(&current.join("same.gguf"), b"same");
    let old = |disk: &str| {
        let models = temp.path().join(disk).join("Jarvis").join("models");
        write(&models.join("same.gguf"), b"same");
        models
    };
    let (alone, beside, default) = (old("alone"), old("beside"), old("default"));
    write(&beside.with_file_name("mine.txt"), b"mine");
    let location = disk_location(&current, &default, &[]);

    for previous in [&alone, &beside, &default] {
        location.cleanup(&previous_folder(previous)).await.unwrap();
        assert!(!previous.exists(), "{}", previous.display());
    }

    assert!(!temp.path().join("alone/Jarvis").exists());
    assert!(temp.path().join("alone").exists(), "the user's own folder");
    assert!(temp.path().join("beside/Jarvis/mine.txt").exists());
    assert!(
        temp.path().join("default/Jarvis").exists(),
        "the data folder"
    );
}

#[cfg(unix)]
#[tokio::test]
async fn a_jarvis_link_above_the_old_models_stays() {
    let temp = tempfile::tempdir().unwrap();
    let current = temp.path().join("new").join("Jarvis").join("models");
    write(&current.join("same.gguf"), b"same");
    let real = temp.path().join("real");
    write(&real.join("models").join("same.gguf"), b"same");
    let link = temp.path().join("Jarvis");
    std::os::unix::fs::symlink(&real, &link).unwrap();
    let location = disk_location(&current, &current, &[]);

    location
        .cleanup(&previous_folder(&link.join("models")))
        .await
        .unwrap();

    assert!(!real.join("models").exists());
    assert!(fs::symlink_metadata(&link).is_ok(), "the user's link");
}

#[cfg(unix)]
#[tokio::test]
async fn a_linked_previous_folder_written_with_a_trailing_slash_is_refused() {
    let temp = tempfile::tempdir().unwrap();
    let current = temp.path().join("new").join("Jarvis").join("models");
    write(&current.join("same.gguf"), b"same");
    let real = temp.path().join("real");
    write(&real.join("same.gguf"), b"same");
    let link = temp.path().join("models");
    std::os::unix::fs::symlink(&real, &link).unwrap();
    let location = disk_location(&current, &current, &[]);

    for suffix in ["/", "/."] {
        let written = format!("{}{suffix}", link.display());
        let previous = PreviousModelsFolder::parse(&written).unwrap();
        let error = location.cleanup(&previous).await.unwrap_err();
        assert_eq!(error.failure, ModelsFolderFailure::Symlink, "{suffix}");
    }

    assert!(real.join("same.gguf").exists(), "the linked file");
}

/// Two names of one file, `voice-a/shared.bin` and `voice-b/shared.bin`.
fn linked_voices(models: &Path) {
    write(&models.join("voice-a/shared.bin"), b"0123456789");
    fs::create_dir_all(models.join("voice-b")).unwrap();
    fs::hard_link(
        models.join("voice-a/shared.bin"),
        models.join("voice-b/shared.bin"),
    )
    .unwrap();
}

#[tokio::test]
async fn a_linked_file_counts_once_and_stays_one_file_after_a_move() {
    let temp = tempfile::tempdir().unwrap();
    let current = temp.path().join("data").join("models");
    let chosen = temp.path().join("disk");
    linked_voices(&current);
    let location = DiskModelsLocation::new(
        CurrentFolder::new(current.as_path()),
        DefaultFolder::new(current.as_path()),
        Vec::new(),
    )
    .with_free_space(Arc::new(|_: &Path| Some(jarvis_models::RESERVE + 10)));

    let size = jarvis_protocol::Bytes::new(10);
    assert_eq!(location.info().await.unwrap().size_bytes, size);
    let checked = location.check(Some(chosen.to_str().unwrap())).await;
    assert_eq!((checked.failure, checked.needed_bytes), (None, size));
    let seen = Arc::new(parking_lot::Mutex::new(Vec::new()));
    let told = Arc::clone(&seen);
    location
        .copy(
            Some(chosen.to_str().unwrap()),
            Arc::new(move |now: jarvis_protocol::ModelsFolderProgress| {
                told.lock().push((now.done_bytes, now.total_bytes));
            }),
            CancellationToken::new(),
        )
        .await
        .unwrap();

    assert_eq!(seen.lock().last(), Some(&(size, size)));
    let target = chosen.join("Jarvis").join("models");
    assert!(
        same_file::is_same_file(
            target.join("voice-a/shared.bin"),
            target.join("voice-b/shared.bin")
        )
        .unwrap()
    );
    assert_eq!(
        tree(&target).len(),
        2,
        "no temporary file of the link's trial"
    );
}

#[tokio::test]
async fn a_killed_moves_temporary_files_are_deleted_not_copied_and_their_room_reused() {
    let temp = tempfile::tempdir().unwrap();
    let current = temp.path().join("data").join("models");
    let chosen = temp.path().join("disk");
    let target = chosen.join("Jarvis").join("models");
    write(&current.join("a/model.gguf"), b"0123456789");
    write(&current.join("a/.jarvis-models-src.part"), b"cut");
    write(&current.join("a/kept.part"), b"mine");
    write(&target.join("a/.jarvis-models-dst.part"), b"cut short");
    // Room for the file and the reserve only once the temporary file is gone.
    let location = DiskModelsLocation::new(
        CurrentFolder::new(current.as_path()),
        DefaultFolder::new(current.as_path()),
        Vec::new(),
    )
    .with_free_space(Arc::new(|_: &Path| Some(jarvis_models::RESERVE + 5)));

    let checked = location.check(Some(chosen.to_str().unwrap())).await;
    assert_eq!(checked.failure, None);
    location
        .copy(
            Some(chosen.to_str().unwrap()),
            Arc::new(|_: jarvis_protocol::ModelsFolderProgress| {}),
            CancellationToken::new(),
        )
        .await
        .unwrap();

    let names: Vec<_> = tree(&target).into_iter().map(|(name, _)| name).collect();
    assert_eq!(names, ["a/kept.part", "a/model.gguf"]);
    assert!(!current.join("a/.jarvis-models-src.part").exists());
}

#[tokio::test]
async fn the_previous_folder_loses_a_killed_moves_temporary_files() {
    let temp = tempfile::tempdir().unwrap();
    let current = temp.path().join("new").join("models");
    let previous = temp.path().join("old").join("models");
    write(&current.join("same.gguf"), b"same");
    write(&previous.join("same.gguf"), b"same");
    write(&previous.join("a/.jarvis-models-old.part"), b"cut");

    disk_location(&current, &current, &[])
        .cleanup(&previous_folder(&previous))
        .await
        .unwrap();

    assert!(!previous.exists(), "the emptied previous folder stays");
}
