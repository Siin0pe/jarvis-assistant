//! The echo canceller's reference: what Jarvis plays, at 16 kHz, from the
//! output's thread to the listening thread.
//!
//! A wait-free ring ([`rtrb`]) carries the samples: the writer never blocks
//! nor allocates, so the output may feed it from its audio callback. The
//! reader takes as many reference samples as microphone samples it
//! processes, so the two streams advance at the same pace, the pace of the
//! microphone: what is played after a silence starts at the next block the
//! listening thread reads, never before the speech it echoes (AEC3 needs the
//! reference first, and finds the delay itself).

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use crate::vad::{SAMPLE_RATE, samples_in};

/// Why the echo canceller's reference could not be set up.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum ReferenceError {
    /// The reference's buffer holds no sample, or is too large.
    #[error("invalid echo cancellation settings: {reason}")]
    InvalidSettings {
        /// What is wrong.
        reason: String,
    },
}

/// State shared by the writer and the reader.
#[derive(Debug, Default)]
struct Shared {
    /// Samples written before the last [`EchoReference::clear`]: the reader
    /// skips them.
    cleared_up_to: AtomicU64,
    /// Samples the writer dropped because the ring was full.
    dropped: AtomicU64,
}

/// The writing end of the reference: the speech Jarvis plays, as 16 kHz mono
/// samples. [`EchoTap`](crate::EchoTap) feeds it from the speaker's output.
#[derive(Debug)]
pub struct EchoReference {
    producer: rtrb::Producer<f32>,
    shared: Arc<Shared>,
    /// Samples written so far.
    written: u64,
}

/// The reading end of the reference, owned by the
/// [`EchoCanceller`](crate::EchoCanceller).
#[derive(Debug)]
pub struct ReferenceReader {
    consumer: rtrb::Consumer<f32>,
    shared: Arc<Shared>,
    /// Samples read or skipped so far.
    read: u64,
}

impl EchoReference {
    /// A reference that holds `buffer` of speech not yet read by the
    /// listening thread, and its reader. The listening thread reads while
    /// Jarvis speaks (barge-in needs it), so the buffer has to hold the
    /// longest sentence handed to the output at once: the end of a longer
    /// one is dropped and logged, and the canceller goes to rest a tail
    /// later while that end still sounds.
    ///
    /// # Errors
    ///
    /// [`ReferenceError::InvalidSettings`] when `buffer` holds no sample at
    /// 16 kHz, or more samples than a `usize` counts. A buffer the memory
    /// cannot hold aborts, as any allocation that fails.
    pub fn new(buffer: Duration) -> Result<(Self, ReferenceReader), ReferenceError> {
        let capacity = match samples_in(buffer, SAMPLE_RATE) {
            Some(0) | None => {
                return Err(ReferenceError::InvalidSettings {
                    reason: format!("a reference buffer of {buffer:?} is unusable"),
                });
            }
            Some(capacity) => capacity,
        };
        let (producer, consumer) = rtrb::RingBuffer::new(capacity);
        let shared = Arc::new(Shared::default());
        Ok((
            Self {
                producer,
                shared: Arc::clone(&shared),
                written: 0,
            },
            ReferenceReader {
                consumer,
                shared,
                read: 0,
            },
        ))
    }

    /// Appends samples handed to the loudspeaker, 16 kHz mono. Never blocks
    /// nor allocates; when the ring is full, the newest samples are dropped
    /// and counted, and the reader logs them.
    pub fn push(&mut self, samples: &[f32]) {
        let written = samples.len().min(self.producer.slots());
        if written < samples.len() {
            self.shared
                .dropped
                .fetch_add((samples.len() - written) as u64, Ordering::Relaxed);
        }
        if written == 0 {
            return;
        }
        // `written` is at most the free slots, so the chunk is always there.
        if let Ok(chunk) = self.producer.write_chunk_uninit(written) {
            chunk.fill_from_iter(samples[..written].iter().copied());
            self.written += written as u64;
        }
    }

    /// Forgets what was pushed and not read yet: speech cut by a stop never
    /// sounds, and a reference of it would have the canceller remove a voice
    /// that is not there. What is pushed afterwards is read as usual.
    pub fn clear(&self) {
        // Release: the reader that sees this mark sees the samples before it.
        self.shared
            .cleared_up_to
            .store(self.written, Ordering::Release);
    }
}

impl ReferenceReader {
    /// Reference samples waiting to be read.
    pub(crate) fn pending(&mut self) -> usize {
        self.skip_cleared();
        self.consumer.slots()
    }

