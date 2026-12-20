//! How a turn stops before its answer, and the two waits every step makes
//! unless the turn is cancelled: a leaf the loop and its parts share.

use jarvis_protocol::EngineEvent;
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

/// Why a turn stopped before its answer.
pub(super) enum Stop {
    /// Cancelled: barge-in, « stop », a new request.
    Interrupted,
    /// Something failed; the message goes to `turn.ended`.
    Failed(String),
    /// The request does not fit the model's context, even bounded: the
    /// user is told in the turn's language, and the reason goes to
    /// `turn.ended`.
    ContextFull(String),
}

/// Sends an event to the turn's stream, waiting while it is full
/// (backpressure), unless the turn is cancelled first.
///
/// # Errors
///
/// [`Stop::Interrupted`] when the turn is cancelled, or the stream was
/// dropped: nobody reads the turn any more, so it stops as on a cancel,
/// without asking the model or running a tool for nobody.
pub(super) async fn emit(
    events: &mpsc::Sender<EngineEvent>,
    cancel: &CancellationToken,
    event: EngineEvent,
) -> Result<(), Stop> {
    // `Sender::send` is cancel safe: a lost race sends nothing.
    race(cancel, events.send(event))
        .await?
        .map_err(|_dropped| Stop::Interrupted)
}

/// Waits for `future` unless the turn is cancelled first.
pub(super) async fn race<T>(
    cancel: &CancellationToken,
    future: impl Future<Output = T>,
) -> Result<T, Stop> {
    tokio::select! {
        biased;
        () = cancel.cancelled() => Err(Stop::Interrupted),
        value = future => Ok(value),
    }
}
