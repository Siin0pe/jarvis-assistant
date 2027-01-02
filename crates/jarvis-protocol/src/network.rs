//! Whether the computer reaches the internet, for the HUD's telemetry
//! (`telemetry.tick`): what the core asks of the system, through
//! [`NetworkProbe`].

use async_trait::async_trait;

/// Reads the system's own view of the network, once a second while the HUD is
/// visible. No request is sent to find out. Implemented by an adapter the
/// shell wires.
#[async_trait]
pub trait NetworkProbe: Send + Sync {
    /// Whether the system says the internet is reached; `None` when it does
    /// not say. Runs off the async threads when the system's call blocks.
    async fn online(&self) -> Option<bool>;
}
