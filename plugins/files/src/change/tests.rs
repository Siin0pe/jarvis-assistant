use super::*;

fn folder_with(files: &[(&str, &str)]) -> tempfile::TempDir {
    let dir = tempfile::tempdir().expect("a folder");
    for (name, content) in files {
        fs::write(dir.path().join(name), content).expect("written");
    }
    dir
}

fn at(dir: &tempfile::TempDir, name: &str) -> String {
    dir.path().join(name).to_string_lossy().into_owned()
}

fn pair(from: &str, to: &str) -> Rename {
    Rename {
        from: from.to_owned(),
        to: to.to_owned(),
    }
}

#[test]
fn a_write_returns_what_it_changed() {
    let dir = folder_with(&[("a.txt", "one\n")]);
    let diff = write(&at(&dir, "a.txt"), "two\n").expect("written");
    assert!(diff.contains("-one\n+two\n"), "{diff}");
    assert_eq!(
        fs::read_to_string(at(&dir, "a.txt")).expect("read"),
        "two\n"
    );
}

#[test]
fn a_write_never_drops_most_of_a_long_file() {
    let folder = tempfile::tempdir().expect("folder");
    let file = folder.path().join("notes.txt");
    let path = file.to_str().expect("a path");
    let long = "une ligne\n".repeat(400);
    fs::write(&file, &long).expect("written");

    let some = "une ligne\n".repeat(199);
    let refused = write(path, &some).expect_err("most of the text lost");
    assert!(matches!(refused, FilesError::LosesText(_)), "{refused}");
    assert!(refused.to_string().contains("Do not delete it"));
    assert_eq!(fs::read_to_string(&file).expect("read"), long);

    // Half of it stays, and a short file is rewritten as the user wants.
    write(path, &"une ligne\n".repeat(200)).expect("half kept");
    write(path, "vide").expect("a short file");
}

#[test]
fn a_write_over_the_limit_is_refused_and_the_file_is_kept() {
    let dir = folder_with(&[("a.txt", "one\n")]);
    let over = "a".repeat(usize::try_from(WRITE_MAX_BYTES).expect("small") + 1);
    assert!(matches!(
        write(&at(&dir, "a.txt"), &over),
        Err(FilesError::TooLarge { .. })
    ));
    assert_eq!(fs::read(at(&dir, "a.txt")).expect("read"), b"one\n");
    // At the limit it is written.
    let exact = "a".repeat(usize::try_from(WRITE_MAX_BYTES).expect("small"));
    write(&at(&dir, "a.txt"), &exact).expect("written");
    assert_eq!(
        fs::read(at(&dir, "a.txt")).expect("read").len(),
        exact.len()
    );
}

#[test]
fn a_write_leaves_a_file_it_could_not_show() {
    let dir = folder_with(&[]);
    fs::write(at(&dir, "binary"), [0xff]).expect("written");
    assert!(write(&at(&dir, "binary"), "text").is_err());
    assert_eq!(fs::read(at(&dir, "binary")).expect("read"), [0xff]);
}

#[test]
fn a_batch_with_one_bad_rename_renames_nothing() {
    let dir = folder_with(&[("a", "A"), ("b", "B"), ("taken", "T")]);
    let root = dir.path().to_string_lossy();
    for second in [
        pair("b", "taken"),
        pair("b", "../out"),
        pair("missing", "c"),
        pair("b", "x"),
    ] {
        let batch = [pair("a", "x"), second];
        assert!(rename(&root, &batch).is_err(), "{batch:?}");
        assert!(dir.path().join("a").exists(), "{batch:?}");
    }
    rename(&root, &[pair("a", "x"), pair("b", "y")]).expect("renamed");
    assert_eq!(fs::read_to_string(at(&dir, "y")).expect("read"), "B");
}

#[test]
fn a_move_never_overwrites() {
    let dir = folder_with(&[("a", "A"), ("b", "B")]);
    let moved = move_to(&at(&dir, "a"), &at(&dir, "b"));
    assert!(matches!(moved, Err(FilesError::Exists(_))));
    assert_eq!(fs::read_to_string(at(&dir, "b")).expect("read"), "B");
    move_to(&at(&dir, "a"), &at(&dir, "c")).expect("moved");
    assert!(!dir.path().join("a").exists());
}

#[test]
fn a_delete_never_takes_a_tree() {
    let dir = folder_with(&[("a", "A")]);
    assert!(delete(&dir.path().to_string_lossy()).is_err());
    assert!(dir.path().join("a").exists());
    delete(&at(&dir, "a")).expect("deleted");
    assert!(!dir.path().join("a").exists());
}
