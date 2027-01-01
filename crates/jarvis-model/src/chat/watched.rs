//! An answer of the server at an endpoint, watched for its silence.

use std::sync::Arc;

use async_trait::async_trait;
use jarvis_protocol::{AnswerStream, ChatError, ChatEvent, ModelEndpoint, ModelServer};

use super::silence::report_silence;
use super::stream::ChatStream;

/// A [`ChatStream`] that has its server restarted when it goes silent.
pub(super) struct WatchedStream {
    stream: ChatStream,
    server: Arc<dyn ModelServer>,
    endpoint: ModelEndpoint,
}

impl WatchedStream {
    /// `stream`, answered by the launch of `server` at `endpoint`.
    pub(super) fn new(
        stream: ChatStream,
        server: Arc<dyn ModelServer>,
        endpoint: ModelEndpoint,
    ) -> Self {
        Self {
            stream,
            server,
            endpoint,
        }
    }
}

#[async_trait]
impl AnswerStream for WatchedStream {
    async fn next(&mut self) -> Result<Option<ChatEvent>, ChatError> {
        self.stream
            .next()
            .await
            .inspect_err(|error| report_silence(&*self.server, &self.endpoint, error))
    }
}
