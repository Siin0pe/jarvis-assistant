//! What the tray icon runs and shows: an item chosen goes to the
//! core as a command, or ends Jarvis; the listening item and the
//! tooltip follow the core's `listen.state`, and « Redémarrer et installer »
//! its `update.state`. No Tauri here: the native menu is a [`Shown`], the
//! core a [`CommandSink`].

use std::sync::Arc;

use jarvis_protocol::{Event, EventEnvelope, Lang, ListenState};
use parking_lot::Mutex;
use tokio::sync::broadcast::{self, error::RecvError};

use super::menu::{Choice, Item, choose, update_waits};
use crate::shortcuts::CommandSink;

/// What of the tray follows the listening state: the listening item's
/// words and the tooltip.
pub(crate) trait Shown: Send + Sync {
    /// Shows `listen`, and sets it in the same step as the state `actions`
    /// choose by ([`Actions::settle`]): the listening item's choice changes
    /// with its words, never before (a click in between would do what it
    /// no longer says). Never waits: the native menu changes on the main
    /// thread, after the call.
    fn show(&self, actions: &Arc<Actions>, listen: ListenState);

    /// Puts « Redémarrer et installer » in the menu while `waits`, and takes
    /// it out otherwise. Never waits, as [`show`](Self::show).
    fn show_update(&self, waits: bool);
}

/// What the tray reads of the core after a lag.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Seen {
    /// The listening state.
    pub(crate) listen: ListenState,
    /// Whether a downloaded update waits for a restart.
    pub(crate) update_waits: bool,
}

/// Runs the items chosen, and keeps the listening state the menu shows.
pub(crate) struct Actions {
    lang: Lang,
    /// The state the listening item's words say: its choice does what the
    /// user read.
    listen: Mutex<ListenState>,
    sink: CommandSink,
    quit: Box<dyn Fn() + Send + Sync>,
}

impl Actions {
    /// Actions in `lang`, the menu showing `listen` first, the commands
    /// given to `sink` and « Quitter » running `quit`.
    pub(crate) fn new(
        lang: Lang,
        listen: ListenState,
        sink: CommandSink,
        quit: Box<dyn Fn() + Send + Sync>,
    ) -> Self {
        Self {
            lang,
            listen: Mutex::new(listen),
            sink,
            quit,
        }
    }

    /// The menu's language.
    pub(crate) const fn lang(&self) -> Lang {
        self.lang
    }

    /// Sets the listening state the item chooses by, as its words change.
    pub(crate) fn settle(&self, listen: ListenState) {
        *self.listen.lock() = listen;
    }

    /// Runs `item`. Never waits: it runs on the main thread, and the sink
    /// queues the command.
    pub(crate) fn run(&self, item: Item) {
        match choose(item, *self.listen.lock()) {
            Choice::Send(command) => (self.sink)(command),
            Choice::Quit => {
                tracing::info!("quit from the tray icon");
                (self.quit)();
            }
        }
    }
}

