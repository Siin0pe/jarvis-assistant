//! Port that reads a connected server's line under the clock (ADR-0237).
//! Implemented by [`ToolRegistry`](crate::ToolRegistry); a leaf module so
//! `home` never imports `plugins`.

use std::fmt::Debug;

use async_trait::async_trait;
use jarvis_protocol::{HomeLine, HomeLineRequest, PluginId, Timestamp, ToolCall};
use tokio_util::sync::CancellationToken;

/// Reads a connected source's line under the clock without the model.
#[async_trait]
pub trait HomeReader: Send + Sync + Debug {
    /// Every attached owner that declares a line, with its call.
    fn home_requests(&self) -> Vec<(PluginId, HomeLineRequest)>;

    /// The tool call `owner` would run, when it is attached and declares one.
    fn home_request(&self, owner: &PluginId) -> Option<HomeLineRequest>;

    /// Reads the line still to show after `now`, using the gate-approved
    /// `call`. Cancel safe.
    async fn home_line(
        &self,
        call: &ToolCall,
        now: Timestamp,
        cancel: CancellationToken,
    ) -> Option<HomeLine>;
}
