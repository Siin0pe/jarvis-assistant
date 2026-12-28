//! The stores in memory: those of `config.toml`, [`MockProfileStore`] and
//! [`MockSettingsStore`], and that of the history, [`MockSessionStore`].

use std::collections::BTreeMap;
use std::sync::mpsc as std_mpsc;

use parking_lot::Mutex;

use crate::history::{
    HISTORY_PREVIEW_CHARS, HistoryCursor, HistoryPage, HistoryQuery, SessionHead, SessionSummary,
};
use crate::ids::{ModelProfileId, SessionId, TurnId};
use crate::model::{ModelProfile, SavedProfiles};
use crate::settings::CoreSettings;
use crate::shortcut::ShortcutAction;
use crate::theme::Theme;
use crate::traits::{ProfileStore, SessionStore, SettingsStore, StoreError};
use crate::turn::{Session, Turn};

use super::refusal::Refusal;

/// A [`ProfileStore`] in memory: the saved profiles, the active one, and
/// what was recorded.
#[derive(Debug)]
pub struct MockProfileStore {
    saved: Mutex<SavedProfiles>,
    /// `customModel`, the GGUF file the user brought.
    custom: Mutex<Option<String>>,
    fail_save: Mutex<bool>,
}

impl MockProfileStore {
    /// A store holding `profiles`, with `active` chosen.
    #[must_use]
    pub fn new(profiles: Vec<ModelProfile>, active: Option<ModelProfileId>) -> Self {
        Self {
            saved: Mutex::new(SavedProfiles { profiles, active }),
            custom: Mutex::default(),
            fail_save: Mutex::default(),
        }
    }

    /// The GGUF file `profile.add` recorded, `None` before any.
    #[must_use]
    pub fn custom_model(&self) -> Option<String> {
        self.custom.lock().clone()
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

    fn save_custom_model(&self, path: &str) -> Result<(), StoreError> {
        if *self.fail_save.lock() {
            return Err(StoreError::Write("the mock refuses to save".to_owned()));
        }
        *self.custom.lock() = Some(path.to_owned());
        Ok(())
    }
}

/// The next record a test holds open, as a slow disk would.
#[derive(Debug, Default)]
struct Hold(Mutex<Option<std_mpsc::Receiver<()>>>);

impl Hold {
    /// Holds the next record until the returned sender sends or is dropped.
    fn next(&self) -> std_mpsc::Sender<()> {
        let (release, held) = std_mpsc::channel();
        *self.0.lock() = Some(held);
        release
    }

    /// Blocks while the record is held; returns at once otherwise.
    fn wait(&self) {
        let held = self.0.lock().take();
        if let Some(held) = held {
            // A send or the sender's drop both release the record.
            match held.recv() {
                Ok(()) | Err(std_mpsc::RecvError) => {}
            }
        }
    }
}

/// A [`SettingsStore`] in memory: what was recorded, as the next start
/// would read it.
#[derive(Debug)]
pub struct MockSettingsStore {
    voice_output: Mutex<bool>,
    settings: Mutex<Option<CoreSettings>>,
    theme: Mutex<Option<Theme>>,
    autostart_asked: Mutex<bool>,
    onboarding: Mutex<Option<crate::OnboardingProgress>>,
    models_folder: Mutex<Option<crate::ModelsFolder>>,
    previous_models_folders: Mutex<Vec<crate::PreviousModelsFolder>>,
    last_destination: Mutex<Option<crate::ModelsPath>>,
    shortcuts: Mutex<BTreeMap<ShortcutAction, String>>,
    saves: Mutex<u32>,
    fail_save: Mutex<bool>,
    held: Hold,
}

impl MockSettingsStore {
    /// A store whose `voiceOutput` is `voice_output`.
    #[must_use]
    pub fn new(voice_output: bool) -> Self {
        Self {
            voice_output: Mutex::new(voice_output),
            settings: Mutex::default(),
            theme: Mutex::default(),
            autostart_asked: Mutex::default(),
            onboarding: Mutex::default(),
            models_folder: Mutex::default(),
            previous_models_folders: Mutex::default(),
            last_destination: Mutex::default(),
            shortcuts: Mutex::default(),
            saves: Mutex::default(),
            fail_save: Mutex::default(),
            held: Hold::default(),
        }
    }

