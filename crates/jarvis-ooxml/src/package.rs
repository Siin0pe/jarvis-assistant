//! The container of an `OOXML` document: a ZIP archive whose XML parts the
//! plugin reads and writes.
//!
//! A change rewrites the archive around one part: every other entry is copied
//! verbatim, and the new archive is written to a temporary file in the same
//! folder, synced, then renamed over the document, so a crash leaves either the
//! old file or the new one (a crash can leave the temporary file behind). A
//! part is never read past [`MAX_PART_BYTES`] decompressed: a small archive
//! can inflate to gigabytes.

use std::fs::File;
use std::io::{Read as _, Write as _};
use std::path::{Path, PathBuf};

use tempfile::NamedTempFile;
use zip::result::ZipError;
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

use crate::error::Error;

/// The most a part may hold once decompressed. A Word body of hundreds of
/// pages is a few megabytes of XML.
pub const MAX_PART_BYTES: u64 = 64 * 1024 * 1024;

/// One document package on disk.
#[derive(Debug, Clone)]
pub struct Package {
    path: PathBuf,
}

impl Package {
    /// The package at `path`, which the caller has already canonicalized.
    #[must_use]
    pub fn new(path: PathBuf) -> Self {
        Self { path }
    }

    /// Where the package is.
    #[must_use]
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Checks that no XML part holds more than [`MAX_PART_BYTES`] once
    /// decompressed, by reading them: for a caller that hands the file to a
    /// library with no bound of its own.
    ///
    /// # Errors
    ///
    /// Those of [`Package::read_part`].
    pub fn check_xml_parts(&self) -> Result<(), Error> {
        let file = File::open(&self.path).map_err(|source| Error::Io {
            path: display(&self.path),
            source,
        })?;
        let mut archive = ZipArchive::new(file)
            .map_err(|source| not_a_package(&self.path, "the package", source))?;
        for index in 0..archive.len() {
            let mut entry = archive
                .by_index(index)
                .map_err(|source| not_a_package(&self.path, "the package", source))?;
            let is_xml = entry.name().is_ok_and(|name| {
                Path::new(name.as_ref())
                    .extension()
                    .is_some_and(|extension| extension == "xml" || extension == "rels")
            });
            if !is_xml {
                continue;
            }
            let read = std::io::copy(
                &mut entry.by_ref().take(MAX_PART_BYTES + 1),
                &mut std::io::sink(),
            )
            .map_err(|source| Error::Io {
                path: display(&self.path),
                source,
            })?;
            if read > MAX_PART_BYTES {
                return Err(Error::Document {
                    path: display(&self.path),
                    reason: format!("a part holds more than {} MiB", MAX_PART_BYTES >> 20),
                });
            }
        }
        Ok(())
    }

