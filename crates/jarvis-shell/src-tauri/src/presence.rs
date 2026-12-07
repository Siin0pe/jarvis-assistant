//! Whether the user can see the HUD (JAR-136). Each window says whether it
//! is seen with `hud.visibility`; the HUD is visible while one of them is.
//! The telemetry ticks and the sound levels (§ 6.7) follow
//! [`HudPresence::subscribe`], so a hidden HUD costs nothing.

use std::collections::BTreeMap;

use jarvis_protocol::{Command, CommandOutcome};
use parking_lot::Mutex;
use tokio::sync::watch;

/// The HUD's windows that are seen, and whether any is.
#[derive(Debug)]
pub struct HudPresence {
    /// Each window's last report, by label. The two windows of
    /// `tauri.conf.json` at most, so a map never grows past them.
    windows: Mutex<BTreeMap<String, bool>>,
    visible: watch::Sender<bool>,
}

impl Default for HudPresence {
    fn default() -> Self {
        Self::new()
    }
}

impl HudPresence {
    /// No window reported yet: the HUD counts as hidden.
    #[must_use]
    pub fn new() -> Self {
        Self {
            windows: Mutex::new(BTreeMap::new()),
            visible: watch::Sender::new(false),
        }
    }

    /// Records that the window `label` is seen or not.
    pub fn set(&self, label: &str, visible: bool) {
        let any = {
            let mut windows = self.windows.lock();
            windows.insert(label.to_owned(), visible);
            windows.values().any(|seen| *seen)
        };
        // Under no lock: `send_if_modified` takes the channel's own.
        let changed = self.visible.send_if_modified(|current| {
            let changed = *current != any;
            *current = any;
            changed
        });
        if changed {
            tracing::debug!(visible = any, "hud visibility changed");
        }
    }

    /// Whether one of the HUD's windows is seen.
    #[must_use]
    pub fn is_visible(&self) -> bool {
        *self.visible.borrow()
    }

    /// Follows whether the HUD is seen: the telemetry and the sound levels
    /// run only while it is (§ 6.7).
    #[must_use]
    pub fn subscribe(&self) -> watch::Receiver<bool> {
        self.visible.subscribe()
    }

    /// Handles `hud.visibility` sent by the window `label`, and gives any
    /// other command back.
    ///
    /// # Errors
    ///
    /// The command itself, when it is not `hud.visibility`.
    pub fn try_handle(&self, label: &str, command: Command) -> Result<CommandOutcome, Command> {
        match command {
            Command::HudVisibility { visible } => {
                self.set(label, visible);
                Ok(CommandOutcome::Accepted)
            }
            other => Err(other),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_hud_is_hidden_until_a_window_says_it_is_seen() {
        let presence = HudPresence::new();
        assert!(!presence.is_visible());
        presence.set("main", true);
        assert!(presence.is_visible());
    }

    #[test]
    fn the_hud_stays_visible_while_one_window_is_seen() {
        let presence = HudPresence::new();
        presence.set("main", true);
        // « Réduire »: the orb shows, then the main window hides.
        presence.set("orb", true);
        presence.set("main", false);
        assert!(presence.is_visible());
        presence.set("orb", false);
        assert!(!presence.is_visible());
    }

    #[test]
    fn a_subscriber_sees_each_change_once() {
        let presence = HudPresence::new();
        let mut visible = presence.subscribe();
        presence.set("main", true);
        assert!(visible.has_changed().unwrap());
        assert!(*visible.borrow_and_update());
        // Another window seen changes nothing for the HUD as a whole.
        presence.set("orb", true);
        assert!(!visible.has_changed().unwrap());
    }

    #[test]
    fn it_handles_hud_visibility_only() {
        let presence = HudPresence::new();
        assert_eq!(
            presence.try_handle("orb", Command::HudVisibility { visible: true }),
            Ok(CommandOutcome::Accepted)
        );
        assert!(presence.is_visible());
        assert_eq!(
            presence.try_handle("orb", Command::Status),
            Err(Command::Status)
        );
    }
}
