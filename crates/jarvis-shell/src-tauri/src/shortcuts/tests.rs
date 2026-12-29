//! The tests of the shortcut service.

use std::io;
use std::sync::{Arc, LazyLock};

use anyhow::bail;
use jarvis_protocol::{
    CoreSettings, EventEnvelope, Lang, Notice, ShortcutState, mock::MockSettingsStore,
};
use tokio::sync::broadcast;
use tracing::Dispatch;
use tracing::dispatcher::DefaultGuard;
use tracing::subscriber::NoSubscriber;
use tracing_subscriber::fmt::MakeWriter;

use super::fake::{FakeKeys, recording};
use super::{
    Asker, Catalogues, Command, CommandError, CommandOutcome, Event, EventBus, KeysChanged, Mutex,
    NoticeLevel, SettingsStore, ShortcutAction, ShortcutKeys, ShortcutService, ShortcutStatus,
    Shortcuts,
};

fn catalogues() -> Arc<Catalogues> {
    Arc::new(crate::i18n::catalogues().unwrap())
}

struct Started {
    keys: Arc<FakeKeys>,
    service: Arc<ShortcutService>,
    store: Arc<MockSettingsStore>,
    sent: Arc<Mutex<Vec<Command>>>,
    /// The keys told to the core's settings.
    told: Told,
    events: broadcast::Receiver<EventEnvelope>,
}

/// The keys told to the core's settings, in order.
type Told = Arc<Mutex<Vec<(ShortcutAction, String)>>>;

/// Records what the core's settings are told.
fn telling() -> (KeysChanged, Told) {
    let told = Arc::new(Mutex::new(Vec::new()));
    let teller = Arc::clone(&told);
    (
        Arc::new(move |action, keys| teller.lock().push((action, keys))),
        told,
    )
}

fn start_with(keys: Arc<FakeKeys>, shortcuts: &Shortcuts) -> Started {
    let (sink, sent) = recording();
    let store = Arc::new(MockSettingsStore::new(true));
    let bus = EventBus::new();
    let events = bus.subscribe();
    let opened = Arc::clone(&keys);
    let (changed, told) = telling();
    let service = ShortcutService::start(
        move || Ok(opened),
        shortcuts,
        catalogues(),
        sink,
        Arc::clone(&store) as Arc<dyn SettingsStore>,
        changed,
        bus,
    );
    Started {
        keys,
        service,
        store,
        sent,
        told,
        events,
    }
}

fn drain(events: &mut broadcast::Receiver<EventEnvelope>) -> Vec<Event> {
    std::iter::from_fn(|| events.try_recv().ok().map(|envelope| envelope.event)).collect()
}

fn notices(events: &[Event]) -> Vec<Notice> {
    events
        .iter()
        .filter_map(|event| match event {
            Event::Notice { notice } => Some(notice.clone()),
            _ => None,
        })
        .collect()
}

fn state_event(events: &[Event]) -> Vec<ShortcutStatus> {
    let mut states = events.iter().filter_map(|event| match event {
        Event::ShortcutsState { shortcuts } => Some(shortcuts.clone()),
        _ => None,
    });
    let state = states.next().expect("no shortcuts.state");
    assert!(states.next().is_none(), "two shortcuts.state");
    state
}

/// Keeps a second subscriber alive. With a single one, `tracing-core` asks
/// only the default subscriber of the thread that first reaches a log line:
/// a line first reached by another test's thread, which captures nothing,
/// is then cached as unwanted for every thread and never captured here
/// (tracing-core 0.1.36, `callsite::dispatchers`).
static SECOND_DISPATCH: LazyLock<Dispatch> = LazyLock::new(|| Dispatch::new(NoSubscriber::new()));

/// The bytes written so far.
#[derive(Debug, Clone, Default)]
pub(super) struct Captured(Arc<Mutex<Vec<u8>>>);

