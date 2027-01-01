//! The listening timers' state: the window without the wake word, the
//! return to rest without an exchange and the end of the conversation,
//! armed and expired by the controller.

use std::time::Duration;

use jarvis_protocol::TurnId;
use tokio::time::Instant;
use tokio_util::sync::DropGuard;

/// The armed timers. All but `session_end` are `Active` only: leaving it
/// clears them.
#[derive(Debug, Default)]
pub(super) struct Timers {
    /// Open while armed: Jarvis hears a request without the wake word.
    /// Dropping a guard cancels its timer's task.
    pub(super) window: Option<DropGuard>,
    /// Takes Jarvis back to rest when it fires (EF-28).
    pub(super) auto_pause: Option<DropGuard>,
    /// Closes the conversation when it fires, as `listen.stop` does. Kept
    /// at rest, cleared by a pause, which keeps the conversation, and by a
    /// stop.
    pub(super) session_end: Option<DropGuard>,
    /// Armed when a window ends during an utterance that started inside it:
    /// takes Jarvis back to rest if that utterance gives no transcript
    /// within [`TRANSCRIPT_WAIT`]. A window armed again clears it.
    pub(super) transcript: Option<DropGuard>,
    /// The last window's opening and end, kept once it ended: where an
    /// utterance started against them.
    pub(super) bounds: Option<Bounds>,
    /// The utterance under way, from its speech start to its transcript.
    /// Utterances come one at a time, so the next start replaces it,
    /// unless its transcript is awaited past the window's end.
    pub(super) utterance: Option<Utterance>,
    /// What opened the window open, or the last one: in a window an answer
    /// opened, only a transcript that answers the conversation is heard
    /// ([`FollowUp`](super::FollowUp)).
    pub(super) opened_by: Opener,
    /// The turn running now, if any: the return to rest and the conversation's
    /// end wait for its end. Held by its id so a late end of an earlier turn
    /// never makes the controller think the new one ended.
    pub(super) running_turn: Option<TurnId>,
    /// A card of the running turn was answered.
    pub(super) card_answered: bool,
    /// Jarvis speaks (`tts.started` without its `tts.ended` yet): the
    /// return to rest and the conversation's end wait for the end of the
    /// speech.
    pub(super) speaking: bool,
    /// Jarvis's speech was silenced by `listen.wake`: its late `tts.ended`
    /// clears `speaking` without reopening a follow-up window in
    /// `Opener::Answer` mode. Cleared by `on_answer_spoken` or a new
    /// `on_tts_started`.
    pub(super) speech_cut: bool,
    /// Where the push-to-talk key is.
    pub(super) key: Key,
    /// How many times it was pressed: the voice names the press whose
    /// release it applied.
    pub(super) presses: u32,
    /// Transcripts heard as requests since the last wake, the one that
    /// follows « Jarvis » included: past [`FOLLOW_UPS_WITHOUT_WAKE`] more,
    /// an answer opens no follow-up window.
    pub(super) heard_since_wake: u8,
}

/// A window's opening and its end.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Bounds {
    pub(super) opened: Instant,
    pub(super) ends: Instant,
}

/// An utterance the voice heard start (`voice.speech_start`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Utterance {
    /// When its speech started.
    pub(super) started: Instant,
    /// Its transcript is heard even if the window closes while it is said:
    /// it started inside a window, or a shortcut opened one during it.
    pub(super) in_window: bool,
    /// It cut Jarvis's voice (`voice.bargein`): said to him, never a flow
    /// of speech from elsewhere.
    pub(super) cut_jarvis: bool,
}

impl Utterance {
    /// Whether it can still be under way at `now`: no utterance outlasts
    /// [`TRANSCRIPT_WAIT`], so one started longer ago ended without a
    /// transcript.
    pub(super) fn under_way(self, now: Instant) -> bool {
        now.saturating_duration_since(self.started) < TRANSCRIPT_WAIT
    }
}

/// What opened a window without the wake word.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(super) enum Opener {
    /// « Jarvis », or a wake from the HUD: any request is heard.
    #[default]
    Wake,
    /// Jarvis's answer: only a reply to the conversation is heard.
    Answer,
    /// A card's question: heard as after an answer, then only a direct
    /// command is (« oui », « non »).
    Question,
}

/// The push-to-talk key, as the listening window sees it.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(super) enum Key {
    /// Let go, and nothing said with it is still to come.
    #[default]
    Up,
    /// Held: the window has no end, and nothing takes Jarvis back to rest
    /// by itself.
    Held,
    /// Let go, and the voice has not said yet that it sent all it heard:
    /// an answer that ends leaves the window as it is.
    Released,
}

/// How many requests in a row Jarvis hears without the wake word, after the
/// one that followed it, before « Jarvis » must be said again: 3.
/// A television that talks in each follow-up window starts 3 turns at
/// most, then Jarvis goes back to rest.
pub(super) const FOLLOW_UPS_WITHOUT_WAKE: u8 = 3;

/// How long the end of a window waits for the transcript of an utterance
/// started inside it: 22 s, the longest utterance the recognizer takes
/// (20 s, Nemotron's `max_utterance`), its end silence and the short
/// answer's second reading (800 ms + 250 ms), rounded up
/// (`docs/rules/numbers.md`). An utterance the voice drops (a cough, a breath,
/// Jarvis's echo) sends no event: without this end, Jarvis would stay awake
/// with no window.
pub(super) const TRANSCRIPT_WAIT: Duration = Duration::from_secs(22);

