//! The container of an `OOXML` document: a ZIP archive whose XML parts the
//! plugin reads and writes.
//!
//! A change rewrites the archive around one part: every other entry is copied
//! verbatim, and the new archive is written to a temporary file in the same
//! folder, synced, then renamed over the document, so a crash leaves either the
//! old file or the new one (a crash can leave the temporary file behind). A
//! part is never read past [`MAX_PART_BYTES`] decompressed: a small archive
//! can inflate to gigabytes.

use std::fs::{File, Permissions};
use std::io::{Read as _, Write as _};
use std::path::{Path, PathBuf};

use tempfile::NamedTempFile;
use zip::result::ZipError;
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

use crate::error::OfficeError;

/// The most a part may hold once decompressed. A Word body of hundreds of
/// pages is a few megabytes of XML.
pub(crate) const MAX_PART_BYTES: u64 = 64 * 1024 * 1024;

/// One document package on disk.
#[derive(Debug, Clone)]
pub(crate) struct Package {
    path: PathBuf,
}

impl Package {
    /// The package at `path`, which the caller has already canonicalized.
    #[must_use]
    pub(crate) fn new(path: PathBuf) -> Self {
        Self { path }
    }

    /// One part, decompressed.
    ///
    /// # Errors
    ///
    /// [`OfficeError::Io`] when the file cannot be read, and
    /// [`OfficeError::Document`] when it is not a `ZIP` archive or has no such
    /// part.
    pub(crate) fn read_part(&self, part: &str) -> Result<Vec<u8>, OfficeError> {
        let file = File::open(&self.path).map_err(|source| OfficeError::Io {
            path: display(&self.path),
            source,
        })?;
        let mut archive =
            ZipArchive::new(file).map_err(|source| not_a_package(&self.path, part, source))?;
        let mut entry = archive
            .by_name(part)
            .map_err(|source| not_a_package(&self.path, part, source))?;
        let too_big = || OfficeError::Document {
            path: display(&self.path),
            reason: format!("{part} holds more than {} MiB", MAX_PART_BYTES >> 20),
        };
        // The declared size is the archive's word: the read is bounded too.
        if entry.size() > MAX_PART_BYTES {
            return Err(too_big());
        }
        let mut bytes = Vec::new();
        entry
            .by_ref()
            .take(MAX_PART_BYTES + 1)
            .read_to_end(&mut bytes)
            .map_err(|source| OfficeError::Io {
                path: display(&self.path),
                source,
            })?;
        if u64::try_from(bytes.len()).map_or(true, |len| len > MAX_PART_BYTES) {
            return Err(too_big());
        }
        Ok(bytes)
    }

    /// Rewrites the package with `bytes` in place of `part`, every other entry
    /// copied as it was.
    ///
    /// # Errors
    ///
    /// [`OfficeError::Io`] when the file cannot be read or replaced, and
    /// [`OfficeError::Document`] when it is not a `ZIP` archive, has no such
    /// part, or cannot be written back.
    pub(crate) fn replace_part(&self, part: &str, bytes: &[u8]) -> Result<(), OfficeError> {
        let folder = self.path.parent().ok_or_else(|| OfficeError::Document {
            path: display(&self.path),
            reason: "the file has no folder to write in".to_owned(),
        })?;
        let file = File::open(&self.path).map_err(|source| OfficeError::Io {
            path: display(&self.path),
            source,
        })?;
        let permissions = file
            .metadata()
            .map_err(|source| OfficeError::Io {
                path: display(&self.path),
                source,
            })?
            .permissions();
        // A rename replaces a read-only file on Unix: the user's mark is
        // read as a refusal.
        if permissions.readonly() {
            return Err(OfficeError::Document {
                path: display(&self.path),
                reason: "the file is read-only".to_owned(),
            });
        }
        let mut archive =
            ZipArchive::new(file).map_err(|source| not_a_package(&self.path, part, source))?;
        let mut temporary = tempfile::Builder::new()
            .prefix(".jarvis-office-")
            .tempfile_in(folder)
            .map_err(|source| OfficeError::Io {
                path: display(&self.path),
                source,
            })?;
        let mut found = false;
        {
            let mut writer = ZipWriter::new(temporary.as_file_mut());
            for index in 0..archive.len() {
                let entry = archive
                    .by_index(index)
                    .map_err(|source| not_a_package(&self.path, part, source))?;
                let name = entry
                    .name()
                    .map_err(|source| not_a_package(&self.path, part, source))?
                    .into_owned();
                if name == part {
                    if entry.is_dir() {
                        return Err(OfficeError::Document {
                            path: display(&self.path),
                            reason: format!("{part} is a folder, not a part"),
                        });
                    }
                    found = true;
                    // Word writes its parts deflated; anything else is stored
                    // or, where this build can read it, written back deflated.
                    let method = if entry.compression() == CompressionMethod::Stored {
                        CompressionMethod::Stored
                    } else {
                        CompressionMethod::Deflated
                    };
                    writer
                        .start_file(
                            name,
                            SimpleFileOptions::default().compression_method(method),
                        )
                        .map_err(|source| not_a_package(&self.path, part, source))?;
                    writer.write_all(bytes).map_err(|source| OfficeError::Io {
                        path: display(&self.path),
                        source,
                    })?;
                } else {
                    writer
                        .raw_copy_file(entry)
                        .map_err(|source| not_a_package(&self.path, part, source))?;
                }
            }
            if !found {
                return Err(OfficeError::Document {
                    path: display(&self.path),
                    reason: format!("the package has no {part}"),
                });
            }
            writer
                .finish()
                .map_err(|source| not_a_package(&self.path, part, source))?;
        }
        // The source archive still holds the file open; Windows refuses to
        // replace an open file, so it goes before the rename.
        drop(archive);
        self.commit(temporary, permissions, folder)
    }

    /// Puts the new archive in the place of the file: its permission bits, a
    /// sync, a rename, then a sync of the folder.
    fn commit(
        &self,
        temporary: NamedTempFile,
        permissions: Permissions,
        folder: &Path,
    ) -> Result<(), OfficeError> {
        temporary
            .as_file()
            .set_permissions(permissions)
            .map_err(|source| OfficeError::Io {
                path: display(&self.path),
                source,
            })?;
        temporary
            .as_file()
            .sync_all()
            .map_err(|source| OfficeError::Io {
                path: display(&self.path),
                source,
            })?;
        temporary
            .persist(&self.path)
            .map_err(|error| OfficeError::Io {
                path: display(&self.path),
                source: error.error,
            })?;
        // The rename itself reaches the disk once its folder is synced. The
        // file is replaced already: a folder that cannot be synced (Windows
        // has no such call) is no reason to report a failure.
        File::open(folder).and_then(|folder| folder.sync_all()).ok();
        Ok(())
    }
}

#[cfg(test)]
mod tests;

/// The file as the model reads it.
fn display(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

/// A `ZIP` reader's refusal, read as the package's fault, not the caller's.
fn not_a_package(path: &Path, part: &str, source: ZipError) -> OfficeError {
    let reason = match source {
        ZipError::FileNotFound => format!("the package has no {part}"),
        other => format!("the package could not be read: {other}"),
    };
    OfficeError::Document {
        path: display(path),
        reason,
    }
}
