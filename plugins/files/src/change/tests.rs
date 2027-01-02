use super::{
    FilesError, Path, Recycled, Removed, Rename, TEXT_MAX_BYTES, bin, delete, fs, move_to, remove,
    rename, rename_exclusive, write, write_keeping,
};
use crate::change::edit::edit_keeping;
use crate::save::Edited;
use serde_json::{Value, json};

fn facts(told: &str) -> Value {
    serde_json::from_str(told).expect("fields")
}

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

/// A recycle bin of the test's own: the entry moves into `bin` under a name
/// of its own.
fn into(bin: &tempfile::TempDir) -> impl FnOnce(&Path) -> Result<Recycled, FilesError> {
    let kept = fs::read_dir(bin.path()).expect("listed").count();
    let binned = bin.path().join(format!("$R{kept}"));
    move |target| {
        rename_exclusive(target, &binned).map_err(FilesError::io(target))?;
        Ok(Recycled::InBin(binned))
    }
}

/// Writes `content` to the file `name`; the answer, and the text its bin got.
fn replaced(dir: &tempfile::TempDir, name: &str, content: &str) -> (String, Option<String>) {
    let bin = tempfile::tempdir().expect("a bin");
    let told = write_keeping(&at(dir, name), content, into(&bin)).expect("written");
    (told.diff, fs::read_to_string(bin.path().join("$R0")).ok())
}

#[test]
fn a_text_is_never_written_under_the_name_of_another_kind_of_file() {
    let dir = folder_with(&[]);
    for name in ["fiche.pdf", "fiche.DOCX", "notes.xlsx", "photo.png"] {
        let path = at(&dir, name);
        let refused = write(&path, "# Fiche")
            .expect_err("no text in it")
            .to_string();
        assert!(refused.contains("not plain text"), "{name}: {refused}");
        assert!(!Path::new(&path).exists(), "{name}");
    }
    for name in [
        "notes.md",
        "page.html",
        "dessin.svg",
        "lettre.rtf",
        "LISEZMOI",
    ] {
        write(&at(&dir, name), "texte").expect(name);
    }
}

#[test]
fn a_write_keeps_the_previous_version_in_the_bin() {
    let dir = folder_with(&[("a.txt", "one\n"), ("empty.txt", "")]);
    let (_, kept) = replaced(&dir, "a.txt", "two\n");
    assert_eq!(kept.as_deref(), Some("one\n"));
    // Nothing to lose: the same text, an empty file, a new one.
    let (told, kept) = replaced(&dir, "a.txt", "two\n");
    assert!(told.ends_with("is unchanged."), "{told}");
    assert_eq!(kept, None);
    for name in ["empty.txt", "new.txt"] {
        assert_eq!(replaced(&dir, name, "text").1, None, "{name}");
        assert_eq!(fs::read_to_string(at(&dir, name)).expect("read"), "text");
    }
}

#[test]
fn an_edit_replaces_one_passage_and_keeps_the_previous_version() {
    let long = "une ligne\n".repeat(400);
    let dir = folder_with(&[("a.txt", "milk\nbread\neggs\n"), ("long.txt", &long)]);
    let path = at(&dir, "a.txt");
    let bin = tempfile::tempdir().expect("a bin");
    let Edited { diff, lines } = edit_keeping(&path, "bread", "rice", into(&bin)).expect("edited");
    assert_eq!((lines.added, lines.removed), (1, 1));
    assert!(diff.contains("-bread\n+rice\n"), "{diff}");
    assert_eq!(
        fs::read_to_string(&path).expect("read"),
        "milk\nrice\neggs\n"
    );
    assert_eq!(
        fs::read_to_string(bin.path().join("$R0")).expect("read"),
        "milk\nbread\neggs\n"
    );

    // A passage that is not one place changes nothing and recycles nothing.
    for (name, old) in [("a.txt", "bread"), ("a.txt", ""), ("long.txt", "ligne")] {
        let refused = edit_keeping(&at(&dir, name), old, "x", |_| panic!("recycled"));
        assert!(refused.is_err(), "{name}: {old:?}");
    }
    let refused = edit_keeping(&at(&dir, "none.txt"), "a", "b", |_| panic!("recycled"));
    assert!(
        matches!(refused, Err(FilesError::Missing { .. })),
        "{refused:?}"
    );
    assert_eq!(
        fs::read_to_string(at(&dir, "long.txt")).expect("read"),
        long
    );
}

#[test]
fn a_write_whose_previous_version_is_not_kept_leaves_the_file_as_it_was() {
    let dir = folder_with(&[("a.txt", "one\n")]);
    let path = at(&dir, "a.txt");
    let refused = write_keeping(&path, "two\n", |target| {
        bin::outcome(target, Err(std::io::Error::other("no bin here")))
    });
    assert!(
        matches!(refused, Err(FilesError::NoBin { .. })),
        "{refused:?}"
    );
    assert_eq!(fs::read_to_string(&path).expect("read"), "one\n");

    // A bin that is turned off may delete for good.
    let refused = write_keeping(&path, "two\n", |target| {
        fs::remove_file(target).expect("deleted");
        Ok(Recycled::Unseen)
    });
    assert!(
        matches!(refused, Err(FilesError::NotKept { .. })),
        "{refused:?}"
    );
    assert_eq!(fs::read_to_string(&path).expect("read"), "one\n");
    assert_eq!(names(&dir), ["a.txt"]);
}

