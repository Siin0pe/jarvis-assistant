//! Unpacks a verified archive into a folder.

use std::fs::{self, File};
use std::io::{self, BufReader, Read, Write};
use std::path::{Component, Path, PathBuf};

use bzip2::read::MultiBzDecoder;
use tar::EntryType;

use crate::error::{ModelsError, Result, io_error};

/// Unpacks the `.tar.bz2` archive at `archive` into `into`, without its
/// top folder: `top/encoder.onnx` becomes `into/encoder.onnx`.
///
/// Every entry must sit under the same top folder, and only plain files
/// and folders are written: a link, a device, an absolute path or a `..`
/// is refused, so nothing is written outside `into`. Each file is flushed
/// to the disk (`sync_all`).
///
/// # Errors
///
/// [`ModelsError::Archive`] when the archive cannot be read or holds an
/// entry refused above, [`ModelsError::Io`] when a file cannot be written.
pub(crate) fn tar_bz2(name: &str, archive: &Path, into: &Path) -> Result<()> {
    let reader = BufReader::new(File::open(archive).map_err(io_error(archive))?);
    // Multi-stream: `pbzip2` and `lbzip2` write several bzip2 streams.
    let mut tar = tar::Archive::new(MultiBzDecoder::new(reader));
    let refuse = |reason: String| ModelsError::Archive {
        name: name.to_owned(),
        reason,
    };
    let unreadable = |err: io::Error| refuse(err.to_string());

    let mut top: Option<PathBuf> = None;
    for entry in tar.entries().map_err(unreadable)? {
        let mut entry = entry.map_err(unreadable)?;
        let kind = entry.header().entry_type();
        if matches!(kind, EntryType::XGlobalHeader | EntryType::XHeader) {
            // PAX metadata, not a file (`tar` reads a path held there).
            continue;
        }
        let path = entry.path().map_err(unreadable)?.into_owned();
        let (first, rest) =
            split_top(&path).ok_or_else(|| refuse(format!("unsafe path {}", path.display())))?;
        match &top {
            Some(top) if *top != first => {
                return Err(refuse(format!(
                    "{} is outside the top folder {}",
                    path.display(),
                    top.display()
                )));
            }
            Some(_) => {}
            None => top = Some(first),
        }
        let target = into.join(&rest);
        match kind {
            EntryType::Directory => fs::create_dir_all(&target).map_err(io_error(&target))?,
            EntryType::Regular | EntryType::Continuous if !rest.is_empty() => {
                if let Some(parent) = target.parent() {
                    fs::create_dir_all(parent).map_err(io_error(parent))?;
                }
                let mut out = File::create(&target).map_err(io_error(&target))?;
                copy(&mut entry, &mut out, &target).map_err(|err| match err {
                    Copy::Read(err) => unreadable(err),
                    Copy::Write(err) => err,
                })?;
                out.sync_all().map_err(io_error(&target))?;
            }
            _ => {
                return Err(refuse(format!(
                    "{} is not a plain file or folder",
                    path.display()
                )));
            }
        }
    }
    if top.is_none() {
        return Err(refuse("the archive is empty".to_owned()));
    }
    Ok(())
}

/// Why a copy out of the archive stopped.
enum Copy {
    /// The archive could not be read: it is broken.
    Read(io::Error),
    /// The file could not be written: the disk, not the archive.
    Write(ModelsError),
}

/// Copies an entry into `out`, keeping a broken archive apart from a disk
/// that refuses the write (full, read-only).
fn copy(entry: &mut impl Read, out: &mut File, target: &Path) -> Result<(), Copy> {
    let mut buffer = vec![0; 1 << 16];
    loop {
        let read = entry.read(&mut buffer).map_err(Copy::Read)?;
        if read == 0 {
            return Ok(());
        }
        out.write_all(&buffer[..read])
            .map_err(|err| Copy::Write(io_error(target)(err)))?;
    }
}

/// Splits `top/a/b` into `top` and `a/b`. `None` for a path that is not
/// made of plain names only (absolute, `..`, a Windows prefix). A leading
/// `./` is skipped.
fn split_top(path: &Path) -> Option<(PathBuf, PathBuf)> {
    let mut names = path.components().filter(|c| *c != Component::CurDir);
    let first = match names.next()? {
        Component::Normal(name) => PathBuf::from(name),
        _ => return None,
    };
    let mut rest = PathBuf::new();
    for component in names {
        match component {
            Component::Normal(name) => rest.push(name),
            _ => return None,
        }
    }
    Some((first, rest))
}

#[cfg(test)]
mod tests {
    use super::{Path, PathBuf, split_top};

    #[test]
    fn the_top_folder_is_split_from_the_rest() {
        assert_eq!(
            split_top(Path::new("./model/sub/a.onnx")),
            Some(("model".into(), "sub/a.onnx".into()))
        );
        assert_eq!(
            split_top(Path::new("model/")),
            Some(("model".into(), PathBuf::new()))
        );
    }

    #[test]
    fn a_path_leaving_the_folder_is_refused() {
        for path in ["/etc/passwd", "model/../../a", "../a", ""] {
            assert_eq!(split_top(Path::new(path)), None, "{path} accepted");
        }
    }
}