    /// One part, decompressed.
    ///
    /// # Errors
    ///
    /// [`Error::Io`] when the file cannot be read, and
    /// [`Error::Document`] when it is not a `ZIP` archive or has no such
    /// part.
    pub fn read_part(&self, part: &str) -> Result<Vec<u8>, Error> {
        let file = File::open(&self.path).map_err(|source| Error::Io {
            path: display(&self.path),
            source,
        })?;
        let mut archive =
            ZipArchive::new(file).map_err(|source| not_a_package(&self.path, part, source))?;
        let mut entry = archive
            .by_name(part)
            .map_err(|source| not_a_package(&self.path, part, source))?;
        let too_big = || Error::Document {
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
            .map_err(|source| Error::Io {
                path: display(&self.path),
                source,
            })?;
        if u64::try_from(bytes.len()).map_or(true, |len| len > MAX_PART_BYTES) {
            return Err(too_big());
        }
        Ok(bytes)
    }

    /// One part, as its XML tree.
    ///
    /// # Errors
    ///
    /// Those of [`Package::read_part`], and [`Error::Document`] when the part
    /// is not XML this crate reads.
    pub fn load(&self, part: &str) -> Result<crate::xml::Document, Error> {
        crate::xml::parse(&self.read_part(part)?).map_err(|error| Error::Document {
            path: display(&self.path),
            reason: format!("{part}: {error}"),
        })
    }

    /// Whether the package has this part.
    ///
    /// # Errors
    ///
    /// [`Error::Io`] when the file cannot be read, and
    /// [`Error::Document`] when it is not a `ZIP` archive.
    pub fn has_part(&self, part: &str) -> Result<bool, Error> {
        let file = File::open(&self.path).map_err(|source| Error::Io {
            path: display(&self.path),
            source,
        })?;
        let archive =
            ZipArchive::new(file).map_err(|source| not_a_package(&self.path, part, source))?;
        Ok(archive.index_for_name(part).is_some())
    }

    /// Rewrites the package with `bytes` in place of `part`, every other entry
    /// copied as it was.
    ///
    /// # Errors
    ///
    /// [`Error::Io`] when the file cannot be read or replaced, and
    /// [`Error::Document`] when it is not a `ZIP` archive, has no such
    /// part, or cannot be written back.
    pub fn replace_part(&self, part: &str, bytes: &[u8]) -> Result<(), Error> {
        self.change_parts(&[(part, bytes)], &[])
    }

    /// Rewrites the package with each part of `replaced` holding its new
    /// bytes, without the parts of `removed`, and every other entry copied as
    /// it was: all the changes reach the disk, or none does.
    ///
    /// # Errors
    ///
    /// Those of [`Package::replace_part`], for each part named.
    pub fn change_parts(&self, replaced: &[(&str, &[u8])], removed: &[&str]) -> Result<(), Error> {
        let part = replaced.first().map_or("the package", |(name, _)| *name);
        let folder = self.path.parent().ok_or_else(|| Error::Document {
            path: display(&self.path),
            reason: "the file has no folder to write in".to_owned(),
        })?;
        let file = File::open(&self.path).map_err(|source| Error::Io {
            path: display(&self.path),
            source,
        })?;
        let permissions = file
            .metadata()
            .map_err(|source| Error::Io {
                path: display(&self.path),
                source,
            })?
            .permissions();
        // A rename replaces a read-only file on Unix: the user's mark is
        // read as a refusal.
        if permissions.readonly() {
            return Err(Error::Document {
                path: display(&self.path),
                reason: "the file is read-only".to_owned(),
            });
        }
        let mut archive =
            ZipArchive::new(file).map_err(|source| not_a_package(&self.path, part, source))?;
        let mut temporary = tempfile::Builder::new()
            .prefix(".jarvis-ooxml-")
            .tempfile_in(folder)
            .map_err(|source| Error::Io {
                path: display(&self.path),
                source,
            })?;
        let mut found = 0;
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
                if removed.contains(&name.as_str()) {
                    found += 1;
                } else if let Some((part, bytes)) =
                    replaced.iter().find(|(part, _)| *part == name.as_str())
                {
                    if entry.is_dir() {
                        return Err(Error::Document {
                            path: display(&self.path),
                            reason: format!("{part} is a folder, not a part"),
                        });
                    }
                    found += 1;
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
                    writer.write_all(bytes).map_err(|source| Error::Io {
                        path: display(&self.path),
                        source,
                    })?;
                } else {
                    writer
                        .raw_copy_file(entry)
                        .map_err(|source| not_a_package(&self.path, part, source))?;
                }
            }
            // Each part is named once in a package: `ZipArchive` keeps one
            // entry per name.
            if found != replaced.len() + removed.len() {
                return Err(Error::Document {
                    path: display(&self.path),
                    reason: format!("the package lacks {part} or a part changed with it"),
                });
            }
            writer
                .finish()
                .map_err(|source| not_a_package(&self.path, part, source))?;
        }
        // The source archive still holds the file open; Windows refuses to
        // replace an open file, so it goes before the rename.
        drop(archive);
        temporary
            .as_file()
            .set_permissions(permissions)
            .map_err(|source| Error::Io {
                path: display(&self.path),
                source,
            })?;
        self.commit(temporary, folder)
    }

    /// Writes a new package at this path with `parts`, replacing the file if
    /// it exists. Every part is deflated, as Office writes them; an existing
    /// file keeps its permission bits.
    ///
    /// # Errors
    ///
    /// [`Error::Io`] when the file cannot be written, and
    /// [`Error::Document`] when the path is a folder, the file is read-only,
    /// or the archive cannot be written.
    pub fn write(&self, parts: &[(&str, &[u8])]) -> Result<(), Error> {
        let folder = self.path.parent().ok_or_else(|| Error::Document {
            path: display(&self.path),
            reason: "the file has no folder to write in".to_owned(),
        })?;
        let permissions = match std::fs::metadata(&self.path) {
            Ok(metadata) => {
                if metadata.is_dir() {
                    return Err(Error::Document {
                        path: display(&self.path),
                        reason: "the path is a folder".to_owned(),
                    });
                }
                if metadata.permissions().readonly() {
                    return Err(Error::Document {
                        path: display(&self.path),
                        reason: "the file is read-only".to_owned(),
                    });
                }
                Some(metadata.permissions())
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
            Err(source) => {
                return Err(Error::Io {
                    path: display(&self.path),
                    source,
                });
            }
        };
        let mut temporary = tempfile::Builder::new()
            .prefix(".jarvis-ooxml-")
            .tempfile_in(folder)
            .map_err(|source| Error::Io {
                path: display(&self.path),
                source,
            })?;
        {
            let mut writer = ZipWriter::new(temporary.as_file_mut());
            for &(name, bytes) in parts {
                writer
                    .start_file(
                        name,
                        SimpleFileOptions::default()
                            .compression_method(CompressionMethod::Deflated),
                    )
                    .map_err(|source| not_a_package(&self.path, name, source))?;
                writer.write_all(bytes).map_err(|source| Error::Io {
                    path: display(&self.path),
                    source,
                })?;
            }
            writer
                .finish()
                .map_err(|source| not_a_package(&self.path, "the package", source))?;
        }
        if let Some(permissions) = permissions {
            temporary
                .as_file()
                .set_permissions(permissions)
                .map_err(|source| Error::Io {
                    path: display(&self.path),
                    source,
                })?;
        }
        self.commit(temporary, folder)
    }

    /// Puts the new archive in the place of the file: a sync, a rename, then a
    /// sync of the folder.
    fn commit(&self, temporary: NamedTempFile, folder: &Path) -> Result<(), Error> {
        temporary.as_file().sync_all().map_err(|source| Error::Io {
            path: display(&self.path),
            source,
        })?;
        temporary.persist(&self.path).map_err(|error| Error::Io {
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
fn not_a_package(path: &Path, part: &str, source: ZipError) -> Error {
    let reason = match source {
        ZipError::FileNotFound => format!("the package has no {part}"),
        other => format!("the package could not be read: {other}"),
    };
    Error::Document {
        path: display(path),
        reason,
    }
}
