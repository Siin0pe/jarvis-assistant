//! The `ModelsRelocation` adapter over a real folder: a verified copy that
//! leaves the source intact, reused identical files, conflicts, space and
//! permission checks, symbolic links, cancellation and the next start's
//! cleanup (ADR-0128).

#![expect(
    clippy::unwrap_used,
    reason = "test code: a failed unwrap is a failed test"
)]

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use jarvis_models::{DiskModelsLocation, FreeSpace};
use jarvis_protocol::{ModelsFolderCopy, ModelsFolderFailure, ModelsRelocation};
use tokio_util::sync::CancellationToken;

fn plenty() -> FreeSpace {
    Arc::new(|_| Some(10_000_000_000))
}

fn disk_location(current: &Path, default: &Path, forbidden: &[PathBuf]) -> DiskModelsLocation {
    DiskModelsLocation::new(
        current.to_path_buf(),
        default.to_path_buf(),
        forbidden.to_vec(),
    )
    .with_free_space(plenty())
}

fn write(path: &Path, bytes: &[u8]) {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    fs::write(path, bytes).unwrap();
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
    let location = DiskModelsLocation::new(current.clone(), default.clone(), vec![data.clone()])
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
    let checked = location.check(Some(current.to_str().unwrap())).await;
    assert_eq!(checked.failure, Some(ModelsFolderFailure::Current));
    let checked = location.check(Some("relative")).await;
    assert_eq!(checked.failure, Some(ModelsFolderFailure::Invalid));
    let checked = location.check(None).await;
    assert_eq!(checked.failure, Some(ModelsFolderFailure::Current));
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

    location.cleanup(&previous.to_string_lossy()).await.unwrap();
    assert!(!previous.join("same.gguf").exists());
    assert!(previous.join("changed.gguf").exists());
    assert!(previous.join("extra.txt").exists());
    assert!(!previous.join(".lock").exists());
    assert!(current.join("same.gguf").exists());
    assert!(current.join("changed.gguf").exists());

    let empty = temp.path().join("empty-old").join("models");
    write(&empty.join("same.gguf"), b"same");
    write(&empty.join(".lock"), b"");
    location.cleanup(&empty.to_string_lossy()).await.unwrap();
    assert!(!empty.exists(), "the emptied previous folder stays");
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
        .cleanup(&previous.to_string_lossy())
        .await
        .unwrap_err();
    assert_eq!(error.failure, ModelsFolderFailure::Folder);
    assert_eq!(fs::read(previous.join("same.gguf")).unwrap(), b"same");
}

#[cfg(unix)]
#[tokio::test]
async fn a_read_only_destination_and_symbolic_links_are_refused() {
    use std::os::unix::fs::{PermissionsExt as _, symlink};

    let temp = tempfile::tempdir().unwrap();
    let current = temp.path().join("data").join("models");
    let default = current.clone();
    write(&current.join("model.gguf"), b"weights");
    let read_only = temp.path().join("read-only");
    fs::create_dir_all(&read_only).unwrap();
    fs::set_permissions(&read_only, fs::Permissions::from_mode(0o555)).unwrap();
    let location = disk_location(&current, &default, &[]);
    let checked = location.check(Some(read_only.to_str().unwrap())).await;
    assert_eq!(checked.failure, Some(ModelsFolderFailure::ReadOnly));
    fs::set_permissions(&read_only, fs::Permissions::from_mode(0o755)).unwrap();

    let outside = temp.path().join("outside.txt");
    write(&outside, b"outside");
    symlink(&outside, current.join("link.gguf")).unwrap();
    let checked = location
        .check(Some(temp.path().join("disk").to_str().unwrap()))
        .await;
    assert_eq!(checked.failure, Some(ModelsFolderFailure::Symlink));
}

#[cfg(unix)]
#[tokio::test]
async fn a_link_or_a_file_in_place_of_the_chosen_folder_is_refused() {
    use std::os::unix::fs::symlink;

    let temp = tempfile::tempdir().unwrap();
    let current = temp.path().join("data").join("models");
    write(&current.join("model.gguf"), b"weights");
    let location = disk_location(&current, &current, &[]);

    let real = temp.path().join("real");
    fs::create_dir_all(&real).unwrap();
    let link = temp.path().join("link");
    symlink(&real, &link).unwrap();
    let broken = temp.path().join("broken");
    symlink(temp.path().join("nowhere"), &broken).unwrap();
    let file = temp.path().join("file");
    write(&file, b"not a folder");
    let taken = temp.path().join("taken");
    write(&taken.join("Jarvis").join("models"), b"not a folder");

    for (chosen, failure) in [
        (link, ModelsFolderFailure::Symlink),
        (broken.join("inner"), ModelsFolderFailure::Symlink),
        (file, ModelsFolderFailure::Folder),
        (taken, ModelsFolderFailure::Conflict),
    ] {
        let checked = location.check(Some(chosen.to_str().unwrap())).await;
        assert_eq!(checked.failure, Some(failure), "{}", chosen.display());
    }
    assert!(!real.join("Jarvis").exists());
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
    let location = DiskModelsLocation::new(current.clone(), current, Vec::new())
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
    location.cleanup(deleted.to_str().unwrap()).await.unwrap();

    let unplugged = temp.path().join("disk").join("Jarvis").join("models");
    let error = location
        .cleanup(unplugged.to_str().unwrap())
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
        location.cleanup(&previous.to_string_lossy()).await.unwrap();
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
        .cleanup(&link.join("models").to_string_lossy())
        .await
        .unwrap();

    assert!(!real.join("models").exists());
    assert!(fs::symlink_metadata(&link).is_ok(), "the user's link");
}
