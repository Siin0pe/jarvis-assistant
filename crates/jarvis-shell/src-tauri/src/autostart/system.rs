//! [`LoginItem`](super::ports::LoginItem) over `auto-launch` (the crate under
//! `tauri-plugin-autostart`, which does not let the Windows entry be limited
//! to the user, ADR-0050):
//!
//! - Windows: `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`, value
//!   `Jarvis`; added there only, never for the whole machine. The crate also
//!   reads a `Jarvis` value of the machine's key, and removing the entry
//!   deletes that value too when Jarvis has the right to. An entry turned
//!   off in Task Manager reads as off.
//! - Linux: `~/.config/autostart/Jarvis.desktop` (XDG Autostart).
//! - macOS: the launch agent `~/Library/LaunchAgents/Jarvis.plist`.

use std::ffi::OsString;
use std::path::PathBuf;

use anyhow::Context as _;
use auto_launch::{AutoLaunch, AutoLaunchBuilder, WindowsEnableMode};

use super::ports::{HIDDEN_ARG, LoginItem};

/// The name of the entry.
const APP_NAME: &str = "Jarvis";

/// Jarvis's start entry in the system.
pub(crate) struct SystemLoginItem(AutoLaunch);

impl SystemLoginItem {
    /// The entry that starts this executable; `appimage` is the `AppImage` it
    /// runs from, which starts in its place.
    ///
    /// # Errors
    ///
    /// When the executable cannot be found, or its path is not Unicode.
    pub(crate) fn open(appimage: Option<OsString>) -> anyhow::Result<Self> {
        let program = if let Some(appimage) = appimage {
            PathBuf::from(appimage)
        } else {
            let running = std::env::current_exe().context("cannot locate the Jarvis executable")?;
            // The start entry runs the default build, which picks the
            // `x86-64-v3` one again at each start (JAR-179).
            crate::launch::entry_program(&running)
        };
        let program = program
            .to_str()
            .context("the Jarvis executable's path is not Unicode")?;
        let entry = AutoLaunchBuilder::new()
            .set_app_name(APP_NAME)
            .set_app_path(program)
            .set_args(&[HIDDEN_ARG])
            // Never for every user of the computer, even run as an
            // administrator.
            .set_windows_enable_mode(WindowsEnableMode::CurrentUser)
            .build()
            .context("cannot prepare the start entry")?;
        Ok(Self(entry))
    }
}

impl LoginItem for SystemLoginItem {
    fn is_enabled(&self) -> anyhow::Result<bool> {
        self.0.is_enabled().context("cannot read the start entry")
    }

    fn set(&self, enabled: bool) -> anyhow::Result<()> {
        if enabled {
            self.0.enable().context("cannot add the start entry")
        } else {
            self.0.disable().context("cannot remove the start entry")
        }
    }
}

// The XDG entry only: the registry and the launch agents are the real user's,
// which a test does not touch.
#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::*;

    /// Set in the child process that runs the entry's checks in a home of
    /// its own.
    const IN_CHILD: &str = "JARVIS_AUTOSTART_TEST_CHILD";

    #[test]
    fn the_desktop_entry_starts_jarvis_hidden_and_goes_away() {
        let name = "autostart::system::tests::the_desktop_entry_starts_jarvis_hidden_and_goes_away";
        if std::env::var_os(IN_CHILD).is_none() {
            let home = tempfile::tempdir().unwrap();
            let status = std::process::Command::new(std::env::current_exe().unwrap())
                .args([name, "--exact", "--nocapture"])
                .env("HOME", home.path())
                .env(IN_CHILD, "1")
                .status()
                .unwrap();
            assert!(status.success());
            assert!(
                home.path().join(".config/autostart").is_dir(),
                "the child ran no check"
            );
            return;
        }
        let entry = PathBuf::from(std::env::var_os("HOME").unwrap())
            .join(".config/autostart/Jarvis.desktop");
        let item = SystemLoginItem::open(Some("/opt/My Apps/Jarvis.AppImage".into())).unwrap();
        assert!(!item.is_enabled().unwrap());
        item.set(true).unwrap();
        assert!(item.is_enabled().unwrap());
        let written = std::fs::read_to_string(&entry).unwrap();
        // Quoted: a path with a space is one program.
        assert!(
            written.contains("Exec=\"/opt/My Apps/Jarvis.AppImage\" --hidden\n"),
            "{written}"
        );
        item.set(false).unwrap();
        assert!(!entry.exists());
        // Removing what is not there is no error: a refusal at first launch.
        item.set(false).unwrap();
    }
}
