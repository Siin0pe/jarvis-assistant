//! The controller's listening timers: arming them, replacing them and acting
//! when one falls due. The state they hold is the
//! `schedule` module's.

use std::sync::Weak;
use std::sync::atomic::Ordering;
use std::time::Duration;

use jarvis_protocol::ListenState;
use tokio_util::sync::CancellationToken;

use super::ListenController;
use super::journal::{self, Marks};
use super::schedule::{Bounds, Deadline, Key, TRANSCRIPT_WAIT, Timers};
use super::transition::{Request, Rest};

impl ListenController {
    /// After an exchange: arms the return to rest in a conversation that
    /// listens, and the conversation's end unless it is paused; neither
    /// while a turn, Jarvis's speech or the push-to-talk key holds them off:
    /// their end arms them.
    pub(super) fn arm_exchange(&self, timers: &mut Timers) {
        self.session_due.store(false, Ordering::Release);
        let state = self.state();
        if timers.busy() || timers.key == Key::Held {
            timers.auto_pause = None;
            timers.session_end = None;
            return;
        }
        let timeouts = *self.timeouts.lock();
        if state == ListenState::Active {
            self.arm(timers, Deadline::AutoPause, timeouts.auto_pause);
        }
        if state != ListenState::Paused {
            self.arm(timers, Deadline::SessionEnd, timeouts.session_end);
        }
    }

    /// Arms `deadline` to fire `after` from now, replacing (and so
    /// cancelling) the one in place. A window armed ends the wait for a
    /// transcript: the window hears it. While the push-to-talk key is held,
    /// the window has no timer: the release arms its end.
    pub(super) fn arm(&self, timers: &mut Timers, deadline: Deadline, after: Duration) {
        let now = tokio::time::Instant::now();
        let Some(at) = now.checked_add(after) else {
            if deadline == Deadline::Window {
                timers.transcript = None;
                timers.bounds = None;
            }
            // Past what the system clock's `Instant` can represent: keep the
            // slot armed until cancelled (`SESSION_END` still closes the
            // conversation after 5 minutes).
            *timers.slot(deadline) = Some(CancellationToken::new().drop_guard());
            return;
        };
        if deadline == Deadline::Window {
            timers.transcript = None;
            timers.bounds = Some(Bounds {
                opened: now,
                ends: at,
            });
            if timers.key == Key::Held {
                timers.window = Some(CancellationToken::new().drop_guard());
                return;
            }
        }
        let cancel = CancellationToken::new();
        let token = cancel.clone();
        let me = Weak::clone(&self.me);
        tokio::spawn(async move {
            // Only the sleep is cancelled: once due, the expiry runs to its
            // end, even when it clears its own timer.
            let due = token
                .clone()
                .run_until_cancelled_owned(tokio::time::sleep_until(at))
                .await;
            if let (Some(()), Some(me)) = (due, me.upgrade()) {
                me.expire(deadline, &token).await;
            }
        });
        *timers.slot(deadline) = Some(cancel.drop_guard());
    }

    /// `deadline` came for the timer of `token`: acts if it is still the
    /// one in place. A timer replaced or cleared had its token cancelled,
    /// under the same lock as this check.
    ///
    /// The check and the change happen in one hold of `order`: no wake,
    /// stop or rearm comes between them. An exchange that takes it first
    /// cancels this timer, so the expiry sees it and stops; one that comes
    /// later waits for the change to be applied.
    pub(super) async fn expire(&self, deadline: Deadline, token: &CancellationToken) {
        let _order = self.order.lock().await;
        let rest = {
            // Read under `timers`, where a timer is replaced and its token
            // cancelled.
            let mut timers = self.timers.lock();
            if token.is_cancelled() {
                return;
            }
            match deadline {
                Deadline::Window => {
                    timers.window = None;
                    // A voice that never answered the release.
                    timers.key_settled();
                    let marks = Marks::of(&timers, tokio::time::Instant::now());
                    if timers.busy() {
                        // A turn or Jarvis's speech decides at its end.
                        journal::window_end(&marks, "a turn or speech decides");
                        None
                    } else if timers
                        .utterance
                        .is_some_and(|utterance| utterance.in_window)
                    {
                        // An utterance started in the window is heard
                        // first, or ends in rest without a transcript.
                        journal::window_end(&marks, "awaiting the utterance under way");
                        self.arm(&mut timers, Deadline::Transcript, TRANSCRIPT_WAIT);
                        None
                    } else {
                        journal::window_end(&marks, "back to rest");
                        Some(Rest::WindowEnded)
                    }
                }
                Deadline::Transcript => {
                    timers.transcript = None;
                    timers.utterance = None;
                    let rest = !timers.busy() && timers.window.is_none();
                    tracing::info!(
                        turn_running = timers.turn_running(),
                        speaking = timers.speaking,
                        "utterance under way gave no transcript in time"
                    );
                    rest.then_some(Rest::NoTranscript)
                }
                Deadline::AutoPause => Some(Rest::NoExchange),
                Deadline::SessionEnd => {
                    tracing::info!("no exchange, conversation ended");
                    timers.session_end = None;
                    self.session_due.store(true, Ordering::Release);
                    None
                }
            }
        };
        if deadline == Deadline::SessionEnd {
            // As `listen.stop`: listening stops, then the orchestrator
            // closes the session.
            self.apply_in_order(Request::Stop).await;
            self.session_ended.notify_one();
        } else if let Some(rest) = rest {
            self.apply_in_order(Request::Rest(rest)).await;
        }
    }
}
