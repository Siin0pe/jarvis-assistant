//! Jarvis model server (spec §6.3, ADR-0242): starts the local
//! `llama-server`, waits until it answers, watches it and restarts it after a
//! crash.
//!
//! [`LlamaServerManager`] implements the [`ModelServer`](jarvis_protocol::ModelServer)
//! trait the core depends on. It serves one [`ModelProfile`](jarvis_protocol::ModelProfile)
//! at a time, on 127.0.0.1 only, with a new random API key at every launch.
//! [`LlamaClient`] sends it chat requests and streams the answer;
//! [`LocalModel`] puts both behind the [`ChatModel`](jarvis_protocol::ChatModel)
//! trait the agent loop depends on. [`SystemGpu`] reads the graphics card it
//! computes on.
//!
//! # Example
//!
//! ```
//! use jarvis_model::{LlamaServerConfig, LlamaServerManager};
//! use jarvis_protocol::{ModelHealth, ModelServer};
//!
//! let manager = LlamaServerManager::new(LlamaServerConfig::new(
//!     "llama-server.exe",
//!     "models",
//! ))?;
//! assert_eq!(*manager.health_updates().borrow(), ModelHealth::Stopped);
//! # Ok::<(), jarvis_protocol::ModelError>(())
//! ```

#![forbid(unsafe_code)]
mod chat;
mod devices;
mod embedder;
mod gpu;
mod health;
mod launch;
mod manager;
mod process;
mod server_log;

pub use chat::{AdvisedSampling, ChatStream, LlamaClient, LocalModel};
pub use devices::{Device, DeviceId, DeviceListing, DeviceMemory, Placement};
pub use embedder::LocalEmbedder;
pub use gpu::SystemGpu;
pub use launch::{API_KEY_ENV, LaunchSpec, ProfileError, ServerRole};
pub use manager::{LlamaServerConfig, LlamaServerManager, RunningServer, Timings};
pub use process::{Launcher, ProcessExit, ServerProcess, SystemLauncher};
