//! The package on small archives the tests build.

use std::fs;

use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

use super::{Error, MAX_PART_BYTES, Package};
use crate::fixture;
use std::io::Write as _;

const PART: &str = "word/document.xml";

#[test]
fn a_new_package_is_written_and_read_back() {
    let dir = tempfile::tempdir().expect("a folder");
    let path = dir.path().join("new.docx");
    Package::new(path.clone())
        .write(&[
            ("[Content_Types].xml", b"<Types/>".as_slice()),
            (PART, b"<w:document/>".as_slice()),
        ])
        .expect("the package is written");
    assert_eq!(
        fixture::part(&path, PART).expect("the fixture is read"),
        b"<w:document/>"
    );
}

#[test]
fn a_part_is_replaced_and_the_others_are_kept_verbatim() {
    let dir = tempfile::tempdir().expect("a folder");
    let path =
        fixture::write(dir.path(), &fixture::document("<w:p/>")).expect("the fixture is written");
    let before = fixture::part(&path, "[Content_Types].xml").expect("the fixture is read");
    Package::new(path.clone())
        .replace_part(PART, b"<changed/>")
        .expect("the part is replaced");
    assert_eq!(
        fixture::part(&path, PART).expect("the fixture is read"),
        b"<changed/>"
    );
    assert_eq!(
        fixture::part(&path, "[Content_Types].xml").expect("the fixture is read"),
        before
    );
    // No temporary file stays in the folder.
    assert_eq!(
        fs::read_dir(dir.path()).expect("the folder reads").count(),
        1
    );
}

#[test]
fn a_package_without_the_part_is_left_as_it_was() {
    let dir = tempfile::tempdir().expect("a folder");
    let path =
        fixture::write(dir.path(), &fixture::document("<w:p/>")).expect("the fixture is written");
    let before = fs::read(&path).expect("the file reads");
    let error = Package::new(path.clone())
        .replace_part("word/other.xml", b"<x/>")
        .expect_err("no such part");
    assert!(matches!(error, Error::Document { .. }), "{error:?}");
    assert_eq!(fs::read(&path).expect("the file reads"), before);
    assert_eq!(
        fs::read_dir(dir.path()).expect("the folder reads").count(),
        1
    );
}

#[test]
fn a_part_that_inflates_past_the_limit_is_refused() {
    let dir = tempfile::tempdir().expect("a folder");
    let path = dir.path().join("bomb.docx");
    let file = fs::File::create(&path).expect("the file is created");
    let mut writer = ZipWriter::new(file);
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    writer.start_file(PART, options).expect("the part starts");
    // Zeros compress to almost nothing: far less than a megabyte on disk.
    let block = vec![0_u8; 1 << 20];
    for _ in 0..=(MAX_PART_BYTES >> 20) {
        writer.write_all(&block).expect("the part is written");
    }
    writer.finish().expect("the package ends");
    assert!(fs::metadata(&path).expect("metadata").len() < 1 << 20);
    let error = Package::new(path)
        .read_part(PART)
        .expect_err("past the limit");
    assert!(
        matches!(&error, Error::Document { reason, .. } if reason.contains("more than")),
        "{error:?}"
    );
}

#[test]
#[expect(
    clippy::permissions_set_readonly_false,
    reason = "the test gives the file back so that its folder can be deleted"
)]
fn a_read_only_file_is_not_replaced() {
    let dir = tempfile::tempdir().expect("a folder");
    let path =
        fixture::write(dir.path(), &fixture::document("<w:p/>")).expect("the fixture is written");
    let before = fs::read(&path).expect("the file reads");
    let mut permissions = fs::metadata(&path).expect("metadata").permissions();
    permissions.set_readonly(true);
    fs::set_permissions(&path, permissions.clone()).expect("the file is protected");
    let error = Package::new(path.clone())
        .replace_part(PART, b"<changed/>")
        .expect_err("a read-only file");
    assert!(
        matches!(&error, Error::Document { reason, .. } if reason.contains("read-only")),
        "{error:?}"
    );
    assert_eq!(fs::read(&path).expect("the file reads"), before);
    permissions.set_readonly(false);
    fs::set_permissions(&path, permissions).expect("the file is released");
}

#[test]
fn parts_past_their_total_are_refused_and_bytes_held_are_not_written() {
    let dir = tempfile::tempdir().expect("a folder");
    let path =
        fixture::write(dir.path(), &fixture::document("<w:p/>")).expect("the fixture is written");
    let held = Package::from_bytes(
        path.clone(),
        fs::read(&path).expect("the file reads").into(),
    );
    let error = held
        .check_parts::<Error>(1, || Ok(()))
        .expect_err("past the total");
    assert!(
        matches!(&error, Error::Document { reason, .. } if reason.starts_with("its parts hold")),
        "{error:?}"
    );
    held.check_parts::<Error>(u64::MAX, || Ok(()))
        .expect("within the total");
    let error = held.replace_part(PART, b"<x/>").expect_err("read only");
    assert!(
        matches!(&error, Error::Document { reason, .. } if reason.contains("held in memory")),
        "{error:?}"
    );
}
