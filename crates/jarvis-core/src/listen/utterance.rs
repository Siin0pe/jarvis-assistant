//! The utterance under way, from its speech start to its transcript: what
//! the core learns of it in between. A wake by the shortcut counts it as
//! said in the window it opens, and a barge-in marks it as said to Jarvis.

use jarvis_protocol::{ListenState, WakeSource};

use super::ListenController;
use super::follow_up::{Heard, Said};
use super::journal::{self, Marks, OnTranscript};
use super::schedule::{Deadline, TRANSCRIPT_WAIT, Timers, Utterance};

impl ListenController {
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

    /// The transcript `said` goes on with the request that runs (ADR-0133):
    /// heard whenever Jarvis is awake, even when that request was the last
    /// one heard without « Jarvis » and closed the window, and not counted
    /// as another. Consumes the utterance.
    pub(crate) async fn hears_rest(&self, said: Said) -> Heard {
        let _order = self.order.lock().await;
        let state = self.state();
        let mut timers = self.timers.lock();
        let marks = Marks::of(&timers, tokio::time::Instant::now());
        let started_in_window = (timers.utterance.take()).is_some_and(|said| said.in_window);
        timers.transcript = None;
        let (heard, decision) = if state != ListenState::Active {
            (Heard::No, OnTranscript::Outside)
        } else if started_in_window || timers.window.is_some() {
            (Heard::Request, OnTranscript::Rest)
        } else {
            (Heard::AsRest, OnTranscript::Rest)
        };
        journal::transcript(state, &marks, &said, decision);
        heard
    }

    /// A stop opens the utterance under way, said while a turn ran
    /// (`voice.stop_heard`): its transcript is heard, and awaited past the
    /// turn's end, which may open no window.
    pub(crate) async fn on_stop_heard(&self) {
        let _order = self.order.lock().await;
        let mut timers = self.timers.lock();
        let now = tokio::time::Instant::now();
        // Its speech start is not told while the gate is closed to it.
        let utterance = timers.utterance.get_or_insert(Utterance {
            started: now,
            in_window: true,
            cut_jarvis: true,
        });
        utterance.in_window = true;
        utterance.cut_jarvis = true;
        self.arm(&mut timers, Deadline::Transcript, TRANSCRIPT_WAIT);
        journal::stop_heard(&Marks::of(&timers, now));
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
