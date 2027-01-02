//! Whether the computer reaches the internet, as the system says it
//! ([`NetworkProbe`](jarvis_protocol::NetworkProbe)), read through
//! `jarvis-desktop` on the blocking pool.

use async_trait::async_trait;
use jarvis_protocol::NetworkProbe;

/// The system's own view of the network.
#[derive(Debug)]
pub(crate) struct SystemNetwork;

#[async_trait]
impl NetworkProbe for SystemNetwork {
    async fn online(&self) -> Option<bool> {
        match tokio::task::spawn_blocking(jarvis_desktop::online).await {
            Ok(online) => online,
            Err(err) => {
                tracing::warn!(error = %err, "the network's state was not read");
                None
            }
        }
    }
}
