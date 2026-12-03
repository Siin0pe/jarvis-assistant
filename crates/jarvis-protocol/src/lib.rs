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

pub use command::{
    Command, CommandError, CommandOutcome, CoreStatus, HISTORY_PAGE_MAX, Hello, PipeFrame,
    check_version,
};
pub use event::{EVENT_TYPES, Event, EventEnvelope};
pub use ids::{MemoryId, ModelProfileId, PlanId, PluginId, SessionId, ToolCallId, TurnId};
pub use memory::{MemoryItem, MemoryKind};
pub use model::{ModelHealth, ModelProfile, ProfileKind};
pub use permission::{
    Decision, PermissionReason, PermissionRequest, PermissionRule, PermissionSettings, PlannedCall,
    ToolPlan, UserDecision, ValidationMode,
};
pub use plugin::{
    EventScope, ManifestError, PLUGIN_API, PluginInfo, PluginManifest, PluginState, RadialAction,
    RadialEntry, SettingDecl, SettingKind, SettingValue, THEME_TOKENS, ToolPolicy, WIDGET_COMMANDS,
    event_scope,
};
pub use tool::{ToolCall, ToolContent, ToolResult, ToolSpec};
pub use traits::{
    Engine, EngineError, EngineEvent, McpServerSpec, ModelError, ModelServer, PluginEngineSpec,
    TokenUsage, TurnContext, VoiceError, VoiceLink,
};
pub use turn::{LatencyStats, Session, SessionSummary, Turn, TurnStatus, UserInput};
pub use voice::{ListenState, VoiceEvent, VoiceMode};

/// Version of the protocol exchanged between components.
///
/// Bump it on any breaking change to a serialized type.
pub const PROTOCOL_VERSION: u32 = 1;