    /// Holds the next record open, as a slow disk would, until the returned
    /// sender sends or is dropped. The record blocks its thread meanwhile:
    /// the port is blocking I/O.
    #[must_use]
    pub fn hold_next_save(&self) -> std_mpsc::Sender<()> {
        self.held.next()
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

    /// The settings of the last `save_settings`, `None` before any.
    #[must_use]
    pub fn settings(&self) -> Option<CoreSettings> {
        self.settings.lock().clone()
    }

    /// The theme recorded, `None` before any record.
    #[must_use]
    pub fn theme(&self) -> Option<Theme> {
        self.theme.lock().clone()
    }

    /// Whether the user's answer about the start with the computer was
    /// recorded.
    #[must_use]
    pub fn autostart_asked(&self) -> bool {
        *self.autostart_asked.lock()
    }

    /// The journey's progress as recorded, `None` when none was.
    #[must_use]
    pub fn onboarding(&self) -> Option<crate::OnboardingProgress> {
        *self.onboarding.lock()
    }

    /// The models folder recorded, `None` when none was.
    #[must_use]
    pub fn models_folder(&self) -> Option<crate::ModelsFolder> {
        self.models_folder.lock().clone()
    }

    /// The previous models folders recorded, empty when none are pending.
    #[must_use]
    pub fn previous_models_folders(&self) -> Vec<crate::PreviousModelsFolder> {
        self.previous_models_folders.lock().clone()
    }

    /// The destination of the last models folder record.
    #[must_use]
    pub fn models_destination(&self) -> Option<crate::ModelsPath> {
        self.last_destination.lock().clone()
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
        self.held.wait();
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

    fn save_settings(&self, settings: &CoreSettings) -> Result<(), StoreError> {
        self.record(|| {
            *self.voice_output.lock() = settings.voice_output;
            *self.settings.lock() = Some(settings.clone());
        })
    }

    fn save_theme(&self, theme: &Theme) -> Result<(), StoreError> {
        self.record(|| *self.theme.lock() = Some(theme.clone()))
    }

    fn save_autostart_asked(&self) -> Result<(), StoreError> {
        self.record(|| *self.autostart_asked.lock() = true)
    }

    fn save_onboarding(&self, progress: crate::OnboardingProgress) -> Result<(), StoreError> {
        self.record(|| *self.onboarding.lock() = Some(progress))
    }

    fn save_models_folder(
        &self,
        folder: Option<&crate::ModelsFolder>,
        destination: &crate::ModelsPath,
        previous: Option<&crate::PreviousModelsFolder>,
    ) -> Result<(), StoreError> {
        self.record(|| {
            *self.models_folder.lock() = folder.cloned();
            let mut pending = self.previous_models_folders.lock();
            pending.retain(|entry| entry.path() != destination.path());
            if let Some(previous) = previous
                && previous.path() != destination.path()
                && !pending.iter().any(|entry| entry.path() == previous.path())
            {
                pending.push(previous.clone());
            }
            *self.last_destination.lock() = Some(destination.clone());
        })
    }

    fn clear_previous_models_folder(
        &self,
        previous: &crate::PreviousModelsFolder,
    ) -> Result<(), StoreError> {
        self.record(|| {
            self.previous_models_folders
                .lock()
                .retain(|entry| entry != previous);
        })
    }
}

/// A [`SessionStore`] in memory: the sessions recorded, and each turn
/// record in the order it came.
#[derive(Debug, Default)]
pub struct MockSessionStore {
    sessions: Mutex<BTreeMap<SessionId, Session>>,
    saves: Mutex<Vec<TurnId>>,
    refusal: Refusal,
    held: Hold,
}

impl MockSessionStore {
    /// An empty store.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// The session `id` as recorded.
    #[must_use]
    pub fn session(&self, id: &SessionId) -> Option<Session> {
        self.sessions.lock().get(id).cloned()
    }

    /// Every session recorded, by identifier.
    #[must_use]
    pub fn sessions(&self) -> Vec<Session> {
        self.sessions.lock().values().cloned().collect()
    }

    /// The turns recorded, one entry per record that succeeded, in order.
    #[must_use]
    pub fn saves(&self) -> Vec<TurnId> {
        self.saves.lock().clone()
    }

    /// Makes every call fail (disk full, database locked).
    pub fn fail(&self, fail: bool) {
        self.refusal.set(fail);
    }

    /// Holds the next record open, as a slow disk would, until the returned
    /// sender sends or is dropped. The record blocks its thread meanwhile:
    /// the port is blocking I/O.
    #[must_use]
    pub fn hold_next_save(&self) -> std_mpsc::Sender<()> {
        self.held.next()
    }
}

impl SessionStore for MockSessionStore {
    fn save_turn(&self, session: &SessionHead, turn: &Turn) -> Result<(), StoreError> {
        self.held.wait();
        self.refusal.check(StoreError::Write)?;
        let mut sessions = self.sessions.lock();
        // As SQLite's upsert: a turn of another session is never moved.
        let elsewhere = sessions.values().any(|other| {
            other.id != session.id && other.turns.iter().any(|saved| saved.id == turn.id)
        });
        let recorded = sessions
            .entry(session.id.clone())
            .or_insert_with(|| Session {
                id: session.id.clone(),
                turns: Vec::new(),
                profile: session.profile.clone(),
                created_at_ms: session.created_at_ms,
                updated_at_ms: session.updated_at_ms,
            });
        recorded.profile = session.profile.clone();
        recorded.updated_at_ms = session.updated_at_ms;
        match recorded.turns.iter_mut().find(|saved| saved.id == turn.id) {
            Some(saved) => *saved = turn.clone(),
            None if elsewhere => {}
            None => recorded.turns.push(turn.clone()),
        }
        self.saves.lock().push(turn.id.clone());
        Ok(())
    }

    fn load_session(&self, id: &SessionId) -> Result<Option<Session>, StoreError> {
        self.refusal.check(StoreError::Read)?;
        Ok(self.session(id))
    }

    fn delete_session(&self, id: &SessionId) -> Result<bool, StoreError> {
        self.refusal.check(StoreError::Write)?;
        Ok(self.sessions.lock().remove(id).is_some())
    }

    /// Lists as `jarvis-storage` does: newest activity first, then by
    /// identifier, a page starting after its cursor's pair (keyset paging,
    /// whether that session still exists or not); the query searched in
    /// the first request.
    fn list_sessions(&self, query: &HistoryQuery<'_>) -> Result<HistoryPage, StoreError> {
        self.refusal.check(StoreError::Read)?;
        let mut all: Vec<SessionSummary> = self
            .sessions
            .lock()
            .values()
            .filter(|session| {
                // As storage: the preview only, not the whole request.
                query.query.is_none_or(|text| {
                    session.turns.first().is_some_and(|turn| {
                        let preview: String = turn
                            .input
                            .text()
                            .chars()
                            .take(HISTORY_PREVIEW_CHARS)
                            .collect();
                        preview
                            .to_ascii_lowercase()
                            .contains(&text.to_ascii_lowercase())
                    })
                })
            })
            .map(|session| SessionSummary {
                id: session.id.clone(),
                preview: session.turns.first().map_or_default(|turn| {
                    turn.input
                        .text()
                        .chars()
                        .take(HISTORY_PREVIEW_CHARS)
                        .collect()
                }),
                turn_count: u32::try_from(session.turns.len()).unwrap_or(u32::MAX),
                created_at_ms: session.created_at_ms,
                updated_at_ms: session.updated_at_ms,
            })
            .collect();
        all.sort_by(|a, b| {
            b.updated_at_ms
                .cmp(&a.updated_at_ms)
                .then_with(|| a.id.cmp(&b.id))
        });
        if let Some(after) = query.after {
            all.retain(|s| {
                s.updated_at_ms < after.updated_at_ms
                    || (s.updated_at_ms == after.updated_at_ms && s.id > after.session_id)
            });
        }
        let limit = query.limit.get() as usize;
        let more = all.len() > limit;
        all.truncate(limit);
        let next = all.last().filter(|_| more).map(HistoryCursor::after);
        Ok(HistoryPage {
            sessions: all,
            next,
        })
    }
}
