//! Whether the user can see the HUD. A window is seen while its
//! page says so (`hud.visibility`) and the shell finds it on screen: neither
//! hidden nor minimized, which a page may not know (ADR-0247).
//! The HUD is visible while one window is seen. The core's telemetry ticks
//! and sound levels (§ 6.7) follow it ([`tell_core`]).

use std::collections::BTreeMap;

use async_trait::async_trait;
use jarvis_protocol::{Command, CommandOutcome};
use parking_lot::Mutex;
use tokio::sync::watch;

use crate::routing::Handler;

/// The HUD's windows that are seen, and whether any is.
#[derive(Debug)]
pub struct HudPresence {
    /// What is known of each window, by label. The two windows of
    /// `tauri.conf.json` at most, so a map never grows past them.
    windows: Mutex<BTreeMap<String, Seen>>,
    visible: watch::Sender<bool>,
}

/// What is known of one window.
#[derive(Debug, Clone, Copy)]
struct Seen {
    /// Its page's last `hud.visibility`; `false` until it sends one.
    page: bool,
    /// Whether the shell last found it neither hidden nor minimized; `true`
    /// until it looks, the page alone deciding meanwhile.
    on_screen: bool,
}

impl Default for Seen {
    fn default() -> Self {
        Self {
            page: false,
            on_screen: true,
        }
    }
}

impl Default for HudPresence {
    fn default() -> Self {
        Self::new()
    }
}

impl HudPresence {
    /// No window reported yet: the HUD counts as hidden.
    #[must_use]
    pub fn new() -> Self {
        Self {
            windows: Mutex::new(BTreeMap::new()),
            visible: watch::Sender::new(false),
        }
    }

    /// Records what the page of the window `label` says of itself.
    pub fn set(&self, label: &str, visible: bool) {
        self.update(label, |seen| seen.page = visible);
    }

    /// Records whether the shell finds the window `label` on screen: a
    /// hidden or minimized one is not seen, whatever its page says (§ 6.7,
    /// ENF-02).
    pub fn set_on_screen(&self, label: &str, on_screen: bool) {
        self.update(label, |seen| seen.on_screen = on_screen);
    }

    /// Whether the shell last found the window `label` on screen; one it has
    /// not looked at yet counts as on screen, as its default is. Only the
    /// shell's window events write this, on the main thread.
    #[must_use]
    pub fn on_screen(&self, label: &str) -> bool {
        self.windows
            .lock()
            .get(label)
            .is_none_or(|seen| seen.on_screen)
    }

    fn update(&self, label: &str, change: impl FnOnce(&mut Seen)) {
        // Published under the lock: the pages report from the bridge's
        // threads and the shell from the main one, and an older value sent
        // after a newer one would stay.
        let mut windows = self.windows.lock();
        // A copy: the map's key outlives the call.
        change(windows.entry(label.to_owned()).or_default());
        let any = windows.values().any(|seen| seen.page && seen.on_screen);
        let changed = self.visible.send_if_modified(|current| {
            let changed = *current != any;
            *current = any;
            changed
        });
        drop(windows);
        if changed {
            tracing::debug!(visible = any, "hud visibility changed");
        }
    }

    /// Whether one of the HUD's windows is seen.
    #[must_use]
    pub fn is_visible(&self) -> bool {
        *self.visible.borrow()
    }

    /// Follows whether the HUD is seen, for the telemetry and the sound
    /// levels, which are to run only while it is (§ 6.7).
    #[must_use]
    pub fn subscribe(&self) -> watch::Receiver<bool> {
        self.visible.subscribe()
    }
}

/// [`HudPresence`] as one window's service: it handles that window's
/// `hud.visibility` in the bridge's route. The core hears of it through
/// [`tell_core`].
pub(crate) struct FromWindow<'a> {
    /// The sending window's label.
    pub(crate) label: &'a str,
    /// Where its visibility goes.
    pub(crate) presence: &'a HudPresence,
}

#[async_trait]
impl Handler for FromWindow<'_> {
    async fn try_handle(&self, command: Command) -> Result<CommandOutcome, Command> {
        match command {
            Command::HudVisibility { visible } => {
                self.presence.set(self.label, visible);
                Ok(CommandOutcome::Accepted)
            }
            other => Err(other),
        }
    }
}

