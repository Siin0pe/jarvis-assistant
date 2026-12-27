//! The user's environment, given back to what Jarvis opens.
//!
//! In an `AppImage`, Jarvis runs with variables that point to the libraries,
//! themes and schemas of its own image, and every process it starts inherits
//! them: an application of the computer would load them instead of its own,
//! which may crash it. `open` leaves this to its caller.

use std::env;
use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};
use std::process::Command;

/// Where the running image is mounted, set by its runtime.
const IMAGE_FOLDER: &str = "APPDIR";

/// What the image's start scripts set without naming its folder: their value
/// says nothing of the user's, so they go.
const IMAGE_ONLY: [&str; 7] = [
    "APPIMAGE",
    "ARGV0",
    "GDK_BACKEND",
    "GST_REGISTRY_REUSE_PLUGIN_SCANNER",
    "GTK_THEME",
    "OWD",
    "PYTHONDONTWRITEBYTECODE",
];

/// The folder of the image Jarvis runs from, `None` when it is installed.
pub(super) fn image() -> Option<PathBuf> {
    env::var_os(IMAGE_FOLDER)
        .map(PathBuf::from)
        // Every path is under the root or an empty path: neither is an image.
        .filter(|folder| folder.is_absolute() && folder.parent().is_some())
}

/// Takes what `image` added to `vars`, the environment `command` would
/// inherit, out of the one it gets.
pub(super) fn leave_image(
    command: &mut Command,
    image: &Path,
    vars: impl Iterator<Item = (OsString, OsString)>,
) {
    for (name, value) in vars {
        if IMAGE_ONLY.iter().any(|only| name == *only) {
            command.env_remove(name);
        } else if let Some(kept) = outside(&value, image) {
            if kept.is_empty() {
                command.env_remove(name);
            } else {
                command.env(name, kept);
            }
        }
    }
}

/// `value`, a list of paths, without those in `image`; `None` when it holds
/// none of them and stays as it is.
fn outside(value: &OsStr, image: &Path) -> Option<OsString> {
    let in_image = |path: &PathBuf| path.starts_with(image);
    if !env::split_paths(value).any(|path| in_image(&path)) {
        return None;
    }
    // The scripts leave an empty path when the user had no list: it would
    // mean the current folder.
    let kept = env::split_paths(value).filter(|path| !in_image(path) && !path.is_empty());
    // Paths split on the separator never hold it.
    Some(env::join_paths(kept).unwrap_or_default())
}

#[cfg(test)]
mod tests {
    use super::{Command, OsStr, Path, leave_image};

    /// What `leave_image` changes of `vars`, by name.
    fn changes(vars: &[(&str, &str)]) -> Vec<(String, Option<String>)> {
        let mut command = Command::new("true");
        let vars = vars.iter().map(|(name, value)| (name.into(), value.into()));
        leave_image(&mut command, Path::new("/tmp/.mount_Jarvis"), vars);
        let text = |value: &OsStr| value.to_string_lossy().into_owned();
        command
            .get_envs()
            .map(|(name, value)| (text(name), value.map(text)))
            .collect()
    }

    #[test]
    fn what_the_image_added_goes_and_what_the_user_set_stays() {
        let changed = changes(&[
            ("APPDIR", "/tmp/.mount_Jarvis"),
            ("APPIMAGE", "/home/me/Jarvis.AppImage"),
            ("GTK_THEME", "Adwaita:light"),
            ("GTK_PATH", "/tmp/.mount_Jarvis/usr/lib/gtk-3.0"),
            (
                "LD_LIBRARY_PATH",
                "/tmp/.mount_Jarvis/usr/lib/:/tmp/.mount_Jarvis/lib/:",
            ),
            (
                "PATH",
                "/tmp/.mount_Jarvis/usr/bin/:/usr/local/bin:/usr/bin",
            ),
            // Another image, whose name starts alike.
            ("QT_PLUGIN_PATH", "/tmp/.mount_Jarvis2/usr/lib"),
            ("DBUS_SESSION_BUS_ADDRESS", "unix:path=/run/user/1000/bus"),
            ("HOME", "/home/me"),
        ]);
        let removed = |name: &str| (name.to_owned(), None);
        assert_eq!(
            changed,
            [
                removed("APPDIR"),
                removed("APPIMAGE"),
                removed("GTK_PATH"),
                removed("GTK_THEME"),
                removed("LD_LIBRARY_PATH"),
                (
                    "PATH".to_owned(),
                    Some("/usr/local/bin:/usr/bin".to_owned())
                ),
            ]
        );
    }
}
