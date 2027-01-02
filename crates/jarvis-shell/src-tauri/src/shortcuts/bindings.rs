//! [`Bindings`]: which keys each shortcut has, whether the system gave them
//! to Jarvis, and changing them while Jarvis runs.

use std::sync::Arc;

use jarvis_protocol::{
    Command, CommandError, ShortcutAction, ShortcutState, ShortcutStatus, Shortcuts,
};

use super::keys::{self, Keys};
use super::ports::{CommandSink, GlobalKeys};

/// One shortcut.
#[derive(Debug)]
struct Binding {
    /// Its keys, as the settings hold them.
    text: String,
    /// The keys registered for it; `None` when none are.
    registered: Option<Keys>,
    state: ShortcutState,
}

/// The three shortcuts, registered on the system's shortcuts.
pub(super) struct Bindings {
    /// `None` when the session gives no global shortcut.
    keys: Option<Arc<dyn GlobalKeys>>,
    sink: CommandSink,
    /// One per action, in [`ShortcutAction::ALL`] order.
    slots: Vec<Binding>,
}

impl std::fmt::Debug for Bindings {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Bindings")
            .field("slots", &self.slots)
            .finish_non_exhaustive()
    }
}

impl Bindings {
    /// Registers the keys of `shortcuts` on `keys`; each press sends its
    /// command to `sink`. A shortcut whose keys cannot be read, are those of
    /// an earlier one, or are refused by the system stays off, the others
    /// work.
    pub(super) fn register(
        keys: Option<Arc<dyn GlobalKeys>>,
        shortcuts: &Shortcuts,
        sink: CommandSink,
    ) -> Self {
        let mut bindings = Self {
            keys,
            sink,
            slots: Vec::with_capacity(ShortcutAction::ALL.len()),
        };
        for action in ShortcutAction::ALL {
            let text = shortcuts.keys(action);
            bindings.slots.push(Binding {
                text: text.trim().to_owned(),
                registered: None,
                state: ShortcutState::Invalid,
            });
            // The same checks as a change; the earlier shortcuts only hold
            // keys yet.
            let state = match bindings.plan(action, text) {
                Ok(change) => match change.run() {
                    Ok(()) => {
                        bindings.apply(change);
                        continue;
                    }
                    Err(_) => ShortcutState::Refused,
                },
                Err(CommandError::ShortcutsUnavailable) => ShortcutState::Unavailable,
                Err(_) => ShortcutState::Invalid,
            };
            bindings.slots[slot(action)].state = state;
        }
        bindings
    }

    /// Checks that `action` can have the keys written in `text`, and says
    /// what to ask the system for. Nothing changes yet: [`Change::run`]
    /// asks the system, out of any lock, then [`apply`](Self::apply)
    /// records the result.
    ///
    /// # Errors
    ///
    /// The keys cannot be read or have no Ctrl, Alt or Super key, another
    /// shortcut of Jarvis holds them, or the session has no global shortcut.
    pub(super) fn plan(&self, action: ShortcutAction, text: &str) -> Result<Change, CommandError> {
        let text = text.trim();
        let parsed = keys::parse(text).ok_or_else(|| CommandError::ShortcutInvalid {
            // Copies, here and below: the change owns the keys the command lends.
            keys: text.to_owned(),
        })?;
        if let Some(other) = self.holder(parsed).filter(|other| *other != action) {
            return Err(CommandError::ShortcutInUse {
                keys: text.to_owned(),
                action: other,
            });
        }
        let system = self
            .keys
            .clone()
            .ok_or(CommandError::ShortcutsUnavailable)?;
        Ok(Change {
            action,
            text: text.to_owned(),
            keys: parsed,
            old: self.binding(action).registered,
            system,
            sink: Arc::clone(&self.sink),
        })
    }

    /// Refuses `text` for `action` when it would cost the stop shortcut its
    /// keys: another shortcut taking the keys the stop is set to, or the stop
    /// taking those another is set to, registered or not. At the next start
    /// the earlier shortcut gets them and the stop is lost.
    ///
    /// # Errors
    ///
    /// [`CommandError::ShortcutInUse`], naming the other shortcut.
    pub(super) fn spare_stop(
        &self,
        action: ShortcutAction,
        text: &str,
    ) -> Result<(), CommandError> {
        let Some(new) = keys::parse(text) else {
            return Ok(());
        };
        let stop = ShortcutAction::Stop;
        let clash = ShortcutAction::ALL.into_iter().find(|&other| {
            other != action
                && (action == stop || other == stop)
                && keys::parse(&self.binding(other).text) == Some(new)
        });
        match clash {
            Some(other) => Err(CommandError::ShortcutInUse {
                keys: text.trim().to_owned(),
                action: other,
            }),
            None => Ok(()),
        }
    }

