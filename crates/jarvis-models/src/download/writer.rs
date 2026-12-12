//! The disk side of a download: a blocking thread that hashes and writes
//! the blocks the network side hands it, so the next bytes are received
//! while the last ones are written (JAR-295).
//!
//! Before, each chunk was hashed then written through `tokio::fs::File`
//! between two reads of the body: the network waited for the disk, and the
//! disk for the network. Measured on the human's machine (918 MB from
//! Hugging Face, release build): 101 MB/s for the body alone, 28 MB/s
//! hashed and written that way, the hash itself costing 0.6 s. Tokio's
//! documentation advises `std::fs` inside `spawn_blocking` for this
//! (« Tokio's file uses `spawn_blocking` behind the scenes, and this has
//! serious performance consequences », module `tokio::fs`).

use std::fs::File;
use std::io::{self, Seek as _, SeekFrom, Write as _};

use sha2::{Digest as _, Sha256};
use tokio::sync::mpsc;
use tokio::task::JoinHandle;

/// Bytes gathered before a block is handed to the disk: the body arrives
/// in chunks of about 16 KiB (measured), each a call to the thread
/// otherwise.
pub(super) const BLOCK: usize = 1 << 20;

/// Blocks waiting for the disk at most: the network side waits beyond, so
/// a download holds at most `(QUEUE + 2) × BLOCK` in memory (the queue,
/// the block being filled, the block being written). 8 MiB is 80 ms of the
/// human's 100 MB/s line, room for a disk that stalls under
/// load (JAR-295, proposed).
pub(super) const QUEUE: usize = 8;

/// What the thread hands back: the hash of every byte before and of every
/// byte it wrote, or the error that stopped it. Its handle of the file is
/// closed.
pub(super) struct Written {
    pub(super) hasher: Sha256,
    pub(super) error: Option<io::Error>,
}

/// The network side's end: gathers chunks into blocks and hands them over.
pub(super) struct Blocks {
    block: Vec<u8>,
    to_disk: mpsc::Sender<Vec<u8>>,
}

/// Starts the thread that writes `out` from byte `from` on, `hasher`
/// having hashed the bytes before it.
pub(super) fn start(out: File, hasher: Sha256, from: u64) -> (Blocks, JoinHandle<Written>) {
    let (to_disk, blocks) = mpsc::channel(QUEUE);
    let thread = tokio::task::spawn_blocking(move || write(out, hasher, from, blocks));
    (
        Blocks {
            block: Vec::with_capacity(BLOCK),
            to_disk,
        },
        thread,
    )
}

impl Blocks {
    /// Adds `chunk`, handing a full block to the disk; waits while the
    /// queue is full. `false` when the thread stopped (a write failed):
    /// its error is in [`Written`].
    pub(super) async fn push(&mut self, mut chunk: &[u8]) -> bool {
        while !chunk.is_empty() {
            let room = BLOCK - self.block.len();
            let (now, rest) = chunk.split_at(room.min(chunk.len()));
            self.block.extend_from_slice(now);
            chunk = rest;
            if self.block.len() == BLOCK && !self.hand_over().await {
                return false;
            }
        }
        true
    }

    /// Hands the last block over and closes the queue: the thread writes
    /// what it holds, then ends.
    pub(super) async fn close(mut self) {
        if !self.block.is_empty() {
            // A stopped thread has its error already.
            self.hand_over().await;
        }
    }

    async fn hand_over(&mut self) -> bool {
        let block = std::mem::replace(&mut self.block, Vec::with_capacity(BLOCK));
        self.to_disk.send(block).await.is_ok()
    }
}

/// The thread: writes each block after the last, hashing it. On an error
/// it stops reading the queue, so the network side stops too.
fn write(
    mut out: File,
    mut hasher: Sha256,
    from: u64,
    mut blocks: mpsc::Receiver<Vec<u8>>,
) -> Written {
    let error = (|| {
        out.seek(SeekFrom::Start(from))?;
        while let Some(block) = blocks.blocking_recv() {
            out.write_all(&block)?;
            hasher.update(&block);
        }
        out.flush()
    })()
    .err();
    Written { hasher, error }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn content(len: usize) -> Vec<u8> {
        (0..len)
            .map(|n| u8::try_from(n * 7 % 251).unwrap())
            .collect()
    }

    #[tokio::test]
    async fn blocks_are_written_after_the_bytes_kept_and_hashed_with_them() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("model.part");
        // Past a block, and not a multiple of one: the last block is short.
        let whole = content(BLOCK * 2 + 12_345);
        let kept = 5_000;
        std::fs::write(&path, &whole[..kept]).unwrap();
        let out = File::options().write(true).open(&path).unwrap();
        let mut hasher = Sha256::new();
        hasher.update(&whole[..kept]);

        let (mut blocks, thread) = start(out, hasher, kept as u64);
        for chunk in whole[kept..].chunks(16_384) {
            assert!(blocks.push(chunk).await);
        }
        blocks.close().await;
        let written = thread.await.unwrap();

        assert!(written.error.is_none(), "{:?}", written.error);
        assert_eq!(written.hasher.finalize(), Sha256::digest(&whole));
        assert_eq!(std::fs::read(&path).unwrap(), whole);
    }

    #[tokio::test]
    async fn a_failed_write_stops_the_network_side_with_its_error() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("model.part");
        std::fs::write(&path, b"").unwrap();
        // Opened to read only: every write fails.
        let out = File::open(&path).unwrap();

        let (mut blocks, thread) = start(out, Sha256::new(), 0);
        let chunk = content(BLOCK);
        let mut pushed = 0;
        // The queue holds `QUEUE` blocks; past them, a stopped thread
        // refuses the next one instead of waiting forever.
        while blocks.push(&chunk).await {
            pushed += 1;
            assert!(pushed <= QUEUE + 2, "the network side was never stopped");
        }
        blocks.close().await;
        let written = thread.await.unwrap();

        assert!(written.error.is_some());
    }
}
