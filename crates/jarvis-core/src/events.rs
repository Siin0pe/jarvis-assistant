//! [`EventBus`]: the core publishes typed events, the HUD, the CLI and the
//! plugins subscribe (spec §5, principle 6; §6.7).

use std::sync::Arc;
use std::time::Instant;

use jarvis_protocol::{Event, EventEnvelope, Notice, NoticeId, NoticeLevel, Theme, TurnId};
use parking_lot::Mutex;
use tokio::sync::broadcast;
use uuid::Uuid;

use crate::clock;

mod current;
mod popups;

pub(crate) use current::Current;

/// Publishes the core's events to every subscriber, in one order.
///
/// Each event goes in an [`EventEnvelope`]: an increasing `seq` (a gap
/// means a lost event), a monotonic `tsMs` since the bus started, and the
/// turn it belongs to (ENF-10). Every subscriber gets every event, in `seq`
/// order.
///
/// The subscribers share one `tokio::sync::broadcast` buffer of
/// [`EVENTS_KEPT`] events, whatever their number: an event is stored once,
/// and a subscriber that stops reading cannot make Jarvis's memory grow.
/// One that falls that far behind gets `Lagged(n)`, the number of events it
/// missed, never a silent gap: it asks for the state again (`core.status`)
/// and goes on from the oldest event still kept.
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

/// Events kept for a subscriber that has not read them yet: 1,024, the
/// default of NATS's .NET client for a subscription's bounded channel
/// (decided by the user, 2026-12-05). At about 30 events a second while the
/// model answers, a subscriber falls that far behind only after more than
/// 30 s without reading.
pub const EVENTS_KEPT: usize = 1024;

// `broadcast` rounds its capacity up to a power of two: any other value
// would keep more events than this constant says.
const _: () = assert!(EVENTS_KEPT.is_power_of_two());

#[derive(Debug)]
struct Inner {
    started: Instant,
    sender: broadcast::Sender<EventEnvelope>,
    /// Locked while an event is numbered, applied and sent: `seq` order is
    /// delivery order, and a client that read event `n` reads the state at
    /// `n` or later.
    state: Mutex<Published>,
}

