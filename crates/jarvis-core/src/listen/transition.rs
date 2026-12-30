//! The listening states' transitions (spec §7): which state a wake, a
//! return to rest, a pause or a stop leads to, from each state. A pure
//! rule, tested alone.

use jarvis_protocol::{ListenState, WakeSource};

/// A request to change the listening state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Request {
    /// The wake word or the shortcut, as the log names it.
    Wake(WakeSource),
    /// Back to waiting for his name, the conversation kept, for the
    /// reason the log names.
    Rest(Rest),
    Pause,
    Stop,
}

/// Why Jarvis goes back to rest.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Rest {
    /// The listening window ended.
    WindowEnded,
    /// The utterance awaited past the window gave no transcript in time.
    NoTranscript,
    /// No exchange for the automatic pause's time (EF-28).
    NoExchange,
    /// Speech started outside a window, nothing running.
    SpeechOutside,
    /// A transcript not heard as a request came with no window open,
    /// nothing running.
    TranscriptOutside,
    /// The user closed the window (« merci », « c'est bon »).
    WindowClosed,
    /// The requests without « Jarvis » reached their bound: the answer
    /// opens no window.
    NoFollowUp,
    /// The microphone no longer listens by itself: cut, or in push to talk.
    MicrophoneClosed,
    /// The push-to-talk key was released and the voice has nothing more to
    /// send of what was said.
    KeyReleased,
    /// A request was handled with no window, no turn and no speech left to
    /// hold the listening.
    NothingHolds,
}

/// The state after `request` in `state`: the whole state machine.
///
/// A wake opens or resumes a conversation; a return to rest leaves a
/// pause as it is; a pause keeps the conversation, and with none (`Idle`)
/// there is nothing to pause; a stop ends it.
pub(super) fn next(state: ListenState, request: Request) -> ListenState {
    match (state, request) {
        (_, Request::Wake(_)) => ListenState::Active,
        (ListenState::Idle, Request::Pause)
        | (ListenState::Idle | ListenState::Active, Request::Rest(_))
        | (_, Request::Stop) => ListenState::Idle,
        (ListenState::Paused, Request::Rest(_))
        | (ListenState::Active | ListenState::Paused, Request::Pause) => ListenState::Paused,
    }
}

#[cfg(test)]
mod tests {
    use super::{ListenState, Request, Rest, WakeSource, next};

    use ListenState::{Active, Idle, Paused};

    const WAKE: Request = Request::Wake(WakeSource::WakeWord);
    const REST: Request = Request::Rest(Rest::WindowEnded);

    #[test]
    fn every_transition() {
        for (state, request, after) in [
            (Idle, WAKE, Active),
            (Idle, REST, Idle),
            (Idle, Request::Pause, Idle),
            (Idle, Request::Stop, Idle),
            (Active, WAKE, Active),
            (Active, REST, Idle),
            (Active, Request::Pause, Paused),
            (Active, Request::Stop, Idle),
            (Paused, WAKE, Active),
            (Paused, REST, Paused),
            (Paused, Request::Pause, Paused),
            (Paused, Request::Stop, Idle),
        ] {
            assert_eq!(next(state, request), after, "{state:?} + {request:?}");
        }
        assert_eq!(next(Idle, Request::Wake(WakeSource::Shortcut)), Active);
    }
}
