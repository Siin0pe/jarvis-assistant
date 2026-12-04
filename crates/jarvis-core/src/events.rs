//! [`EventBus`]: the core publishes typed events, the HUD, the CLI and the
//! plugins subscribe (spec §5, principle 6; §6.7).

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Instant;

use jarvis_protocol::{Event, EventEnvelope, TurnId};
use tokio::sync::mpsc;

/// Publishes the core's events to every subscriber, in one order.
///
/// Each event goes in an [`EventEnvelope`]: an increasing `seq` (a gap
/// means a lost event), a monotonic `tsMs` since the bus started, and the
/// turn it belongs to (ENF-10). Every subscriber gets every event, in `seq`
/// order: delivery never drops one. A subscriber that went away is
/// forgotten at the next event.
///
/// # Example
///
/// ```
/// use jarvis_core::EventBus;
/// use jarvis_protocol::Event;
///
/// let bus = EventBus::new();
/// let mut hud = bus.subscribe();
/// bus.publish(None, Event::VoiceOutput { enabled: false });
/// let envelope = hud.try_recv().unwrap();
/// assert_eq!(envelope.seq, 1);
/// assert_eq!(envelope.event, Event::VoiceOutput { enabled: false });
/// ```
#[derive(Debug, Clone)]
pub struct EventBus {
    inner: Arc<Inner>,
}

#[derive(Debug)]
struct Inner {
    started: Instant,
    /// The last number and the subscribers, under one lock: an event is
    /// numbered and sent in one step, so `seq` order is delivery order.
    state: Mutex<State>,
}

#[derive(Debug, Default)]
struct State {
    seq: u64,
    subscribers: Vec<mpsc::UnboundedSender<EventEnvelope>>,
}

impl Default for EventBus {
    fn default() -> Self {
        Self::new()
    }
}

impl EventBus {
    /// A bus with no subscriber; its clock starts now.
    #[must_use]
    pub fn new() -> Self {
        Self {
            inner: Arc::new(Inner {
                started: Instant::now(),
                state: Mutex::default(),
            }),
        }
    }

    /// A new subscriber: it gets every event published from now on.
    #[must_use]
    pub fn subscribe(&self) -> mpsc::UnboundedReceiver<EventEnvelope> {
        let (sender, receiver) = mpsc::unbounded_channel();
        self.lock().subscribers.push(sender);
        receiver
    }

    /// Publishes `event`, with the turn it belongs to.
    pub fn publish(&self, turn_id: Option<TurnId>, event: Event) {
        // Sending to an unbounded channel never waits: the lock is short.
        let mut state = self.lock();
        state.seq += 1;
        let envelope = EventEnvelope {
            seq: state.seq,
            // Saturates after 584 million years of uptime.
            ts_ms: u64::try_from(self.inner.started.elapsed().as_millis()).unwrap_or(u64::MAX),
            turn_id,
            event,
        };
        state
            .subscribers
            .retain(|subscriber| subscriber.send(envelope.clone()).is_ok());
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        // A panic while publishing leaves the state whole: a number and a
        // list. The bus keeps working.
        self.inner
            .state
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_events_and_gives_each_to_every_subscriber() {
        let bus = EventBus::new();
        let mut hud = bus.subscribe();
        let mut cli = bus.subscribe();
        bus.publish(None, Event::VoiceOutput { enabled: true });
        bus.publish(
            Some(TurnId::new("t1")),
            Event::TurnDelta {
                text: "Bonjour".into(),
            },
        );

        for receiver in [&mut hud, &mut cli] {
            let first = receiver.try_recv().unwrap();
            let second = receiver.try_recv().unwrap();
            assert_eq!((first.seq, second.seq), (1, 2));
            assert!(second.ts_ms >= first.ts_ms);
            assert_eq!(second.turn_id, Some(TurnId::new("t1")));
        }
    }

    #[test]
    fn a_late_subscriber_gets_only_later_events() {
        let bus = EventBus::new();
        bus.publish(None, Event::VoiceOutput { enabled: true });
        let mut late = bus.subscribe();
        bus.publish(None, Event::VoiceOutput { enabled: false });
        assert_eq!(late.try_recv().unwrap().seq, 2);
        assert!(late.try_recv().is_err());
    }

    #[test]
    fn forgets_a_subscriber_that_went_away() {
        let bus = EventBus::new();
        let gone = bus.subscribe();
        drop(gone);
        bus.publish(None, Event::VoiceOutput { enabled: true });
        assert_eq!(bus.lock().subscribers.len(), 0);
    }
}
