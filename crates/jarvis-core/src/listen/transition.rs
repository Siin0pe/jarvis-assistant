//! The listening states' transitions (spec §7): which state a wake, a
//! pause or a stop leads to, from each state. A pure rule, tested alone.

use jarvis_protocol::ListenState;

/// A request to change the listening state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Request {
    Wake,
    Pause,
    Stop,
}

/// The state after `request` in `state`: the whole state machine.
///
/// A wake opens or resumes a conversation; a pause keeps it, and with no
/// conversation (`Idle`) there is nothing to pause; a stop ends it.
pub(super) fn next(state: ListenState, request: Request) -> ListenState {
    match (state, request) {
        (_, Request::Wake) => ListenState::Active,
        (ListenState::Idle, Request::Pause) | (_, Request::Stop) => ListenState::Idle,
        (ListenState::Active | ListenState::Paused, Request::Pause) => ListenState::Paused,
    }
}

#[cfg(test)]
mod tests {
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
}
