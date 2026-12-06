//! The stores of `config.toml` in memory: [`MockProfileStore`] and
//! [`MockSettingsStore`].

use std::collections::BTreeMap;
use std::sync::mpsc as std_mpsc;

use parking_lot::Mutex;

use crate::ids::ModelProfileId;
use crate::model::{ModelProfile, SavedProfiles};
use crate::shortcut::ShortcutAction;
use crate::traits::{ProfileStore, SettingsStore, StoreError};

/// A [`ProfileStore`] in memory: the saved profiles, the active one, and
/// what was recorded.
#[derive(Debug)]
pub struct MockProfileStore {
    saved: Mutex<SavedProfiles>,
    fail_save: Mutex<bool>,
}

impl MockProfileStore {
    /// A store holding `profiles`, with `active` chosen.
    #[must_use]
    pub fn new(profiles: Vec<ModelProfile>, active: Option<ModelProfileId>) -> Self {
        Self {
            saved: Mutex::new(SavedProfiles { profiles, active }),
            fail_save: Mutex::default(),
        }
    }

    /// The active profile as recorded.
    #[must_use]
    pub fn active(&self) -> Option<ModelProfileId> {
        self.saved.lock().active.clone()
    }

    /// The profiles and the active one, as the application reads them from
    /// `config.toml` at start.
    #[must_use]
    pub fn saved(&self) -> SavedProfiles {
        self.saved.lock().clone()
    }

    /// Makes `save_active` fail (disk full, file locked).
    pub fn fail_save(&self, fail: bool) {
        *self.fail_save.lock() = fail;
    }
}

impl ProfileStore for MockProfileStore {
    fn save_active(&self, profile: &ModelProfileId) -> Result<(), StoreError> {
        if *self.fail_save.lock() {
            return Err(StoreError::Write("the mock refuses to save".to_owned()));
        }
        self.saved.lock().active = Some(profile.clone());
        Ok(())
    }
}

/// A [`SettingsStore`] in memory: what was recorded, as the next start
/// would read it.
#[derive(Debug)]
pub struct MockSettingsStore {
    voice_output: Mutex<bool>,
    shortcuts: Mutex<BTreeMap<ShortcutAction, String>>,
    saves: Mutex<u32>,
    fail_save: Mutex<bool>,
    held: Mutex<Option<std_mpsc::Receiver<()>>>,
}

impl MockSettingsStore {
    /// A store whose `voiceOutput` is `voice_output`.
    #[must_use]
    pub fn new(voice_output: bool) -> Self {
        Self {
            voice_output: Mutex::new(voice_output),
            shortcuts: Mutex::default(),
            saves: Mutex::default(),
            fail_save: Mutex::default(),
            held: Mutex::default(),
        }
    }

    /// Holds the next record open, as a slow disk would, until the returned
    /// sender sends or is dropped. The record blocks its thread meanwhile:
    /// the port is blocking I/O.
    #[must_use]
    pub fn hold_next_save(&self) -> std_mpsc::Sender<()> {
        let (release, held) = std_mpsc::channel();
        *self.held.lock() = Some(held);
        release
    }

    /// `voiceOutput` as recorded.
    #[must_use]
    pub fn voice_output(&self) -> bool {
        *self.voice_output.lock()
    }

    /// The keys recorded for `action`, `None` before any record.
    #[must_use]
    pub fn shortcut(&self, action: ShortcutAction) -> Option<String> {
        self.shortcuts.lock().get(&action).cloned()
    }

    /// How many records succeeded.
    #[must_use]
    pub fn saves(&self) -> u32 {
        *self.saves.lock()
    }

    /// Makes every record fail (disk full, file locked).
    pub fn fail_save(&self, fail: bool) {
        *self.fail_save.lock() = fail;
    }
}

impl MockSettingsStore {
    /// Waits while the record is held, fails when told to, else applies
    /// `change` and counts the record.
    fn record(&self, change: impl FnOnce()) -> Result<(), StoreError> {
        let held = self.held.lock().take();
        if let Some(held) = held {
            // A send or the sender's drop both release the record.
            match held.recv() {
                Ok(()) | Err(std_mpsc::RecvError) => {}
            }
        }
        if *self.fail_save.lock() {
            return Err(StoreError::Write("the mock refuses to save".to_owned()));
        }
        change();
        *self.saves.lock() += 1;
        Ok(())
    }
}

impl SettingsStore for MockSettingsStore {
    fn save_voice_output(&self, enabled: bool) -> Result<(), StoreError> {
        self.record(|| *self.voice_output.lock() = enabled)
    }

    fn save_shortcut(&self, action: ShortcutAction, keys: &str) -> Result<(), StoreError> {
        self.record(|| {
            self.shortcuts.lock().insert(action, keys.to_owned());
        })
    }
}
