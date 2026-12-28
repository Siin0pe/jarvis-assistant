//! Downloads one file into a partial file, resuming what an earlier run
//! left, and checks its size and SHA-256.

use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};

use futures::StreamExt;
use http_content_range::{ContentRange, ContentRangeBytes, ContentRangeUnbound};
use reqwest::StatusCode;
use reqwest::header::{CONTENT_RANGE, HeaderMap, RANGE};
use sha2::{Digest, Sha256};
use tokio_util::sync::CancellationToken;
use tracing::{debug, info, warn};

use crate::digest::{Sha256Digest, hash_prefix};
use crate::error::{ModelsError, Result, io_error};
use crate::manifest::ModelFile;

pub(crate) mod http_error;
mod writer;

/// Who follows a download: told the bytes of the file on disk, counting
/// the bytes received, and able to stop it.
#[derive(Clone, Copy)]
pub(crate) struct Watch<'a> {
    /// Called with the bytes of the partial file: once opened (the bytes an
    /// earlier run kept), then after each chunk received.
    pub(crate) progress: &'a (dyn Fn(u64) + Send + Sync),
    /// Bytes received from the network, added to before `progress` is
    /// told: a restart from the first byte does not take them back.
    pub(crate) received: &'a AtomicU64,
    /// Stops the download at once: the bytes received are kept.
    pub(crate) cancel: &'a CancellationToken,
}

/// How a download ended without error.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Fetched {
    /// The file is complete and checked.
    Done,
    /// Stopped by the watch's cancel token; the bytes received are kept.
    Stopped,
}

/// Downloads `file` into `part`, then checks it.
///
/// `part` is kept between runs: bytes already there are hashed again, and
/// only the rest is asked for (`Range`). A server that ignores the range
/// sends the whole file, which replaces them. On success `part` holds the
/// exact file, flushed to the disk (`sync_all`); the caller renames it.
///
/// The caller holds the destination's lock: no other run writes `part`.
///
/// # Errors
///
/// - [`ModelsError::Http`] or [`ModelsError::HttpStatus`] when the request
///   fails; [`ModelsError::Io`] when `part` cannot be written. The bytes
///   received so far are kept, to resume.
/// - [`ModelsError::SizeMismatch`] when the server sends more bytes than the
///   manifest says (`part` is deleted), or fewer (`part` is kept).
/// - [`ModelsError::ChecksumMismatch`] when the file is complete but not the
///   one in the manifest: `part` is deleted.
///
/// A resume that fails (the server refuses the range, or the resumed file
/// has another SHA-256) is tried once more from the first byte.
///
/// When `watch`'s token fires, the download stops at its next wait and
/// returns [`Fetched::Stopped`], the bytes received flushed to `part`.
pub(crate) async fn fetch(
    client: &reqwest::Client,
    file: &ModelFile,
    part: &Path,
    watch: Watch<'_>,
) -> Result<Fetched> {
    let resuming = tokio::fs::metadata(part)
        .await
        .is_ok_and(|meta| meta.len() > 0);
    match attempt(client, file, part, watch).await {
        Ok(Attempt::Done) => Ok(Fetched::Done),
        Ok(Attempt::Stopped) => Ok(Fetched::Stopped),
        // The bytes kept could not be resumed, or were not the start of
        // this file (an older version, a power loss): one more try from the
        // first byte, the partial file being deleted.
        Ok(Attempt::Restart) => restart(client, file, part, watch).await,
        Err(ModelsError::ChecksumMismatch { .. }) if resuming => {
            warn!(file = %file.name, "the resumed file is not the manifest's, starting over");
            restart(client, file, part, watch).await
        }
        Err(err) => Err(err),
    }
}

/// Downloads `file` from its first byte, `part` having been deleted.
async fn restart(
    client: &reqwest::Client,
    file: &ModelFile,
    part: &Path,
    watch: Watch<'_>,
) -> Result<Fetched> {
    match attempt(client, file, part, watch).await? {
        Attempt::Done => Ok(Fetched::Done),
        Attempt::Stopped => Ok(Fetched::Stopped),
        // Without a partial file no range is asked for, so no restart.
        Attempt::Restart => Err(ModelsError::SizeMismatch {
            name: file.name.clone(),
            expected: file.size,
            actual: 0,
        }),
    }
}

/// How one try ended.
enum Attempt {
    Done,
    /// The server refused to resume (`416`, or a `206` that starts
    /// elsewhere): the partial file was deleted.
    Restart,
    /// The watch's token fired: the bytes received are kept.
    Stopped,
}

