//! [`ListenController`]: the listening states IDLE, ACTIVE and PAUSED
//! (spec §6.2, §7; EF-25 to EF-27). The core owns them: the voice chain never
//! changes state by itself, it is told each new state through
//! [`VoiceLink::set_listen_state`].
//!
//! The session is not here: the orchestrator keeps it on a pause and closes
//! it on a stop, so this module depends on the bus and the voice port only.

use std::sync::Arc;

use jarvis_protocol::{Event, ListenState, VoiceLink};
use parking_lot::Mutex;

use crate::clock::Clock;
use crate::events::EventBus;

/// What woke Jarvis up (EF-01).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum WakeSource {
    /// The wake word « Jarvis » (`voice.wake`).
    WakeWord,
    /// The activation shortcut, or `listen.wake` from the HUD or a widget.
    Shortcut,
}

/// A request to change the listening state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Request {
    Wake,
    Pause,
    Stop,
}

/// The state after `request` in `state`: the whole state machine.
///
/// A wake opens or resumes a conversation; a pause keeps it, and with no
/// conversation (`Idle`) there is nothing to pause; a stop ends it.
fn next(state: ListenState, request: Request) -> ListenState {
    match (state, request) {
        (_, Request::Wake) => ListenState::Active,
        (ListenState::Idle, Request::Pause) | (_, Request::Stop) => ListenState::Idle,
        (ListenState::Active | ListenState::Paused, Request::Pause) => ListenState::Paused,
    }
}

/// Conducts the listening states (EF-25 to EF-28), from the wake word, the
/// shortcuts, the HUD's commands and the voice's direct commands.
///
/// Each new state is published as `listen.state` and sent to the voice
/// chain. A request that leaves the state as it is (a wake while active, a
/// pause at rest) publishes and sends nothing.
///
/// Out of a conversation (`Idle`) and in a pause, only the wake word and the
/// shortcut count (EF-25): [`hears_voices`](Self::hears_voices) is `false`,
/// and the orchestrator drops the transcripts and the barge-ins.
pub struct ListenController {
    voice: Arc<dyn VoiceLink>,
    bus: EventBus,
    clock: Arc<dyn Clock>,
    /// The state, read without waiting by [`state`](Self::state).
    state: Mutex<ListenState>,
    /// Held while a new state is published and sent to the voice: two
    /// requests at once reach the voice in the order they changed the state.
    /// Telling the voice is a short call (it sets a flag of the listening
    /// thread), never cancelled.
    order: tokio::sync::Mutex<()>,
    /// When the last exchange (a request or an answer) happened, in epoch
    /// milliseconds: the automatic pause after 1 min without one (EF-28,
    /// JAR-107) counts from it.
    last_activity_ms: Mutex<Option<u64>>,
}

impl std::fmt::Debug for ListenController {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ListenController")
            .field("state", &*self.state.lock())
            .finish_non_exhaustive()
    }
}

impl ListenController {
    /// A controller at rest (`Idle`), as the voice chain starts, telling
    /// `voice` and publishing on `bus`.
    #[must_use]
    pub fn new(voice: Arc<dyn VoiceLink>, bus: EventBus, clock: Arc<dyn Clock>) -> Self {
        Self {
            voice,
            bus,
            clock,
            state: Mutex::new(ListenState::Idle),
            order: tokio::sync::Mutex::new(()),
            last_activity_ms: Mutex::new(None),
        }
    }

    /// The current state.
    #[must_use]
    pub fn state(&self) -> ListenState {
        *self.state.lock()
    }

    /// Whether what the voice hears besides the wake word counts, a
    /// transcript or a barge-in: only in a conversation that listens
    /// (`Active`). At rest and in a pause, they are other voices in the room
    /// (EF-25), even over an answer still spoken after a pause.
    #[must_use]
    pub fn hears_voices(&self) -> bool {
        self.state() == ListenState::Active
    }

    /// Wakes Jarvis (EF-01): opens a conversation from `Idle`, resumes the
    /// paused one (EF-26). Returns the new state.
    pub async fn wake(&self, source: WakeSource) -> ListenState {
        tracing::debug!(?source, "wake");
        self.apply(Request::Wake).await
    }

    /// Stops listening and keeps the conversation (EF-26); at rest, nothing
    /// changes. Returns the new state.
    pub async fn pause(&self) -> ListenState {
        self.apply(Request::Pause).await
    }

    /// Stops listening (EF-27). The orchestrator closes the session. Returns
    /// the new state.
    pub async fn stop(&self) -> ListenState {
        self.apply(Request::Stop).await
    }

