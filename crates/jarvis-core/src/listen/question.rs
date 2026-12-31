//! The window a card's question opens: the turn waits for the user, so the
//! answer needs no « Jarvis », however many requests came without it.

use std::sync::atomic::Ordering;
use std::time::Duration;

use jarvis_protocol::{ListenState, TurnId};
use tokio::time::Instant;

use super::ListenController;
use super::follow_up::{FollowUp, Said};
use super::schedule::{Deadline, Key, Opener, Timers};

impl ListenController {
    /// Jarvis asked for the user's answer on a card and is silent (the
    /// question was said, was cut, or is only shown): awake, a window opens
    /// for as long as Jarvis stays awake without an exchange
    /// ([`ListenTimeouts::auto_pause`](super::ListenTimeouts::auto_pause)),
    /// as the user may read the card first. Past
    /// [`ListenTimeouts::follow_up`](super::ListenTimeouts::follow_up), or
    /// past 3 requests without « Jarvis » (`FOLLOW_UPS_WITHOUT_WAKE`), where
    /// an answer has no window, it hears only a direct command (« oui »,
    /// « non », « stop »): a television takes the card's place no more.
    ///
    /// A question cut by `listen.wake` leaves the window that wake opened:
    /// the user is about to speak, of the card or of anything else.
    pub async fn on_question(&self) {
        let _order = self.order.lock().await;
        let cut = {
            let mut timers = self.timers.lock();
            timers.speaking = false;
            std::mem::take(&mut timers.speech_cut)
        };
        if cut {
            self.cut_spoken_in_order().await;
            return;
        }
        let mut timers = self.timers.lock();
        self.arm_exchange(&mut timers);
        // The window of the push-to-talk key ends with it, and a closed
        // microphone hears nothing in one.
        if self.state() == ListenState::Active
            && timers.key == Key::Up
            && self.hands_free.load(Ordering::Acquire)
        {
            let timeouts = *self.timeouts.lock();
            let lasts = timeouts.auto_pause.max(timeouts.follow_up);
            self.arm(&mut timers, Deadline::Window, lasts);
            timers.opened_by = Opener::Question;
        }
    }

    /// The card is answered, by voice or on screen: the window its question
    /// opened closes, and an utterance started in it is no request either.
    /// The turn carries out what was approved, and a remark to someone else
    /// must not replace it. A window a wake or the push-to-talk key opened
    /// stays.
    pub async fn on_question_answered(&self) {
        let _order = self.order.lock().await;
        self.timers.lock().close_question();
    }

    /// The card of turn `turn_id` was answered: its window closes, as
    /// [`on_question_answered`](Self::on_question_answered), and while that
    /// turn runs, no request is heard without a window.
    pub async fn on_card_answered(&self, turn_id: &TurnId) {
        // One hold of `order`: a judged request waiting for it must find the
        // window closed and the card answered together.
        let _order = self.order.lock().await;
        let mut timers = self.timers.lock();
        timers.close_question();
        if timers.running_turn.as_ref() == Some(turn_id) {
            timers.card_answered = true;
        }
    }

    /// The question went silent once its card was answered (a click while it
    /// was said) and its turn goes on: no answer is awaited, so no window
    /// opens.
    pub async fn on_question_outlived(&self) {
        let _order = self.order.lock().await;
        let mut timers = self.timers.lock();
        timers.speaking = false;
        timers.speech_cut = false;
    }
}

impl Timers {
    /// Closes the window a card's question opened, with what was started in
    /// it.
    fn close_question(&mut self) {
        if self.opened_by == Opener::Question {
            self.window = None;
            self.transcript = None;
            self.utterance = None;
        }
    }

    /// Whether `said`, heard in the window, is no request: no word of one;
    /// a flow of speech in a window Jarvis opened, unless it cut his voice
    /// (`cut_jarvis`); or, in a question's window opened longer than
    /// `follow_up` ago or past the bound of requests without « Jarvis »,
    /// anything but a direct command.
    pub(super) fn ignores(&self, said: &Said, cut_jarvis: bool, follow_up: Duration) -> bool {
        match said.follow_up {
            FollowUp::Empty => true,
            FollowUp::Flow if self.opened_by != Opener::Wake && !cut_jarvis => true,
            FollowUp::Command => false,
            FollowUp::Flow | FollowUp::Reply => {
                let long_ago = self
                    .bounds
                    .is_some_and(|bounds| Instant::now() > bounds.opened + follow_up);
                self.opened_by == Opener::Question && (long_ago || !self.follows_up())
            }
        }
    }
}
