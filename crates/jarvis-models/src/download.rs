//! Downloads one file into a partial file, resuming what an earlier run
//! left, and checks its size and SHA-256.

use std::path::Path;

use futures::StreamExt;
use reqwest::StatusCode;
use reqwest::header::{CONTENT_RANGE, RANGE};
use sha2::{Digest, Sha256};
use tokio::fs::{File, OpenOptions};
use tokio::io::{AsyncReadExt, AsyncSeekExt, AsyncWriteExt};
use tracing::{debug, info, warn};

use crate::error::{ModelsError, Result, io_error};
use crate::manifest::{ModelFile, Sha256Digest};

/// Bytes read at once to hash what an earlier run already downloaded.
const READ_CHUNK: usize = 1 << 20;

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
pub(crate) async fn fetch(client: &reqwest::Client, file: &ModelFile, part: &Path) -> Result<()> {
    let resuming = tokio::fs::metadata(part)
        .await
        .is_ok_and(|meta| meta.len() > 0);
    match attempt(client, file, part).await {
        Ok(Attempt::Done) => Ok(()),
        // The bytes kept could not be resumed, or were not the start of
        // this file (an older version, a power loss): one more try from the
        // first byte, the partial file being deleted.
        Ok(Attempt::Restart) => restart(client, file, part).await,
        Err(ModelsError::ChecksumMismatch { .. }) if resuming => {
            warn!(file = %file.name, "the resumed file is not the manifest's, starting over");
            restart(client, file, part).await
        }
        Err(err) => Err(err),
    }
}

/// Downloads `file` from its first byte, `part` having been deleted.
async fn restart(client: &reqwest::Client, file: &ModelFile, part: &Path) -> Result<()> {
    match attempt(client, file, part).await? {
        Attempt::Done => Ok(()),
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
}

async fn attempt(client: &reqwest::Client, file: &ModelFile, part: &Path) -> Result<Attempt> {
    let mut out = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(part)
        .await
        .map_err(io_error(part))?;
    let mut have = out.metadata().await.map_err(io_error(part))?.len();
    if have > file.size {
        have = 0;
        out.set_len(0).await.map_err(io_error(part))?;
    }
    let mut hasher = hash_existing(&mut out, part, have).await?;

    if have < file.size {
        let mut request = client.get(&file.url);
        if have > 0 {
            request = request.header(RANGE, format!("bytes={have}-"));
        }
        let response = request.send().await.map_err(|source| ModelsError::Http {
            url: file.url.clone(),
            source,
        })?;
        match response.status() {
            StatusCode::PARTIAL_CONTENT if have > 0 && resumes_at(&response, have) => {
                info!(file = %file.name, from = have, "resuming download");
            }
            StatusCode::PARTIAL_CONTENT | StatusCode::RANGE_NOT_SATISFIABLE if have > 0 => {
                debug!(file = %file.name, from = have, "the server cannot resume");
                drop(out);
                remove(part).await?;
                return Ok(Attempt::Restart);
            }
            StatusCode::OK => {
                if have > 0 {
                    debug!(file = %file.name, "the server ignored the range, starting over");
                }
                have = 0;
                hasher = Sha256::new();
                out.set_len(0).await.map_err(io_error(part))?;
                out.rewind().await.map_err(io_error(part))?;
            }
            status => {
                return Err(ModelsError::HttpStatus {
                    url: file.url.clone(),
                    status: status.as_u16(),
                });
            }
        }
        out.seek(std::io::SeekFrom::Start(have))
            .await
            .map_err(io_error(part))?;
        match receive(response, file, part, &mut out, &mut hasher, have).await {
            Ok(len) => have = len,
            Err(err @ ModelsError::SizeMismatch { .. }) => {
                // Too long: not the file of the manifest. Closed first, as
                // Windows refuses to delete an open file.
                drop(out);
                remove(part).await?;
                return Err(err);
            }
            Err(err) => return Err(err),
        }
    }

    if have != file.size {
        return Err(ModelsError::SizeMismatch {
            name: file.name.clone(),
            expected: file.size,
            actual: have,
        });
    }
    let actual = Sha256Digest::from(<[u8; 32]>::from(hasher.finalize()));
    if actual != file.sha256 {
        drop(out);
        remove(part).await?;
        return Err(ModelsError::ChecksumMismatch {
            name: file.name.clone(),
            expected: file.sha256.to_string(),
            actual: actual.to_string(),
        });
    }
    out.sync_all().await.map_err(io_error(part))?;
    Ok(Attempt::Done)
}

/// Hashes the first `len` bytes of `out`, the part of the file an earlier
/// run downloaded.
async fn hash_existing(out: &mut File, part: &Path, len: u64) -> Result<Sha256> {
    let mut hasher = Sha256::new();
    let mut left = len;
    let mut buffer = vec![0; READ_CHUNK];
    while left > 0 {
        let want = usize::try_from(left).map_or(READ_CHUNK, |left| left.min(READ_CHUNK));
        let read = out
            .read(&mut buffer[..want])
            .await
            .map_err(io_error(part))?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
        left -= read as u64;
    }
    Ok(hasher)
}

/// Whether a `206` answer starts where the partial file ends
/// (`Content-Range: bytes <have>-…`).
fn resumes_at(response: &reqwest::Response, have: u64) -> bool {
    response
        .headers()
        .get(CONTENT_RANGE)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.strip_prefix("bytes "))
        .and_then(|range| range.split_once('-'))
        .is_some_and(|(start, _)| start.trim().parse() == Ok(have))
}

/// Writes the body to `out` after the `have` bytes already there, and
/// returns the new length. Stops with [`ModelsError::SizeMismatch`] as soon
/// as the file gets longer than the manifest says.
async fn receive(
    response: reqwest::Response,
    file: &ModelFile,
    part: &Path,
    out: &mut File,
    hasher: &mut Sha256,
    mut have: u64,
) -> Result<u64> {
    let mut body = response.bytes_stream();
    while let Some(chunk) = body.next().await {
        let chunk = match chunk {
            Ok(chunk) => chunk,
            Err(source) => {
                // Keep what was received: the next run resumes from there.
                out.flush().await.map_err(io_error(part))?;
                return Err(ModelsError::Http {
                    url: file.url.clone(),
                    source,
                });
            }
        };
        have += chunk.len() as u64;
        if have > file.size {
            return Err(ModelsError::SizeMismatch {
                name: file.name.clone(),
                expected: file.size,
                actual: have,
            });
        }
        out.write_all(&chunk).await.map_err(io_error(part))?;
        hasher.update(&chunk);
    }
    out.flush().await.map_err(io_error(part))?;
    Ok(have)
}

async fn remove(path: &Path) -> Result<()> {
    tokio::fs::remove_file(path).await.map_err(io_error(path))
}
