//! The core's snapshot, the answer to `status` (spec §6.7): a leaf of
//! `command`, so a client can rebuild its state at any time.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::ids::{ModelProfileId, SessionId, TurnId};
use crate::model::ModelHealth;
use crate::model_install::ModelInstall;
use crate::notice::Notice;
use crate::permission::PermissionRequest;
use crate::settings::CoreSettings;
use crate::shortcut::ShortcutStatus;
use crate::theme::Theme;
use crate::upcoming::UpcomingItem;
use crate::update::UpdateState;
use crate::voice::{ListenState, VoiceHealth, VoiceMode};
use crate::weather::WeatherReading;

/// Snapshot of the core, so a client can rebuild its state at any time.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct CoreStatus {
    /// Listening state.
    pub listen: ListenState,
    /// Microphone mode (`voice.mode`), whether or not a key is held.
    pub voice_mode: VoiceMode,
    /// `false` when the assistant's voice is cut (EF-14).
    pub voice_output: bool,
    /// Current conversation, if any.
    pub session_id: Option<SessionId>,
    /// Running turn, if any.
    pub active_turn: Option<TurnId>,
    /// Validation cards waiting for an answer.
    pub pending_requests: Vec<PermissionRequest>,
    /// Active model profile.
    pub profile: ModelProfileId,
    /// Model server state.
    pub model: ModelHealth,
    /// The theme in use.
    pub theme: Theme,
    /// Voice chain state; `None` until the voice reported one, while it
    /// starts.
    pub voice: Option<VoiceHealth>,
    /// Where the update stands; `None` until an update service reports:
    /// no check has run.
    pub update: Option<UpdateState>,
    /// Where the first-launch journey stands (`onboarding.state`);
    /// `None` until the core has read where it was left.
    pub onboarding: Option<crate::OnboardingState>,
    /// The version of Jarvis that runs, `x.y.z`: the updater's
    /// `current_version`, so the HUD shows it without asking Tauri.
    pub version: String,
    /// Notices shown and not yet dismissed.
    pub notices: Vec<Notice>,
    /// Jarvis's voice plays (`speech.state`).
    pub speaking: bool,
    /// The installation of the models (`models.state`); `None`
    /// until it has read what is installed.
    pub models: Option<ModelInstall>,
    /// The settings in use, so a HUD that starts reads the recorded
    /// language, telemetry and keys at once instead of its own defaults.
    pub settings: CoreSettings,
    /// Each global shortcut and whether it works (`shortcuts.state`), kept
    /// by the bus; empty until the shell published one.
    pub shortcuts: Vec<ShortcutStatus>,
    /// What comes next (`upcoming.changed`), kept by the bus; `None` when
    /// nothing is to come.
    pub upcoming: Option<UpcomingItem>,
    /// The latest weather (`weather.changed`), kept by the bus; `None` when
    /// no plugin has one.
    pub weather: Option<WeatherReading>,
}
