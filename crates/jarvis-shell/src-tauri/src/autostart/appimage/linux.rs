//! Linux: the `AppImage` Jarvis runs from, which the start entry runs in
//! place of the executable mounted inside it.

use std::ffi::OsString;

/// The `AppImage` Tauri found (`APPIMAGE`, checked against the mount folder
/// by `tauri-utils`), if Jarvis runs from one.
pub(super) fn of(env: tauri::Env) -> Option<OsString> {
    env.appimage
}
