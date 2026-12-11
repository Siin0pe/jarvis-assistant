//! Windows: no `AppImage`, the start entry runs the executable itself.

use std::ffi::OsString;

/// Always `None`: only Linux runs Jarvis from an `AppImage`.
pub(super) fn of(env: tauri::Env) -> Option<OsString> {
    drop(env);
    None
}
