//! Why the core refuses a command: [`CommandError`], the `error` of a
//! `rejected` answer.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::RequirementError;
use crate::connection::ConnectionFailure;
use crate::ids::{
    ConnectionId, MemoryId, ModelProfileId, PlanId, PluginId, SessionId, ToolCallId, TurnId,
};
use crate::shortcut::ShortcutAction;
use crate::voice::VoiceMode;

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
    /// `plugin.enable`: a plugin it needs, directly or through another, is
    /// not installed. Nothing is turned on.
    #[error("plugin {plugin_id} needs {requires}, which is not installed")]
    PluginRequirementMissing {
        /// The plugin that names it.
        plugin_id: PluginId,
        /// The plugin missing.
        requires: PluginId,
    },
    /// `plugin.enable`: it needs itself through the plugins it requires.
    /// Nothing is turned on.
    #[error("plugin {plugin_id} needs itself through the plugins it requires")]
    PluginRequirementCycle {
        /// A plugin of the cycle.
        plugin_id: PluginId,
    },
    /// No such connection.
    #[error("unknown connection {connection_id}")]
    UnknownConnection {
        /// The connection.
        connection_id: ConnectionId,
    },
    /// `connection.add` names an address a connection already has.
    #[error("the connection {connection_id} already has this address")]
    ConnectionExists {
        /// The connection that has it.
        connection_id: ConnectionId,
    },
    /// The connections cannot be recorded: `config.toml` cannot be read or
    /// written. The reason is in the log, not here.
    #[error("the connections cannot be recorded")]
    ConnectionsUnavailable,
    /// `connection.inspect` could not read the server's metadata.
    #[error("the server's metadata cannot be read: {failure:?}")]
    ConnectionFailed {
        /// Why.
        failure: ConnectionFailure,
    },
    /// No such memory item.
    #[error("unknown memory item {id}")]
    UnknownMemoryItem {
        /// The item.
        id: MemoryId,
    },
    /// `memory.update`: another item already has this text.
    #[error("the memory already holds this text")]
    MemoryItemExists,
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
    /// `memory.update`, `memory.forget`, `memory.clear`): the database
    /// failed. The reason is in the log, not here.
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
    /// `onboarding.go` or `onboarding.finish`: the journey cannot do it
    /// now. Nothing changed.
    #[error("the first-launch journey refuses {step}: {reason}")]
    OnboardingRefused {
        /// The step asked for, or the one being left for `onboarding.finish`.
        step: crate::OnboardingStep,
        /// Why, for the user.
        reason: String,
    },
    /// `onboarding.models_folder`, or `onboarding.go` leaving the folder
    /// or model step: the folder cannot hold the models. Nothing was recorded.
    #[error("the models folder is refused: {reason:?}")]
    ModelsFolderRefused {
        /// Why.
        reason: crate::ModelsFolderProblem,
    },
    /// `profile.add`: the file is not a GGUF model (its first bytes are not
    /// `GGUF`). Nothing was recorded.
    #[error("not a GGUF file: {path}")]
    NotAGguf {
        /// The file the user chose.
        path: String,
    },
    /// `profile.add`: the file is one part of a model split in several
    /// files (`<name>-00001-of-00003.gguf`), and the model server reads a
    /// model from one file. Nothing was recorded.
    #[error("one part of a split GGUF model: {path}")]
    SplitGguf {
        /// The file the user chose.
        path: String,
    },
    /// `profile.add`: the file is larger than the card holds
    /// ([`crate::MachineState::brought_model_max_mib`]). Nothing was
    /// recorded.
    #[error("the model file is too large for the card: {path}")]
    ModelTooLarge {
        /// The file the user chose.
        path: String,
        /// The file's size, in MiB.
        size_mib: crate::Mib,
        /// The largest file the card holds, in MiB.
        max_mib: crate::Mib,
    },
    /// The voice cannot do it: not started, no voice for the language, or
    /// its models cannot be read (`voice.list`, `voice.test`).
    #[error("the voice cannot do it: {reason}")]
    VoiceUnavailable {
        /// Why, for the user.
        reason: String,
    },
    /// The microphone does not listen by itself: cut (`voice.ptt`,
    /// `listen.wake`), or in push to talk (`listen.wake`).
    #[error("the microphone does not listen by itself")]
    MicrophoneClosed {
        /// Its mode, `muted` or `ptt`.
        mode: VoiceMode,
    },
    /// The model server is not ready (starting, down): see `model.health`.
    #[error("the model is not ready")]
    ModelUnavailable,
    /// An update is being installed: nothing that starts a turn, or changes
    /// the conversation or the model, is taken until Jarvis restarts or the
    /// install fails.
    #[error("Jarvis is installing an update")]
    UpdateInstalling,
    /// A models folder operation was refused: see `failure` for what the
    /// user can do about it.
    #[error("the models folder cannot be changed: {failure:?}")]
    ModelsFolderFailed {
        /// Why.
        failure: crate::ModelsFolderFailure,
    },
    /// No service handles this command, or the system offers no way to do
    /// it. Never a pretended success.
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

