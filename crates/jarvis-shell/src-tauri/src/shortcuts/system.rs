//! Whether the session gives global shortcuts, per system: Linux needs an
//! X11 session (`linux`); Windows and macOS give them to every session. A
//! leaf beside `plugin`, which asks it, so that `plugin` never imports its
//! parent (docs/rules/code.md, « Split by dependency too »).

#[cfg(target_os = "linux")]
pub(super) use super::linux::unavailable;

/// Never a reason: every session has global shortcuts.
#[cfg(not(target_os = "linux"))]
pub(super) fn unavailable() -> Option<&'static str> {
    None
}
