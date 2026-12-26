//! The session of this system: Linux needs an X11 session for global
//! shortcuts (`linux`), the others give them to every session (`other`). A
//! leaf beside `plugin`, which asks it, so that `plugin` never imports its
//! parent (docs/rules/code.md, « Split by dependency too »).

#[cfg(target_os = "linux")]
pub(super) use super::linux::SystemSession;
#[cfg(any(windows, target_os = "macos"))]
pub(super) use super::other::SystemSession;
