//! The update tests' fakes and rig: an updater that follows a script, notes
//! kept in memory, the turns, a fixed clock, and the waits on the paused
//! clock.

use std::collections::VecDeque;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use async_trait::async_trait;
use futures::future::BoxFuture;
use jarvis_core::{Clock, EventBus, Turns, UpdateManager, UpdatePorts};
use jarvis_protocol::{
    AvailableUpdate, DownloadOutcome, Event, EventEnvelope, UpdateChannel, UpdateNotes,
    UpdateState, Updater, UpdaterError,
};
use parking_lot::Mutex;
use tokio::sync::{broadcast, oneshot};
use tokio_util::sync::CancellationToken;
/// What the fake does at each call, in order, then repeats the last.
#[derive(Clone)]
pub(crate) enum Found {
    Nothing,
    Version(&'static str),
    Unavailable,
    CheckFails,
    BadSignature,
}

pub(crate) struct FakeUpdater {
    pub(crate) script: Mutex<VecDeque<Found>>,
    pub(crate) last: Mutex<Found>,
    pub(crate) checks: AtomicUsize,
    /// The channel of the latest check.
    pub(crate) channel: Mutex<Option<UpdateChannel>>,
    /// What the calls did, in order: `flush`, `install`, `restart`.
    pub(crate) log: Arc<Mutex<Vec<String>>>,
    /// Holds the next install until the test lets it go.
    hold: Mutex<Option<oneshot::Receiver<()>>>,
}

impl FakeUpdater {
    pub(crate) fn new(script: Vec<Found>, log: Arc<Mutex<Vec<String>>>) -> Arc<Self> {
        Arc::new(Self {
            last: Mutex::new(script.last().cloned().unwrap_or(Found::Nothing)),
            script: Mutex::new(script.into()),
            checks: AtomicUsize::new(0),
            channel: Mutex::new(None),
            log,
            hold: Mutex::new(None),
        })
    }

    /// Holds the next install; a send on the result lets it end.
    pub(crate) fn hold_install(&self) -> oneshot::Sender<()> {
        let (release, released) = oneshot::channel();
        *self.hold.lock() = Some(released);
        release
    }

    pub(crate) fn checks(&self) -> usize {
        self.checks.load(Ordering::SeqCst)
    }

    pub(crate) fn channel(&self) -> Option<UpdateChannel> {
        *self.channel.lock()
    }

    pub(crate) fn next(&self) -> Found {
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

    async fn install(&self) -> Result<(), UpdaterError> {
        self.log.lock().push("install".to_owned());
        let hold = self.hold.lock().take();
        if let Some(released) = hold {
            // A release dropped lets the install end too.
            released.await.unwrap_or_default();
        }
        Ok(())
    }

    fn restart(&self) {
        self.log.lock().push("restart".to_owned());
    }
}

#[derive(Default)]
pub(crate) struct FakeNotes {
    pub(crate) kept: Mutex<Vec<(String, String)>>,
    pub(crate) waiting: Mutex<Option<(String, String)>>,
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
pub(crate) struct FakeTurns {
    pub(crate) busy: AtomicBool,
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
pub(crate) struct FixedClock;

impl Clock for FixedClock {
    fn now(&self) -> jarvis_protocol::Timestamp {
        jarvis_protocol::Timestamp::new(1_000)
    }
}

pub(crate) struct Rig {
    pub(crate) manager: UpdateManager,
    pub(crate) updater: Arc<FakeUpdater>,
    pub(crate) notes: Arc<FakeNotes>,
    pub(crate) turns: Arc<FakeTurns>,
    pub(crate) bus: EventBus,
    pub(crate) events: broadcast::Receiver<EventEnvelope>,
    pub(crate) log: Arc<Mutex<Vec<String>>>,
    pub(crate) auto: Arc<AtomicBool>,
    pub(crate) channel: Arc<Mutex<UpdateChannel>>,
}

pub(crate) fn rig(script: Vec<Found>) -> Rig {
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
    pub(crate) fn states(&mut self) -> Vec<UpdateState> {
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
pub(crate) async fn settle() {
    for _ in 0..10 {
        tokio::task::yield_now().await;
    }
}

/// Waits, in real time, until the manager reaches a downloaded version: the
/// release notes are kept on the blocking pool, which `yield_now` alone does
/// not wait for.
pub(crate) async fn until_ready(rig: &Rig) {
    for _ in 0..1000 {
        if matches!(rig.manager.state(), UpdateState::Ready { .. }) {
            return;
        }
        tokio::task::yield_now().await;
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    panic!("never ready: {:?}", rig.manager.state());
}

pub(crate) fn ready(version: &str) -> UpdateState {
    UpdateState::Ready {
        version: version.to_owned(),
        notes: "Nouveautés".to_owned(),
        size_bytes: Some(jarvis_protocol::Bytes::new(10)),
    }
}
