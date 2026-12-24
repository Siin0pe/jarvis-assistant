//! What the voice needs from a system to run its threads first (ADR-0014):
//! each system's `SystemPriority` implements it.

use std::fmt;

use super::level::{Priority, Raised};

/// Why a thread's priority could not be read or changed.
#[derive(Debug, thiserror::Error)]
#[error("thread priority: {0}")]
pub struct PriorityError(#[source] pub std::io::Error);

/// Raises a thread above other programs, behind a trait so the system's
/// call stays in one module per system.
pub trait ThreadPriority: Send + Sync + fmt::Debug {
    /// Raises the calling thread above other programs, as far as the system
    /// lets this process without administrator rights. Never lowers it.
    ///
    /// # Errors
    ///
    /// A [`PriorityError`] when the system refuses to read or change the
    /// priority for another reason than missing rights.
    fn raise_current(&self) -> Result<Raised, PriorityError>;

    /// The calling thread's priority.
    ///
    /// # Errors
    ///
    /// A [`PriorityError`] when the system cannot read it.
    fn current(&self) -> Result<Priority, PriorityError>;
}