/// Follows the core on `events` until the bus closes: each `listen.state`
/// sets what `actions` choose and what `shown` shows, each `update.state`
/// whether `shown` holds « Redémarrer et installer ». After a lag, both are
/// read again from `status`, since the lost events may have changed them.
/// `events` is subscribed before the first state is read, so no change
/// falls between.
pub(crate) async fn follow(
    mut events: broadcast::Receiver<EventEnvelope>,
    status: impl Fn() -> Seen + Send,
    actions: Arc<Actions>,
    shown: Arc<dyn Shown>,
) {
    loop {
        match events.recv().await {
            Ok(EventEnvelope {
                event: Event::ListenState { state },
                ..
            }) => shown.show(&actions, state),
            Ok(EventEnvelope {
                event: Event::UpdateState { state },
                ..
            }) => shown.show_update(update_waits(Some(&state))),
            Ok(_) => {}
            Err(RecvError::Lagged(missed)) => {
                tracing::debug!(missed, "the tray fell behind the bus, reading the state");
                let seen = status();
                shown.show(&actions, seen.listen);
                shown.show_update(seen.update_waits);
            }
            Err(RecvError::Closed) => return,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use jarvis_protocol::{Command, HudScreen, UpdateState};

    /// The commands sent and the times « Quitter » ran.
    #[derive(Default)]
    struct FakeCore {
        commands: Mutex<Vec<Command>>,
        quits: Mutex<u32>,
    }

    fn actions(core: &Arc<FakeCore>, listen: ListenState) -> Arc<Actions> {
        let sent = Arc::clone(core);
        let quit = Arc::clone(core);
        Arc::new(Actions::new(
            Lang::Fr,
            listen,
            Arc::new(move |command| sent.commands.lock().push(command)),
            Box::new(move || *quit.quits.lock() += 1),
        ))
    }

    #[derive(Default)]
    struct FakeShown {
        listen: Mutex<Vec<(Lang, ListenState)>>,
        update: Mutex<Vec<bool>>,
    }

    impl Shown for FakeShown {
        fn show(&self, actions: &Arc<Actions>, listen: ListenState) {
            actions.settle(listen);
            self.listen.lock().push((actions.lang(), listen));
        }

        fn show_update(&self, waits: bool) {
            self.update.lock().push(waits);
        }
    }

    fn ready(version: &str) -> Event {
        Event::UpdateState {
            state: UpdateState::Ready {
                version: version.to_owned(),
                notes: String::new(),
                size_bytes: None,
            },
        }
    }

    fn envelope(seq: u64, event: Event) -> EventEnvelope {
        EventEnvelope {
            seq,
            ts_ms: jarvis_protocol::Millis::new(0),
            turn_id: None,
            event,
        }
    }

    #[test]
    fn each_item_reaches_the_core_as_its_command() {
        let core = Arc::new(FakeCore::default());
        let actions = actions(&core, ListenState::Active);
        for item in [Item::Open, Item::Orb, Item::Listen, Item::Settings] {
            actions.run(item);
        }
        assert_eq!(
            *core.commands.lock(),
            [
                Command::HudShow {
                    screen: HudScreen::Fullscreen,
                    page: None
                },
                Command::HudShow {
                    screen: HudScreen::Orb,
                    page: None
                },
                Command::ListenPause,
                Command::HudShow {
                    screen: HudScreen::Settings,
                    page: None
                },
            ]
        );
        assert_eq!(*core.quits.lock(), 0);
    }

    #[test]
    fn quit_ends_jarvis_and_sends_no_command() {
        let core = Arc::new(FakeCore::default());
        actions(&core, ListenState::Idle).run(Item::Quit);
        assert_eq!(*core.quits.lock(), 1);
        assert!(core.commands.lock().is_empty());
    }

    #[tokio::test]
    async fn the_listening_item_follows_the_core() {
        let core = Arc::new(FakeCore::default());
        let actions = actions(&core, ListenState::Active);
        let shown = Arc::new(FakeShown::default());
        let (bus, events) = broadcast::channel(8);
        let follower = tokio::spawn(follow(
            events,
            || panic!("no lag"),
            Arc::clone(&actions),
            Arc::clone(&shown) as _,
        ));
        bus.send(envelope(1, Event::SpeechState { speaking: true }))
            .unwrap();
        bus.send(envelope(
            2,
            Event::ListenState {
                state: ListenState::Paused,
            },
        ))
        .unwrap();
        drop(bus);
        follower.await.unwrap();

        assert_eq!(*shown.listen.lock(), [(Lang::Fr, ListenState::Paused)]);
        assert!(shown.update.lock().is_empty());
        // Paused, the item resumes.
        actions.run(Item::Listen);
        assert_eq!(*core.commands.lock(), [Command::ListenWake]);
    }

    #[tokio::test]
    async fn after_a_lag_the_state_is_read_again() {
        let core = Arc::new(FakeCore::default());
        let actions = actions(&core, ListenState::Idle);
        let shown = Arc::new(FakeShown::default());
        let (bus, events) = broadcast::channel(1);
        // Two events in a channel of one: the first, which may have been a
        // `listen.state`, is lost.
        for seq in [1, 2] {
            bus.send(envelope(seq, Event::SpeechState { speaking: true }))
                .unwrap();
        }
        drop(bus);
        follow(
            events,
            || Seen {
                listen: ListenState::Active,
                update_waits: true,
            },
            Arc::clone(&actions),
            Arc::clone(&shown) as _,
        )
        .await;

        assert_eq!(*shown.listen.lock(), [(Lang::Fr, ListenState::Active)]);
        assert_eq!(*shown.update.lock(), [true]);
        actions.run(Item::Listen);
        assert_eq!(*core.commands.lock(), [Command::ListenPause]);
    }

    #[tokio::test]
    async fn install_is_in_the_menu_while_the_downloaded_update_waits() {
        let core = Arc::new(FakeCore::default());
        let actions = actions(&core, ListenState::Idle);
        let shown = Arc::new(FakeShown::default());
        let (bus, events) = broadcast::channel(8);
        let follower = tokio::spawn(follow(
            events,
            || panic!("no lag"),
            Arc::clone(&actions),
            Arc::clone(&shown) as _,
        ));
        bus.send(envelope(1, ready("0.2.0"))).unwrap();
        bus.send(envelope(
            2,
            Event::UpdateState {
                state: UpdateState::Checking,
            },
        ))
        .unwrap();
        drop(bus);
        follower.await.unwrap();

        assert_eq!(*shown.update.lock(), [true, false]);
        assert!(shown.listen.lock().is_empty());
        actions.run(Item::Install);
        assert_eq!(*core.commands.lock(), [Command::UpdateInstall]);
    }
}
