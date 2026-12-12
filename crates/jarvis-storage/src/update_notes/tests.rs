use std::fs;
use std::path::PathBuf;

use jarvis_protocol::UpdateNotes as _;

use super::{UPDATE_NOTES_FILE, UpdateNotesFile};

fn notes() -> (tempfile::TempDir, UpdateNotesFile, PathBuf) {
    let dir = tempfile::tempdir().expect("a folder");
    let path = dir.path().join(UPDATE_NOTES_FILE);
    (dir, UpdateNotesFile::new(path.clone()), path)
}

#[test]
fn notes_are_shown_once_at_the_start_of_their_version() {
    let (_dir, notes, _path) = notes();
    notes.keep("0.1.1", "Les nouveautés").expect("kept");
    assert_eq!(notes.take("0.1.1"), Ok(Some("Les nouveautés".to_owned())));
    assert_eq!(notes.take("0.1.1"), Ok(None), "taken once");
}

#[test]
fn notes_for_another_version_stay_for_theirs() {
    let (_dir, notes, _path) = notes();
    notes.keep("0.1.1", "Les nouveautés").expect("kept");
    assert_eq!(
        notes.take("0.1.0"),
        Ok(None),
        "the running version is older"
    );
    assert_eq!(notes.take("0.1.1"), Ok(Some("Les nouveautés".to_owned())));
}

#[test]
fn no_file_is_no_notes() {
    let (_dir, notes, _path) = notes();
    assert_eq!(notes.take("0.1.1"), Ok(None));
}

#[test]
fn a_file_that_is_not_notes_is_an_error_reported_once() {
    let (_dir, notes, path) = notes();
    fs::write(&path, "not json").expect("written");
    let error = notes
        .take("0.1.1")
        .expect_err("an error, never « no notes »");
    assert!(
        !error.contains("not json"),
        "never the file's text: {error}"
    );
    assert!(!path.exists(), "removed, so the next start says nothing");
    assert_eq!(notes.take("0.1.1"), Ok(None));
}

#[test]
fn a_field_this_build_does_not_know_is_an_error() {
    let (_dir, notes, path) = notes();
    fs::write(&path, r#"{"version":"0.1.1","notes":"x","extra":1}"#).expect("written");
    assert!(notes.take("0.1.1").is_err());
}
