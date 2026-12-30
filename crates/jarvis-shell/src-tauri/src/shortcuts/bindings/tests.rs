//! The tests of the bindings.

use super::super::fake::{FakeKeys, recording};
use super::{
    Bindings, Command, CommandError, ShortcutAction, ShortcutState, Shortcuts, keys, slot,
};

fn shortcuts(wake: &str, pause: &str, stop: &str) -> Shortcuts {
    Shortcuts {
        wake: wake.into(),
        pause: pause.into(),
        stop: stop.into(),
    }
}

/// `shortcut.set` without the service: plan, run, apply.
fn rebind(bindings: &mut Bindings, action: ShortcutAction, text: &str) -> Result<(), CommandError> {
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
        ["Alt+Space", "Alt+Shift+KeyP", "Alt+Shift+KeyS"].map(|text| keys::parse(text).unwrap())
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
