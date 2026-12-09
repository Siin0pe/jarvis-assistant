//! The package on small archives the tests build.

use std::fs;

use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

use super::*;
use crate::ooxml::fixture;

const PART: &str = "word/document.xml";

#[test]
fn a_part_is_replaced_and_the_others_are_kept_verbatim() {
    let dir = tempfile::tempdir().expect("a folder");
    let path = fixture::write(dir.path(), &fixture::document("<w:p/>"));
    let before = fixture::part(&path, "[Content_Types].xml");
    Package::new(path.clone())
        .replace_part(PART, b"<changed/>")
        .expect("the part is replaced");
    assert_eq!(fixture::part(&path, PART), b"<changed/>");
    assert_eq!(fixture::part(&path, "[Content_Types].xml"), before);
    // No temporary file stays in the folder.
    assert_eq!(
        fs::read_dir(dir.path()).expect("the folder reads").count(),
        1
    );
}

#[test]
fn a_package_without_the_part_is_left_as_it_was() {
    let dir = tempfile::tempdir().expect("a folder");
    let path = fixture::write(dir.path(), &fixture::document("<w:p/>"));
    let before = fs::read(&path).expect("the file reads");
    let error = Package::new(path.clone())
        .replace_part("word/other.xml", b"<x/>")
        .expect_err("no such part");
    assert!(matches!(error, OfficeError::Document { .. }), "{error:?}");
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
        matches!(&error, OfficeError::Document { reason, .. } if reason.contains("more than")),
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
    let path = fixture::write(dir.path(), &fixture::document("<w:p/>"));
    let before = fs::read(&path).expect("the file reads");
    let mut permissions = fs::metadata(&path).expect("metadata").permissions();
    permissions.set_readonly(true);
    fs::set_permissions(&path, permissions.clone()).expect("the file is protected");
    let error = Package::new(path.clone())
        .replace_part(PART, b"<changed/>")
        .expect_err("a read-only file");
    assert!(
        matches!(&error, OfficeError::Document { reason, .. } if reason.contains("read-only")),
        "{error:?}"
    );
    assert_eq!(fs::read(&path).expect("the file reads"), before);
    permissions.set_readonly(false);
    fs::set_permissions(&path, permissions).expect("the file is released");
}
