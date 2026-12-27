//! Whether a model is installed, without downloading or hashing anything:
//! the installer skips such a model, and the settings show a
//! voice that is not as one to download (`voice.list`). Built
//! without the `download` feature, so a crate that only reads the manifest
//! can ask.

use std::fs;
use std::path::{Path, PathBuf};

use crate::error::Result;
use crate::manifest::{Model, ModelFile};
use crate::record;

/// In an unpacked model's folder, the SHA-256 of the archive it came from,
/// written once every file is in place.
pub(crate) const ARCHIVE_MARKER: &str = ".archive.sha256";

/// The folder of partial downloads, one per model, kept between runs to
/// resume them.
pub(crate) const PARTIAL_DIR: &str = ".partial";

/// Whether `model` is installed in `dest`, from what proves it without
/// hashing a file again: an unpacked archive's `.archive.sha256`, and for
/// each plain file its size and the record of the SHA-256 it was checked
/// with (`.<name>.sha256`, written by the installer). A file
/// installed before these records existed reads as not installed; an
/// install then hashes it once and records it, without downloading it.
///
/// Blocking file I/O: an async caller runs it on a blocking thread. Takes
/// no lock: an install running meanwhile shows as not installed yet.
///
/// # Errors
///
/// [`ModelsError::Io`](crate::ModelsError::Io) when a file or a record exists but cannot be read.
pub fn installed(dest: &Path, model: &Model) -> Result<bool> {
    let dir = model.dir_in(dest);
    if let [
        file @ ModelFile {
            unpack: Some(_), ..
        },
    ] = model.files.as_slice()
    {
        return record::names(&dir.join(ARCHIVE_MARKER), &file.sha256);
    }
    for file in &model.files {
        if !record::holds(&dir, file)? {
            return Ok(false);
        }
    }
    Ok(true)
}

/// The bytes `model` still downloads into `dest`, by the installer's own
/// rule ([`file_to_download`]). Reads sizes and markers only. Blocking.
#[must_use]
pub(crate) fn bytes_to_download(dest: &Path, model: &Model) -> u64 {
    let dir = model.dir_in(dest);
    let partial = dest.join(PARTIAL_DIR).join(&model.id);
    model
        .files
        .iter()
        .filter_map(|file| file_to_download(file, &dir, &partial))
        .fold(0, u64::saturating_add)
}

/// The bytes `file` still downloads, less what a download already kept in
/// `partial`; `None` when it is in place in `dir`. A plain file of the right
/// size is in place even without its record: an install hashes it, and
/// downloads it again only when it is damaged.
pub(crate) fn file_to_download(file: &ModelFile, dir: &Path, partial: &Path) -> Option<u64> {
    let len = |path: PathBuf| fs::metadata(path).map_or(0, |meta| meta.len());
    let in_place = match file.unpack {
        Some(_) => record::names(&dir.join(ARCHIVE_MARKER), &file.sha256).unwrap_or(false),
        None => len(dir.join(&file.name)) == file.size,
    };
    let kept = || len(partial.join(format!("{}.part", file.name))).min(file.size);
    (!in_place).then(|| file.size - kept())
}

#[cfg(test)]
mod tests {
    use super::{ARCHIVE_MARKER, PARTIAL_DIR, bytes_to_download, fs, installed};
    use crate::Manifest;

    const DIGEST: &str = "0000000000000000000000000000000000000000000000000000000000000001";

    fn manifest() -> Manifest {
        Manifest::from_toml(&format!(
            r#"
            version = 1
            [[models]]
            id = "plain"
            description = "two files"
            license = "MIT"
            homepage = "https://example.com"
            [[models.files]]
            name = "a.bin"
            url = "https://example.com/a.bin"
            size = 3
            sha256 = "{DIGEST}"
            [[models.files]]
            name = "b.bin"
            url = "https://example.com/b.bin"
            size = 2
            sha256 = "{DIGEST}"

            [[models]]
            id = "packed"
            description = "an archive"
            license = "MIT"
            homepage = "https://example.com"
            [[models.files]]
            name = "packed.tar.bz2"
            url = "https://example.com/packed.tar.bz2"
            size = 10
            sha256 = "{DIGEST}"
            unpack = "tar_bz2"
            "#
        ))
        .unwrap()
    }

    #[test]
    fn plain_files_are_installed_once_each_has_its_size_and_record() {
        let models = tempfile::tempdir().unwrap();
        let manifest = manifest();
        let model = manifest.model("plain").unwrap();
        assert!(!installed(models.path(), model).unwrap());
        let dir = models.path().join("plain");
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("a.bin"), b"abc").unwrap();
        assert!(!installed(models.path(), model).unwrap(), "b.bin missing");
        fs::write(dir.join("b.bin"), b"x").unwrap();
        assert!(!installed(models.path(), model).unwrap(), "b.bin cut short");
        fs::write(dir.join("b.bin"), b"xy").unwrap();
        assert!(
            !installed(models.path(), model).unwrap(),
            "no record of their check"
        );
        fs::write(dir.join(".a.bin.sha256"), DIGEST).unwrap();
        fs::write(dir.join(".b.bin.sha256"), DIGEST).unwrap();
        assert!(installed(models.path(), model).unwrap());
    }

    #[test]
    fn an_archive_is_installed_once_its_folder_records_its_digest() {
        let models = tempfile::tempdir().unwrap();
        let manifest = manifest();
        let model = manifest.model("packed").unwrap();
        let dir = models.path().join("packed");
        fs::create_dir_all(&dir).unwrap();
        assert!(!installed(models.path(), model).unwrap());
        fs::write(dir.join(ARCHIVE_MARKER), "0000\n").unwrap();
        assert!(!installed(models.path(), model).unwrap(), "another version");
        fs::write(dir.join(ARCHIVE_MARKER), format!("{DIGEST}\n")).unwrap();
        assert!(installed(models.path(), model).unwrap());
    }

    #[test]
    fn a_folder_that_cannot_be_read_is_an_error_not_a_missing_model() {
        // A folder where the marker should be: reading it fails with
        // another error than « not found », on every system.
        let models = tempfile::tempdir().unwrap();
        fs::create_dir_all(models.path().join("packed").join(ARCHIVE_MARKER)).unwrap();
        let manifest = manifest();
        let error = installed(models.path(), manifest.model("packed").unwrap()).unwrap_err();
        assert!(matches!(error, crate::ModelsError::Io { .. }), "{error}");
    }

    #[test]
    fn only_what_is_neither_in_place_nor_received_is_still_to_download() {
        let models = tempfile::tempdir().unwrap();
        let manifest = manifest();
        let left = |id: &str| bytes_to_download(models.path(), manifest.model(id).unwrap());
        assert_eq!((left("plain"), left("packed")), (5, 10));

        // Copied by hand, without its record: checked, not downloaded again.
        fs::create_dir_all(models.path().join("plain")).unwrap();
        fs::write(models.path().join("plain").join("a.bin"), b"abc").unwrap();
        assert_eq!(left("plain"), 2);

        let partial = models.path().join(PARTIAL_DIR).join("packed");
        fs::create_dir_all(&partial).unwrap();
        fs::write(partial.join("packed.tar.bz2.part"), b"1234").unwrap();
        assert_eq!(left("packed"), 6);

        fs::create_dir_all(models.path().join("packed")).unwrap();
        fs::write(models.path().join("packed").join(ARCHIVE_MARKER), DIGEST).unwrap();
        assert_eq!(left("packed"), 0);
    }
}
