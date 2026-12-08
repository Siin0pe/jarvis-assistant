//! The global shortcuts (EF-01, EF-26, EF-27): the keys of each one, kept
//! in [`CoreSettings`](crate::CoreSettings), and whether the system gave
//! them to Jarvis (JAR-109).

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// What a global shortcut does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum ShortcutAction {
    /// Wake Jarvis: `listen.wake` (EF-01).
    Wake,
    /// Pause the conversation: `listen.pause` (EF-26).
    Pause,
    /// End the conversation: `listen.stop` (EF-27).
    Stop,
}

impl ShortcutAction {
    /// Every action, in the order the settings show them.
    pub const ALL: [Self; 3] = [Self::Wake, Self::Pause, Self::Stop];

    /// Its name on the wire and in `config.toml`: `wake`, `pause`, `stop`.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Wake => "wake",
            Self::Pause => "pause",
            Self::Stop => "stop",
        }
    }
}

/// The keys of each global shortcut, in the syntax of the system's
/// shortcuts: modifiers then one key, joined by `+`, such as
/// `Control+Shift+KeyP` (`Ctrl`, `Alt`, `Shift`, `Super` and the key's name
/// or character are read too).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct Shortcuts {
    /// Wakes Jarvis, `Control+Space` by default (EF-01).
    pub wake: String,
    /// Pauses the conversation, `Control+Shift+KeyP` by default (EF-26).
    pub pause: String,
    /// Ends the conversation, `Control+Shift+KeyS` by default (EF-27).
    pub stop: String,
}

impl Shortcuts {
    /// The keys of `action`.
    #[must_use]
    pub fn keys(&self, action: ShortcutAction) -> &str {
        match action {
            ShortcutAction::Wake => &self.wake,
            ShortcutAction::Pause => &self.pause,
            ShortcutAction::Stop => &self.stop,
        }
    }

    /// Gives `action` the keys `keys`.
    pub fn set(&mut self, action: ShortcutAction, keys: String) {
        match action {
            ShortcutAction::Wake => self.wake = keys,
            ShortcutAction::Pause => self.pause = keys,
            ShortcutAction::Stop => self.stop = keys,
        }
    }
}

/// The keys of the specification. `Control` is the Ctrl key on every
/// system, macOS included: the specification names Ctrl, not Command.
impl Default for Shortcuts {
    fn default() -> Self {
        Self {
            wake: "Control+Space".to_owned(),
            pause: "Control+Shift+KeyP".to_owned(),
            stop: "Control+Shift+KeyS".to_owned(),
        }
    }
}

/// Whether a global shortcut works.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum ShortcutState {
    /// Registered: a press reaches Jarvis, application in the background.
    Active,
    /// The keys cannot be read, would be taken from every text typed (a key
    /// alone or with Shift alone; Ctrl+Alt on a letter, digit or punctuation
    /// key, which Windows reads as AltGr), or are those of another shortcut
    /// of Jarvis.
    Invalid,
    /// The system refused the keys: another application holds them, or the
    /// system keeps them for itself.
    Refused,
    /// This session gives no global shortcut to an application (a Wayland
    /// session, no X server): use the wake word or the HUD.
    Unavailable,
}

/// One global shortcut as the settings show it (`shortcuts.state`,
/// `shortcut.list`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct ShortcutStatus {
    /// What it does.
    pub action: ShortcutAction,
    /// Its keys, as the settings hold them.
    pub keys: String,
    /// Whether it works.
    pub state: ShortcutState,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_shortcut_reads_and_sets_each_action() {
        let defaults = Shortcuts::default();
        let mut shortcuts = Shortcuts::default();
        for action in ShortcutAction::ALL {
            assert_eq!(shortcuts.keys(action), defaults.keys(action));
        }
        for (action, keys) in [
            (ShortcutAction::Wake, "a"),
            (ShortcutAction::Pause, "b"),
            (ShortcutAction::Stop, "c"),
        ] {
            shortcuts.set(action, keys.to_owned());
            assert_eq!(shortcuts.keys(action), keys);
        }
        assert_eq!(shortcuts.wake, "a");
        assert_eq!(shortcuts.pause, "b");
        assert_eq!(shortcuts.stop, "c");
    }

    #[test]
    fn the_actions_keep_the_settings_order_and_names() {
        assert_eq!(
            ShortcutAction::ALL,
            [
                ShortcutAction::Wake,
                ShortcutAction::Pause,
                ShortcutAction::Stop
            ]
        );
        let mut names = Vec::new();
        for action in ShortcutAction::ALL {
            names.push(action.as_str());
        }
        assert_eq!(names, ["wake", "pause", "stop"]);
    }
}