#[test]
fn a_file_put_there_meanwhile_is_never_replaced() {
    let dir = folder_with(&[("a.txt", "one\n")]);
    let bin = tempfile::tempdir().expect("a bin");
    let path = at(&dir, "a.txt");
    let recycle = into(&bin);
    let refused = write_keeping(&path, "two\n", |target| {
        let recycled = recycle(target);
        fs::write(target, "another program's").expect("written");
        recycled
    });
    assert!(
        matches!(refused, Err(FilesError::LeftInBin { .. })),
        "{refused:?}"
    );
    assert_eq!(
        fs::read_to_string(&path).expect("read"),
        "another program's"
    );
    assert_eq!(
        fs::read_to_string(bin.path().join("$R0")).expect("read"),
        "one\n"
    );
}

#[test]
fn a_write_returns_what_it_changed() {
    let dir = folder_with(&[("a.txt", "one\n")]);
    let (diff, _) = replaced(&dir, "a.txt", "two\n");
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
    assert_eq!(
        facts(&refused.to_string()),
        json!({
            "written": false,
            "reason": "the file is long, and would lose more than half of its text",
            "path": file.to_string_lossy(),
        })
    );
    assert_eq!(fs::read_to_string(&file).expect("read"), long);

    // Half of it stays, and a short file is rewritten as the user wants.
    let bin = tempfile::tempdir().expect("a bin");
    for content in ["une ligne\n".repeat(200), "vide".to_owned()] {
        write_keeping(path, &content, into(&bin)).expect("half kept, then a short file");
    }
}

