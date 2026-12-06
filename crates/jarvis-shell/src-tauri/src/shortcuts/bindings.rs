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
mod tests {
    use super::super::fake::{FakeKeys, recording};
    use super::*;

    fn shortcuts(wake: &str, pause: &str, stop: &str) -> Shortcuts {
        Shortcuts {
            wake: wake.into(),
            pause: pause.into(),
            stop: stop.into(),
        }
    }

    /// `shortcut.set` without the service: plan, run, apply.
    fn rebind(
        bindings: &mut Bindings,
        action: ShortcutAction,
        text: &str,
    ) -> Result<(), CommandError> {
        let change = bindings.plan(action, text)?;
        change.run()?;
        bindings.apply(change);
        Ok(())
    }

    fn states(bindings: &Bindings) -> Vec<ShortcutState> {
        bindings
            .statuses()
            .iter()
            .map(|status| status.state)
            .collect()
    }

    #[test]
    fn each_action_has_its_place() {
        for (place, action) in ShortcutAction::ALL.into_iter().enumerate() {
            assert_eq!(slot(action), place);
        }
    }

    #[test]
    fn each_press_sends_its_listen_command() {
        let keys = FakeKeys::new();
        let (sink, sent) = recording();
        let bindings = Bindings::register(Some(keys.system()), &Shortcuts::default(), sink);
        assert_eq!(states(&bindings), [ShortcutState::Active; 3]);
        // Registering sends nothing: only a press does.
        assert!(sent.lock().is_empty());

        keys.press("Control+Shift+KeyP");
        keys.press("Control+Space");
        keys.press("Control+Shift+KeyS");
        keys.press("Control+Space");
        assert_eq!(
            *sent.lock(),
            [
                Command::ListenPause,
                Command::ListenWake,
                Command::ListenStop,
                Command::ListenWake,
            ]
        );
    }

    #[test]
    fn the_configured_keys_are_registered() {
        let keys = FakeKeys::new();
        let (sink, sent) = recording();
        Bindings::register(
            Some(keys.system()),
            &shortcuts("Alt+Space", "Alt+Shift+KeyP", "Alt+Shift+KeyS"),
            sink,
        );
        assert_eq!(
            keys.registered(),
            ["Alt+Space", "Alt+Shift+KeyP", "Alt+Shift+KeyS"]
                .map(|text| keys::parse(text).unwrap())
        );
        keys.press("Alt+Space");
        assert_eq!(*sent.lock(), [Command::ListenWake]);
    }

    #[test]
    fn a_bad_or_refused_shortcut_at_start_leaves_the_others() {
        let keys = FakeKeys::refusing("Control+Shift+KeyS");
        let (sink, sent) = recording();
        let bindings = Bindings::register(
            Some(keys.system()),
            &shortcuts("Control+Banana", "Control+Shift+KeyP", "Control+Shift+KeyS"),
            sink,
        );
        assert_eq!(
            states(&bindings),
            [
                ShortcutState::Invalid,
                ShortcutState::Active,
                ShortcutState::Refused
            ]
        );
        // The settings show the keys as written, even refused ones.
        assert_eq!(bindings.text(ShortcutAction::Wake), "Control+Banana");
        keys.press("Control+Shift+KeyP");
        assert_eq!(*sent.lock(), [Command::ListenPause]);
    }

    #[test]
    fn the_same_keys_twice_at_start_bind_the_first_only() {
        let keys = FakeKeys::new();
        let (sink, _) = recording();
        let bindings = Bindings::register(
            Some(keys.system()),
            &shortcuts("Control+Space", "Ctrl+Space", "Control+Shift+KeyS"),
            sink,
        );
        assert_eq!(
            states(&bindings),
            [
                ShortcutState::Active,
                ShortcutState::Invalid,
                ShortcutState::Active
            ]
        );
    }

    #[test]
    fn keys_only_named_by_a_duplicate_are_free() {
        // Pause named Ctrl+Space too, and got nothing at start: it holds
        // nothing, so wake can have Ctrl+Space back.
        let keys = FakeKeys::new();
        let (sink, _) = recording();
        let mut bindings = Bindings::register(
            Some(keys.system()),
            &shortcuts("Control+Space", "Control+Space", "Control+Shift+KeyS"),
            sink,
        );
        rebind(&mut bindings, ShortcutAction::Wake, "Alt+KeyJ").unwrap();
        rebind(&mut bindings, ShortcutAction::Wake, "Control+Space").unwrap();
        assert!(keys.holds("Control+Space"));
    }

