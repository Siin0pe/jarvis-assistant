//! Why the core refuses a command: [`CommandError`], the `error` of a
//! `rejected` answer.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::ids::{MemoryId, ModelProfileId, PlanId, PluginId, SessionId, ToolCallId, TurnId};
use crate::shortcut::ShortcutAction;

/// Why a command was refused.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, thiserror::Error)]
#[serde(
    tag = "code",
    rename_all = "snake_case",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
#[ts(export)]
pub enum CommandError {
    /// The core never issued this turn.
    #[error("unknown turn {turn_id}")]
    UnknownTurn {
        /// The turn.
        turn_id: TurnId,
    },
    /// The core never issued this plan.
    #[error("unknown plan {plan_id}")]
    UnknownPlan {
        /// The plan.
        plan_id: PlanId,
    },
    /// `rejected` names a call that is not in the card.
    #[error("call {call_id} is not in the card")]
    UnknownToolCall {
        /// The call.
        call_id: ToolCallId,
    },
    /// No such model profile.
    #[error("unknown model profile {profile}")]
    UnknownProfile {
        /// The profile.
        profile: ModelProfileId,
    },
    /// No such plugin.
    #[error("unknown plugin {plugin_id}")]
    UnknownPlugin {
        /// The plugin.
        plugin_id: PluginId,
    },
    /// No such memory item.
    #[error("unknown memory item {id}")]
    UnknownMemoryItem {
        /// The item.
        id: MemoryId,
    },
    /// No such session in the history.
    #[error("unknown session {session_id}")]
    UnknownSession {
        /// The session.
        session_id: SessionId,
    },
    /// The history cannot be read or changed (`history.list`,
    /// `history.get`, `history.resume`, `history.delete`): the database
    /// failed. The reason is in the log, not here.
    #[error("the history cannot be read or changed")]
    HistoryUnavailable,
    /// The memory cannot be read or changed (`memory.list`,
    /// `memory.forget`, `memory.clear`): the database failed. The reason is
    /// in the log, not here.
    #[error("the memory cannot be read or changed")]
    MemoryUnavailable,
    /// An argument is out of range or the settings break a rule.
    #[error("invalid argument: {reason}")]
    InvalidArgument {
        /// What is wrong, for the user.
        reason: String,
    },
    /// `permission.update` or `settings.update` was based on an old
    /// revision: read again and retry.
    #[error("settings changed meanwhile (revision {current})")]
    Conflict {
        /// The core's current revision.
        current: u32,
    },
    /// `shortcut.set`: the keys cannot be read, or would be taken from
    /// every text typed (see `ShortcutState::Invalid`). The old keys stay
    /// active.
    #[error("invalid shortcut keys {keys}")]
    ShortcutInvalid {
        /// The keys refused.
        keys: String,
    },
    /// `shortcut.set`: the system refused the keys (another application
    /// holds them). The old keys stay active.
    #[error("shortcut keys {keys} refused by the system")]
    ShortcutRefused {
        /// The keys refused.
        keys: String,
    },
    /// `shortcut.set`: another shortcut of Jarvis has these keys. The old
    /// keys stay active.
    #[error("shortcut keys {keys} already used by {}", action.as_str())]
    ShortcutInUse {
        /// The keys refused.
        keys: String,
        /// The shortcut that has them.
        action: ShortcutAction,
    },
    /// `shortcut.set`: this session gives no global shortcut to an
    /// application (a Wayland session, no X server).
    #[error("no global shortcut in this session")]
    ShortcutsUnavailable,
    /// `autostart.get` or `autostart.set`: the system's start entries
    /// cannot be read or changed. The log says why.
    #[error("the system's start entry cannot be read or changed")]
    AutostartFailed,
    /// The voice cannot do it: not started, no voice for the language, or
    /// its models cannot be read (`voice.list`, `voice.test`).
    #[error("the voice cannot do it: {reason}")]
    VoiceUnavailable {
        /// Why, for the user.
        reason: String,
    },
    /// The model server is not ready (starting, down): see `model.health`.
    #[error("the model is not ready")]
    ModelUnavailable,
    /// No service of the core handles this command yet: its feature is
    /// still to build (plugins JAR-7, settings, updates
    /// JAR-36). Never a pretended success.
    #[error("{command} is not available yet")]
    Unavailable {
        /// The command's `type`, as `plugin.list`.
        command: String,
    },
    /// The client speaks another protocol version.
    #[error("protocol version {got}, expected {expected}")]
    VersionMismatch {
        /// Version of the core.
        expected: u32,
        /// Version of the client.
        got: u32,
    },
}