/// Gives `core` whether the HUD is seen, now and at each change of `seen`,
/// until the [`HudPresence`] is gone: the one place that tells it, so a
/// change the shell finds (a window closed or minimized) and a page's report
/// reach it in order. A `watch` channel keeps the latest value only, which
/// is all the telemetry needs.
pub(crate) async fn tell_core(mut seen: watch::Receiver<bool>, core: &dyn Handler) {
    loop {
        let visible = *seen.borrow_and_update();
        if core
            .try_handle(Command::HudVisibility { visible })
            .await
            .is_err()
        {
            tracing::warn!("the core does not take hud.visibility");
        }
        if seen.changed().await.is_err() {
            return;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{
        Command, CommandOutcome, FromWindow, Handler, HudPresence, async_trait, tell_core,
    };

    #[test]
    fn the_hud_is_hidden_until_a_window_says_it_is_seen() {
        let presence = HudPresence::new();
        assert!(!presence.is_visible());
        presence.set("main", true);
        assert!(presence.is_visible());
    }

    #[test]
    fn the_hud_stays_visible_while_one_window_is_seen() {
        let presence = HudPresence::new();
        presence.set("main", true);
        // « Réduire »: the orb shows, then the main window hides.
        presence.set("orb", true);
        presence.set("main", false);
        assert!(presence.is_visible());
        presence.set("orb", false);
        assert!(!presence.is_visible());
    }

    #[test]
    fn a_subscriber_sees_each_change_once() {
        let presence = HudPresence::new();
        let mut visible = presence.subscribe();
        presence.set("main", true);
        assert!(visible.has_changed().unwrap());
        assert!(*visible.borrow_and_update());
        // Another window seen changes nothing for the HUD as a whole.
        presence.set("orb", true);
        assert!(!visible.has_changed().unwrap());
    }

    #[test]
    fn a_window_off_screen_is_not_seen_whatever_its_page_says() {
        let presence = HudPresence::new();
        presence.set("main", true);
        presence.set_on_screen("main", false);
        assert!(!presence.is_visible());
        // A late report from the hidden page changes nothing.
        presence.set("main", true);
        assert!(!presence.is_visible());
        presence.set_on_screen("main", true);
        assert!(presence.is_visible());
    }

    #[test]
    fn a_window_on_screen_whose_page_says_nothing_is_not_seen() {
        let presence = HudPresence::new();
        presence.set_on_screen("orb", true);
        assert!(!presence.is_visible());
    }

    /// A core that sends each `hud.visibility` it takes.
    struct FakeCore(tokio::sync::mpsc::Sender<bool>);

    #[async_trait]
    impl Handler for FakeCore {
        async fn try_handle(&self, command: Command) -> Result<CommandOutcome, Command> {
            let Command::HudVisibility { visible } = command else {
                return Err(command);
            };
            self.0.send(visible).await.unwrap();
            Ok(CommandOutcome::Accepted)
        }
    }

    #[tokio::test]
    async fn the_core_hears_each_change_the_shell_finds_too() {
        let presence = HudPresence::new();
        let (told, mut heard) = tokio::sync::mpsc::channel(8);
        let core = FakeCore(told);
        let seen = presence.subscribe();
        // Bounded: a change that never reaches the core fails, not hangs.
        let mut next = async || {
            tokio::time::timeout(std::time::Duration::from_secs(5), heard.recv())
                .await
                .expect("the core heard nothing")
        };
        let script = async {
            assert_eq!(next().await, Some(false));
            presence.set("main", true);
            assert_eq!(next().await, Some(true));
            // Closed to the notification area: no page report needed.
            presence.set_on_screen("main", false);
            assert_eq!(next().await, Some(false));
        };
        tokio::select! {
            () = tell_core(seen, &core) => panic!("the follower ended"),
            () = script => {}
        }
    }

    #[tokio::test]
    async fn a_window_report_is_the_shell_s_to_handle() {
        let presence = HudPresence::new();
        let from = FromWindow {
            label: "orb",
            presence: &presence,
        };
        let shown = from
            .try_handle(Command::HudVisibility { visible: true })
            .await;
        assert_eq!(shown, Ok(CommandOutcome::Accepted));
        assert!(presence.is_visible());
        let other = from.try_handle(Command::Status).await;
        assert_eq!(other, Err(Command::Status));
    }
}