/// What the bus keeps of the events published.
#[derive(Debug, Default)]
struct Published {
    /// The last number given.
    seq: u64,
    /// The state the events carried.
    current: Current,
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
                sender: broadcast::Sender::new(EVENTS_KEPT),
                state: Mutex::new(Published::default()),
            }),
        }
    }

    /// A bus with no subscriber, on the theme `theme`, the one recorded
    /// (JAR-149): `status` reads it before any `theme.changed`.
    #[must_use]
    pub fn with_theme(theme: Theme) -> Self {
        let bus = Self::new();
        bus.inner.state.lock().current.theme = theme;
        bus
    }

    /// The theme in use.
    #[must_use]
    pub fn theme(&self) -> Theme {
        self.inner.state.lock().current.theme.clone()
    }

    /// A new subscriber: it gets every event published from now on.
    #[must_use]
    pub fn subscribe(&self) -> broadcast::Receiver<EventEnvelope> {
        self.inner.sender.subscribe()
    }

    /// The `seq` of the last event published, 0 before the first one. A
    /// client that reads the state after this call sees every event up to
    /// it: the HUD's feed takes it before a snapshot, so the events it
    /// still holds up to that number are already in the snapshot (JAR-137).
    #[must_use]
    pub fn last_seq(&self) -> u64 {
        self.inner.state.lock().seq
    }

    /// The bus's clock now, on the scale of an event's `tsMs`.
    #[must_use]
    pub fn now_ms(&self) -> u64 {
        clock::millis(self.inner.started.elapsed())
    }

    /// Publishes `event`, with the turn it belongs to.
    pub fn publish(&self, turn_id: Option<TurnId>, event: Event) {
        self.publish_locked(&mut self.inner.state.lock(), turn_id, event);
    }

    /// Numbers, applies and sends `event` under the lock `state` holds.
    /// `send` never waits: the lock is short.
    fn publish_locked(&self, state: &mut Published, turn_id: Option<TurnId>, event: Event) {
        state.seq += 1;
        state.current.apply(&event);
        let envelope = EventEnvelope {
            seq: state.seq,
            // Saturates after 584 million years of uptime.
            ts_ms: self.now_ms(),
            turn_id,
            event,
        };
        if self.inner.sender.send(envelope).is_err() {
            tracing::trace!("an event with no subscriber");
        }
    }

    /// The state the events published so far carry: the voice's health,
    /// the theme, the update, the open notices (`status`).
    pub(crate) fn current(&self) -> Current {
        self.inner.state.lock().current.clone()
    }

    /// Closes the notice `id` (`notice.dismiss`): `notice.closed` follows,
    /// so every client hides it. A notice already closed, or never shown,
    /// changes nothing: a click racing another client is not an error.
    pub fn dismiss(&self, id: NoticeId) {
        let mut state = self.inner.state.lock();
        if state.current.is_open(&id) {
            self.publish_locked(&mut state, None, Event::NoticeClosed { id });
        }
    }

    /// Whether the notice `id` is still open.
    pub(crate) fn is_open(&self, id: &NoticeId) -> bool {
        self.inner.state.lock().current.is_open(id)
    }

    /// Publishes a notice of Jarvis itself (no plugin, no button), shown or
    /// also said aloud.
    pub fn notify(&self, level: NoticeLevel, text: String, delivery: Delivery) {
        // The callers of `notify` never close their notice.
        let _id = self.notify_turn(None, level, text, delivery);
    }

    /// Publishes a notice of Jarvis, as [`notify`](Self::notify), with the
    /// turn it belongs to (ENF-10). Returns its id, to close it later
    /// (`notice.closed`).
    #[must_use]
    pub fn notify_turn(
        &self,
        turn_id: Option<TurnId>,
        level: NoticeLevel,
        text: String,
        delivery: Delivery,
    ) -> NoticeId {
        let id = NoticeId::new(Uuid::now_v7().to_string());
        let notice = Notice {
            id: id.clone(),
            plugin_id: None,
            level,
            text,
            spoken: delivery == Delivery::Spoken,
            actions: Vec::new(),
        };
        self.publish(turn_id, Event::Notice { notice });
        id
    }
}

/// How a notice of Jarvis reaches the user ([`EventBus::notify`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Delivery {
    /// Only shown in the HUD.
    Shown,
    /// Shown and said aloud.
    Spoken,
}

impl Delivery {
    /// Said aloud when the answers are (`voice.output`, EF-14), else shown.
    #[must_use]
    pub fn as_answers(voice_output: bool) -> Self {
        if voice_output {
            Self::Spoken
        } else {
            Self::Shown
        }
    }
}

#[cfg(test)]
mod tests {
    use tokio::sync::broadcast::error::TryRecvError;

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
    fn a_subscriber_that_stops_reading_learns_what_it_missed() {
        let bus = EventBus::new();
        let mut stuck = bus.subscribe();
        let mut reader = bus.subscribe();
        let published = EVENTS_KEPT as u64 + 10;
        for seq in 1..=published {
            bus.publish(None, Event::VoiceOutput { enabled: true });
            assert_eq!(reader.try_recv().unwrap().seq, seq);
        }
        // Told how many it missed, never a silent gap, then the oldest kept.
        assert_eq!(stuck.try_recv(), Err(TryRecvError::Lagged(10)));
        assert_eq!(stuck.try_recv().unwrap().seq, 11);
    }

    #[test]
    fn last_seq_names_the_last_event_published() {
        let bus = EventBus::new();
        assert_eq!(bus.last_seq(), 0);
        bus.publish(None, Event::VoiceOutput { enabled: true });
        bus.publish(None, Event::VoiceOutput { enabled: false });
        assert_eq!(bus.last_seq(), 2);
        let mut late = bus.subscribe();
        bus.publish(None, Event::VoiceOutput { enabled: true });
        assert_eq!(late.try_recv().unwrap().seq, bus.last_seq());
    }