impl Captured {
    /// Captures the lines logged on this thread until the guard drops.
    pub(super) fn start() -> (Self, DefaultGuard) {
        let captured = Self::default();
        let subscriber = tracing_subscriber::fmt()
            .with_max_level(tracing::Level::INFO)
            .with_ansi(false)
            .with_writer(captured.clone())
            .finish();
        let guard = tracing::subscriber::set_default(subscriber);
        LazyLock::force(&SECOND_DISPATCH);
        (captured, guard)
    }

    /// Everything written, as text.
    pub(super) fn text(&self) -> String {
        String::from_utf8(self.0.lock().clone()).expect("the log is UTF-8")
    }
}

impl io::Write for Captured {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.0.lock().extend_from_slice(buf);
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl MakeWriter<'_> for Captured {
    type Writer = Self;

    fn make_writer(&self) -> Self {
        self.clone()
    }
}

#[test]
fn the_start_publishes_the_state_and_tells_a_conflict() {
    let mut started = start_with(FakeKeys::refusing("Control+Space"), &Shortcuts::default());
    let events = drain(&mut started.events);
    let shortcuts = state_event(&events);
    assert_eq!(shortcuts, started.service.list());
    assert_eq!(shortcuts[0].state, ShortcutState::Refused);
    assert_eq!(shortcuts[1].state, ShortcutState::Active);

    let notices = notices(&events);
    assert_eq!(notices.len(), 1, "{notices:?}");
    assert_eq!(notices[0].level, NoticeLevel::Warning);
    assert!(!notices[0].spoken);
    assert!(
        notices[0].text.contains("Ctrl + Espace"),
        "{}",
        notices[0].text
    );
}

#[test]
fn invalid_keys_in_the_settings_do_not_stop_the_start() {
    let shortcuts = Shortcuts {
        stop: "Control+Banana".into(),
        ..Shortcuts::default()
    };
    let mut started = start_with(FakeKeys::new(), &shortcuts);
    let events = drain(&mut started.events);
    assert_eq!(state_event(&events)[2].state, ShortcutState::Invalid);
    assert!(notices(&events)[0].text.contains("pas valable"));
    started.keys.press("Control+Space");
    assert_eq!(*started.sent.lock(), [Command::ListenWake]);
}

#[test]
fn shortcuts_that_cannot_open_do_not_stop_the_start() {
    let (sink, sent) = recording();
    let bus = EventBus::new();
    let mut events = bus.subscribe();
    let service = ShortcutService::start(
        || -> anyhow::Result<Arc<FakeKeys>> { bail!("a Wayland session") },
        &Shortcuts::default(),
        catalogues(),
        sink,
        Arc::new(MockSettingsStore::new(true)),
        telling().0,
        bus,
    );
    let events = drain(&mut events);
    assert!(
        state_event(&events)
            .iter()
            .all(|status| status.state == ShortcutState::Unavailable)
    );
    // Logged and shown in the settings, not a notice at each start.
    assert_eq!(notices(&events), []);
    assert!(sent.lock().is_empty());
    assert_eq!(service.list().len(), 3);
}

#[tokio::test]
async fn a_change_applies_at_once_and_is_recorded() {
    let mut started = start_with(FakeKeys::new(), &Shortcuts::default());
    drain(&mut started.events);
    let outcome = started
        .service
        .try_handle(Command::ShortcutSet {
            action: ShortcutAction::Wake,
            keys: "Alt+Shift+KeyJ".into(),
        })
        .await
        .unwrap();
    assert_eq!(outcome, CommandOutcome::Accepted);

    started.keys.press("Alt+Shift+KeyJ");
    assert_eq!(*started.sent.lock(), [Command::ListenWake]);
    assert_eq!(
        started.store.shortcut(ShortcutAction::Wake).as_deref(),
        Some("Alt+Shift+KeyJ")
    );
    // The core's settings follow.
    assert_eq!(
        *started.told.lock(),
        [(ShortcutAction::Wake, "Alt+Shift+KeyJ".to_owned())]
    );
    let events = drain(&mut started.events);
    assert_eq!(state_event(&events)[0].keys, "Alt+Shift+KeyJ");
    assert_eq!(
        started.service.try_handle(Command::ShortcutList).await,
        Ok(CommandOutcome::Shortcuts {
            shortcuts: started.service.list()
        })
    );
}

