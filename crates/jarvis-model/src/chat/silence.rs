//! The limit on how long llama-server may stay silent during a request.

use std::time::Duration;

use jarvis_protocol::{ChatError, ModelEndpoint, ModelServer};

/// How long llama-server may give nothing, before its headers or between two
/// payloads of its answer, until it is taken as frozen: about four times the
/// longest batch of a prompt read without a graphics card
/// (`docs/rules/numbers.md`). Its SSE pings do not count, since they go on
/// while its inference is stuck; the progress it gives of a long prompt does
/// (`return_progress`). Never a limit on a whole answer.
pub(super) const SILENCE_LIMIT: Duration = Duration::from_mins(2);

/// The error of a server that gave nothing for [`SILENCE_LIMIT`].
pub(super) fn silent() -> ChatError {
    ChatError::Connection(format!(
        "the model server gave nothing for {} s",
        SILENCE_LIMIT.as_secs()
    ))
}

/// Has `server` restart the launch at `endpoint` when `error` is its silence:
/// no other error says it is stuck.
pub(super) fn report_silence(
    server: &dyn ModelServer,
    endpoint: &ModelEndpoint,
    error: &ChatError,
) {
    if *error == silent() {
        server.restart_silent(endpoint);
    }
}
