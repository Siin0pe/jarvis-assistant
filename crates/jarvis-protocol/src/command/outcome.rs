//! The core's answer to a command: [`CommandOutcome`].

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::error::CommandError;
use super::status::CoreStatus;
use crate::autostart::Autostart;
use crate::connection::{
    AccountInfo, CatalogueEntry, ConnectionInfo, ConnectionMetadata, ConnectionSearch,
};
use crate::display::ScreenInfo;
use crate::history::{HistoryCursor, SessionSummary};
use crate::ids::{ModelProfileId, TurnId};
use crate::memory::{MemoryCursor, MemoryItem};
use crate::model::ModelProfile;
use crate::onboarding::OnboardingState;
use crate::permission::PermissionSettings;
use crate::plugin::{PluginInfo, SettingValue};
use crate::settings::{AudioDevice, CoreSettings};
use crate::shortcut::ShortcutStatus;
use crate::tool::ToolResult;
use crate::turn::Session;
use crate::voice::VoiceInfo;

/// The core's answer to a command.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "status",
    rename_all = "snake_case",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
#[ts(export)]
pub enum CommandOutcome {
    /// Done, or started; progress follows as events.
    Accepted,
    /// `turn.submit` created this turn.
    TurnStarted {
        /// The new turn.
        turn_id: TurnId,
    },
    /// `tool.run` ran a read unseen, outside any turn: its result.
    ToolAnswered {
        /// What the tool returned, `done` or `failed`.
        result: ToolResult,
    },
    /// Answer to `status`.
    Status {
        /// The state. Boxed: the largest answer by far, it would make every
        /// `CommandOutcome` as big.
        core: Box<CoreStatus>,
    },
    /// Answer to `profile.list`.
    Profiles {
        /// The profiles.
        profiles: Vec<ModelProfile>,
        /// The active one.
        active: ModelProfileId,
    },
    /// Answer to `profile.add`: the profiles with the brought model added or
    /// replaced, and whether the file exceeds what the card holds.
    ProfileAdded {
        /// The profiles.
        profiles: Vec<ModelProfile>,
        /// The active one.
        active: ModelProfileId,
        /// The file is larger than the card holds (its video memory less what
        /// the model server leaves free): it may still run, slower.
        exceeds_card: bool,
    },
    /// Answer to `plugin.list`.
    Plugins {
        /// The built-in plugins.
        plugins: Vec<PluginInfo>,
    },
    /// Answer to `memory.list`.
    Memory {
        /// The memory items of this page, newest first.
        items: Vec<MemoryItem>,
        /// How many items the memory holds in all.
        total: u32,
        /// Where the next page starts; `None` on the last page.
        next: Option<MemoryCursor>,
    },
    /// Answer to `history.list`.
    Sessions {
        /// One page of sessions, newest first.
        sessions: Vec<SessionSummary>,
        /// Where the next page starts, to send back as `after`; `None` when
        /// no older session remains.
        next: Option<HistoryCursor>,
    },
    /// Answer to `history.get`.
    Session {
        /// The full conversation.
        session: Session,
    },
    /// Answer to `settings.get`.
    Settings {
        /// Current settings.
        settings: CoreSettings,
    },
    /// Answer to `audio.devices`.
    AudioDevices {
        /// The microphones.
        devices: Vec<AudioDevice>,
    },
    /// Answer to `voice.list`.
    Voices {
        /// The voices, in the manifest's order: a language's first voice is
        /// its default one.
        voices: Vec<VoiceInfo>,
    },
    /// Answer to `plugin.settings`.
    PluginSettings {
        /// Values set or defaulted, by key; secrets never appear here.
        values: BTreeMap<String, SettingValue>,
        /// Keys of the secrets that are set.
        secrets_set: Vec<String>,
    },
    /// Answer to `permission.settings`.
    PermissionSettings {
        /// Current settings.
        settings: PermissionSettings,
        /// Jarvis's data folder, canonical: always refused (ADR-0028), so not
        /// one of `settings`' folders; shown by the settings.
        data_folder: String,
    },
    /// Answer to `shortcut.list`.
    Shortcuts {
        /// Each global shortcut, in [`ShortcutAction::ALL`](crate::ShortcutAction::ALL) order.
        shortcuts: Vec<ShortcutStatus>,
    },
    /// Answer to `modelsFolder.check`.
    ModelsFolder {
        /// Where the models folder stands and, when asked, the destination.
        check: crate::ModelsFolderCheck,
    },
    /// Answer to `autostart.get` and `autostart.set`.
    Autostart {
        /// Jarvis's start with the computer.
        autostart: Autostart,
    },
    /// Answer to `display.screens`.
    Screens {
        /// The screens, from left to right.
        screens: Vec<ScreenInfo>,
        /// Whether Jarvis can choose the screen of his windows: `false` in
        /// a Wayland session, where the system places them.
        placeable: bool,
    },
    /// Answer to the `onboarding.*` commands: the journey once changed.
    Onboarding {
        /// Where the journey stands.
        onboarding: OnboardingState,
    },
    /// Answer to `connection.list`.
    Connections {
        /// The connections, in the order they were added.
        connections: Vec<ConnectionInfo>,
    },
    /// Answer to `connection.catalogue`.
    ConnectionCatalogue {
        /// The servers of the catalogue, in the order they are offered.
        entries: Vec<CatalogueEntry>,
    },
    /// Answer to `connection.add`: the connection recorded.
    Connection {
        /// The connection and where it stands.
        connection: ConnectionInfo,
    },
    /// Answer to `connection.inspect`.
    ConnectionMetadata {
        /// What the server publishes about its sign-in.
        metadata: ConnectionMetadata,
    },
    /// Answer to `connection.search`.
    ConnectionSearch {
        /// What the search ended with.
        search: ConnectionSearch,
    },
    /// Answer to `account.list`.
    Accounts {
        /// The accounts the plugins declare, in the manifest order.
        accounts: Vec<AccountInfo>,
    },
    /// Refused.
    Rejected {
        /// Why.
        error: CommandError,
    },
}