    #[test]
    fn without_global_shortcuts_every_one_is_unavailable() {
        let (sink, _) = recording();
        let mut bindings = Bindings::register(None, &Shortcuts::default(), sink);
        assert_eq!(states(&bindings), [ShortcutState::Unavailable; 3]);
        assert_eq!(
            rebind(&mut bindings, ShortcutAction::Wake, "Alt+Space"),
            Err(CommandError::ShortcutsUnavailable)
        );
    }

    #[test]
    fn a_change_registers_the_new_keys_and_lets_the_old_go() {
        let keys = FakeKeys::new();
        let (sink, sent) = recording();
        let mut bindings = Bindings::register(Some(keys.system()), &Shortcuts::default(), sink);

        rebind(&mut bindings, ShortcutAction::Wake, " Alt+Shift+KeyJ ").unwrap();
        assert!(!keys.holds("Control+Space"));
        keys.press("Alt+Shift+KeyJ");
        assert_eq!(*sent.lock(), [Command::ListenWake]);
        assert_eq!(bindings.text(ShortcutAction::Wake), "Alt+Shift+KeyJ");
        // The keys let go can be had again by another shortcut.
        rebind(&mut bindings, ShortcutAction::Pause, "Control+Space").unwrap();
        keys.press("Control+Space");
        assert_eq!(*sent.lock(), [Command::ListenWake, Command::ListenPause]);
    }

    #[test]
    fn invalid_keys_are_refused_and_the_old_ones_stay() {
        let keys = FakeKeys::new();
        let (sink, sent) = recording();
        let mut bindings = Bindings::register(Some(keys.system()), &Shortcuts::default(), sink);
        for text in ["Control+Banana", "KeyJ", "Shift+KeyJ"] {
            assert_eq!(
                rebind(&mut bindings, ShortcutAction::Wake, text),
                Err(CommandError::ShortcutInvalid { keys: text.into() })
            );
        }
        assert_eq!(bindings.text(ShortcutAction::Wake), "Control+Space");
        keys.press("Control+Space");
        assert_eq!(*sent.lock(), [Command::ListenWake]);
    }

    #[test]
    fn keys_held_elsewhere_are_refused_and_the_old_ones_stay() {
        // Another application holds Ctrl+Alt+J: the system refuses it.
        let keys = FakeKeys::refusing("Alt+Shift+KeyJ");
        let (sink, sent) = recording();
        let mut bindings = Bindings::register(Some(keys.system()), &Shortcuts::default(), sink);
        assert_eq!(
            rebind(&mut bindings, ShortcutAction::Wake, "Alt+Shift+KeyJ"),
            Err(CommandError::ShortcutRefused {
                keys: "Alt+Shift+KeyJ".into()
            })
        );
        assert_eq!(states(&bindings), [ShortcutState::Active; 3]);
        keys.press("Control+Space");
        assert_eq!(*sent.lock(), [Command::ListenWake]);
    }

    #[test]
    fn keys_of_another_shortcut_are_refused() {
        let keys = FakeKeys::new();
        let (sink, _) = recording();
        let mut bindings = Bindings::register(Some(keys.system()), &Shortcuts::default(), sink);
        assert_eq!(
            rebind(&mut bindings, ShortcutAction::Wake, "Ctrl+Shift+P"),
            Err(CommandError::ShortcutInUse {
                keys: "Ctrl+Shift+P".into(),
                action: ShortcutAction::Pause,
            })
        );
        assert_eq!(keys.registered().len(), 3);
    }

    #[test]
    fn the_same_keys_spelled_another_way_stay_registered() {
        let keys = FakeKeys::new();
        let (sink, _) = recording();
        let mut bindings = Bindings::register(Some(keys.system()), &Shortcuts::default(), sink);
        // Registered again, the fake would refuse keys it already holds.
        rebind(&mut bindings, ShortcutAction::Wake, "Ctrl+Space").unwrap();
        assert_eq!(bindings.text(ShortcutAction::Wake), "Ctrl+Space");
    }

    #[test]
    fn a_shortcut_refused_at_start_can_be_given_other_keys() {
        let keys = FakeKeys::refusing("Control+Space");
        let (sink, sent) = recording();
        let mut bindings = Bindings::register(Some(keys.system()), &Shortcuts::default(), sink);
        assert_eq!(states(&bindings)[0], ShortcutState::Refused);
        rebind(&mut bindings, ShortcutAction::Wake, "Alt+Space").unwrap();
        assert_eq!(states(&bindings), [ShortcutState::Active; 3]);
        keys.press("Alt+Space");
        assert_eq!(*sent.lock(), [Command::ListenWake]);
    }
}