    /// Fills `block` with the next reference samples, and with silence past
    /// what is there. Returns how many samples were reference.
    pub(crate) fn take(&mut self, block: &mut [f32]) -> usize {
        self.skip_cleared();
        let taken = block.len().min(self.consumer.slots());
        if let Ok(chunk) = self.consumer.read_chunk(taken) {
            let (first, second) = chunk.as_slices();
            block[..first.len()].copy_from_slice(first);
            block[first.len()..taken].copy_from_slice(second);
            chunk.commit_all();
            self.read += taken as u64;
        }
        block[taken..].fill(0.0);
        self.log_dropped();
        taken
    }

    /// Throws away what is waiting: the canceller is off.
    pub(crate) fn discard(&mut self) {
        let waiting = self.consumer.slots();
        self.skip(waiting);
        self.log_dropped();
    }

    fn skip_cleared(&mut self) {
        let cleared_up_to = self.shared.cleared_up_to.load(Ordering::Acquire);
        if let Some(behind) = cleared_up_to.checked_sub(self.read).filter(|&n| n > 0) {
            // The samples before the mark are all in the ring (Acquire).
            let behind = usize::try_from(behind).unwrap_or(usize::MAX);
            self.skip(behind.min(self.consumer.slots()));
        }
    }

    fn skip(&mut self, count: usize) {
        if let Ok(chunk) = self.consumer.read_chunk(count) {
            chunk.commit_all();
            self.read += count as u64;
        }
    }

    fn log_dropped(&self) {
        // A load first: the writer's counter is not written to at each block.
        if self.shared.dropped.load(Ordering::Relaxed) == 0 {
            return;
        }
        let dropped = self.shared.dropped.swap(0, Ordering::Relaxed);
        if dropped > 0 {
            tracing::warn!(
                dropped,
                "echo reference dropped: the listening thread fell behind"
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pair(capacity: usize) -> (EchoReference, ReferenceReader) {
        let buffer = Duration::from_micros(capacity as u64 * 1_000_000 / u64::from(SAMPLE_RATE));
        EchoReference::new(buffer).unwrap()
    }

    #[test]
    fn samples_are_read_in_order_then_silence() {
        let (mut writer, mut reader) = pair(8);
        writer.push(&[1.0, 2.0, 3.0]);
        let mut block = [9.0; 4];
        assert_eq!(reader.take(&mut block), 3);
        assert_eq!(block, [1.0, 2.0, 3.0, 0.0]);
        assert_eq!(reader.take(&mut block), 0);
        assert_eq!(block, [0.0; 4]);
    }

    #[test]
    fn a_full_ring_drops_and_counts_the_newest_samples() {
        let (mut writer, mut reader) = pair(4);
        writer.push(&[1.0, 2.0, 3.0]);
        writer.push(&[4.0, 5.0, 6.0]);
        assert_eq!(writer.shared.dropped.load(Ordering::Relaxed), 2);
        let mut block = [0.0; 4];
        assert_eq!(reader.take(&mut block), 4);
        assert_eq!(block, [1.0, 2.0, 3.0, 4.0]);
        assert_eq!(writer.shared.dropped.load(Ordering::Relaxed), 0, "logged");
    }

    #[test]
    fn a_clear_skips_what_was_pushed_before_it_only() {
        let (mut writer, mut reader) = pair(16);
        writer.push(&[1.0, 2.0]);
        let mut block = [0.0; 1];
        reader.take(&mut block);
        writer.push(&[3.0, 4.0]);
        writer.clear();
        // Pushed after the clear, before the reader saw it: still read.
        writer.push(&[5.0, 6.0]);
        assert_eq!(reader.pending(), 2);
        let mut block = [0.0; 3];
        assert_eq!(reader.take(&mut block), 2);
        assert_eq!(block, [5.0, 6.0, 0.0]);
    }

    #[test]
    fn discard_empties_the_ring() {
        let (mut writer, mut reader) = pair(8);
        writer.push(&[1.0; 5]);
        reader.discard();
        assert_eq!(reader.pending(), 0);
        writer.push(&[2.0]);
        let mut block = [0.0; 2];
        assert_eq!(reader.take(&mut block), 1);
        assert_eq!(block, [2.0, 0.0]);
    }

    #[test]
    fn a_buffer_without_a_sample_is_refused() {
        assert!(matches!(
            EchoReference::new(Duration::from_micros(10)),
            Err(ReferenceError::InvalidSettings { .. })
        ));
    }

    #[test]
    fn a_clear_leaves_nothing_of_the_speech_pushed_before_it() {
        let (mut writer, mut reader) = pair(8);
        writer.push(&[1.0, 2.0]);
        writer.clear();
        assert_eq!(reader.pending(), 0);
        // What comes after the clear is read from its first sample.
        writer.push(&[3.0]);
        let mut block = [0.0; 2];
        assert_eq!(reader.take(&mut block), 1);
        assert_eq!(block, [3.0, 0.0]);
    }
}