#[tokio::test]
async fn a_conflict_is_refused_and_nothing_is_recorded() {
    let mut started = start_with(FakeKeys::refusing("Alt+Shift+KeyJ"), &Shortcuts::default());
    drain(&mut started.events);
    for (keys, error) in [
        (
            "Alt+Shift+KeyJ",
            CommandError::ShortcutRefused {
                keys: "Alt+Shift+KeyJ".into(),
            },
        ),
        (
            "Control+Banana",
            CommandError::ShortcutInvalid {
                keys: "Control+Banana".into(),
            },
        ),
    ] {
        let outcome = started.service.set(ShortcutAction::Wake, keys.into()).await;
        assert_eq!(outcome, CommandOutcome::Rejected { error });
    }
    assert_eq!(started.store.saves(), 0);
    assert!(started.told.lock().is_empty(), "refused keys are not told");
    assert_eq!(drain(&mut started.events), []);
    // The old keys still work.
    started.keys.press("Control+Space");
    assert_eq!(*started.sent.lock(), [Command::ListenWake]);
}

#[tokio::test]
async fn a_failed_record_keeps_the_change_and_says_so() {
    let mut started = start_with(FakeKeys::new(), &Shortcuts::default());
    drain(&mut started.events);
    started.store.fail_save(true);
    let outcome = started
        .service
        .set(ShortcutAction::Stop, "Alt+KeyS".into())
        .await;
    assert_eq!(outcome, CommandOutcome::Accepted);
    started.keys.press("Alt+KeyS");
    assert_eq!(*started.sent.lock(), [Command::ListenStop]);
    let notices = notices(&drain(&mut started.events));
    assert_eq!(notices.len(), 1);
    assert!(notices[0].text.contains("Alt + S"), "{}", notices[0].text);
}

#[tokio::test]
async fn a_notice_follows_the_language_in_use() {
    let mut started = start_with(FakeKeys::new(), &Shortcuts::default());
    started.service.bus.publish(
        None,
        Event::SettingsChanged {
            settings: CoreSettings {
                language: Lang::En,
                ..CoreSettings::default()
            },
        },
    );
    drain(&mut started.events);
    started.store.fail_save(true);
    let outcome = started
        .service
        .set(ShortcutAction::Stop, "Alt+KeyS".into())
        .await;
    assert_eq!(outcome, CommandOutcome::Accepted);
    let notices = notices(&drain(&mut started.events));
    assert_eq!(notices.len(), 1);
    assert!(
        notices[0].text.contains("The shortcut Alt + S works"),
        "{}",
        notices[0].text
    );
}

#[test]
fn the_state_is_read_while_the_system_registers() {
    // The plugin blocks until the main thread registers the keys: the
    // main thread may read the state meanwhile, and must not wait.
    let started = start_with(FakeKeys::new(), &Shortcuts::default());
    let (has_started, release) = started.keys.hold_next_register();
    let service = Arc::clone(&started.service);
    let change =
        std::thread::spawn(move || service.set_now(Asker::User, ShortcutAction::Wake, "Alt+KeyJ"));
    has_started
        .recv_timeout(std::time::Duration::from_secs(5))
        .expect("the registration never started");

    let service = Arc::clone(&started.service);
    let (listed, list) = std::sync::mpsc::channel();
    std::thread::spawn(move || listed.send(service.list()).unwrap());
    let during = list
        .recv_timeout(std::time::Duration::from_secs(5))
        .expect("list waited for the registration");
    // Not applied yet.
    assert_eq!(during[0].keys, "Control+Space");

    drop(release);
    assert_eq!(change.join().unwrap(), CommandOutcome::Accepted);
    assert_eq!(started.service.list()[0].keys, "Alt+KeyJ");
}

