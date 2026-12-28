//! French words the unit rule of a delay reads.

/// What follows « à » when it announces no hour: « à partir de maintenant ».
pub(super) const NO_HOUR: &[&str] = &["la", "le", "les", "l", "partir", "compter"];

/// Hours of the clock with a name of their own.
pub(super) const NAMED_HOURS: &[&str] = &["midi", "minuit"];

/// Words before an hour of the clock.
pub(super) const CLOCK_LEADS: &[&str] = &["à", "vers"];

/// Parts of an hour, which the model may write in minutes.
pub(super) const PARTS: &[&str] = &["quart", "quarts", "demi", "demie"];
