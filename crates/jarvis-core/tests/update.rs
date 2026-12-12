//! The update of Jarvis (JAR-36): a check at start and every 6 hours while
//! the setting is on, a download in the background reported as
//! `update.state`, an install that never cuts a turn, a build without a key
//! that says `unavailable` once, and a signature refused that says `failed`.
//! On tokio's paused clock, with a fake updater.

use std::collections::VecDeque;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::Duration;

use async_trait::async_trait;
use futures::future::BoxFuture;
use jarvis_core::{CHECK_EVERY, Clock, EventBus, Turns, UpdateManager, UpdatePorts};
use jarvis_protocol::{
    AvailableUpdate, Command, DownloadOutcome, Event, EventEnvelope, LatencyStats, TurnId,
    TurnStatus, UpdateChannel, UpdateNotes, UpdateState, Updater, UpdaterError,
};
use parking_lot::Mutex;
use tokio::sync::broadcast;
use tokio_util::sync::CancellationToken;

/// What the fake does at each call, in order, then repeats the last.
#[derive(Clone)]
enum Found {
    Nothing,
    Version(&'static str),
    Unavailable,
    CheckFails,
    BadSignature,
}

struct FakeUpdater {
    script: Mutex<VecDeque<Found>>,
    last: Mutex<Found>,
    checks: AtomicUsize,
    /// The channel of the latest check.
    channel: Mutex<Option<UpdateChannel>>,
    /// What the calls did, in order: `flush`, `install(restart)`.
    log: Arc<Mutex<Vec<String>>>,
}

impl FakeUpdater {
    fn new(script: Vec<Found>, log: Arc<Mutex<Vec<String>>>) -> Arc<Self> {
        Arc::new(Self {
            last: Mutex::new(script.last().cloned().unwrap_or(Found::Nothing)),
            script: Mutex::new(script.into()),
            checks: AtomicUsize::new(0),
            channel: Mutex::new(None),
            log,
        })
    }

    fn checks(&self) -> usize {
        self.checks.load(Ordering::SeqCst)
    }

    fn channel(&self) -> Option<UpdateChannel> {
        *self.channel.lock()
    }

    fn next(&self) -> Found {
        let mut script = self.script.lock();
        match script.pop_front() {
            Some(found) => {
                *self.last.lock() = found.clone();
                found
            }
            None => self.last.lock().clone(),
        }
    }
}

#[async_trait]
impl Updater for FakeUpdater {
    fn current_version(&self) -> String {
        "0.1.0".to_owned()
    }

    async fn check(&self, channel: UpdateChannel) -> Result<Option<AvailableUpdate>, UpdaterError> {
        self.checks.fetch_add(1, Ordering::SeqCst);
        *self.channel.lock() = Some(channel);
        match self.next() {
            Found::Nothing => Ok(None),
            Found::Version(version) => Ok(Some(AvailableUpdate {
                version: version.to_owned(),
                notes: "Nouveautés".to_owned(),
            })),
            Found::BadSignature => Ok(Some(AvailableUpdate {
                version: "0.1.1".to_owned(),
                notes: String::new(),
            })),
            Found::Unavailable => Err(UpdaterError::Unavailable("no update key".to_owned())),
            Found::CheckFails => Err(UpdaterError::Failed("HTTP status 404".to_owned())),
        }
    }

    async fn download(
        &self,
        progress: &(dyn Fn(u64, Option<u64>) + Send + Sync),
        _cancel: CancellationToken,
    ) -> Result<DownloadOutcome, UpdaterError> {
        if matches!(*self.last.lock(), Found::BadSignature) {
            return Err(UpdaterError::Failed("invalid signature".to_owned()));
        }
        progress(10, Some(10));
        Ok(DownloadOutcome::Done)
    }

    async fn install(&self, restart: bool) -> Result<(), UpdaterError> {
        self.log.lock().push(format!("install({restart})"));
        Ok(())
    }
}

#[derive(Default)]
struct FakeNotes {
    kept: Mutex<Vec<(String, String)>>,
    waiting: Mutex<Option<(String, String)>>,
}

impl UpdateNotes for FakeNotes {
    fn keep(&self, version: &str, notes: &str) -> Result<(), String> {
        self.kept
            .lock()
            .push((version.to_owned(), notes.to_owned()));
        Ok(())
    }

