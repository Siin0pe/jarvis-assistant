//! What the start with the computer needs from the system, and the argument
//! its entry passes.

/// The argument of the start entry: Jarvis starts with its main window
/// hidden, reduced to the orb. Entries already written pass it, so its name
/// stays (ADR-0113).
pub(crate) const HIDDEN_ARG: &str = "--hidden";

/// The system's entry that starts Jarvis with the computer. Both calls are
/// blocking I/O.
pub(crate) trait LoginItem: Send + Sync {
    /// Whether the system will start Jarvis.
    ///
    /// # Errors
    ///
    /// When the system's entries cannot be read.
    fn is_enabled(&self) -> anyhow::Result<bool>;

    /// Adds the entry, or removes it; nothing when it is already so.
    ///
    /// # Errors
    ///
    /// When the system's entries cannot be written.
    fn set(&self, enabled: bool) -> anyhow::Result<()>;
}