impl CommandError {
    /// The error's `code` on the wire, as `shortcut_invalid`: names it in a
    /// log line without the values it carries, which may hold what the user
    /// or the model wrote.
    #[must_use]
    pub const fn code(&self) -> &'static str {
        match self {
            Self::UnknownTurn { .. } => "unknown_turn",
            Self::UnknownPlan { .. } => "unknown_plan",
            Self::UnknownToolCall { .. } => "unknown_tool_call",
            Self::UnknownProfile { .. } => "unknown_profile",
            Self::UnknownPlugin { .. } => "unknown_plugin",
            Self::PluginRequirementMissing { .. } => "plugin_requirement_missing",
            Self::PluginRequirementCycle { .. } => "plugin_requirement_cycle",
            Self::UnknownConnection { .. } => "unknown_connection",
            Self::ConnectionExists { .. } => "connection_exists",
            Self::ConnectionsUnavailable => "connections_unavailable",
            Self::ConnectionFailed { .. } => "connection_failed",
            Self::UnknownMemoryItem { .. } => "unknown_memory_item",
            Self::MemoryItemExists => "memory_item_exists",
            Self::UnknownSession { .. } => "unknown_session",
            Self::HistoryUnavailable => "history_unavailable",
            Self::MemoryUnavailable => "memory_unavailable",
            Self::InvalidArgument { .. } => "invalid_argument",
            Self::Conflict { .. } => "conflict",
            Self::ShortcutInvalid { .. } => "shortcut_invalid",
            Self::ShortcutRefused { .. } => "shortcut_refused",
            Self::ShortcutInUse { .. } => "shortcut_in_use",
            Self::ShortcutsUnavailable => "shortcuts_unavailable",
            Self::AutostartFailed => "autostart_failed",
            Self::OnboardingRefused { .. } => "onboarding_refused",
            Self::ModelsFolderRefused { .. } => "models_folder_refused",
            Self::NotAGguf { .. } => "not_a_gguf",
            Self::SplitGguf { .. } => "split_gguf",
            Self::ModelTooLarge { .. } => "model_too_large",
            Self::VoiceUnavailable { .. } => "voice_unavailable",
            Self::MicrophoneClosed { .. } => "microphone_closed",
            Self::ModelUnavailable => "model_unavailable",
            Self::UpdateInstalling => "update_installing",
            Self::ModelsFolderFailed { .. } => "models_folder_failed",
            Self::Unavailable { .. } => "unavailable",
            Self::VersionMismatch { .. } => "version_mismatch",
        }
    }
}