    fn take(&self, running: &str) -> Result<Option<String>, String> {
        let mut waiting = self.waiting.lock();
        Ok(match waiting.take() {
            Some((version, notes)) if version == running => Some(notes),
            other => {
                *waiting = other;
                None
            }
        })
    }
}

/// Turns that run while `busy` is set; an install is not run then.
struct FakeTurns {
    busy: AtomicBool,
}

#[async_trait]
impl Turns for FakeTurns {
    async fn between_turns(&self, work: BoxFuture<'_, ()>) -> bool {
        if self.busy.load(Ordering::SeqCst) {
            return false;
        }
        work.await;
        true
    }
}

#[derive(Debug)]
struct FixedClock;

impl Clock for FixedClock {
    fn now_ms(&self) -> u64 {
        1_000
    }
}

struct Rig {
    manager: UpdateManager,
    updater: Arc<FakeUpdater>,
    notes: Arc<FakeNotes>,
    turns: Arc<FakeTurns>,
    bus: EventBus,
    events: broadcast::Receiver<EventEnvelope>,
    log: Arc<Mutex<Vec<String>>>,
    auto: Arc<AtomicBool>,
    channel: Arc<Mutex<UpdateChannel>>,
}

fn rig(script: Vec<Found>) -> Rig {
    let bus = EventBus::new();
    let events = bus.subscribe();
    let log = Arc::new(Mutex::new(Vec::new()));
    let updater = FakeUpdater::new(script, Arc::clone(&log));
    let notes = Arc::new(FakeNotes::default());
    let turns = Arc::new(FakeTurns {
        busy: AtomicBool::new(false),
    });
    let auto = Arc::new(AtomicBool::new(true));
    let channel = Arc::new(Mutex::new(UpdateChannel::Live));
    let flush_log = Arc::clone(&log);
    let auto_read = Arc::clone(&auto);
    let channel_read = Arc::clone(&channel);
    let manager = UpdateManager::new(
        bus.clone(),
        UpdatePorts {
            updater: Arc::clone(&updater) as Arc<dyn Updater>,
            notes: Arc::clone(&notes) as Arc<dyn UpdateNotes>,
            turns: Arc::clone(&turns) as Arc<dyn Turns>,
            clock: Arc::new(FixedClock),
            auto_check: Arc::new(move || auto_read.load(Ordering::SeqCst)),
            channel: Arc::new(move || *channel_read.lock()),
            before_exit: Arc::new(move || {
                let log = Arc::clone(&flush_log);
                Box::pin(async move { log.lock().push("flush".to_owned()) })
            }),
        },
    );
    Rig {
        manager,
        updater,
        notes,
        turns,
        bus,
        events,
        log,
        auto,
        channel,
    }
}

impl Rig {
    /// The update states published so far.
    fn states(&mut self) -> Vec<UpdateState> {
        let mut states = Vec::new();
        while let Ok(envelope) = self.events.try_recv() {
            if let Event::UpdateState { state } = envelope.event {
                states.push(state);
            }
        }
        states
    }
}

/// Lets the spawned tasks run to their next wait.
async fn settle() {
    for _ in 0..10 {
        tokio::task::yield_now().await;
    }
}

/// Waits, in real time, until the manager reaches a downloaded version: the
/// release notes are kept on the blocking pool, which `yield_now` alone does
/// not wait for, so a loaded runner left `Ready` unreached (JAR-312).
async fn until_ready(rig: &Rig) {
    for _ in 0..1000 {
        if matches!(rig.manager.state(), UpdateState::Ready { .. }) {
            return;
        }
        tokio::task::yield_now().await;
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    panic!("never ready: {:?}", rig.manager.state());
}

fn ready(version: &str) -> UpdateState {
    UpdateState::Ready {
        version: version.to_owned(),
        notes: "Nouveautés".to_owned(),
        size_bytes: Some(10),
    }
}

#[tokio::test(start_paused = true)]
async fn the_check_follows_the_channel_in_the_settings() {
    let rig = rig(vec![Found::Nothing]);
    *rig.channel.lock() = UpdateChannel::Beta;
    rig.manager.start().await;
    settle().await;
    assert_eq!(rig.updater.channel(), Some(UpdateChannel::Beta));
}

#[tokio::test(start_paused = true)]
async fn a_newer_version_downloads_in_the_background_and_is_ready() {
    let mut rig = rig(vec![Found::Version("0.1.1")]);
    rig.manager.start().await;
    until_ready(&rig).await;
    let states = rig.states();
    assert_eq!(states.first(), Some(&UpdateState::Checking), "{states:?}");
    assert!(
        states.contains(&UpdateState::Downloading {
            version: "0.1.1".into(),
            done_bytes: 10,
            total_bytes: Some(10),
        }),
        "{states:?}"
    );
    assert_eq!(states.last(), Some(&ready("0.1.1")), "{states:?}");
    assert_eq!(rig.manager.state(), ready("0.1.1"));
    // Kept for the first start of that version.
    assert_eq!(
        *rig.notes.kept.lock(),
        [("0.1.1".to_owned(), "Nouveautés".to_owned())]
    );
    // Nothing is installed by the check itself.
    assert!(rig.log.lock().is_empty());
}

#[tokio::test(start_paused = true)]
async fn the_check_runs_at_start_then_every_six_hours() {
    let mut rig = rig(vec![Found::Nothing]);
    rig.manager.start().await;
    settle().await;
    assert_eq!(rig.updater.checks(), 1);
    assert_eq!(
        rig.states().last(),
        Some(&UpdateState::UpToDate {
            checked_at_ms: Some(1_000)
        })
    );
    tokio::time::advance(CHECK_EVERY.saturating_sub(Duration::from_secs(1))).await;
    settle().await;
    assert_eq!(rig.updater.checks(), 1, "not before six hours");
    tokio::time::advance(Duration::from_secs(2)).await;
    settle().await;
    assert_eq!(rig.updater.checks(), 2);
}

#[tokio::test(start_paused = true)]
async fn the_setting_turns_the_periodic_check_off_but_not_the_button() {
    let mut rig = rig(vec![Found::Nothing]);
    rig.auto.store(false, Ordering::SeqCst);
    rig.manager.start().await;
    settle().await;
    tokio::time::advance(CHECK_EVERY * 2).await;
    settle().await;
    assert_eq!(rig.updater.checks(), 0, "no check while the setting is off");
    rig.manager.try_handle(Command::UpdateCheck).unwrap();
    settle().await;
    assert_eq!(rig.updater.checks(), 1, "update.check is asked for");
    assert_eq!(rig.states().len(), 2, "checking, then up to date");
}

#[tokio::test(start_paused = true)]
async fn a_build_without_a_key_says_unavailable_once_and_is_left_alone() {
    let mut rig = rig(vec![Found::Unavailable]);
    rig.manager.start().await;
    settle().await;
    tokio::time::advance(CHECK_EVERY * 3).await;
    settle().await;
    assert_eq!(rig.updater.checks(), 1, "never asked again");
    assert_eq!(
        rig.states().last(),
        Some(&UpdateState::Unavailable {
            reason: "no update key".into()
        })
    );
    // The button says it again, without asking the updater.
    rig.manager.try_handle(Command::UpdateCheck).unwrap();
    settle().await;
    assert_eq!(rig.updater.checks(), 1);
    assert_eq!(
        rig.states(),
        [UpdateState::Unavailable {
            reason: "no update key".into()
        }]
    );
}

#[tokio::test(start_paused = true)]
async fn a_signature_refused_is_failed_and_the_next_check_tries_again() {
    let mut rig = rig(vec![Found::BadSignature, Found::Version("0.1.1")]);
    rig.manager.start().await;
    settle().await;
    assert_eq!(
        rig.states().last(),
        Some(&UpdateState::Failed {
            reason: "invalid signature".into()
        })
    );
    assert!(rig.notes.kept.lock().is_empty(), "nothing is kept");
    tokio::time::advance(CHECK_EVERY + Duration::from_secs(1)).await;
    settle().await;
    assert_eq!(rig.states().last(), Some(&ready("0.1.1")));
}

#[tokio::test(start_paused = true)]
async fn an_endpoint_that_fails_is_failed_not_unavailable() {
    let mut rig = rig(vec![Found::CheckFails]);
    rig.manager.start().await;
    settle().await;
    assert_eq!(
        rig.states().last(),
        Some(&UpdateState::Failed {
            reason: "HTTP status 404".into()
        })
    );
    tokio::time::advance(CHECK_EVERY + Duration::from_secs(1)).await;
    settle().await;
    assert_eq!(rig.updater.checks(), 2, "a failure is retried");
}

#[tokio::test(start_paused = true)]
async fn the_install_waits_for_the_turn_to_end_and_flushes_first() {
    let rig = rig(vec![Found::Version("0.1.1")]);
    rig.manager.start().await;
    until_ready(&rig).await;
    rig.turns.busy.store(true, Ordering::SeqCst);
    rig.manager.try_handle(Command::UpdateInstall).unwrap();
    settle().await;
    assert!(
        rig.log.lock().is_empty(),
        "nothing is flushed or installed during a turn: {:?}",
        rig.log.lock()
    );
    // The turn ends: the install goes on.
    rig.turns.busy.store(false, Ordering::SeqCst);
    rig.bus.publish(
        Some(TurnId::new("turn-1")),
        Event::TurnEnded {
            status: TurnStatus::Done,
            latency: LatencyStats::default(),
            error: None,
        },
    );
    settle().await;
    assert_eq!(*rig.log.lock(), ["flush", "install(true)"]);
}

#[tokio::test(start_paused = true)]
async fn a_check_does_not_start_while_a_version_waits_to_be_installed() {
    let rig = rig(vec![Found::Version("0.1.1")]);
    rig.manager.start().await;
    until_ready(&rig).await;
    assert_eq!(rig.manager.state(), ready("0.1.1"));
    assert_eq!(rig.updater.checks(), 1);
    rig.manager.try_handle(Command::UpdateCheck).unwrap();
    settle().await;
    assert_eq!(rig.updater.checks(), 1, "a version is already downloaded");
    assert_eq!(rig.manager.state(), ready("0.1.1"));
}

#[tokio::test(start_paused = true)]
async fn two_install_requests_while_one_waits_install_once() {
    let rig = rig(vec![Found::Version("0.1.1")]);
    rig.manager.start().await;
    until_ready(&rig).await;
    rig.turns.busy.store(true, Ordering::SeqCst);
    rig.manager.try_handle(Command::UpdateInstall).unwrap();
    rig.manager.try_handle(Command::UpdateInstall).unwrap();
    settle().await;
    rig.turns.busy.store(false, Ordering::SeqCst);
    rig.bus.publish(
        Some(TurnId::new("turn-1")),
        Event::TurnEnded {
            status: TurnStatus::Done,
            latency: LatencyStats::default(),
            error: None,
        },
    );
    settle().await;
    assert_eq!(*rig.log.lock(), ["flush", "install(true)"]);
}

#[tokio::test(start_paused = true)]
async fn an_install_with_nothing_downloaded_does_nothing() {
    let rig = rig(vec![Found::Nothing]);
    rig.manager.start().await;
    settle().await;
    rig.manager.try_handle(Command::UpdateInstall).unwrap();
    settle().await;
    assert!(rig.log.lock().is_empty());
}

#[tokio::test(start_paused = true)]
async fn a_downloaded_version_is_installed_at_exit_without_a_restart() {
    let rig = rig(vec![Found::Version("0.1.1")]);
    rig.manager.start().await;
    until_ready(&rig).await;
    rig.manager.install_on_exit().await;
    assert_eq!(*rig.log.lock(), ["install(false)"]);
}

#[tokio::test(start_paused = true)]
async fn nothing_is_installed_at_exit_when_nothing_was_downloaded() {
    let rig = rig(vec![Found::Nothing]);
    rig.manager.start().await;
    settle().await;
    rig.manager.install_on_exit().await;
    assert!(rig.log.lock().is_empty());
}

#[tokio::test(start_paused = true)]
async fn the_notes_of_the_version_just_installed_show_once_at_its_start() {
    let mut rig = rig(vec![Found::Nothing]);
    *rig.notes.waiting.lock() = Some(("0.1.0".to_owned(), "Les nouveautés".to_owned()));
    rig.manager.start().await;
    settle().await;
    let states = rig.states();
    assert_eq!(
        states.first(),
        Some(&UpdateState::Installed {
            version: "0.1.0".into(),
            notes: "Les nouveautés".into()
        }),
        "{states:?}"
    );
    assert!(rig.notes.waiting.lock().is_none(), "taken, so shown once");
}

#[tokio::test(start_paused = true)]
async fn notes_kept_for_another_version_are_not_shown() {
    let mut rig = rig(vec![Found::Nothing]);
    *rig.notes.waiting.lock() = Some(("9.9.9".to_owned(), "Plus tard".to_owned()));
    rig.manager.start().await;
    settle().await;
    assert!(
        !rig.states()
            .iter()
            .any(|state| matches!(state, UpdateState::Installed { .. }))
    );
}
