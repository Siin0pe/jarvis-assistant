//! English words the unit rule of a delay reads.

/// What follows « at » when it announces no hour: « at the moment ».
pub(super) const NO_HOUR: &[&str] = &["the"];

/// Hours of the clock with a name of their own.
pub(super) const NAMED_HOURS: &[&str] = &["noon", "midnight"];

/// Words before an hour of the clock.
pub(super) const CLOCK_LEADS: &[&str] = &["at", "around", "until"];

/// Parts of an hour, which the model may write in minutes.
pub(super) const PARTS: &[&str] = &["quarter", "quarters", "half"];
