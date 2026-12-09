//! The controller's listening timers: arming them, replacing them and acting
//! when one falls due (JAR-107, JAR-224). The state they hold is the
//! `schedule` module's.

use std::sync::Weak;
use std::time::Duration;

use tokio_util::sync::CancellationToken;

use super::ListenController;
use super::schedule::{Deadline, Timers};
use super::transition::Request;

impl ListenController {
    /// Arms the automatic pause, unless a turn or Jarvis's speech holds it
    /// off: their end arms it.
    pub(super) fn arm_auto_pause(&self, timers: &mut Timers) {
        if timers.busy() {
            timers.auto_pause = None;
        } else {
            self.arm(timers, Deadline::AutoPause, self.timeouts.lock().auto_pause);
        }
    }

    /// Arms `deadline` to fire `after` from now, replacing (and so
    /// cancelling) the one in place.
    pub(super) fn arm(&self, timers: &mut Timers, deadline: Deadline, after: Duration) {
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
    pub(super) async fn expire(&self, deadline: Deadline, token: &CancellationToken) {
        match deadline {
            Deadline::Window => {
                let mut timers = self.timers.lock();
                if !token.is_cancelled() {
                    timers.window = None;
                    tracing::debug!("listening window closed");
                }
            }
            Deadline::AutoPause => {
                // The check and the pause in one hold of `order`: no wake,
                // stop or rearm comes between them. An exchange that takes
                // it first cancels this timer, so the pause sees it and
                // stops; one that comes later waits for the pause to be
                // applied and finds the conversation paused (JAR-224).
                let _order = self.order.lock().await;
                // Read under `timers`, where a timer is replaced and its
                // token cancelled.
                let cancelled = {
                    let _timers = self.timers.lock();
                    token.is_cancelled()
                };
                if cancelled {
                    return;
                }
                tracing::debug!("no exchange, automatic pause");
                self.apply_in_order(Request::Pause).await;
            }
        }
    }
}
