//! Jarvis agent engine.
//!
//! Hosts the [`Orchestrator`], which conducts the turns and publishes them on
//! the [`EventBus`] (JAR-47), the agent loop, [`AgentLoop`] (JAR-46), the
//! sentence splitter for the voice (JAR-45) and the direct commands of an
//! utterance, [`DirectCommand`] (JAR-113). Will host the model profiles
//! (JAR-43), the tool registry (JAR-7), the permission gate (JAR-8),
//! sessions and memory.
//!
//! # Example
//!
//! ```
//! use jarvis_core::SentenceSplitter;
//!
//! let mut splitter = SentenceSplitter::new();
//! assert_eq!(splitter.feed("Bonjour ! Comment"), ["Bonjour !"]);
//! assert_eq!(splitter.flush().as_deref(), Some("Comment"));
//! ```

mod agent;
mod clock;
mod direct_command;
mod events;
mod orchestrator;
mod permissions;
mod profiles;
mod sentence;
mod ui_show;

pub use agent::{
    AgentLoop, ENGINE_EVENTS_KEPT, NoPlugins, PlanGate, RegisteredTool, Reviewed, ToolExecutor,
    Verdict,
};
pub use direct_command::DirectCommand;
pub use events::{Delivery, EVENTS_KEPT, EventBus};
pub use jarvis_protocol::PROTOCOL_VERSION;
pub use orchestrator::{Clock, Orchestrator, OrchestratorConfig, Profiles};
pub use permissions::{PathResolver, PermissionGate};
pub use profiles::{ProfileError, ProfileManager};
pub use sentence::SentenceSplitter;
