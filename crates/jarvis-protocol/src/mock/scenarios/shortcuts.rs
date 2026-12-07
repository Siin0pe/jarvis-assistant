//! The global shortcuts as the shell reports them when the session cannot
//! have any (JAR-152): a Wayland session or no X server
//! (`jarvis-shell`'s `shortcuts/linux.rs`, JAR-108), so each one is
//! `unavailable`.

use crate::event::{Event, EventEnvelope};
use crate::shortcut::{ShortcutAction, ShortcutState, ShortcutStatus, Shortcuts};

use super::script::Script;

/// `shortcuts.state` with every shortcut unavailable, at start.
#[must_use]
pub fn shortcuts_unavailable() -> Vec<EventEnvelope> {
    let keys = Shortcuts::default();
    Script::new(None)
        .after(
            0,
            Event::ShortcutsState {
                shortcuts: ShortcutAction::ALL
                    .into_iter()
                    .map(|action| ShortcutStatus {
                        action,
                        keys: keys.keys(action).to_owned(),
                        state: ShortcutState::Unavailable,
                    })
                    .collect(),
            },
        )
        .done()
}
