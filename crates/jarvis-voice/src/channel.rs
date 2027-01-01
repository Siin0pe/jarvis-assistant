//! Channels a stepped clock can see (ADR-0250).
//!
//! A worker blocked on a channel does not sleep on the clock. These wrappers
//! of [`std::sync::mpsc`] tell the clock who is blocked and how many
//! messages wait, so that a step knows whether that worker can move. On a
//! clock that watches no channel, they are the plain channels.

use std::fmt;
use std::sync::Arc;
use std::sync::mpsc::{self, SendError, TrySendError};

use crate::clock::{Clock, QueueEvent, QueueId};

/// A channel's registration, shared by its ends.
#[derive(Debug, Clone)]
struct Watch {
    clock: Arc<dyn Clock>,
    id: Option<QueueId>,
}

impl Watch {
    fn new(clock: &Arc<dyn Clock>, capacity: usize) -> Self {
        Self {
            clock: Arc::clone(clock),
            id: clock.register_queue(capacity),
        }
    }

    fn tell(&self, event: QueueEvent) {
        if let Some(id) = self.id {
            self.clock.queue_event(id, event);
        }
    }
}

/// The sending end of an unbounded channel.
pub(crate) struct Sender<T> {
    inner: mpsc::Sender<T>,
    watch: Watch,
}

impl<T> Sender<T> {
    pub(crate) fn send(&self, message: T) -> Result<(), SendError<T>> {
        self.watch.tell(QueueEvent::Offered);
        self.inner.send(message).inspect_err(|_| {
            self.watch.tell(QueueEvent::Withdrawn);
        })
    }
}

impl<T> fmt::Debug for Sender<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Sender").finish_non_exhaustive()
    }
}

/// The sending end of a bounded channel.
pub(crate) struct SyncSender<T> {
    inner: mpsc::SyncSender<T>,
    watch: Watch,
}

impl<T> SyncSender<T> {
    pub(crate) fn send(&self, message: T) -> Result<(), SendError<T>> {
        self.watch.tell(QueueEvent::Offered);
        self.watch.tell(QueueEvent::BlockedSend);
        let sent = self.inner.send(message);
        self.watch.tell(QueueEvent::Resumed);
        sent.inspect_err(|_| self.watch.tell(QueueEvent::Withdrawn))
    }

    pub(crate) fn try_send(&self, message: T) -> Result<(), TrySendError<T>> {
        self.watch.tell(QueueEvent::Offered);
        self.inner.try_send(message).inspect_err(|_| {
            self.watch.tell(QueueEvent::Withdrawn);
        })
    }
}

impl<T> Clone for SyncSender<T> {
    fn clone(&self) -> Self {
        Self {
            inner: self.inner.clone(),
            watch: self.watch.clone(),
        }
    }
}

impl<T> fmt::Debug for SyncSender<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SyncSender").finish_non_exhaustive()
    }
}

/// The receiving end of either channel.
pub(crate) struct Receiver<T> {
    inner: mpsc::Receiver<T>,
    watch: Watch,
}

impl<T> Receiver<T> {
    /// The messages, until every sender is gone.
    pub(crate) fn iter(&self) -> impl Iterator<Item = T> + '_ {
        std::iter::from_fn(move || {
            self.watch.tell(QueueEvent::BlockedReceive);
            let message = self.inner.recv().ok();
            self.watch.tell(QueueEvent::Resumed);
            if message.is_some() {
                self.watch.tell(QueueEvent::Taken);
            }
            message
        })
    }
}

/// [`std::sync::mpsc::channel`], seen by `clock`.
pub(crate) fn channel<T>(clock: &Arc<dyn Clock>) -> (Sender<T>, Receiver<T>) {
    let (sender, receiver) = mpsc::channel();
    let watch = Watch::new(clock, usize::MAX);
    (
        Sender {
            inner: sender,
            watch: watch.clone(),
        },
        Receiver {
            inner: receiver,
            watch,
        },
    )
}

/// [`std::sync::mpsc::sync_channel`], seen by `clock`.
pub(crate) fn sync_channel<T>(
    clock: &Arc<dyn Clock>,
    capacity: usize,
) -> (SyncSender<T>, Receiver<T>) {
    let (sender, receiver) = mpsc::sync_channel(capacity);
    let watch = Watch::new(clock, capacity);
    (
        SyncSender {
            inner: sender,
            watch: watch.clone(),
        },
        Receiver {
            inner: receiver,
            watch,
        },
    )
}
