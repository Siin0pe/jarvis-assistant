//! Turns a [`ModelProfile`](jarvis_protocol::ModelProfile) into a checked
//! `llama-server` command line, one module per rule: the base URL's port, the
//! model files' names, the key, and the spec that joins them.

mod base_url;
mod error;
mod key;
mod paths;
mod spec;

/// Environment variable through which llama-server reads its API key.
///
/// The key goes through the environment, not the command line, which other
/// processes of the machine can read.
pub const API_KEY_ENV: &str = "LLAMA_API_KEY";

pub use error::ProfileError;
pub(crate) use key::new_api_key;
pub use spec::{LaunchSpec, ServerRole};
