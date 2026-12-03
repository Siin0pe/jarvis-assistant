//! Commands sent to the core by the HUD (Tauri IPC) and the CLI (named pipe).
//!
//! Named pipe framing: one JSON value per line. Each side first sends a
//! [`Hello`]; the core refuses a client whose version differs.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::PROTOCOL_VERSION;
use crate::ids::{ModelProfileId, PluginId, ToolCallId, TurnId};
use crate::permission::UserDecision;
use crate::turn::UserInput;

/// Commands accepted by the core.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all_fields = "camelCase")]
#[ts(export)]
pub enum Command {
    /// Start a turn.
    #[serde(rename = "turn.submit")]
    TurnSubmit {
        /// The request.
        input: UserInput,
    },
    /// Stop a running turn.
    #[serde(rename = "turn.interrupt")]
    TurnInterrupt {
        /// The turn to stop.
        turn_id: TurnId,
    },
    /// Answer a confirmation card.
    #[serde(rename = "permission.decide")]
    PermissionDecide {
        /// The call waiting for confirmation.
        call_id: ToolCallId,
        /// The answer.
        decision: UserDecision,
    },
    /// Switch the model profile.
    #[serde(rename = "profile.select")]
    ProfileSelect {
        /// The profile to use.
        profile_id: ModelProfileId,
    },
    /// Enable a plugin.
    #[serde(rename = "plugin.enable")]
    PluginEnable {
        /// The plugin.
        plugin_id: PluginId,
    },
    /// Disable a plugin.
    #[serde(rename = "plugin.disable")]
    PluginDisable {
        /// The plugin.
        plugin_id: PluginId,
    },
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
    /// Accepted. Progress follows as events.
    Accepted {
        /// The turn created by `turn.submit`.
        turn_id: Option<TurnId>,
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
    #[error("unknown model profile {profile_id}")]
    UnknownProfile {
        /// The profile.
        profile_id: ModelProfileId,
    },
    /// No such plugin.
    #[error("unknown plugin {plugin_id}")]
    UnknownPlugin {
        /// The plugin.
        plugin_id: PluginId,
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