    #[test]
    fn publishing_with_no_subscriber_is_fine() {
        let bus = EventBus::new();
        drop(bus.subscribe());
        bus.publish(None, Event::VoiceOutput { enabled: true });
        assert_eq!(bus.subscribe().try_recv(), Err(TryRecvError::Empty));
    }

    #[test]
    fn a_bus_starts_on_the_recorded_theme_and_follows_every_change() {
        let light = Theme {
            plugin_id: None,
            appearance: jarvis_protocol::Appearance::Light,
        };
        let bus = EventBus::with_theme(light.clone());
        assert_eq!(bus.theme(), light);
        assert_eq!(EventBus::new().theme(), Theme::default());

        let dark = Theme::default();
        bus.publish(
            None,
            Event::ThemeChanged {
                theme: dark.clone(),
            },
        );
        assert_eq!(bus.theme(), dark);
    }

    #[test]
    fn dismissing_an_unknown_or_closed_notice_publishes_nothing() {
        let bus = EventBus::new();
        let mut events = bus.subscribe();
        bus.dismiss(NoticeId::new("never-shown"));
        assert!(events.try_recv().is_err(), "nothing to close");

        let id = bus.notify_turn(
            None,
            NoticeLevel::Info,
            "rappel".to_owned(),
            Delivery::Shown,
        );
        // Its own `Notice` first, then nothing more moved.
        assert!(matches!(
            events.try_recv().unwrap().event,
            Event::Notice { .. }
        ));
        bus.dismiss(id.clone());
        assert_eq!(
            events.try_recv().unwrap().event,
            Event::NoticeClosed { id: id.clone() }
        );
        // A second click on a notice already closed changes nothing.
        bus.dismiss(id);
        assert!(events.try_recv().is_err(), "no second close");
    }

    #[test]
    fn a_notice_is_spoken_only_when_delivery_says_so() {
        for (delivery, spoken) in [(Delivery::Shown, false), (Delivery::Spoken, true)] {
            let bus = EventBus::new();
            let mut events = bus.subscribe();
            bus.notify(NoticeLevel::Warning, "attention".to_owned(), delivery);
            let Event::Notice { notice } = events.try_recv().unwrap().event else {
                panic!("a notice was expected");
            };
            assert_eq!(notice.spoken, spoken, "{delivery:?}");
            assert_eq!(notice.plugin_id, None);
            assert_eq!(notice.text, "attention");
            assert_eq!(notice.level, NoticeLevel::Warning);
        }
    }

    #[test]
    fn a_notice_belongs_to_the_turn_it_was_published_with() {
        let bus = EventBus::new();
        let mut events = bus.subscribe();
        let turn = TurnId::new("t1");
        let id = bus.notify_turn(
            Some(turn.clone()),
            NoticeLevel::Info,
            "x".to_owned(),
            Delivery::Shown,
        );
        let envelope = events.try_recv().unwrap();
        assert_eq!(envelope.turn_id, Some(turn));
        let Event::Notice { notice } = envelope.event else {
            panic!("a notice was expected");
        };
        assert_eq!(notice.id, id);
    }

    #[test]
    fn a_notice_is_spoken_when_the_answers_are() {
        assert_eq!(Delivery::as_answers(true), Delivery::Spoken);
        assert_eq!(Delivery::as_answers(false), Delivery::Shown);
    }

    #[test]
    fn a_notice_evicted_past_the_kept_ones_cannot_be_dismissed() {
        let bus = EventBus::new();
        let mut ids = Vec::new();
        for at in 0..=EVENTS_KEPT {
            ids.push(bus.notify_turn(None, NoticeLevel::Info, at.to_string(), Delivery::Shown));
        }
        // A fresh reader, so the bus's own limit is the only thing at play.
        let mut events = bus.subscribe();
        // The oldest was dropped when the 1,025th came.
        bus.dismiss(ids[0].clone());
        assert!(events.try_recv().is_err(), "nothing to close");
        bus.dismiss(ids[EVENTS_KEPT].clone());
        assert!(matches!(
            events.try_recv().unwrap().event,
            Event::NoticeClosed { .. }
        ));
    }
}
