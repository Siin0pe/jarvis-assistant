//! The limit on how long llama-server may stay silent during a request.

use std::time::Duration;

use jarvis_protocol::ChatError;

/// How long llama-server may give nothing, before its headers or between two
/// payloads of its answer, until it is taken as frozen: the default timeout of
/// OpenAI's own client (`DEFAULT_TIMEOUT` in openai-python). Its SSE pings do
/// not count, since they go on while its inference is stuck; the progress it
/// gives of a long prompt does (`return_progress`). Never a limit on a whole
/// answer.
pub(super) const SILENCE_LIMIT: Duration = Duration::from_mins(10);

/// The error of a server that gave nothing for [`SILENCE_LIMIT`].
pub(super) fn silent() -> ChatError {
    ChatError::Connection(format!(
        "the model server gave nothing for {} s",
        SILENCE_LIMIT.as_secs()
    ))
}
