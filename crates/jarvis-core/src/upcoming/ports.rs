//! Port that reads a connected server's nearest upcoming item (for example
//! Google Agenda, ADR-0151). Implemented by
//! [`ToolRegistry`](crate::ToolRegistry); a leaf module so `upcoming` never
//! imports `plugins`.

use std::fmt::Debug;

use async_trait::async_trait;
use jarvis_protocol::{NextEventRequest, PluginId, Timestamp, ToolCall, UpcomingItem};
use tokio_util::sync::CancellationToken;

/// Reads the nearest upcoming item from connected servers that offer one.
#[async_trait]
pub trait UpcomingReader: Send + Sync + Debug {
    /// Every attached owner that can report an upcoming item, with the tool
    /// call it would run.
    fn upcoming_requests(&self) -> Vec<(PluginId, NextEventRequest)>;

    /// The tool call `owner` would run, when it is attached and offers one.
    fn upcoming_request(&self, owner: &PluginId) -> Option<NextEventRequest>;

    /// Reads the nearest upcoming item still to start after `now`, using the
    /// gate-approved `call`. Cancel safe.
    async fn next_event(
        &self,
        call: &ToolCall,
        now: Timestamp,
        cancel: CancellationToken,
    ) -> Option<UpcomingItem>;
}