impl Timers {
    pub(super) fn slot(&mut self, deadline: Deadline) -> &mut Option<DropGuard> {
        match deadline {
            Deadline::Window => &mut self.window,
            Deadline::AutoPause => &mut self.auto_pause,
            Deadline::SessionEnd => &mut self.session_end,
            Deadline::Transcript => &mut self.transcript,
        }
    }

    /// Whether an answer may still open a follow-up window: fewer than
    /// [`FOLLOW_UPS_WITHOUT_WAKE`] requests heard without the wake word, the
    /// first one heard after a wake being said with it.
    pub(super) fn follows_up(&self) -> bool {
        self.heard_since_wake <= FOLLOW_UPS_WITHOUT_WAKE
    }

    /// Whether a turn is currently running.
    pub(super) fn turn_running(&self) -> bool {
        self.running_turn.is_some()
    }

    /// Whether a turn or Jarvis's speech holds the return to rest and the
    /// conversation's end off.
    pub(super) fn busy(&self) -> bool {
        self.turn_running() || self.speaking
    }

    /// Nothing more is awaited of a key let go: the voice said so, or the
    /// window that waited for it is over. A key held stays held.
    pub(super) fn key_settled(&mut self) {
        if self.key == Key::Released {
            self.key = Key::Up;
        }
    }

    /// Clears the window, the wait for a transcript, the return to rest
    /// and the requests counted since the wake; what runs (a turn, the
    /// speech), the key held and the conversation's end stay.
    pub(super) fn clear(&mut self) {
        self.window = None;
        self.key_settled();
        self.transcript = None;
        self.auto_pause = None;
        self.utterance = None;
        self.opened_by = Opener::Wake;
        self.heard_since_wake = 0;
    }
}

/// What a timer ends.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Deadline {
    /// The listening window without the wake word.
    Window,
    /// The conversation without an exchange, back to rest (EF-28).
    AutoPause,
    /// The conversation without an exchange for longer, closed.
    SessionEnd,
    /// The transcript of an utterance started in a window that ended.
    Transcript,
}

#[cfg(test)]
mod tests {
    use tokio_util::sync::CancellationToken;

    use super::{
        Deadline, Duration, Instant, Key, Opener, TRANSCRIPT_WAIT, Timers, TurnId, Utterance,
    };

    #[test]
    fn each_deadline_has_its_own_slot() {
        let mut timers = Timers::default();
        *timers.slot(Deadline::Window) = Some(CancellationToken::new().drop_guard());
        assert!(timers.window.is_some());
        assert!(timers.auto_pause.is_none());

        *timers.slot(Deadline::AutoPause) = Some(CancellationToken::new().drop_guard());
        assert!(timers.auto_pause.is_some());
        assert!(timers.window.is_some(), "one does not replace the other");

        *timers.slot(Deadline::SessionEnd) = Some(CancellationToken::new().drop_guard());
        assert!(timers.session_end.is_some());
        assert!(timers.auto_pause.is_some() && timers.window.is_some());

        *timers.slot(Deadline::Transcript) = Some(CancellationToken::new().drop_guard());
        assert!(timers.transcript.is_some());
        assert!(timers.session_end.is_some() && timers.window.is_some());
    }

    #[test]
    fn a_turn_or_a_speech_holds_the_automatic_pause_off() {
        let mut timers = Timers::default();
        assert!(!timers.busy());
        timers.running_turn = Some(TurnId::new("t1"));
        assert!(timers.busy());
        timers.running_turn = None;
        timers.speaking = true;
        assert!(timers.busy());
        timers.running_turn = Some(TurnId::new("t2"));
        assert!(timers.busy());
    }

    #[test]
    fn an_answer_follows_up_until_three_requests_without_the_wake_word() {
        let mut timers = Timers::default();
        // The request said with « Jarvis », then three without it.
        for heard in 0..=4 {
            timers.heard_since_wake = heard;
            assert_eq!(timers.follows_up(), heard <= 3, "{heard} heard");
        }
    }

    #[test]
    fn an_utterance_is_under_way_until_the_longest_wait_for_its_transcript() {
        let started = Instant::now();
        let utterance = Utterance {
            started,
            in_window: false,
            cut_jarvis: false,
        };
        assert!(utterance.under_way(started));
        assert!(utterance.under_way(started + TRANSCRIPT_WAIT - Duration::from_millis(1)));
        assert!(!utterance.under_way(started + TRANSCRIPT_WAIT));
    }

    #[test]
    fn clearing_drops_the_timers_but_keeps_what_runs_and_the_conversations_end() {
        let mut timers = Timers {
            window: Some(CancellationToken::new().drop_guard()),
            auto_pause: Some(CancellationToken::new().drop_guard()),
            session_end: Some(CancellationToken::new().drop_guard()),
            transcript: Some(CancellationToken::new().drop_guard()),
            bounds: None,
            utterance: Some(Utterance {
                started: Instant::now(),
                in_window: true,
                cut_jarvis: true,
            }),
            opened_by: Opener::Answer,
            running_turn: Some(TurnId::new("t1")),
            card_answered: true,
            speaking: true,
            speech_cut: true,
            key: Key::Held,
            presses: 1,
            heard_since_wake: 2,
        };
        timers.clear();
        assert!(timers.window.is_none());
        assert!(timers.transcript.is_none());
        assert!(timers.auto_pause.is_none());
        assert!(timers.utterance.is_none());
        assert_eq!(timers.opened_by, Opener::Wake);
        assert_eq!(timers.heard_since_wake, 0);
        assert!(
            timers.turn_running() && timers.speaking && timers.speech_cut,
            "still known"
        );
        assert_eq!(timers.key, Key::Held, "only its release lets it go");
        assert!(
            timers.session_end.is_some(),
            "the conversation goes on at rest"
        );
    }
}
