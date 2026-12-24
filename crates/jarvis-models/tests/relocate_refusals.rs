//! The destinations the `ModelsRelocation` adapter refuses on Unix: read
//! only, a symbolic link, or a file in place of a folder.

#![cfg(unix)]
#![expect(
    clippy::unwrap_used,
    reason = "test code: a failed unwrap is a failed test"
)]

#[path = "support/relocate.rs"]
mod support;

use std::fs;
use std::os::unix::fs::{PermissionsExt as _, symlink};

use jarvis_protocol::{ModelsFolderFailure, ModelsRelocation as _};
use support::{disk_location, write};

#[tokio::test]
async fn a_read_only_destination_and_symbolic_links_are_refused() {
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

#[tokio::test]
async fn a_link_or_a_file_in_place_of_the_chosen_folder_is_refused() {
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
