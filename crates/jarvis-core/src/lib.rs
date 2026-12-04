//! Jarvis agent engine.
//!
//! Hosts the agent loop, [`AgentLoop`] (JAR-46), and the sentence splitter
//! for the voice (JAR-45). Will host the orchestrator (JAR-47), the model
//! profiles (JAR-43), the tool registry (JAR-7), the permission gate
//! (JAR-8), sessions and memory.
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
mod sentence;

pub use agent::{AgentLoop, PlanGate, RegisteredTool, Reviewed, ToolExecutor, Verdict};
pub use jarvis_protocol::PROTOCOL_VERSION;
pub use sentence::SentenceSplitter;
