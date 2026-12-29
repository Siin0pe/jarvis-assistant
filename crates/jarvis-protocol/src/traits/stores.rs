//! The stores: where the core's changes are recorded and read back
//! (`config.toml`, `permissions.toml`, `jarvis.db`), implemented by
//! `jarvis-storage`.

use std::collections::BTreeMap;

use crate::history::{HistoryPage, HistoryQuery, SessionHead};
use crate::ids::{ModelProfileId, PluginId, SessionId};
use crate::plugin::{SettingDecl, SettingValue};
use crate::turn::{Session, Turn};

/// Where the core's `ProfileManager` records each profile switch
/// (`activeProfile` in `config.toml`, §6.6). Implemented by
/// `jarvis-storage`. The profiles themselves are read once at start, with
/// the rest of `config.toml`, and given to the `ProfileManager` as
/// [`SavedProfiles`](crate::SavedProfiles) (ADR-0022).
///
/// Small, blocking file I/O: an async caller runs it on a blocking thread.
pub trait ProfileStore: Send + Sync {
    /// Records `profile` as the active one, keeping the rest of the file.
    ///
    /// # Errors
    ///
    /// [`StoreError::Write`] when the file cannot be written.
    fn save_active(&self, profile: &ModelProfileId) -> Result<(), StoreError>;

    /// Records the GGUF file the user brought (`profile.add`) under
    /// `customModel`, keeping the rest of the file. The file is read where
    /// it is; only its path is recorded.
    ///
    /// # Errors
    ///
    /// [`StoreError::Write`] when the file cannot be written.
    fn save_custom_model(&self, path: &str) -> Result<(), StoreError>;
}

/// Where a change of the settings made by a command is recorded
/// (`voice.output`, `settings.update` and `theme.select` by the core's
/// orchestrator, the shortcuts' keys by the shell, in `config.toml`, §6.6),
/// so the next start
/// reads it back. Implemented by `jarvis-storage`. The settings themselves
/// are read once at start, with the rest of `config.toml` (ADR-0022).
///
/// Small, blocking file I/O: an async caller runs it on a blocking thread.
pub trait SettingsStore: Send + Sync {
    /// Records whether the answers are spoken (`voice.output`, EF-14),
    /// keeping the rest of the file.
    ///
    /// # Errors
    ///
    /// [`StoreError::Write`] when the file cannot be written.
    fn save_voice_output(&self, enabled: bool) -> Result<(), StoreError>;

    /// Records the keys of the global shortcut `action` (`shortcut.set`),
    /// keeping the rest of the file.
    ///
    /// # Errors
    ///
    /// [`StoreError::Write`] when the file cannot be written.
    fn save_shortcut(&self, action: crate::ShortcutAction, keys: &str) -> Result<(), StoreError>;

    /// Records the settings a `settings.update` changed: each key
    /// whose value differs from what the file holds, and nothing else,
    /// keeping the rest of the file. Neither `revision`, counted while
    /// Jarvis runs, nor `shortcuts`, recorded by
    /// [`save_shortcut`](Self::save_shortcut), is written.
    ///
    /// # Errors
    ///
    /// [`StoreError::Write`] when the file cannot be written.
    fn save_settings(&self, settings: &crate::CoreSettings) -> Result<(), StoreError>;

    /// Records the theme (`theme.select`), keeping the rest of the
    /// file.
    ///
    /// # Errors
    ///
    /// [`StoreError::Write`] when the file cannot be written.
    fn save_theme(&self, theme: &crate::Theme) -> Result<(), StoreError>;

    /// Records that the user answered whether Jarvis starts with the
    /// computer (`autostart.set`), keeping the rest of the file.
    /// Only that they answered: whether it does is read from the system.
    ///
    /// # Errors
    ///
    /// [`StoreError::Write`] when the file cannot be written.
    fn save_autostart_asked(&self) -> Result<(), StoreError>;

    /// Records where the first-launch journey stands, under the one key
    /// `onboarding` (ADR-0072), keeping the rest of the file.
    ///
    /// # Errors
    ///
    /// [`StoreError::Write`] when the file cannot be written.
    fn save_onboarding(&self, progress: crate::OnboardingProgress) -> Result<(), StoreError>;

    /// Records a models folder move in one atomic write (ADR-0128):
    /// `modelsFolder` (`None` removes it, for the default `<data>/models/`),
    /// adds `previous` to `previousModelsFolder` (deduplicated, keeping
    /// existing entries when `previous` is `None` and removing `destination`
    /// if it returned there), and rewrites `customModel` when the file names
    /// one inside `previous` to its place under `destination`, keeping the
    /// rest of the file.
    ///
    /// # Errors
    ///
    /// [`StoreError::Write`] when the file cannot be read or written.
    fn save_models_folder(
        &self,
        folder: Option<&crate::ModelsFolder>,
        destination: &crate::ModelsPath,
        previous: Option<&crate::PreviousModelsFolder>,
    ) -> Result<(), StoreError>;

    /// Removes `previous` from `previousModelsFolder` once its cleanup
    /// succeeded, keeping any other pending folders and the rest of the file.
    ///
    /// # Errors
    ///
    /// [`StoreError::Write`] when the file cannot be read or written.
    fn clear_previous_models_folder(
        &self,
        previous: &crate::PreviousModelsFolder,
    ) -> Result<(), StoreError>;
}