async fn attempt(
    client: &reqwest::Client,
    file: &ModelFile,
    part: &Path,
    watch: Watch<'_>,
) -> Result<Attempt> {
    let Some(mut partial) = PartialFile::open(part, file.size, watch.cancel).await? else {
        return Ok(Attempt::Stopped);
    };
    (watch.progress)(partial.len);
    if partial.len < file.size {
        let mut request = client.get(&file.url);
        if partial.len > 0 {
            request = request.header(RANGE, format!("bytes={}-", partial.len));
        }
        let sent = tokio::select! {
            biased;
            () = watch.cancel.cancelled() => return Ok(Attempt::Stopped),
            sent = request.send() => sent,
        };
        let response = sent.map_err(|source| ModelsError::Http {
            url: file.url.clone(),
            source: source.into(),
        })?;
        match response.status() {
            StatusCode::PARTIAL_CONTENT
                if partial.len > 0 && resumes_at(response.headers(), partial.len, file.size) =>
            {
                info!(file = %file.name, from = partial.len, "resuming download");
            }
            StatusCode::PARTIAL_CONTENT | StatusCode::RANGE_NOT_SATISFIABLE if partial.len > 0 => {
                debug!(file = %file.name, from = partial.len, "the server cannot resume");
                partial.delete().await?;
                return Ok(Attempt::Restart);
            }
            StatusCode::OK => {
                if partial.len > 0 {
                    debug!(file = %file.name, "the server ignored the range, starting over");
                }
                partial.truncate().await?;
                (watch.progress)(0);
            }
            status => {
                return Err(ModelsError::HttpStatus {
                    url: file.url.clone(),
                    status: status.as_u16(),
                });
            }
        }
        match partial.receive(response, file, watch).await {
            Ok(Fetched::Done) => {}
            Ok(Fetched::Stopped) => return Ok(Attempt::Stopped),
            Err(err) => {
                // Too long: not the file of the manifest.
                if matches!(err, ModelsError::SizeMismatch { .. }) {
                    partial.delete().await?;
                }
                return Err(err);
            }
        }
    }
    partial.finish(file).await?;
    Ok(Attempt::Done)
}

/// The partial file of one download: open, its first `len` bytes hashed.
/// A `std` file, used only on blocking threads ([`writer`]).
struct PartialFile<'a> {
    path: &'a Path,
    out: std::fs::File,
    hasher: Sha256,
    len: u64,
}

impl<'a> PartialFile<'a> {
    /// Opens `path`, created when missing, emptied when longer than `size`,
    /// and hashes the bytes it holds (on a blocking thread). `None` when
    /// `cancel` fires meanwhile: the bytes are kept.
    async fn open(path: &'a Path, size: u64, cancel: &CancellationToken) -> Result<Option<Self>> {
        // Copies: the blocking task may outlive the borrows.
        let (owned, cancel) = (path.to_owned(), cancel.clone());
        let opened = blocking(path, move || {
            let out = std::fs::OpenOptions::new()
                .read(true)
                .write(true)
                .create(true)
                .truncate(false)
                .open(&owned)?;
            let mut len = out.metadata()?.len();
            if len > size {
                len = 0;
                out.set_len(0)?;
            }
            Ok(hash_prefix(&owned, len, &cancel)?.map(|hasher| (out, hasher, len)))
        })
        .await?;
        Ok(opened.map(|(out, hasher, len)| Self {
            path,
            out,
            hasher,
            len,
        }))
    }

    /// Empties the file: the server sends it whole.
    async fn truncate(&mut self) -> Result<()> {
        let out = self.out.try_clone().map_err(io_error(self.path))?;
        blocking(self.path, move || out.set_len(0)).await?;
        self.len = 0;
        self.hasher = Sha256::new();
        Ok(())
    }

    /// Writes the body after the bytes already there, on a blocking thread
    /// fed through a bounded queue ([`writer`]), so the network is read
    /// while the disk writes. Stops with [`ModelsError::SizeMismatch`] as
    /// soon as the file gets longer than `file`'s size; on a broken
    /// connection or a cancel, writes what was received, so the next run
    /// resumes from there. `progress` is told the bytes received, at most
    /// the queue's few MiB ahead of the disk, all of them written before
    /// this returns.
    async fn receive(
        &mut self,
        response: reqwest::Response,
        file: &ModelFile,
        watch: Watch<'_>,
    ) -> Result<Fetched> {
        let out = self.out.try_clone().map_err(io_error(self.path))?;
        let (mut blocks, thread) = writer::start(out, self.hasher.clone(), self.len);
        let mut body = response.bytes_stream();
        let mut len = self.len;
        let ended = loop {
            let next = tokio::select! {
                biased;
                () = watch.cancel.cancelled() => break Ok(Fetched::Stopped),
                next = body.next() => next,
            };
            let Some(chunk) = next else {
                break Ok(Fetched::Done);
            };
            let chunk = match chunk {
                Ok(chunk) => chunk,
                Err(source) => {
                    break Err(ModelsError::Http {
                        url: file.url.clone(),
                        source: source.into(),
                    });
                }
            };
            let longer = len + chunk.len() as u64;
            if longer > file.size {
                break Err(ModelsError::SizeMismatch {
                    name: file.name.clone(),
                    expected: file.size,
                    actual: longer,
                });
            }
            if !blocks.push(&chunk).await {
                // The thread stopped on an error, read below.
                break Ok(Fetched::Done);
            }
            len = longer;
            watch
                .received
                .fetch_add(chunk.len() as u64, Ordering::Relaxed);
            (watch.progress)(len);
        };
        blocks.close().await;
        let written = thread.await.map_err(|err| ModelsError::Io {
            path: self.path.to_owned(),
            source: std::io::Error::other(err),
        })?;
        if let Some(source) = written.error {
            return Err(ModelsError::Io {
                path: self.path.to_owned(),
                source,
            });
        }
        self.hasher = written.hasher;
        self.len = len;
        ended
    }