    /// Records a change [`Change::run`] made.
    pub(super) fn apply(&mut self, change: Change) {
        let binding = &mut self.slots[slot(change.action)];
        binding.text = change.text;
        binding.registered = Some(change.keys);
        binding.state = ShortcutState::Active;
    }

    /// The shortcut that holds `keys`, if any. Keys a shortcut only names
    /// (refused, or a duplicate at start) are held by nobody.
    fn holder(&self, keys: Keys) -> Option<ShortcutAction> {
        ShortcutAction::ALL
            .into_iter()
            .zip(&self.slots)
            .find(|(_, binding)| binding.registered == Some(keys))
            .map(|(action, _)| action)
    }

    /// The keys of `action`, as the settings hold them.
    #[cfg(test)]
    pub(super) fn text(&self, action: ShortcutAction) -> &str {
        &self.binding(action).text
    }

    /// Each shortcut, in [`ShortcutAction::ALL`] order.
    pub(super) fn statuses(&self) -> Vec<ShortcutStatus> {
        ShortcutAction::ALL
            .into_iter()
            .map(|action| {
                let binding = self.binding(action);
                ShortcutStatus {
                    action,
                    keys: binding.text.clone(),
                    state: binding.state,
                }
            })
            .collect()
    }

    fn binding(&self, action: ShortcutAction) -> &Binding {
        &self.slots[slot(action)]
    }
}

/// New keys for a shortcut, checked by [`Bindings::plan`].
pub(super) struct Change {
    action: ShortcutAction,
    text: String,
    keys: Keys,
    /// The keys it holds now.
    old: Option<Keys>,
    system: Arc<dyn GlobalKeys>,
    sink: CommandSink,
}

impl Change {
    /// Registers the new keys, then lets the old ones go: whatever goes
    /// wrong, the old keys stay active. The same keys, perhaps spelled
    /// another way, stay registered. Blocks until the system is done.
    ///
    /// # Errors
    ///
    /// The system refuses the new keys.
    pub(super) fn run(&self) -> Result<(), CommandError> {
        if self.old == Some(self.keys) {
            return Ok(());
        }
        register(self.system.as_ref(), &self.sink, self.action, self.keys).map_err(|()| {
            CommandError::ShortcutRefused {
                keys: self.text.clone(),
            }
        })?;
        if let Some(old) = self.old
            && let Err(err) = self.system.unregister(old)
        {
            // The old keys still send this shortcut's command.
            tracing::warn!(
                keys = %old,
                error = %format!("{err:#}"),
                "old global shortcut not released"
            );
        }
        Ok(())
    }
}

/// Registers `keys` for `action` on `system`; a press sends its command to
/// `sink`.
fn register(
    system: &dyn GlobalKeys,
    sink: &CommandSink,
    action: ShortcutAction,
    keys: Keys,
) -> Result<(), ()> {
    let sink = Arc::clone(sink);
    let command = command(action);
    system
        .register(keys, Box::new(move || sink(command.clone())))
        .map_err(|err| {
            // The system's message names no content: it is logged.
            tracing::warn!(
                action = action.as_str(),
                keys = %keys,
                error = %format!("{err:#}"),
                "global shortcut refused by the system"
            );
        })
}

/// The place of `action` in [`ShortcutAction::ALL`].
fn slot(action: ShortcutAction) -> usize {
    match action {
        ShortcutAction::Wake => 0,
        ShortcutAction::Pause => 1,
        ShortcutAction::Stop => 2,
    }
}

/// The command a press of `action` sends to the core.
fn command(action: ShortcutAction) -> Command {
    match action {
        ShortcutAction::Wake => Command::ListenWake,
        ShortcutAction::Pause => Command::ListenPause,
        ShortcutAction::Stop => Command::ListenStop,
    }
}

#[cfg(test)]
mod tests;
