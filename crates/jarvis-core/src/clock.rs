//! The wall clock, a port given by the application ([`Clock`]), and
//! latencies in milliseconds: saturating, never wrapping (`Millis::of`
//! counts a `Duration`).

use std::fmt::Debug;

/// The wall clock, for the session's and turns' times, the first word heard
/// (ENF-01), the last exchange of the listening states and the date in the
/// system prompt. Given by the application, so a test fixes the time.
pub trait Clock: Send + Sync + Debug {
    /// Now, in milliseconds since the Unix epoch.
    fn now(&self) -> jarvis_protocol::Timestamp;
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
    fn saturates_instead_of_wrapping() {
        assert_eq!(latency_ms(u64::from(u32::MAX) + 1), u32::MAX);
        assert_eq!(latency_ms(1_234), 1_234);
    }
}
