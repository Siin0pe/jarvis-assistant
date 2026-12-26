//! What the shortcuts need to know of the session, one implementation per
//! system: `linux`, or `other`.

/// Whether a session gives global shortcuts.
pub(super) trait SessionKeys {
    /// Why this session has no global shortcut, `None` when it has them.
    fn unavailable() -> Option<&'static str>;
}
