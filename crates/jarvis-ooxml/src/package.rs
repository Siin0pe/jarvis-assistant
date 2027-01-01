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
use std::io::{Cursor, Read, Seek, Write as _};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use tempfile::NamedTempFile;
use zip::result::ZipError;
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

use crate::error::Error;

/// The most a part may hold once decompressed. A Word body of hundreds of
/// pages is a few megabytes of XML.
pub const MAX_PART_BYTES: u64 = 64 * 1024 * 1024;

/// Where a package is read from: its file, or the bytes held.
trait Source: Read + Seek {}

impl<T: Read + Seek> Source for T {}

/// One document package.
#[derive(Clone)]
pub struct Package {
    path: PathBuf,
    /// The bytes, when the caller has read them already.
    held: Option<Arc<[u8]>>,
}

// The bytes held are the user's document: never printed.
impl std::fmt::Debug for Package {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Package")
            .field("path", &self.path)
            .finish_non_exhaustive()
    }
}

impl Package {
    /// The package at `path`, which the caller has already canonicalized.
    #[must_use]
    pub fn new(path: PathBuf) -> Self {
        Self { path, held: None }
    }

    /// The package whose `bytes` the caller has read from `path`: the file is
    /// not opened again, so what is read is what the caller checked. Read
    /// only.
    #[must_use]
    pub fn from_bytes(path: PathBuf, bytes: Arc<[u8]>) -> Self {
        Self {
            path,
            held: Some(bytes),
        }
    }

    /// The archive, to read `part` of it.
    fn archive(&self, part: &str) -> Result<ZipArchive<Box<dyn Source>>, Error> {
        let source: Box<dyn Source> = match &self.held {
            Some(bytes) => Box::new(Cursor::new(Arc::clone(bytes))),
            None => Box::new(File::open(&self.path).map_err(|source| Error::Io {
                path: display(&self.path),
                source,
            })?),
        };
        ZipArchive::new(source).map_err(|source| not_a_package(&self.path, part, source))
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
        let is_xml = |name: &str| {
            Path::new(name)
                .extension()
                .is_some_and(|extension| extension == "xml" || extension == "rels")
        };
        self.check(is_xml, u64::MAX, || Ok(()))
    }

    /// Checks that no part, whatever its name, holds more than
    /// [`MAX_PART_BYTES`] once decompressed, nor all of them more than
    /// `total`: for a library that reads a part under any name. `go_on` is
    /// asked before each part, and its error stops the check.
    ///
    /// # Errors
    ///
    /// That of `go_on`, and those of [`Package::read_part`].
    pub fn check_parts<E: From<Error>>(
        &self,
        total: u64,
        go_on: impl FnMut() -> Result<(), E>,
    ) -> Result<(), E> {
        self.check(|_| true, total, go_on)
    }

    fn check<E: From<Error>>(
        &self,
        wanted: impl Fn(&str) -> bool,
        total: u64,
        mut go_on: impl FnMut() -> Result<(), E>,
    ) -> Result<(), E> {
        let mut archive = self.archive("the package")?;
        let mut left = total;
        for index in 0..archive.len() {
            go_on()?;
            let mut entry = archive
                .by_index(index)
                .map_err(|source| not_a_package(&self.path, "the package", source))?;
            // A name that cannot be read is checked too.
            if entry.name().is_ok_and(|name| !wanted(name.as_ref())) {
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
            let refused = |reason: String| Error::Document {
                path: display(&self.path),
                reason,
            };
            if read > MAX_PART_BYTES {
                let max = MAX_PART_BYTES >> 20;
                return Err(refused(format!("a part holds more than {max} MiB")).into());
            }
            left = left
                .checked_sub(read)
                .ok_or_else(|| refused(format!("its parts hold more than {} MiB", total >> 20)))?;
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
        let mut archive = self.archive(part)?;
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
        Ok(self.archive(part)?.index_for_name(part).is_some())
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
        if self.held.is_some() {
            return Err(Error::Document {
                path: display(&self.path),
                reason: "a package held in memory is not written".to_owned(),
            });
        }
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
