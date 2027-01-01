//! How a channel is named and told to a clock that watches it (ADR-0250).

/// A channel registered with a clock that steps its workers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct QueueId(pub(super) usize);

/// What happens to a registered channel, told by the thread it happens on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum QueueEvent {
    /// A message is about to be sent.
    Offered,
    /// The message offered was not sent.
    Withdrawn,
    /// A message was received.
    Taken,
    /// The thread enters a send that blocks while the channel is full.
    BlockedSend,
    /// The thread enters a receive that blocks while the channel is empty.
    BlockedReceive,
    /// The send or receive returned.
    Resumed,
}