    /// An exchange happened now: a request or an answer. The automatic
    /// pause (EF-28, JAR-107) counts from the last one.
    pub fn on_activity(&self) {
        *self.last_activity_ms.lock() = Some(self.clock.now_ms());
    }

    /// When the last exchange happened, `None` before any.
    #[must_use]
    pub fn last_activity_ms(&self) -> Option<u64> {
        *self.last_activity_ms.lock()
    }

    /// Changes the state, then publishes it and tells the voice, in order.
    async fn apply(&self, request: Request) -> ListenState {
        let _order = self.order.lock().await;
        let (before, after) = {
            let mut state = self.state.lock();
            let before = *state;
            *state = next(before, request);
            (before, *state)
        };
        if after != before {
            self.bus.publish(None, Event::ListenState { state: after });
            self.voice.set_listen_state(after).await;
        }
        after
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, reason = "tests")]

    use std::sync::atomic::{AtomicU64, Ordering};

    use jarvis_protocol::mock::MockVoiceLink;

    use super::*;

    use ListenState::{Active, Idle, Paused};

    #[test]
    fn every_transition() {
        for (state, request, after) in [
            (Idle, Request::Wake, Active),
            (Idle, Request::Pause, Idle),
            (Idle, Request::Stop, Idle),
            (Active, Request::Wake, Active),
            (Active, Request::Pause, Paused),
            (Active, Request::Stop, Idle),
            (Paused, Request::Wake, Active),
            (Paused, Request::Pause, Paused),
            (Paused, Request::Stop, Idle),
        ] {
            assert_eq!(next(state, request), after, "{state:?} + {request:?}");
        }
    }

    /// A clock the test moves.
    #[derive(Debug, Default)]
    struct TestClock(AtomicU64);

    impl Clock for TestClock {
        fn now_ms(&self) -> u64 {
            self.0.load(Ordering::Relaxed)
        }
    }

    type Events = tokio::sync::broadcast::Receiver<jarvis_protocol::EventEnvelope>;

    fn controller() -> (ListenController, Arc<MockVoiceLink>, Events, Arc<TestClock>) {
        let voice = Arc::new(MockVoiceLink::default());
        let bus = EventBus::new();
        let events = bus.subscribe();
        let clock = Arc::new(TestClock::default());
        let listen = ListenController::new(voice.clone(), bus, clock.clone());
        (listen, voice, events, clock)
    }

    #[tokio::test]
    async fn a_new_state_is_published_and_sent_to_the_voice() {
        let (listen, voice, mut events, _clock) = controller();
        assert_eq!(listen.state(), Idle);
        for (state, request) in [
            (Active, Request::Wake),
            (Paused, Request::Pause),
            (Idle, Request::Stop),
        ] {
            assert_eq!(listen.apply(request).await, state);
            assert_eq!(listen.state(), state);
            assert_eq!(voice.listen_state(), state);
            assert_eq!(
                events.try_recv().unwrap().event,
                Event::ListenState { state }
            );
        }
    }

    #[tokio::test]
    async fn a_request_that_changes_nothing_publishes_nothing() {
        let (listen, voice, mut events, _clock) = controller();
        assert_eq!(listen.pause().await, Idle);
        assert_eq!(listen.stop().await, Idle);
        assert!(events.try_recv().is_err());

        listen.wake(WakeSource::Shortcut).await;
        events.try_recv().unwrap();
        // Told by someone else, as a test may: a second wake does not tell
        // the voice again.
        voice.set_listen_state(Idle).await;
        assert_eq!(listen.wake(WakeSource::WakeWord).await, Active);
        assert!(events.try_recv().is_err());
        assert_eq!(voice.listen_state(), Idle);
    }

    #[tokio::test]
    async fn only_an_active_conversation_hears_voices() {
        let (listen, _voice, _events, _clock) = controller();
        assert!(!listen.hears_voices());
        listen.wake(WakeSource::WakeWord).await;
        assert!(listen.hears_voices());
        listen.pause().await;
        assert!(!listen.hears_voices());
    }

    #[test]
    fn activity_keeps_the_last_exchange_from_the_clock() {
        let (listen, _voice, _events, clock) = controller();
        assert_eq!(listen.last_activity_ms(), None);
        clock.0.store(1_000, Ordering::Relaxed);
        listen.on_activity();
        clock.0.store(2_500, Ordering::Relaxed);
        listen.on_activity();
        assert_eq!(listen.last_activity_ms(), Some(2_500));
    }
}