    /// Checks the size and the SHA-256, then flushes the file to the disk
    /// (`sync_all`). A complete file with another SHA-256 is deleted; a
    /// short one is kept, to resume.
    async fn finish(self, file: &ModelFile) -> Result<()> {
        if self.len != file.size {
            return Err(ModelsError::SizeMismatch {
                name: file.name.clone(),
                expected: file.size,
                actual: self.len,
            });
        }
        let actual = Sha256Digest::of(self.hasher);
        if actual != file.sha256 {
            remove_closed(self.out, self.path).await?;
            return Err(ModelsError::ChecksumMismatch {
                name: file.name.clone(),
                expected: file.sha256,
                actual,
            });
        }
        let out = self.out;
        blocking(self.path, move || out.sync_all()).await
    }

    /// Closes and deletes the file.
    async fn delete(self) -> Result<()> {
        remove_closed(self.out, self.path).await
    }
}

/// Runs blocking file I/O about `path` on a blocking thread.
async fn blocking<T: Send + 'static>(
    path: &Path,
    work: impl FnOnce() -> std::io::Result<T> + Send + 'static,
) -> Result<T> {
    tokio::task::spawn_blocking(work)
        .await
        .map_err(|err| ModelsError::Io {
            path: path.to_owned(),
            source: std::io::Error::other(err),
        })?
        .map_err(io_error(path))
}

/// Closes `out`, then deletes `path`: Windows refuses to delete an open
/// file.
async fn remove_closed(out: std::fs::File, path: &Path) -> Result<()> {
    drop(out);
    remove(path).await
}

/// Whether a `206` answer resumes the partial file: its `Content-Range`
/// (RFC 7233) starts at the `have` bytes kept and, when it names the file's
/// whole length, that is `size`, so a different file stops at once. A
/// range of unknown length (`/*`) still resumes: the SHA-256 checked at the
/// end catches another file. An absent, malformed or unsatisfied range is
/// no resume: the file starts over.
fn resumes_at(headers: &HeaderMap, have: u64, size: u64) -> bool {
    let range = headers
        .get(CONTENT_RANGE)
        .and_then(|value| ContentRange::parse_bytes(value.as_bytes()));
    match range {
        Some(ContentRange::Bytes(ContentRangeBytes {
            first_byte,
            complete_length,
            ..
        })) => first_byte == have && complete_length == size,
        Some(ContentRange::UnboundBytes(ContentRangeUnbound { first_byte, .. })) => {
            first_byte == have
        }
        Some(ContentRange::Unsatisfied(_)) | None => false,
    }
}

async fn remove(path: &Path) -> Result<()> {
    tokio::fs::remove_file(path).await.map_err(io_error(path))
}

#[cfg(test)]
mod tests {
    use reqwest::header::HeaderValue;

    use super::{CONTENT_RANGE, CancellationToken, HeaderMap, PartialFile, resumes_at};

    #[tokio::test]
    async fn a_cancel_while_the_partial_file_is_hashed_keeps_its_bytes() {
        let temp = tempfile::tempdir().unwrap();
        let part = temp.path().join("m.part");
        std::fs::write(&part, b"abc").unwrap();
        let cancel = CancellationToken::new();
        cancel.cancel();

        let opened = PartialFile::open(&part, 10, &cancel).await.unwrap();

        assert!(opened.is_none());
        assert_eq!(std::fs::read(&part).unwrap(), b"abc");
    }

    fn headers(range: Option<&'static str>) -> HeaderMap {
        let mut headers = HeaderMap::new();
        if let Some(range) = range {
            headers.insert(CONTENT_RANGE, HeaderValue::from_static(range));
        }
        headers
    }

    #[test]
    fn a_range_resumes_only_at_the_bytes_kept_and_for_this_file() {
        assert!(resumes_at(&headers(Some("bytes 100-999/1000")), 100, 1000));
        // Elsewhere in the file, or the right start of another file.
        assert!(!resumes_at(&headers(Some("bytes 0-999/1000")), 100, 1000));
        assert!(!resumes_at(
            &headers(Some("bytes 100-1999/2000")),
            100,
            1000
        ));
        // The length unknown: resumed at the right byte only; the SHA-256
        // at the end catches another file.
        assert!(resumes_at(&headers(Some("bytes 100-999/*")), 100, 1000));
        assert!(!resumes_at(&headers(Some("bytes 0-999/*")), 100, 1000));
    }

    #[test]
    fn an_absent_unsatisfied_or_malformed_range_starts_over() {
        for range in [
            None,
            Some("bytes */1000"),
            Some("bytes 100-"),
            Some("items 100-999/1000"),
            Some("bytes 999-100/1000"),
            Some("bytes 100-999/1000 trailing"),
            Some("bytes 100-99999999999999999999/1000"),
        ] {
            assert!(!resumes_at(&headers(range), 100, 1000), "{range:?}");
        }
    }
}
