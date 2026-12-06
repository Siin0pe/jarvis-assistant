//! A fake of the system's shortcuts, for the tests of this module.

use std::sync::Arc;
use std::sync::mpsc;

use anyhow::bail;
use jarvis_protocol::Command;
use parking_lot::Mutex;

use super::keys::{self, Keys};
use super::{CommandSink, GlobalKeys, OnPress};

/// Records what is registered, refuses the keys it is told to (held by
/// another application) and those it already holds, as the system does,
/// and presses a shortcut on demand.
#[derive(Default)]
pub(super) struct FakeKeys {
    refused: Vec<Keys>,
    registered: Mutex<Vec<(Keys, Arc<OnPress>)>>,
    registrations: Mutex<usize>,
    /// The next registration says it started, then waits to be released.
    held: Mutex<Option<(mpsc::Sender<()>, mpsc::Receiver<()>)>>,
}

impl FakeKeys {
    pub(super) fn new() -> Arc<Self> {
        Arc::new(Self::default())
    }

    /// The system refuses `text`.
    pub(super) fn refusing(text: &str) -> Arc<Self> {
        Arc::new(Self {
            refused: vec![keys::parse(text).unwrap()],
            ..Self::default()
        })
    }

    /// The fake, as the bindings take the system's shortcuts.
    pub(super) fn system(self: &Arc<Self>) -> Arc<dyn GlobalKeys> {
        Arc::clone(self) as Arc<dyn GlobalKeys>
    }

    /// Holds the next registration open, as the plugin does while it waits
    /// for the main thread: the first receiver gets a message once it has
    /// started, and it goes on once the sender sends or is dropped.
    pub(super) fn hold_next_register(&self) -> (mpsc::Receiver<()>, mpsc::Sender<()>) {
        let (started, has_started) = mpsc::channel();
        let (release, released) = mpsc::channel();
        *self.held.lock() = Some((started, released));
        (has_started, release)
    }

    /// The keys registered, in the order they were.
    pub(super) fn registered(&self) -> Vec<Keys> {
        self.registered
            .lock()
            .iter()
            .map(|(keys, _)| *keys)
            .collect()
    }

    /// How many registrations succeeded.
    pub(super) fn registrations(&self) -> usize {
        *self.registrations.lock()
    }

    pub(super) fn holds(&self, text: &str) -> bool {
        self.registered().contains(&keys::parse(text).unwrap())
    }

    /// Presses `text`, which must be registered.
    pub(super) fn press(&self, text: &str) {
        let pressed = keys::parse(text).unwrap();
        // Out of the lock, as the plugin runs its handlers.
        let on_press = self
            .registered
            .lock()
            .iter()
            .find(|(keys, _)| *keys == pressed)
            .map_or_else(
                || panic!("{text} is not registered"),
                |(_, on_press)| Arc::clone(on_press),
            );
        on_press();
    }
}

impl GlobalKeys for FakeKeys {
    fn register(&self, keys: Keys, on_press: OnPress) -> anyhow::Result<()> {
        let held = self.held.lock().take();
        if let Some((started, released)) = held {
            started.send(()).unwrap();
            // A send or the sender's drop both release it.
            match released.recv() {
                Ok(()) | Err(mpsc::RecvError) => {}
            }
        }
        if self.refused.contains(&keys) {
            bail!("{keys} is held by another application");
        }
        let mut registered = self.registered.lock();
        if registered.iter().any(|(held, _)| *held == keys) {
            bail!("{keys} is already registered");
        }
        registered.push((keys, Arc::new(on_press)));
        *self.registrations.lock() += 1;
        Ok(())
    }

    fn unregister(&self, keys: Keys) -> anyhow::Result<()> {
        let mut registered = self.registered.lock();
        let before = registered.len();
        registered.retain(|(held, _)| *held != keys);
        if registered.len() == before {
            bail!("{keys} is not registered");
        }
        Ok(())
    }
}

/// A sink that records the commands sent.
pub(super) fn recording() -> (CommandSink, Arc<Mutex<Vec<Command>>>) {
    let sent = Arc::new(Mutex::new(Vec::new()));
    let record = Arc::clone(&sent);
    (Arc::new(move |command| record.lock().push(command)), sent)
}
