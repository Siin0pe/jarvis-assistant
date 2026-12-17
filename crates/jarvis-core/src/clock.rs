//! The wall clock, a port given by the application ([`Clock`]).

use std::fmt::Debug;

/// The wall clock, for the session's and turns' times, the first word heard
/// (ENF-01), the last exchange of the listening states and the date in the
/// system prompt. Given by the application, so a test fixes the time.
pub trait Clock: Send + Sync + Debug {
    /// Now, in milliseconds since the Unix epoch.
    fn now(&self) -> jarvis_protocol::Timestamp;
}
