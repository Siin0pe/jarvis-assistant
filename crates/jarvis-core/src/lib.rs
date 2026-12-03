//! Jarvis agent engine.
//!
//! Hosts the sentence splitter for the voice (JAR-45). Will host the model
//! profiles (JAR-43), the agent loop and the orchestrator (JAR-46, JAR-47),
//! the tool registry (JAR-7), permissions, sessions and memory.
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

mod sentence;

pub use jarvis_protocol::PROTOCOL_VERSION;
pub use sentence::SentenceSplitter;
