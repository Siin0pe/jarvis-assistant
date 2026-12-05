//! Milliseconds for the events and the latencies, from `Duration`:
//! saturating, never wrapping. The wall clock is a port,
//! [`Clock`](crate::Clock), given by the application.

use std::time::Duration;

/// Whole milliseconds in `duration`. Saturates at `u64::MAX`, after 584
/// million years: no conversion can fail.
pub(crate) fn millis(duration: Duration) -> u64 {
    duration
        .as_secs()
        .saturating_mul(1000)
        .saturating_add(u64::from(duration.subsec_millis()))
}

/// A latency for [`LatencyStats`](jarvis_protocol::LatencyStats), which holds
/// a `u32`: saturates at `u32::MAX`, after 49 days. The one saturating
/// conversion of the core.
pub(crate) fn latency_ms(millis: u64) -> u32 {
    u32::try_from(millis).unwrap_or(u32::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_whole_milliseconds() {
        assert_eq!(millis(Duration::from_micros(1_500_999)), 1_500);
        assert_eq!(millis(Duration::ZERO), 0);
    }

    #[test]
    fn saturates_instead_of_wrapping() {
        assert_eq!(millis(Duration::MAX), u64::MAX);
        assert_eq!(latency_ms(u64::from(u32::MAX) + 1), u32::MAX);
        assert_eq!(latency_ms(1_234), 1_234);
    }
}
