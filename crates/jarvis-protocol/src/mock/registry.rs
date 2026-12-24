//! The mock registry of MCP servers: lists what it is given and records
//! what it is asked.

use async_trait::async_trait;
use parking_lot::Mutex;

use crate::connection::{RegistryEntry, RegistryError, ServerRegistry};

/// A registry that answers every search with the same list, or none when it
/// is down.
#[derive(Debug, Default)]
pub struct MockServerRegistry {
    entries: Vec<RegistryEntry>,
    down: bool,
    asked: Mutex<Vec<String>>,
}

impl MockServerRegistry {
    /// A registry that lists `entries` for every search.
    #[must_use]
    pub fn listing(entries: Vec<RegistryEntry>) -> Self {
        Self {
            entries,
            ..Self::default()
        }
    }

    /// A registry that cannot be read.
    #[must_use]
    pub fn down() -> Self {
        Self {
            down: true,
            ..Self::default()
        }
    }

    /// What it was asked, in order.
    #[must_use]
    pub fn asked(&self) -> Vec<String> {
        self.asked.lock().clone()
    }
}

#[async_trait]
impl ServerRegistry for MockServerRegistry {
    async fn search(&self, name: &str) -> Result<Vec<RegistryEntry>, RegistryError> {
        self.asked.lock().push(name.to_owned());
        if self.down {
            return Err(RegistryError {
                detail: "the mock is down".to_owned(),
            });
        }
        Ok(self.entries.clone())
    }
}
