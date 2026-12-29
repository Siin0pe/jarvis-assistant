//! Jarvis local storage (spec §6.6, ADR-0012): the data folder, the TOML
//! configuration files, the SQLite database of sessions, turns and memory,
//! the secrets kept in the system credential store, the logs, and the
//! build's plugins (manifests and skills) read from disk.
//!
//! Everything is local, under `Jarvis` in the system's local data folder by default
//! ([`DataDir`]). The core (`SessionManager`, `Memory`) builds on these
//! types through the protocol's ports ([`HistoryStore`] is its
//! `SessionStore`, [`MemoryBank`] its `MemoryStore`); it holds no SQL
//! itself.
//!
//! # Example
//!
//! ```
//! use jarvis_protocol::{MemoryId, MemoryItem, MemoryKind, Timestamp};
//! use jarvis_storage::Database;
//!
//! let mut db = Database::open_in_memory()?;
//! db.remember(&[MemoryItem {
//!     id: MemoryId::new("m1"),
//!     kind: MemoryKind::Preference,
//!     content: "prefers short answers".into(),
//!     task: None,
//!     source_session: None,
//!     created_at_ms: Timestamp::new(0),
//! }])?;
//! assert_eq!(db.recall("short", 4)?.len(), 1);
//! # Ok::<(), jarvis_storage::StorageError>(())
//! ```

#![forbid(unsafe_code)]
mod atomic;
pub mod config;
pub mod config_store;
mod confined;
pub mod database;
pub mod error;
pub mod history_store;
pub mod logs;
pub mod memory_store;
pub mod paths;
pub mod permissions;
pub mod plugins;
pub mod secrets;
pub mod skills;
mod toml_file;
pub mod update_notes;

pub use atomic::write_atomic;
pub use config::Config;
pub use config_store::ConfigStore;
pub use database::Database;
pub use error::{Result, StorageError, TomlErrorKind, TomlPlace};
pub use history_store::HistoryStore;
pub use jarvis_protocol::{ModelsFolder, ModelsPath, PreviousModelsFolder};
pub use logs::{LOG_FILES_KEPT, LogFiles, LogGuard};
pub use memory_store::MemoryBank;
pub use paths::{DATA_DIR_ENV, DataDir, MODELS_FOLDER_FILE};
pub use permissions::{ConfigPermissions, StoredPermissions, ValueRules, load_permissions};
pub use plugins::{PluginFolder, Plugins, RefusedFolder};
pub use secrets::{SERVICE, Secrets};
pub use update_notes::{UPDATE_NOTES_FILE, UpdateNotesFile};
