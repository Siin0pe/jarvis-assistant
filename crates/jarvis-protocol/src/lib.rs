//! Contracts shared between the core, voice, shell and CLI.
//!
//! Only types and traits live here, no logic. Every type that crosses the
//! HUD boundary derives [`ts_rs::TS`]: `cargo test` regenerates the TypeScript
//! bindings in the HUD (ADR-0006).
//!
//! Serialization conventions:
//! - message enums are tagged with `type`, using the names of the spec
//!   (`turn.started`, `voice.final`…);
//! - other enums are `snake_case` strings, fields are `camelCase`;
//! - identifiers are strings, numbers stay below 2^53.

pub mod command;
pub mod event;
pub mod ids;
pub mod memory;
pub mod model;
pub mod permission;
pub mod plugin;
pub mod tool;
pub mod traits;
pub mod turn;
pub mod voice;

#[cfg(any(test, feature = "mock"))]
pub mod mock;

pub use command::{Command, CommandError, CommandOutcome, Hello, check_version};
pub use event::{Event, EventEnvelope};
pub use ids::{MemoryId, ModelProfileId, PluginId, SessionId, ToolCallId, TurnId};
pub use memory::{MemoryItem, MemoryKind};
pub use model::{ModelHealth, ModelProfile, ProfileKind};
pub use permission::{Decision, PermissionReason, PermissionRequest, PermissionRule, UserDecision};
pub use plugin::{ManifestError, PLUGIN_API, PluginInfo, PluginManifest, PluginState};
pub use tool::{ToolCall, ToolResult, ToolSpec};
pub use traits::{
    Engine, EngineError, EngineEvent, McpServerSpec, ModelError, ModelServer, VoiceError, VoiceLink,
};
pub use turn::{LatencyStats, Session, Turn, TurnStatus, UserInput};
pub use voice::{ListenState, VoiceEvent, VoiceMode};

/// Version of the protocol exchanged between components.
///
/// Bump it on any breaking change to a serialized type.
pub const PROTOCOL_VERSION: u32 = 1;