/// Where the core's `PermissionGate` records the permission
/// settings (`permissions.toml`, §6.6) when they change: an "always allow"
/// answer or `permission.update`. Implemented by `jarvis-storage`; the
/// settings themselves are read once at start and given to the gate.
///
/// Small, blocking file I/O: an async caller runs it on a blocking thread.
pub trait PermissionStore: Send + Sync {
    /// Writes `settings`, replacing the file atomically.
    ///
    /// # Errors
    ///
    /// [`StoreError::Write`] when the file cannot be written.
    fn save(&self, settings: &crate::PermissionSettings) -> Result<(), StoreError>;
}

/// Where the core's `PluginHost` records which plugins the user
/// turned on or off (`plugin.enable`, `plugin.disable`), so the next start
/// keeps the choice, and the values of a plugin's `[[settings]]`
/// (`plugin.configure`). Implemented by `jarvis-storage`: the choices and
/// the plain values in `config.toml`, the secrets in the system credential
/// store, never in a file.
///
/// Small, blocking I/O (a file, the credential store): an async caller runs
/// it on a blocking thread.
pub trait PluginStore: Send + Sync {
    /// Records whether `plugin_id` is on, keeping the rest of the file.
    ///
    /// # Errors
    ///
    /// [`StoreError::Write`] when the file cannot be written.
    fn save_enabled(&self, plugin_id: &PluginId, enabled: bool) -> Result<(), StoreError>;

    /// The values recorded for the settings `decls` of `plugin_id`, with
    /// the secrets' values only when `secrets` is [`SecretValues::Read`]:
    /// a start of the plugin reads them, its settings screen never does.
    /// A key `decls` does not declare is left out.
    ///
    /// # Errors
    ///
    /// [`StoreError::Read`] when the file or the credential store cannot be
    /// read, or holds a value that does not fit its setting.
    fn settings(
        &self,
        plugin_id: &PluginId,
        decls: &[SettingDecl],
        secrets: SecretValues,
    ) -> Result<RecordedSettings, StoreError>;

    /// Records `values`, already checked against `decls`: a value replaces
    /// the one recorded, `None` removes it. A secret goes to the credential
    /// store, every other value to the file.
    ///
    /// # Errors
    ///
    /// [`StoreError::Write`] when the file or the credential store refuses
    /// the change.
    fn save_settings(
        &self,
        plugin_id: &PluginId,
        decls: &[SettingDecl],
        values: &BTreeMap<String, Option<SettingValue>>,
    ) -> Result<(), StoreError>;
}

/// Whether [`PluginStore::settings`] reads the secrets' values.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SecretValues {
    /// Their values, for the plugin's start.
    Read,
    /// Only which ones are set, for the settings screen.
    Skipped,
}

/// The values [`PluginStore::settings`] read.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RecordedSettings {
    /// Each value recorded, by key; a secret's only when it was read.
    pub values: BTreeMap<String, SettingValue>,
    /// The keys of the secrets that are set.
    pub secrets_set: Vec<String>,
}

/// Where the core's `SessionManager` keeps the conversations
/// (`jarvis.db`, ADR-0012), reads them back for `history.list`,
/// `history.get` and `history.resume`, and deletes them for
/// `history.delete` (EF-15). Implemented by `jarvis-storage`.
///
/// Blocking SQLite I/O: an async caller runs it on a blocking thread.
pub trait SessionStore: Send + Sync {
    /// Records `turn` of `session`: creates the session or updates its
    /// profile and last activity, then writes that one turn, replacing it
    /// when it was recorded before (a first word heard after its end). The
    /// other turns are not written again. A new turn goes after those of
    /// the session already recorded: turns are recorded in their order.
    ///
    /// # Errors
    ///
    /// [`StoreError::Write`] when the database cannot be written.
    fn save_turn(&self, session: &SessionHead, turn: &Turn) -> Result<(), StoreError>;

    /// The session `id` with its turns, oldest first; `None` when it was
    /// never recorded.
    ///
    /// # Errors
    ///
    /// [`StoreError::Read`] when the database cannot be read, or holds a
    /// value Jarvis cannot read.
    fn load_session(&self, id: &SessionId) -> Result<Option<Session>, StoreError>;

    /// One page of the recorded sessions matching `query`, most recent
    /// activity first.
    ///
    /// # Errors
    ///
    /// [`StoreError::Read`] when the database cannot be read, or holds a
    /// value Jarvis cannot read.
    fn list_sessions(&self, query: &HistoryQuery<'_>) -> Result<HistoryPage, StoreError>;

    /// Deletes the session `id` and its turns; the memory items it taught
    /// lose their source and stay. `false` when it was never recorded.
    ///
    /// # Errors
    ///
    /// [`StoreError::Write`] when the database cannot be written.
    fn delete_session(&self, id: &SessionId) -> Result<bool, StoreError>;
}

/// Errors of a [`ProfileStore`], a [`SettingsStore`], a [`PermissionStore`]
/// or a [`SessionStore`].
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum StoreError {
    /// The change cannot be recorded.
    #[error("cannot record the change: {0}")]
    Write(String),
    /// What was recorded cannot be read.
    #[error("cannot read what was recorded: {0}")]
    Read(String),
}
