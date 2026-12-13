//! The controller's listening timers: arming them, replacing them and acting
//! when one falls due. The state they hold is the
//! `schedule` module's.

use std::sync::Weak;
use std::sync::atomic::Ordering;
use std::time::Duration;

use jarvis_protocol::ListenState;
use tokio_util::sync::CancellationToken;

use super::ListenController;
use super::schedule::{Deadline, TRANSCRIPT_WAIT, Timers};
use super::transition::Request;

impl ListenController {
    /// After an exchange: arms the return to rest in a conversation that
    /// listens, and the conversation's end unless it is paused; neither
    /// while a turn or Jarvis's speech holds them off: their end arms them.
    pub(super) fn arm_exchange(&self, timers: &mut Timers) {
        self.session_due.store(false, Ordering::Release);
        let state = self.state();
        if timers.busy() {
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
    /// transcript: the window hears it.
    pub(super) fn arm(&self, timers: &mut Timers, deadline: Deadline, after: Duration) {
        if deadline == Deadline::Window {
            timers.transcript = None;
        }
        let cancel = CancellationToken::new();
        let token = cancel.clone();
        let me = Weak::clone(&self.me);
        let at = tokio::time::Instant::now() + after;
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
                    if timers.busy() {
                        // A turn or Jarvis's speech decides at its end.
                        tracing::info!("listening window ended, a turn or speech decides");
                        false
                    } else if timers.utterance_in_window {
                        // An utterance started in the window is heard
                        // first, or ends in rest without a transcript.
                        tracing::info!("listening window ended, awaiting the utterance under way");
                        self.arm(&mut timers, Deadline::Transcript, TRANSCRIPT_WAIT);
                        false
                    } else {
                        tracing::info!("listening window ended");
                        true
                    }
                }
                Deadline::Transcript => {
                    timers.transcript = None;
                    timers.utterance_in_window = false;
                    let rest = !timers.busy() && timers.window.is_none();
                    if rest {
                        tracing::info!("utterance under way gave no transcript, back to rest");
                    }
                    rest
                }
                Deadline::AutoPause => {
                    tracing::info!("no exchange, back to rest");
                    true
                }
                Deadline::SessionEnd => {
                    tracing::info!("no exchange, conversation ended");
                    timers.session_end = None;
                    self.session_due.store(true, Ordering::Release);
                    false
                }
            }
        };
        if deadline == Deadline::SessionEnd {
            // As `listen.stop`: listening stops, then the orchestrator
            // closes the session.
            self.apply_in_order(Request::Stop).await;
            self.session_ended.notify_one();
        } else if rest {
            self.apply_in_order(Request::Rest).await;
        }
    }
}
