//! The model file the user brings (`profile.add`): the disk side of
//! the core's [`ModelFiles`] port. It resolves and reads; the core
//! judges what it read.

use std::fs::File;
use std::io::Read;

use jarvis_protocol::{ModelFileError, ModelFileHead, ModelFiles};
use soft_canonicalize::soft_canonicalize;

/// Reads a model file from the disk. Blocking.
#[derive(Debug, Clone, Copy, Default)]
pub struct DiskModelFiles;

impl ModelFiles for DiskModelFiles {
    fn head(&self, path: &str, len: usize) -> Result<ModelFileHead, ModelFileError> {
        let file = soft_canonicalize(path).map_err(|_unresolved| ModelFileError::Unresolved)?;
        if !file.is_file() {
            return Err(ModelFileError::NotAFile);
        }
        let mut bytes = Vec::with_capacity(len);
        // The size from the open file, so it is the file whose head is read.
        let size = File::open(&file)
            .and_then(|mut open| {
                let size = open.metadata()?.len();
                Read::by_ref(&mut open)
                    .take(u64::try_from(len).unwrap_or(u64::MAX))
                    .read_to_end(&mut bytes)?;
                Ok(size)
            })
            .map_err(|_unreadable| ModelFileError::Unreadable)?;
        Ok(ModelFileHead {
            canonical: file.to_string_lossy().into_owned(),
            bytes,
            size: jarvis_protocol::Bytes::new(size),
        })
    }
}

#[cfg(test)]
mod tests {
    use jarvis_protocol::{ModelFileError, ModelFiles as _};
    use soft_canonicalize::soft_canonicalize;

    use super::DiskModelFiles;

    #[test]
    fn a_file_is_read_up_to_the_length_asked_at_its_canonical_path() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir(dir.path().join("sub")).unwrap();
        let path = dir.path().join("model.gguf");
        std::fs::write(&path, b"GGUF\x03\x00\x00\x00 and more").unwrap();
        // Through `..`: the canonical path is the file's own.
        let detour = dir.path().join("sub").join("..").join("model.gguf");
        let head = DiskModelFiles.head(&detour.to_string_lossy(), 8).unwrap();
        assert_eq!(head.bytes, b"GGUF\x03\x00\x00\x00");
        assert_eq!(head.size.get(), 17, "the whole file's size");
        let expected = soft_canonicalize(&path).unwrap();
        assert_eq!(head.canonical, expected.to_string_lossy());
    }

    #[test]
    fn a_short_file_gives_what_it_holds() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("short.gguf");
        std::fs::write(&path, b"GG").unwrap();
        let head = DiskModelFiles.head(&path.to_string_lossy(), 8).unwrap();
        assert_eq!(head.bytes, b"GG");
        assert_eq!(head.size, jarvis_protocol::Bytes::new(2));
    }

    #[test]
    fn a_folder_or_a_missing_file_is_no_model_file() {
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path().to_string_lossy().into_owned();
        assert_eq!(
            DiskModelFiles.head(&folder, 8),
            Err(ModelFileError::NotAFile)
        );
        let missing = dir.path().join("missing.gguf");
        assert_eq!(
            DiskModelFiles.head(&missing.to_string_lossy(), 8),
            Err(ModelFileError::NotAFile)
        );
    }
}
