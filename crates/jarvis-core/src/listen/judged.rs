//! A sentence that goes to the short intent request: its utterance is read
//! when its transcript comes, so the judge's late answer never consumes the
//! next one, and a request the judge finds is heard without a window.

use jarvis_protocol::ListenState;
use tokio::time::Instant;

use super::ListenController;
use super::count;
use super::follow_up::{FollowUp, Said};
use super::journal::{self, Marks, OnTranscript};
use super::sentence::Sentence;

impl ListenController {
    /// The transcript that just came, read as `said`, goes to the judge:
    /// consumes its utterance, without counting a request yet.
    pub(crate) async fn take_judged(&self, said: Said) -> Sentence {
        let _order = self.order.lock().await;
        let state = self.state();
        let mut timers = self.timers.lock();
        let marks = Marks::of(&timers, Instant::now());
        let utterance = timers.utterance.take();
        // The transcript awaited past the window came.
        timers.transcript = None;
        journal::transcript(state, &marks, &said, OnTranscript::Judged);
        Sentence {
            said,
            in_window: timers.window.is_some()
                || utterance.is_some_and(|utterance| utterance.in_window),
            cut_jarvis: utterance.is_some_and(|utterance| utterance.cut_jarvis),
        }
    }

    /// Whether the request the judge found in `sentence` is heard: in a
    /// conversation that still listens. In a window, as any transcript.
    /// Outside one, the judge found it said to Jarvis while he was busy, so
    /// no window is needed, within the same bound of requests without
    /// « Jarvis » (ADR-0245); a flow of speech is heard only if it cut his
    /// voice. Not once the turn's card was answered: it carries out what was
    /// approved, and a remark to someone else must not replace it (ADR-0251).
    pub(crate) async fn hears_judged(&self, sentence: Sentence) -> bool {
        let _order = self.order.lock().await;
        let state = self.state();
        let Sentence {
            said,
            in_window,
            cut_jarvis,
        } = sentence;
        let mut timers = self.timers.lock();
        let marks = Marks::of(&timers, Instant::now());
        let ignored = if in_window {
            timers.ignores(&said, cut_jarvis, self.timeouts.lock().follow_up)
        } else {
            said.follow_up == FollowUp::Empty || (said.follow_up == FollowUp::Flow && !cut_jarvis)
        };
        let heard = state == ListenState::Active
            && !ignored
            && (in_window || (timers.follows_up() && !timers.card_answered));
        let decision = if heard {
            count::heard(&mut timers, &said)
        } else if ignored {
            OnTranscript::Ignored
        } else {
            OnTranscript::Outside
        };
        journal::transcript(state, &marks, &said, decision);
        heard
    }
}
