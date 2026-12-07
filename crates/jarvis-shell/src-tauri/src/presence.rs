//! Whether the user can see the HUD (JAR-136). Each window says whether it
//! is seen with `hud.visibility`; the HUD is visible while one of them is.
//! The core's telemetry ticks and sound levels (§ 6.7, JAR-140) follow
//! it: the bridge passes on whether any window is seen.

use std::collections::BTreeMap;

use async_trait::async_trait;
use jarvis_protocol::{Command, CommandOutcome};
use parking_lot::Mutex;
use tokio::sync::watch;

use crate::routing::Handler;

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

    /// Follows whether the HUD is seen, for the telemetry and the sound
    /// levels, which are to run only while it is (§ 6.7, JAR-140).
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

/// [`HudPresence`] as one window's service: it handles that window's
/// `hud.visibility` in the bridge's route.
pub(crate) struct FromWindow<'a> {
    /// The sending window's label.
    pub(crate) label: &'a str,
    /// Where its visibility goes.
    pub(crate) presence: &'a HudPresence,
}

#[async_trait]
impl Handler for FromWindow<'_> {
    /// Records the window's `hud.visibility`, then gives the core whether
    /// any window is seen, for its telemetry and sound levels (JAR-140).
    async fn try_handle(&self, command: Command) -> Result<CommandOutcome, Command> {
        match self.presence.try_handle(self.label, command) {
            Ok(_) => Err(Command::HudVisibility {
                visible: self.presence.is_visible(),
            }),
            Err(command) => Err(command),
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

    #[tokio::test]
    async fn a_window_report_goes_on_to_the_core_as_whether_any_window_is_seen() {
        let presence = HudPresence::new();
        let from = |label| FromWindow {
            label,
            presence: &presence,
        };
        let shown = from("orb")
            .try_handle(Command::HudVisibility { visible: true })
            .await;
        assert_eq!(shown, Err(Command::HudVisibility { visible: true }));
        // The main window hidden while the orb is seen: the HUD still is.
        let hidden = from("main")
            .try_handle(Command::HudVisibility { visible: false })
            .await;
        assert_eq!(hidden, Err(Command::HudVisibility { visible: true }));
        let other = from("main").try_handle(Command::Status).await;
        assert_eq!(other, Err(Command::Status));
    }
}
