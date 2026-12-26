//! What the shortcuts' modules share: the system's global shortcuts as a
//! trait, whether a session has them, what a press runs, and where its
//! command goes. A leaf: the service, its bindings, the plugin, the sessions,
//! the queue and the fake import it, and it imports only the keys
//! (docs/rules/code.md, « Split by dependency too »).

use std::sync::Arc;

use jarvis_protocol::{Command, ShortcutAction};

use super::keys::Keys;

/// Runs on each press of a shortcut.
pub(crate) type OnPress = Box<dyn Fn() + Send + Sync>;

/// Receives the command of a pressed shortcut.
pub(crate) type CommandSink = Arc<dyn Fn(Command) + Send + Sync>;

/// Told the new keys of a shortcut once the system accepted them, so that
/// the core's settings follow (`settings.get`).
pub(crate) type KeysChanged = Arc<dyn Fn(ShortcutAction, String) + Send + Sync>;

/// The system's global shortcuts.
pub(crate) trait GlobalKeys: Send + Sync {
    /// Registers `keys`, system-wide; `on_press` runs at each press, not at
    /// the release.
    ///
    /// # Errors
    ///
    /// When the system refuses them: another application holds them, or
    /// they are registered already.
    fn register(&self, keys: Keys, on_press: OnPress) -> anyhow::Result<()>;

    /// Lets `keys` go.
    ///
    /// # Errors
    ///
    /// When the system cannot release them.
    fn unregister(&self, keys: Keys) -> anyhow::Result<()>;
}

impl<T: GlobalKeys + ?Sized> GlobalKeys for Arc<T> {
    fn register(&self, keys: Keys, on_press: OnPress) -> anyhow::Result<()> {
        (**self).register(keys, on_press)
    }

    fn unregister(&self, keys: Keys) -> anyhow::Result<()> {
        (**self).unregister(keys)
    }
}

/// Whether a session gives global shortcuts, one implementation per system:
/// `linux`, or `other`.
pub(super) trait SessionKeys {
    /// Why this session has no global shortcut, `None` when it has them.
    fn unavailable() -> Option<&'static str>;
}