/// The model can set a shortcut to any string (`settings.set`): a
/// refusal tells it why in its answer, but the log names the cause alone,
/// never what the model wrote.
#[test]
fn a_refused_shortcut_keeps_the_models_keys_out_of_the_log() {
    const MARKER: &str = "MARKER-untrusted-keys-3f7c";
    let started = start_with(FakeKeys::new(), &Shortcuts::default());
    let (captured, _guard) = Captured::start();
    let outcome = started
        .service
        .set_now(Asker::Model, ShortcutAction::Wake, MARKER);
    assert_eq!(
        outcome,
        CommandOutcome::Rejected {
            error: CommandError::ShortcutInvalid {
                keys: MARKER.into()
            },
        }
    );
    let log = captured.text();
    let refusal = log
        .lines()
        .find(|line| line.contains("shortcut keys refused"))
        .unwrap_or_else(|| panic!("the refusal was not logged: {log}"));
    assert!(!refusal.contains(MARKER), "{refusal}");
    assert!(refusal.contains("shortcut_invalid"), "{refusal}");
}

/// The stop keys refused at start (another application holds them) are
/// still the stop shortcut's: given away, the next start would give them
/// to the earlier shortcut and lose the stop.
#[tokio::test]
async fn the_model_cannot_take_the_stop_keys_even_when_they_are_off() {
    let started = start_with(
        FakeKeys::refusing("Control+Shift+KeyS"),
        &Shortcuts::default(),
    );
    assert_eq!(started.service.list()[2].state, ShortcutState::Refused);
    // The other application lets them go.
    started.keys.refuse_nothing();
    for action in [ShortcutAction::Wake, ShortcutAction::Pause] {
        for keys in ["Control+Shift+KeyS", " ctrl+shift+s "] {
            let refused = Arc::clone(&started.service)
                .set_keys(action, keys.into())
                .await;
            assert_eq!(
                refused,
                Err(CommandError::ShortcutInUse {
                    keys: keys.trim().into(),
                    action: ShortcutAction::Stop,
                }),
                "{action:?} {keys}"
            );
        }
    }
    assert!(!started.keys.holds("Control+Shift+KeyS"));
    assert_eq!(started.store.saves(), 0);
    assert!(started.told.lock().is_empty());
    // Other keys, and the stop shortcut's own, are still the model's to
    // ask for.
    for (action, keys) in [
        (ShortcutAction::Wake, "Alt+KeyJ"),
        (ShortcutAction::Stop, "Control+Shift+KeyS"),
    ] {
        let accepted = Arc::clone(&started.service)
            .set_keys(action, keys.into())
            .await;
        assert_eq!(accepted, Ok(()), "{action:?}");
    }
}

/// The other way round: the stop moved onto keys an earlier shortcut is set
/// to, but does not hold, would be lost at the next start too.
#[tokio::test]
async fn the_model_cannot_move_the_stop_onto_keys_another_is_set_to() {
    let started = start_with(FakeKeys::refusing("Control+Space"), &Shortcuts::default());
    started.keys.refuse_nothing();
    let refused = Arc::clone(&started.service)
        .set_keys(ShortcutAction::Stop, "Control+Space".into())
        .await;
    assert_eq!(
        refused,
        Err(CommandError::ShortcutInUse {
            keys: "Control+Space".into(),
            action: ShortcutAction::Wake,
        })
    );
    assert!(!started.keys.holds("Control+Space"));
}

/// The user decides on the settings screen: only the model is refused.
#[tokio::test]
async fn the_user_may_move_the_stop_keys_that_are_off() {
    let started = start_with(
        FakeKeys::refusing("Control+Shift+KeyS"),
        &Shortcuts::default(),
    );
    started.keys.refuse_nothing();
    let outcome = started
        .service
        .set(ShortcutAction::Wake, "Control+Shift+KeyS".into())
        .await;
    assert_eq!(outcome, CommandOutcome::Accepted);
}

#[tokio::test]
async fn other_commands_are_given_back() {
    let started = start_with(FakeKeys::new(), &Shortcuts::default());
    assert_eq!(
        started.service.try_handle(Command::ListenWake).await,
        Err(Command::ListenWake)
    );
}
