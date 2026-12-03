//! Commands sent to the core by the HUD (Tauri IPC) and the CLI (named pipe).
//!
//! Named pipe framing: one JSON value per line. Each side first sends a
//! [`Hello`]; the core answers `rejected { version_mismatch }` and closes when
//! the versions differ. Then the client sends [`Command`]s and the core
//! answers each with a [`CommandOutcome`], followed by the turn's events.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::PROTOCOL_VERSION;
use crate::ids::{MemoryId, ModelProfileId, PluginId, ToolCallId, TurnId};
use crate::memory::MemoryItem;
use crate::permission::UserDecision;
use crate::plugin::PluginInfo;
use crate::turn::UserInput;

/// Commands accepted by the core (spec §6.7).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all_fields = "camelCase")]
#[ts(export)]
pub enum Command {
    /// Start a turn (EF-02, EF-16).
    #[serde(rename = "turn.submit")]
    TurnSubmit {
        /// The request.
        input: UserInput,
    },
    /// Stop a running turn (EF-05).
    #[serde(rename = "turn.interrupt")]
    TurnInterrupt {
        /// The turn to stop.
        turn_id: TurnId,
    },
    /// Answer a confirmation card (EF-07).
    #[serde(rename = "permission.decide")]
    PermissionDecide {
        /// The call waiting for confirmation.
        call_id: ToolCallId,
        /// The answer.
        decision: UserDecision,
    },
    /// Switch the model profile without restart (EF-12).
    #[serde(rename = "profile.select")]
    ProfileSelect {
        /// The profile to use.
        profile: ModelProfileId,
    },
    /// List the built-in plugins with their surfaces, rights and state (EF-11).
    #[serde(rename = "plugin.list")]
    PluginList,
    /// Enable a plugin without restart (EF-10).
    #[serde(rename = "plugin.enable")]
    PluginEnable {
        /// The plugin.
        plugin_id: PluginId,
    },
    /// Disable a plugin without restart (EF-10).
    #[serde(rename = "plugin.disable")]
    PluginDisable {
        /// The plugin.
        plugin_id: PluginId,
    },
    /// Stop listening and keep the conversation (EF-26).
    #[serde(rename = "listen.pause")]
    ListenPause,
    /// Stop listening and close the conversation (EF-27).
    #[serde(rename = "listen.stop")]
    ListenStop,
    /// List the memory items (EF-29).
    #[serde(rename = "memory.list")]
    MemoryList,
    /// Erase one memory item.
    #[serde(rename = "memory.forget")]
    MemoryForget {
        /// The item.
        id: MemoryId,
    },
    /// Erase the whole memory.
    #[serde(rename = "memory.clear")]
    MemoryClear,
}

/// The core's answer to a command.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "status",
    rename_all = "snake_case",
    rename_all_fields = "camelCase"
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
    /// Answer to `plugin.list`.
    Plugins {
        /// The built-in plugins.
        plugins: Vec<PluginInfo>,
    },
    /// Answer to `memory.list`.
    Memory {
        /// The memory items, newest first.
        items: Vec<MemoryItem>,
    },
    /// Refused.
    Rejected {
        /// Why.
        error: CommandError,
    },
}

/// Why a command was refused.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, thiserror::Error)]
#[serde(
    tag = "code",
    rename_all = "snake_case",
    rename_all_fields = "camelCase"
)]
#[ts(export)]
pub enum CommandError {
    /// No such turn, or it already ended.
    #[error("unknown turn {turn_id}")]
    UnknownTurn {
        /// The turn.
        turn_id: TurnId,
    },
    /// No call waits for confirmation with this identifier.
    #[error("no pending confirmation for call {call_id}")]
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
    /// A turn is already running.
    #[error("a turn is already running")]
    Busy,
    /// The client speaks another protocol version.
    #[error("protocol version {got}, expected {expected}")]
    VersionMismatch {
        /// Version of the core.
        expected: u32,
        /// Version of the client.
        got: u32,
    },
}

/// First message on a named pipe connection, in both directions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct Hello {
    /// [`PROTOCOL_VERSION`] of the sender.
    pub protocol_version: u32,
}

impl Default for Hello {
    fn default() -> Self {
        Self {
            protocol_version: PROTOCOL_VERSION,
        }
    }
}

/// Checks a peer's [`Hello`] against this build.
pub fn check_version(peer: Hello) -> Result<(), CommandError> {
    if peer.protocol_version == PROTOCOL_VERSION {
        Ok(())
    } else {
        Err(CommandError::VersionMismatch {
            expected: PROTOCOL_VERSION,
            got: peer.protocol_version,
        })
    }
}
