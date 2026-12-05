//! The last seconds of audio, kept in memory (spec §6.1).
//!
//! The beginning of a sentence comes before the speech detector notices it,
//! and « Qu'est-ce que tu en penses, Jarvis ? » comes before the wake word:
//! both are read back from here. Nothing is written to disk (§6.1).

use std::ops::Range;

/// Why audio could not be read from an [`AudioHistory`].
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum HistoryError {
    /// A setting outside its range.
    #[error("invalid audio history settings: {reason}")]
    InvalidSettings {
        /// Which setting, and the range it must be in.
        reason: &'static str,
    },
    /// The range is empty or reversed.
    #[error("empty audio range {start}..{end}")]
    Empty {
        /// First sample asked for.
        start: u64,
        /// End of the range asked for.
        end: u64,
    },
    /// The start of the range was already overwritten.
    #[error("audio from sample {start} is gone: the history starts at {oldest}")]
    TooOld {
        /// First sample asked for.
        start: u64,
        /// Oldest sample still kept.
        oldest: u64,
    },
    /// The end of the range was not received yet.
    #[error("audio up to sample {end} is not received yet: the history ends at {received}")]
    NotYet {
        /// End of the range asked for.
        end: u64,
        /// Samples received so far.
        received: u64,
    },
}

/// A ring of the last samples received, 16 kHz mono.
///
/// A sample is named by its position: the number of samples received before
/// it. The ring keeps the last `capacity` of them.
#[derive(Clone, PartialEq)]
pub struct AudioHistory {
    ring: Vec<f32>,
    /// Samples received so far: the position of the next one.
    received: u64,
}

impl std::fmt::Debug for AudioHistory {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AudioHistory")
            .field("capacity", &self.ring.len())
            .field("received", &self.received)
            .finish()
    }
}

impl AudioHistory {
    /// An empty history that keeps the last `capacity` samples.
    ///
    /// # Errors
    ///
    /// [`HistoryError::InvalidSettings`] when `capacity` is zero.
    pub fn new(capacity: usize) -> Result<Self, HistoryError> {
        if capacity == 0 {
            return Err(HistoryError::InvalidSettings {
                reason: "the history must keep at least one sample",
            });
        }
        Ok(Self {
            ring: vec![0.0; capacity],
            received: 0,
        })
    }

    /// Samples kept at most.
    #[must_use]
    pub fn capacity(&self) -> usize {
        self.ring.len()
    }

    /// Samples received so far: the position after the newest one.
    #[must_use]
    pub fn received(&self) -> u64 {
        self.received
    }

    /// Position of the oldest sample still kept.
    #[must_use]
    pub fn oldest(&self) -> u64 {
        self.received.saturating_sub(self.capacity_u64())
    }

    /// Appends samples, overwriting the oldest ones past the capacity.
    pub fn push(&mut self, samples: &[f32]) {
        let capacity = self.ring.len();
        // Only the last `capacity` samples can survive.
        let skipped = samples.len().saturating_sub(capacity);
        let kept = &samples[skipped..];
        let mut at = self.index(self.received + skipped as u64);
        let mut rest = kept;
        while !rest.is_empty() {
            let n = rest.len().min(capacity - at);
            self.ring[at..at + n].copy_from_slice(&rest[..n]);
            rest = &rest[n..];
            at = 0;
        }
        self.received += samples.len() as u64;
    }

    /// Appends the samples of `range` to `out`.
    ///
    /// # Errors
    ///
    /// [`HistoryError::Empty`] for an empty range, [`HistoryError::TooOld`]
    /// when its start was overwritten and [`HistoryError::NotYet`] when its
    /// end was not received yet. Nothing is appended then.
    pub fn read(&self, range: Range<u64>, out: &mut Vec<f32>) -> Result<(), HistoryError> {
        let Range { start, end } = range;
        if end <= start {
            return Err(HistoryError::Empty { start, end });
        }
        if start < self.oldest() {
            return Err(HistoryError::TooOld {
                start,
                oldest: self.oldest(),
            });
        }
        if end > self.received {
            return Err(HistoryError::NotYet {
                end,
                received: self.received,
            });
        }
        let (from, to) = (self.index(start), self.index(end));
        if from < to {
            out.extend_from_slice(&self.ring[from..to]);
        } else {
            // The range wraps around the end of the ring (`from == to` is a
            // range of the whole capacity).
            out.extend_from_slice(&self.ring[from..]);
            out.extend_from_slice(&self.ring[..to]);
        }
        Ok(())
    }

    /// Forgets every sample: positions start again from zero.
    pub fn clear(&mut self) {
        self.received = 0;
    }

    fn capacity_u64(&self) -> u64 {
        self.ring.len() as u64
    }

    /// Index in the ring of the sample at `position`.
    #[expect(
        clippy::cast_possible_truncation,
        reason = "the remainder is below the ring's length, a usize"
    )]
    fn index(&self, position: u64) -> usize {
        (position % self.capacity_u64()) as usize
    }
}

#[cfg(test)]
mod tests {
    use super::{AudioHistory, HistoryError};

    #[expect(clippy::cast_precision_loss, reason = "small test values")]
    fn ramp(range: std::ops::Range<u64>) -> Vec<f32> {
        range.map(|i| i as f32).collect()
    }

    fn read(history: &AudioHistory, range: std::ops::Range<u64>) -> Result<Vec<f32>, HistoryError> {
        let mut out = Vec::new();
        history.read(range, &mut out).map(|()| out)
    }

    #[test]
    fn a_history_without_capacity_is_refused() {
        assert!(matches!(
            AudioHistory::new(0),
            Err(HistoryError::InvalidSettings { .. })
        ));
    }

    #[test]
    fn it_keeps_the_last_samples_across_the_wrap() {
        let mut history = AudioHistory::new(10).expect("a capacity");
        // Pushes of every size, so writes start anywhere in the ring.
        for range in [0..3, 3..10, 10..17, 17..18, 18..24] {
            history.push(&ramp(range));
        }
        assert_eq!(history.received(), 24);
        assert_eq!(history.oldest(), 14);
        assert_eq!(read(&history, 14..24), Ok(ramp(14..24)));
        assert_eq!(read(&history, 18..21), Ok(ramp(18..21)));
        assert_eq!(read(&history, 15..23), Ok(ramp(15..23)));
    }

    #[test]
    fn a_push_longer_than_the_ring_keeps_its_end() {
        let mut history = AudioHistory::new(4).expect("a capacity");
        history.push(&ramp(0..3));
        history.push(&ramp(3..13));
        assert_eq!(history.oldest(), 9);
        assert_eq!(read(&history, 9..13), Ok(ramp(9..13)));
    }

    #[test]
    fn a_range_outside_the_history_is_an_error() {
        let mut history = AudioHistory::new(4).expect("a capacity");
        history.push(&ramp(0..6));
        assert_eq!(
            read(&history, 1..5),
            Err(HistoryError::TooOld {
                start: 1,
                oldest: 2
            })
        );
        assert_eq!(
            read(&history, 3..7),
            Err(HistoryError::NotYet {
                end: 7,
                received: 6
            })
        );
        assert_eq!(
            read(&history, 4..4),
            Err(HistoryError::Empty { start: 4, end: 4 })
        );
    }

    #[test]
    fn clear_starts_positions_again() {
        let mut history = AudioHistory::new(4).expect("a capacity");
        history.push(&ramp(0..6));
        history.clear();
        assert_eq!((history.received(), history.oldest()), (0, 0));
        history.push(&ramp(7..9));
        assert_eq!(read(&history, 0..2), Ok(ramp(7..9)));
    }
}