impl From<RequirementError> for CommandError {
    fn from(error: RequirementError) -> Self {
        match error {
            RequirementError::Missing {
                plugin_id,
                requires,
            } => Self::PluginRequirementMissing {
                plugin_id,
                requires,
            },
            RequirementError::Cycle { plugin_id } => Self::PluginRequirementCycle { plugin_id },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_errors_code_is_its_name_on_the_wire() {
        let samples = [
            CommandError::UnknownTurn {
                turn_id: TurnId::new("t1"),
            },
            CommandError::UnknownPlan {
                plan_id: PlanId::new("p1"),
            },
            CommandError::UnknownToolCall {
                call_id: ToolCallId::new("c1"),
            },
            CommandError::UnknownProfile {
                profile: ModelProfileId::new("local"),
            },
            CommandError::UnknownPlugin {
                plugin_id: PluginId::new("jarvis.files"),
            },
            CommandError::PluginRequirementMissing {
                plugin_id: PluginId::new("jarvis.study"),
                requires: PluginId::new("jarvis.office"),
            },
            CommandError::PluginRequirementCycle {
                plugin_id: PluginId::new("jarvis.study"),
            },
            CommandError::UnknownConnection {
                connection_id: ConnectionId::new("c1"),
            },
            CommandError::ConnectionExists {
                connection_id: ConnectionId::new("c1"),
            },
            CommandError::ConnectionsUnavailable,
            CommandError::ConnectionFailed {
                failure: ConnectionFailure::Unreachable,
            },
            CommandError::UnknownMemoryItem {
                id: MemoryId::new("m1"),
            },
            CommandError::MemoryItemExists,
            CommandError::UnknownSession {
                session_id: SessionId::new("s1"),
            },
            CommandError::HistoryUnavailable,
            CommandError::MemoryUnavailable,
            CommandError::InvalidArgument {
                reason: String::new(),
            },
            CommandError::Conflict { current: 4 },
            CommandError::ShortcutInvalid {
                keys: String::new(),
            },
            CommandError::ShortcutRefused {
                keys: String::new(),
            },
            CommandError::ShortcutInUse {
                keys: String::new(),
                action: ShortcutAction::Wake,
            },
            CommandError::ShortcutsUnavailable,
            CommandError::AutostartFailed,
            CommandError::OnboardingRefused {
                step: crate::OnboardingStep::Model,
                reason: String::new(),
            },
            CommandError::ModelsFolderRefused {
                reason: crate::ModelsFolderProblem::Invalid,
            },
            CommandError::NotAGguf {
                path: String::new(),
            },
            CommandError::SplitGguf {
                path: String::new(),
            },
            CommandError::ModelTooLarge {
                path: String::new(),
                size_mib: crate::Mib::new(20_480),
                max_mib: crate::Mib::new(15_279),
            },
            CommandError::VoiceUnavailable {
                reason: String::new(),
            },
            CommandError::MicrophoneClosed {
                mode: VoiceMode::Muted,
            },
            CommandError::ModelUnavailable,
            CommandError::UpdateInstalling,
            CommandError::ModelsFolderFailed {
                failure: crate::ModelsFolderFailure::Busy,
            },
            CommandError::Unavailable {
                command: String::new(),
            },
            CommandError::VersionMismatch {
                expected: 24,
                got: 3,
            },
        ];
        for error in samples {
            let wire = serde_json::to_value(&error).unwrap();
            assert_eq!(Some(error.code()), wire["code"].as_str(), "{error:?}");
        }
    }

    #[test]
    fn a_refusal_has_a_code_and_its_fields() {
        let error = CommandError::UnknownTurn {
            turn_id: TurnId::new("t1"),
        };
        assert_eq!(
            serde_json::to_value(&error).unwrap(),
            serde_json::json!({ "code": "unknown_turn", "turnId": "t1" })
        );
        assert_eq!(
            serde_json::to_value(CommandError::Conflict { current: 4 }).unwrap(),
            serde_json::json!({ "code": "conflict", "current": 4 })
        );
    }

    #[test]
    fn a_refusal_says_what_to_fix() {
        assert_eq!(
            CommandError::VersionMismatch {
                expected: 24,
                got: 3
            }
            .to_string(),
            "protocol version 3, expected 24"
        );
        assert_eq!(
            CommandError::Conflict { current: 4 }.to_string(),
            "settings changed meanwhile (revision 4)"
        );
        assert_eq!(
            CommandError::ShortcutInUse {
                keys: "Control+Space".into(),
                action: ShortcutAction::Wake,
            }
            .to_string(),
            "shortcut keys Control+Space already used by wake"
        );
    }
}
