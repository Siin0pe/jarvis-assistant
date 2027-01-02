//! Mock implementations of the traits, behind the `mock` feature.
//!
//! They let the voice, HUD and plugin projects work before the real core.
//! One module per role: `engine`, `voice`, `server`, `chat` and `embedder` for the
//! trait mocks, `stores` and `memory` for the stores, `registry` for the MCP registry, `history`, `models`, `feed`,
//! `outcomes` and `scenarios` for the HUD's demo data.

mod chat;
mod embedder;
mod engine;
pub mod feed;
pub mod history;
mod judge;
mod known;
mod memory;
pub mod models;
pub mod outcomes;
mod refusal;
mod registry;
pub mod scenarios;
mod server;
mod stores;
mod voice;

#[cfg(test)]
mod fixtures;

pub use chat::{MockAnswer, MockChatModel};
pub use embedder::MockTextEmbedder;
pub use engine::{MOCK_NOTICES_KEPT, MockEngine};
pub use judge::MockSpeechJudge;
pub use known::known_services;
pub use memory::MockMemoryStore;
pub use models::MockModelStore;
pub use registry::MockServerRegistry;
pub use server::MockModelServer;
pub use stores::{MockProfileStore, MockSessionStore, MockSettingsStore};
pub use voice::MockVoiceLink;

#[cfg(test)]
mod tests {
    /// Writes the languages of `Lang::ALL` as a JSON fixture for the HUD,
    /// its single declaration, next to the TypeScript bindings.
    #[test]
    fn export_languages() {
        super::fixtures::write("fixtures", &[("languages", crate::Lang::ALL)]);
    }
}
