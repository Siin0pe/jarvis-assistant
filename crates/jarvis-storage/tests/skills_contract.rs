//! A plugin's skills folder read through the public API (JAR-212): which
//! files are skills, and what an unreadable one does.

use std::fs;

use jarvis_storage::StorageError;
use jarvis_storage::skills::read;

#[test]
fn an_uppercase_extension_is_not_a_skill() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("NOTES.MD"), "not a skill").unwrap();
    fs::write(dir.path().join("mails.md"), "write a mail").unwrap();

    let skills = read(dir.path()).unwrap();
    assert_eq!(skills.len(), 1);
    assert_eq!(skills[0].name, "mails");
}

#[test]
fn a_file_without_an_extension_is_not_a_skill() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("README"), "not a skill").unwrap();
    fs::write(dir.path().join("mails.md"), "write a mail").unwrap();

    let skills = read(dir.path()).unwrap();
    assert_eq!(skills.len(), 1);
    assert_eq!(skills[0].name, "mails");
}

#[test]
fn a_skill_that_is_not_utf8_is_an_error() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("mails.md"), "write a mail").unwrap();
    fs::write(dir.path().join("broken.md"), [0xff, 0xfe, 0x00]).unwrap();

    let err = read(dir.path()).unwrap_err();
    assert!(
        matches!(&err, StorageError::Io { path, .. } if path.ends_with("broken.md")),
        "{err}"
    );
}

#[test]
fn a_skill_keeps_its_unicode_name() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("café.md"), "préparer un café").unwrap();

    let skills = read(dir.path()).unwrap();
    assert_eq!(skills.len(), 1);
    assert_eq!(skills[0].name, "café");
    assert_eq!(skills[0].text, "préparer un café");
}
