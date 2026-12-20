//! The utterance under way, from its speech start to its transcript: what
//! the core learns of it in between. A wake by the shortcut counts it as
//! said in the window it opens, and a barge-in marks it as said to Jarvis.

use jarvis_protocol::WakeSource;

use super::ListenController;
use super::journal::{self, Marks};
use super::schedule::Timers;

impl ListenController {
    /// Require a fresh wake for every request, including after speech ends.
    pub(crate) fn require_wake(&self) {
        self.timers.lock().single_request = true;
    }

    /// A wake opened a window: the utterance under way, if any, is heard in
    /// it. A shortcut pressed while the user speaks counts the sentence
    /// already started, whenever its transcript comes; an utterance
    /// started longer ago than any lasts ended without one. The name is
    /// read from the transcript of the utterance that said it (ADR-0080),
    /// so after a wake by the name none of it is still to come, and its
    /// request comes inside the window just opened.
    pub(super) fn wake_during_speech(timers: &mut Timers, source: WakeSource) {
        if source == WakeSource::WakeWord {
            timers.utterance = None;
            return;
        }
        let now = tokio::time::Instant::now();
        let Some(utterance) = timers.utterance.as_mut() else {
            return;
        };
        let counted = utterance.under_way(now);
        utterance.in_window = counted;
        journal::wake_during_speech(&Marks::of(timers, now), counted);
        if !counted {
            timers.utterance = None;
        }
    }

    /// The user's words cut Jarvis (`voice.bargein`): the utterance under
    /// way is said to him, so its transcript is never dropped as a flow of
    /// speech, however long the user goes on talking, and whatever of his
    /// own voice the echo canceller left in it.
    pub async fn on_barge_in(&self) {
        let _order = self.order.lock().await;
        let mut timers = self.timers.lock();
        if let Some(utterance) = timers.utterance.as_mut() {
            utterance.cut_jarvis = true;
        }
        journal::barge_in(&Marks::of(&timers, tokio::time::Instant::now()));
    }
}
