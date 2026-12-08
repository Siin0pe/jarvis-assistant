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
    /// The range is reversed.
    #[error("reversed audio range {start}..{end}")]
    Reversed {
        /// First sample asked for.
        start: u64,
        /// End of the range asked for.
        end: u64,
    },
    /// The start of the range was overwritten or cleared.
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
/// it. The ring keeps the last `capacity` of them. Positions only grow, even
/// across a clear, so a position read before still names the same sample.
#[derive(Clone)]
pub struct AudioHistory {
    ring: Vec<f32>,
    /// Samples received so far: the position of the next one.
    received: u64,
    /// Position of the first sample received after the last clear.
    cleared: u64,
}

impl std::fmt::Debug for AudioHistory {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AudioHistory")
            .field("capacity", &self.ring.len())
            .field("received", &self.received)
            .field("oldest", &self.oldest())
            .finish_non_exhaustive()
    }
}

/// Equal when they keep the same capacity, positions and samples; what
/// the ring holds outside the samples kept does not count.
impl PartialEq for AudioHistory {
    fn eq(&self, other: &Self) -> bool {
        fn kept(history: &AudioHistory) -> impl Iterator<Item = f32> + '_ {
            (history.oldest()..history.received).map(move |at| history.ring[history.index(at)])
        }
        self.ring.len() == other.ring.len()
            && self.received == other.received
            && self.oldest() == other.oldest()
            && kept(self).eq(kept(other))
    }
}

impl AudioHistory {
    /// An empty history that keeps the last `capacity` samples.
    ///
    /// # Errors
    ///
    /// [`HistoryError::InvalidSettings`] when `capacity` is zero.
    pub(crate) fn new(capacity: usize) -> Result<Self, HistoryError> {
        if capacity == 0 {
            return Err(HistoryError::InvalidSettings {
                reason: "the history must keep at least one sample",
            });
        }
        Ok(Self {
            ring: vec![0.0; capacity],
            received: 0,
            cleared: 0,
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
        self.received
            .saturating_sub(self.capacity_u64())
            .max(self.cleared)
    }

    /// Appends samples, overwriting the oldest ones past the capacity.
    pub(crate) fn push(&mut self, samples: &[f32]) {
        let capacity = self.ring.len();
        // Only the last `capacity` samples can survive.
        let kept = &samples[samples.len().saturating_sub(capacity)..];
        let at = self.index(self.received + (samples.len() - kept.len()) as u64);
        // At most two copies: up to the end of the ring, then from its start.
        let (first, second) = kept.split_at(kept.len().min(capacity - at));
        self.ring[at..at + first.len()].copy_from_slice(first);
        self.ring[..second.len()].copy_from_slice(second);
        self.received += samples.len() as u64;
    }

    /// Appends the samples of `range` to `out`.
    ///
    /// # Errors
    ///
    /// [`HistoryError::Reversed`] for a reversed range,
    /// [`HistoryError::TooOld`] when its start was overwritten or cleared and
    /// [`HistoryError::NotYet`] when its end was not received yet. Nothing
    /// is appended then; an empty range appends nothing.
    pub fn read(&self, range: Range<u64>, out: &mut Vec<f32>) -> Result<(), HistoryError> {
        let Range { start, end } = range;
        if end < start {
            return Err(HistoryError::Reversed { start, end });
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
        if start == end {
            return Ok(());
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

    /// Forgets every sample; positions go on from where they were.
    pub(crate) fn clear(&mut self) {
        self.cleared = self.received;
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
        #[expect(clippy::reversed_empty_ranges, reason = "the case under test")]
        let reversed = 5..4;
        assert_eq!(
            read(&history, reversed),
            Err(HistoryError::Reversed { start: 5, end: 4 })
        );
        assert_eq!(read(&history, 4..4), Ok(Vec::new()));
    }

    /// A position read before the clear names no other sample after it.
    #[test]
    fn clear_forgets_the_samples_and_keeps_the_positions() {
        let mut history = AudioHistory::new(4).expect("a capacity");
        history.push(&ramp(0..6));
        history.clear();
        assert_eq!((history.received(), history.oldest()), (6, 6));
        assert_eq!(
            read(&history, 3..6),
            Err(HistoryError::TooOld {
                start: 3,
                oldest: 6
            })
        );
        history.push(&ramp(6..8));
        assert_eq!(read(&history, 6..8), Ok(ramp(6..8)));
    }

    #[test]
    fn samples_no_longer_kept_do_not_count_in_equality() {
        // Two histories at position 6 that keep the same two samples, one
        // with different samples overwritten in its ring.
        let mut a = AudioHistory::new(4).expect("a capacity");
        a.push(&ramp(0..6));
        let mut b = AudioHistory::new(4).expect("a capacity");
        b.push(&[9.0; 4]);
        b.push(&ramp(4..6));
        a.clear();
        b.clear();
        a.push(&ramp(6..8));
        b.push(&ramp(6..8));
        assert_eq!(a, b);
        b.push(&[0.0]);
        assert_ne!(a, b);
    }

    #[test]
    fn a_failed_read_appends_nothing() {
        let mut history = AudioHistory::new(4).expect("a capacity");
        history.push(&ramp(0..6));
        let mut out = vec![9.0];
        for range in [1..5, 3..7] {
            assert!(history.read(range, &mut out).is_err());
        }
        #[expect(clippy::reversed_empty_ranges, reason = "the case under test")]
        let reversed = 5..4;
        assert!(history.read(reversed, &mut out).is_err());
        assert_eq!(out, [9.0]);
    }

    #[test]
    fn histories_that_keep_different_counts_differ() {
        let mut small = AudioHistory::new(4).expect("a capacity");
        let mut large = AudioHistory::new(6).expect("a capacity");
        small.push(&ramp(0..4));
        large.push(&ramp(0..4));
        assert_ne!(small, large, "the same samples, not the same ring");
    }

    #[test]
    fn a_range_that_starts_at_the_oldest_sample_is_read() {
        let mut history = AudioHistory::new(4).expect("a capacity");
        history.push(&ramp(0..6));
        assert_eq!(history.oldest(), 2);
        assert_eq!(read(&history, 2..6), Ok(ramp(2..6)));
    }

    #[test]
    fn the_accessors_are_the_ring_s_own() {
        let mut history = AudioHistory::new(4).expect("a capacity");
        assert_eq!(
            (history.capacity(), history.received(), history.oldest()),
            (4, 0, 0)
        );
        history.push(&ramp(0..6));
        assert_eq!(
            (history.capacity(), history.received(), history.oldest()),
            (4, 6, 2)
        );
    }
}