#[test]
fn a_write_over_the_limit_is_refused_and_the_file_is_kept() {
    let dir = folder_with(&[("a.txt", "one\n")]);
    let over = "a".repeat(usize::try_from(TEXT_MAX_BYTES).expect("small") + 1);
    assert!(matches!(
        write(&at(&dir, "a.txt"), &over),
        Err(FilesError::TooLarge { .. })
    ));
    assert_eq!(fs::read(at(&dir, "a.txt")).expect("read"), b"one\n");
    // At the limit it is written.
    let exact = "a".repeat(usize::try_from(TEXT_MAX_BYTES).expect("small"));
    replaced(&dir, "a.txt", &exact);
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

/// The names in `dir` as they are spelled, which `exists` does not tell on a
/// system that ignores case.
fn names(dir: &tempfile::TempDir) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(dir.path())
        .expect("listed")
        .map(|entry| entry.expect("an entry").file_name())
        .map(|name| name.to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

// On Windows the target of each of these is found: it is the source.
#[test]
fn a_change_of_case_alone_renames_and_moves_a_file_and_a_folder() {
    let dir = folder_with(&[("photo.jpg", "P")]);
    fs::create_dir(at(&dir, "album")).expect("created");
    let root = dir.path().to_string_lossy();
    let batch = [pair("photo.jpg", "Photo.jpg"), pair("album", "Album")];
    rename(&root, &batch).expect("renamed");
    assert_eq!(names(&dir), ["Album", "Photo.jpg"]);
    move_to(&at(&dir, "Photo.jpg"), &at(&dir, "PHOTO.jpg")).expect("moved");
    move_to(&at(&dir, "Album"), &at(&dir, "ALBUM")).expect("moved");
    assert_eq!(names(&dir), ["ALBUM", "PHOTO.jpg"]);
    assert_eq!(
        fs::read_to_string(at(&dir, "PHOTO.jpg")).expect("read"),
        "P"
    );
}

// Only a system that tells case apart holds the two names at once.
#[cfg(target_os = "linux")]
#[test]
fn another_file_whose_name_differs_by_case_is_not_replaced() {
    let dir = folder_with(&[("photo.jpg", "P"), ("Photo.jpg", "Q")]);
    let renamed = rename(
        &dir.path().to_string_lossy(),
        &[pair("photo.jpg", "Photo.jpg")],
    );
    assert!(matches!(renamed, Err(FilesError::Exists(_))), "{renamed:?}");
    let moved = move_to(&at(&dir, "photo.jpg"), &at(&dir, "Photo.jpg"));
    assert!(matches!(moved, Err(FilesError::Exists(_))), "{moved:?}");
    assert_eq!(
        fs::read_to_string(at(&dir, "Photo.jpg")).expect("read"),
        "Q"
    );
}

#[test]
fn a_file_or_an_empty_folder_is_deleted_for_good() {
    let dir = folder_with(&[("a", "A"), ("b", "B")]);
    fs::create_dir(dir.path().join("empty")).expect("a folder");
    for name in ["a", "empty"] {
        let deleted = delete(&at(&dir, name), false).expect("deleted");
        assert_eq!(facts(&deleted)["recycle_bin"], "not_used", "{deleted}");
        assert!(!dir.path().join(name).exists(), "{name}");
    }
    assert!(dir.path().join("b").exists());
}

#[test]
fn a_filled_folder_approved_as_an_empty_one_is_left_as_it_is() {
    // The gate saw nothing there, then a move of the same step filled it.
    let dir = folder_with(&[]);
    fs::create_dir(dir.path().join("photos")).expect("a folder");
    fs::write(dir.path().join("photos").join("a.jpg"), "A").expect("written");
    move_to(&at(&dir, "photos"), &at(&dir, "tmp")).expect("moved");
    let refused = delete(&at(&dir, "tmp"), false);
    assert!(
        matches!(refused, Err(FilesError::NotEmpty(_))),
        "{refused:?}"
    );
    assert!(dir.path().join("tmp").join("a.jpg").exists());
}

/// Takes the folder at `binned` back out of the recycle bin to `original`,
/// with the record the bin keeps of it (`$I…` on Windows, `.trashinfo` on
/// Linux): the test leaves nothing in the bin of who runs it.
fn restore(binned: &Path, original: &Path) {
    fs::rename(binned, original).expect("still in the bin");
    let name = binned.file_name().expect("a name").to_string_lossy();
    let record = name.strip_prefix("$R").map_or_else(
        || {
            let bin = binned.ancestors().nth(2).expect("the bin");
            bin.join("info").join(format!("{name}.trashinfo"))
        },
        |rest| binned.with_file_name(format!("$I{rest}")),
    );
    if record.exists() {
        fs::remove_file(record).expect("the record removed");
    }
}

#[test]
fn a_filled_folder_goes_to_the_recycle_bin_whole_and_comes_back() {
    // The test's own folder only, made for it and taken back.
    let dir = tempfile::tempdir().expect("a folder");
    let folder = dir.path().join("jarvis-test-folder");
    fs::create_dir_all(folder.join("sub")).expect("folders");
    fs::write(folder.join("sub").join("a.txt"), "A").expect("written");
    fs::write(dir.path().join("beside.txt"), "B").expect("written");

    let removed = remove(&folder, true).expect("moved");
    let Removed::Recycled(Recycled::InBin(binned)) = removed else {
        panic!("{removed:?}");
    };
    assert!(!folder.exists());
    assert!(dir.path().join("beside.txt").exists());

    restore(&binned, &folder);
    assert_eq!(
        fs::read_to_string(folder.join("sub").join("a.txt")).expect("read"),
        "A"
    );
}

#[test]
fn a_file_goes_to_the_systems_bin_and_comes_back() {
    let dir = folder_with(&[("jarvis-test.txt", "one\n")]);
    let file = dir.path().join("jarvis-test.txt");
    let recycled = bin::recycle(&file).expect("recycled");
    let Recycled::InBin(binned) = recycled else {
        panic!("{recycled:?}");
    };
    assert!(!file.exists());
    restore(&binned, &file);
    assert_eq!(fs::read_to_string(&file).expect("read"), "one\n");
}

#[test]
fn what_became_of_a_folder_is_read_on_the_disk_not_in_the_bins_answer() {
    let dir = folder_with(&[]);
    let folder = dir.path().join("photos");
    let binned = dir.path().join("$R1");
    let failed = || Err(std::io::Error::other("refused"));
    fs::create_dir(&folder).expect("a folder");

    // Still in its place, whatever the bin answers: nothing is deleted.
    let missing = dir.path().join("$R2");
    for answer in [failed(), Ok(missing.clone())] {
        let refused = bin::outcome(&folder, answer);
        let Err(error @ FilesError::NoBin { .. }) = refused else {
            panic!("{refused:?}");
        };
        assert!(error.to_string().contains("is still there"), "{error}");
    }

    // Moved, then an error or a path that holds nothing: neither "not
    // deleted" nor "can be restored".
    fs::rename(&folder, &binned).expect("moved");
    for answer in [failed(), Ok(missing)] {
        let seen = bin::outcome(&folder, answer).expect("moved");
        assert_eq!(seen, Recycled::Unseen);
    }
    let seen = bin::outcome(&folder, Ok(binned.clone())).expect("moved");
    assert_eq!(seen, Recycled::InBin(binned));
}

#[test]
fn a_deletion_says_whether_its_object_was_seen_in_the_bin() {
    for (removed, bin) in [
        (
            Removed::Recycled(Recycled::InBin(Path::new("/bin/a").to_owned())),
            "seen",
        ),
        (Removed::Recycled(Recycled::Unseen), "not_seen"),
        (Removed::ForGood, "not_used"),
    ] {
        assert_eq!(
            facts(&removed.told("/a")),
            json!({ "deleted": true, "recycle_bin": bin, "path": "/a" })
        );
    }
}

#[test]
fn a_file_put_where_the_approved_folder_was_is_kept() {
    let dir = folder_with(&[("photos", "a file now")]);
    let refused = delete(&at(&dir, "photos"), true);
    assert!(
        matches!(refused, Err(FilesError::NoLongerAFolder(_))),
        "{refused:?}"
    );
    assert!(dir.path().join("photos").exists());
}
