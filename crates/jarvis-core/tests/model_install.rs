//! The installation of the models: what is installed is never
//! downloaded again, what is missing is downloaded one model at a time and
//! reported as `models.state`, a pause stops at once and a download
//! resumes, a failure ends the run `failed` without a retry by itself.
//! On tokio's paused clock, with a store that holds each download until
//! the test moves it.

#![expect(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "test support code outside #[test] functions"
)]

use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use jarvis_core::{EventBus, ModelInstaller, PROGRESS_TICK};
use jarvis_protocol::{
    Bytes, Command, CommandOutcome, Event, EventEnvelope, InstallOutcome, InstallPhase,
    InstallProgress, Lang, Millis, ModelFailure, ModelInstall, ModelItemStatus, ModelPart,
    ModelStore, ModelStoreError, NeededModel,
};
use parking_lot::Mutex;
use tokio::sync::{broadcast, mpsc};
use tokio_util::sync::CancellationToken;

/// The store's error for `failure`, its reason for the log only.
fn held_error(failure: ModelFailure) -> ModelStoreError {
    ModelStoreError {
        failure,
        reason: format!("held store: {failure:?}"),
    }
}

/// What a held download does next.
enum Step {
    /// Reports this many bytes on disk, and received by this call.
    Bytes { on_disk: Bytes, received: Bytes },
    /// Ends the download.
    End(Result<(), ModelFailure>),
}

/// A store whose downloads wait for the test's steps. A download stops as
/// soon as its token fires, as the port's contract says, unless it is
/// `unpacking`: an archive downloaded is unpacked whatever the token says.
struct HeldStore {
    needed: Mutex<Result<Vec<NeededModel>, ModelFailure>>,
    /// Each call to `install`, in order.
    calls: Mutex<Vec<String>>,
    /// Each call's token, to check a pause fired it.
    tokens: Mutex<Vec<CancellationToken>>,
    steps: tokio::sync::Mutex<mpsc::Receiver<Step>>,
    unpacking: bool,
}

impl HeldStore {
    fn new(needed: Vec<NeededModel>) -> (Arc<Self>, mpsc::Sender<Step>) {
        Self::with(needed, false)
    }

    /// A store whose download goes on once its token fired.
    fn unpacking(needed: Vec<NeededModel>) -> (Arc<Self>, mpsc::Sender<Step>) {
        Self::with(needed, true)
    }

    fn with(needed: Vec<NeededModel>, unpacking: bool) -> (Arc<Self>, mpsc::Sender<Step>) {
        let (send, steps) = mpsc::channel(16);
        let store = Arc::new(Self {
            needed: Mutex::new(Ok(needed)),
            calls: Mutex::new(Vec::new()),
            tokens: Mutex::new(Vec::new()),
            steps: tokio::sync::Mutex::new(steps),
            unpacking,
        });
        (store, send)
    }

    fn calls(&self) -> Vec<String> {
        self.calls.lock().clone()
    }
}

#[async_trait]
impl ModelStore for HeldStore {
    async fn needed(&self) -> Result<Vec<NeededModel>, ModelStoreError> {
        self.needed.lock().clone().map_err(held_error)
    }

    async fn install(
        &self,
        model_id: &str,
        progress: &(dyn Fn(InstallProgress) + Send + Sync),
        cancel: CancellationToken,
    ) -> Result<InstallOutcome, ModelStoreError> {
        self.calls.lock().push(model_id.to_owned());
        self.tokens.lock().push(cancel.clone());
        let mut steps = self.steps.lock().await;
        let ends = async {
            if self.unpacking {
                std::future::pending::<()>().await;
            }
            cancel.cancelled().await;
        };
        tokio::pin!(ends);
        loop {
            let step = tokio::select! {
                biased;
                () = &mut ends => return Ok(InstallOutcome::Stopped),
                step = steps.recv() => step,
            };
            match step {
                Some(Step::Bytes { on_disk, received }) => {
                    progress(InstallProgress { on_disk, received });
                }
                Some(Step::End(Ok(()))) => return Ok(InstallOutcome::Installed),
                Some(Step::End(Err(failure))) => return Err(held_error(failure)),
                None => std::future::pending().await,
            }
        }
    }
}

fn needed(id: &str, size: u64, installed: bool) -> NeededModel {
    NeededModel {
        model_id: id.to_owned(),
        part: ModelPart::Listening,
        lang: None,
        size: Bytes::new(size),
        installed,
    }
}

/// The next `models.state` that `wanted` accepts; fails after 5 s.
async fn until_state(
    events: &mut broadcast::Receiver<EventEnvelope>,
    wanted: impl Fn(&ModelInstall) -> bool,
) -> ModelInstall {
    tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            if let Event::ModelsState { install } = events.recv().await.unwrap().event
                && wanted(&install)
            {
                return install;
            }
        }
    })
    .await
    .expect("the installation never reached that state")
}

fn statuses(install: &ModelInstall) -> Vec<ModelItemStatus> {
    install
        .items
        .iter()
        .map(|item| item.status.clone())
        .collect()
}

#[tokio::test]
async fn installed_models_are_never_downloaded_again() {
    let (store, _steps) = HeldStore::new(vec![needed("vad", 100, true), needed("stt", 900, true)]);
    let bus = EventBus::new();
    let mut events = bus.subscribe();
    let installer = ModelInstaller::new(bus, Arc::clone(&store) as Arc<dyn ModelStore>);

    installer.start().await;

    let checking = until_state(&mut events, |_| true).await;
    assert_eq!(checking.phase, InstallPhase::Checking);
    let ready = until_state(&mut events, |install| install.phase == InstallPhase::Ready).await;
    assert_eq!(
        statuses(&ready),
        [ModelItemStatus::Ready, ModelItemStatus::Ready]
    );
    assert_eq!(
        (ready.done_bytes, ready.total_bytes),
        (Bytes::new(1_000), Bytes::new(1_000))
    );
    assert_eq!(store.calls(), Vec::<String>::new());
    // Asked again, nothing is downloaded either.
    assert_eq!(
        installer.try_handle(Command::ModelsDownload).await.unwrap(),
        CommandOutcome::Accepted
    );
    assert_eq!(store.calls(), Vec::<String>::new());
    assert_eq!(installer.state(), ready);
}

#[tokio::test]
async fn missing_models_are_downloaded_one_at_a_time_in_order() {
    let (store, steps) = HeldStore::new(vec![
        needed("vad", 100, true),
        needed("stt", 900, false),
        needed("voice", 500, false),
    ]);
    let bus = EventBus::new();
    let mut events = bus.subscribe();
    let installer = ModelInstaller::new(bus, Arc::clone(&store) as Arc<dyn ModelStore>);

    installer.start().await;
    let first = until_state(&mut events, |install| {
        install.items.get(1).map(|item| &item.status) == Some(&ModelItemStatus::Downloading)
    })
    .await;
    assert_eq!(first.phase, InstallPhase::Running);
    assert_eq!(first.items[2].status, ModelItemStatus::Waiting);
    steps.send(Step::End(Ok(()))).await.unwrap();
    let second = until_state(&mut events, |install| {
        install.items.get(2).map(|item| &item.status) == Some(&ModelItemStatus::Downloading)
    })
    .await;
    assert_eq!(second.items[1].status, ModelItemStatus::Ready);
    assert_eq!(second.done_bytes, Bytes::new(1_000));
    steps.send(Step::End(Ok(()))).await.unwrap();

    let ready = until_state(&mut events, |install| install.phase == InstallPhase::Ready).await;
    assert_eq!(ready.done_bytes, Bytes::new(1_500));
    assert_eq!(store.calls(), ["stt", "voice"]);
}

#[tokio::test(start_paused = true)]
async fn progress_is_reported_each_tick_with_the_time_left() {
    let (store, steps) = HeldStore::new(vec![needed("stt", 10_000, false)]);
    let bus = EventBus::new();
    let mut events = bus.subscribe();
    let installer = ModelInstaller::new(bus, Arc::clone(&store) as Arc<dyn ModelStore>);
    installer.start().await;
    until_state(&mut events, |install| {
        install.phase == InstallPhase::Running
    })
    .await;

    // 2,000 bytes kept by an earlier run: they took no time of this one.
    steps
        .send(Step::Bytes {
            on_disk: Bytes::new(2_000),
            received: Bytes::new(0),
        })
        .await
        .unwrap();
    tokio::task::yield_now().await;
    tokio::time::advance(PROGRESS_TICK).await;
    let kept = until_state(&mut events, |install| install.done_bytes.get() == 2_000).await;
    assert_eq!(kept.remaining_ms, None, "nothing received yet");

    // 2,000 more bytes in the second tick: 2,000 bytes a second (the
    // first tick, before any byte, is no speed), so the 6,000
    // left take 3 s.
    steps
        .send(Step::Bytes {
            on_disk: Bytes::new(4_000),
            received: Bytes::new(2_000),
        })
        .await
        .unwrap();
    tokio::task::yield_now().await;
    tokio::time::advance(PROGRESS_TICK).await;
    let moving = until_state(&mut events, |install| install.done_bytes.get() == 4_000).await;
    assert_eq!(moving.items[0].done_bytes, Bytes::new(4_000));
    assert_eq!(moving.remaining_ms, Some(Millis::new(3_000)));
}

#[tokio::test]
async fn a_pause_stops_at_once_and_a_download_resumes() {
    let (store, steps) = HeldStore::new(vec![needed("stt", 900, false)]);
    let bus = EventBus::new();
    let mut events = bus.subscribe();
    let installer = ModelInstaller::new(bus, Arc::clone(&store) as Arc<dyn ModelStore>);
    installer.start().await;
    until_state(&mut events, |install| {
        install.items.first().map(|item| &item.status) == Some(&ModelItemStatus::Downloading)
    })
    .await;

    assert_eq!(
        installer.try_handle(Command::ModelsPause).await.unwrap(),
        CommandOutcome::Accepted
    );
    let paused = until_state(&mut events, |_| true).await;
    assert_eq!(paused.phase, InstallPhase::Paused);
    assert_eq!(statuses(&paused), [ModelItemStatus::Waiting]);
    assert!(
        store.tokens.lock()[0].is_cancelled(),
        "the download goes on"
    );
    // A step that comes once paused changes nothing: the run is over.
    steps.send(Step::End(Ok(()))).await.unwrap();
    tokio::time::sleep(Duration::from_millis(50)).await;
    assert_eq!(installer.state(), paused);

    installer.try_handle(Command::ModelsDownload).await.unwrap();
    let resumed = until_state(&mut events, |install| install.phase == InstallPhase::Ready).await;
    assert_eq!(statuses(&resumed), [ModelItemStatus::Ready]);
    assert_eq!(store.calls(), ["stt", "stt"]);
}

#[tokio::test]
async fn a_download_while_one_runs_starts_no_second_run() {
    let (store, steps) = HeldStore::new(vec![needed("stt", 900, false)]);
    let bus = EventBus::new();
    let mut events = bus.subscribe();
    let installer = ModelInstaller::new(bus, Arc::clone(&store) as Arc<dyn ModelStore>);
    installer.start().await;
    until_state(&mut events, |install| {
        install.phase == InstallPhase::Running
    })
    .await;

    installer.try_handle(Command::ModelsDownload).await.unwrap();
    steps.send(Step::End(Ok(()))).await.unwrap();
    until_state(&mut events, |install| install.phase == InstallPhase::Ready).await;

    assert_eq!(store.calls(), ["stt"]);
}

#[tokio::test]
async fn a_failed_model_lets_the_others_install_and_is_tried_again_on_request() {
    let (store, steps) =
        HeldStore::new(vec![needed("stt", 900, false), needed("voice", 500, false)]);
    let bus = EventBus::new();
    let mut events = bus.subscribe();
    let installer = ModelInstaller::new(bus, Arc::clone(&store) as Arc<dyn ModelStore>);
    installer.start().await;

    steps
        .send(Step::Bytes {
            on_disk: Bytes::new(300),
            received: Bytes::new(300),
        })
        .await
        .unwrap();
    steps
        .send(Step::End(Err(ModelFailure::Server)))
        .await
        .unwrap();
    steps.send(Step::End(Ok(()))).await.unwrap();
    let failed = until_state(&mut events, |install| install.phase == InstallPhase::Failed).await;
    assert_eq!(
        statuses(&failed),
        [
            ModelItemStatus::Failed {
                failure: ModelFailure::Server
            },
            ModelItemStatus::Ready
        ]
    );
    assert_eq!(
        failed.items[0].done_bytes.get(),
        300,
        "the bytes kept are shown"
    );
    // Not tried again by itself.
    tokio::time::sleep(Duration::from_millis(50)).await;
    assert_eq!(store.calls(), ["stt", "voice"]);

    installer.try_handle(Command::ModelsDownload).await.unwrap();
    steps.send(Step::End(Ok(()))).await.unwrap();
    until_state(&mut events, |install| install.phase == InstallPhase::Ready).await;
    assert_eq!(store.calls(), ["stt", "voice", "stt"]);
}

#[tokio::test]
async fn an_unreadable_models_folder_fails_and_is_read_again_on_request() {
    let (store, _steps) = HeldStore::new(Vec::new());
    *store.needed.lock() = Err(ModelFailure::Folder);
    let bus = EventBus::new();
    let mut events = bus.subscribe();
    let installer = ModelInstaller::new(bus, Arc::clone(&store) as Arc<dyn ModelStore>);
    installer.start().await;

    let failed = until_state(&mut events, |install| install.phase == InstallPhase::Failed).await;
    assert_eq!(failed.error, Some(ModelFailure::Folder));

    *store.needed.lock() = Ok(vec![NeededModel {
        lang: Some(Lang::Fr),
        part: ModelPart::Voice,
        ..needed("voice", 500, true)
    }]);
    installer.try_handle(Command::ModelsDownload).await.unwrap();
    let ready = until_state(&mut events, |install| install.phase == InstallPhase::Ready).await;
    assert_eq!(ready.error, None);
    assert_eq!(ready.items[0].lang, Some(Lang::Fr));
}

#[tokio::test]
async fn another_command_is_given_back() {
    let (store, _steps) = HeldStore::new(Vec::new());
    let installer = ModelInstaller::new(EventBus::new(), store as Arc<dyn ModelStore>);

    assert_eq!(
        installer.try_handle(Command::Status).await,
        Err(Command::Status)
    );
}

#[tokio::test(start_paused = true)]
async fn the_time_left_counts_only_the_bytes_received_and_the_models_still_to_get() {
    let (store, steps) = HeldStore::new(vec![
        needed("stt", 1_000_000, false),
        needed("voice", 10_000, false),
    ]);
    let bus = EventBus::new();
    let mut events = bus.subscribe();
    let installer = ModelInstaller::new(bus, Arc::clone(&store) as Arc<dyn ModelStore>);
    installer.start().await;
    until_state(&mut events, |install| {
        install.phase == InstallPhase::Running
    })
    .await;
    steps
        .send(Step::End(Err(ModelFailure::Server)))
        .await
        .unwrap();
    until_state(&mut events, |install| {
        install.items[1].status == ModelItemStatus::Downloading
    })
    .await;

    // A file of 4,000 bytes found on disk, then 2,000 bytes received in
    // the next second: 2,000 bytes a second, and only `voice`'s 4,000
    // left (the failed `stt` is not tried again in this run), so 2 s.
    // Counting the bytes found on disk would say 0.7 s, counting `stt`
    // 500 s.
    steps
        .send(Step::Bytes {
            on_disk: Bytes::new(4_000),
            received: Bytes::new(0),
        })
        .await
        .unwrap();
    tokio::task::yield_now().await;
    tokio::time::advance(PROGRESS_TICK).await;
    let found = until_state(&mut events, |install| {
        install.items[1].done_bytes == Bytes::new(4_000)
    })
    .await;
    assert_eq!(found.remaining_ms, None, "nothing received yet");
    steps
        .send(Step::Bytes {
            on_disk: Bytes::new(6_000),
            received: Bytes::new(2_000),
        })
        .await
        .unwrap();
    tokio::task::yield_now().await;
    tokio::time::advance(PROGRESS_TICK).await;
    let moving = until_state(&mut events, |install| {
        install.items[1].done_bytes.get() == 6_000
    })
    .await;
    assert_eq!(moving.remaining_ms, Some(Millis::new(2_000)));
}

#[tokio::test]
async fn a_download_after_a_pause_is_shown_at_once_and_a_second_pause_keeps_it_from_starting() {
    let (store, steps) = HeldStore::unpacking(vec![needed("stt", 900, false)]);
    let bus = EventBus::new();
    let mut events = bus.subscribe();
    let installer = Arc::new(ModelInstaller::new(
        bus,
        Arc::clone(&store) as Arc<dyn ModelStore>,
    ));
    installer.start().await;
    until_state(&mut events, |install| {
        install.items.first().map(|item| &item.status) == Some(&ModelItemStatus::Downloading)
    })
    .await;
    installer.try_handle(Command::ModelsPause).await.unwrap();
    until_state(&mut events, |install| install.phase == InstallPhase::Paused).await;

    // The archive still unpacks: the download waits for it, but says so.
    let resume = tokio::spawn({
        let installer = Arc::clone(&installer);
        async move { installer.try_handle(Command::ModelsDownload).await }
    });
    until_state(&mut events, |install| {
        install.phase == InstallPhase::Running
    })
    .await;
    installer.try_handle(Command::ModelsPause).await.unwrap();
    until_state(&mut events, |install| install.phase == InstallPhase::Paused).await;

    // The unpacking ends: the model is installed, shown so while paused,
    // and the download that waited does not start a run.
    steps.send(Step::End(Ok(()))).await.unwrap();
    let unpacked = until_state(&mut events, |install| {
        install.items[0].status == ModelItemStatus::Ready
    })
    .await;
    assert_eq!(unpacked.phase, InstallPhase::Paused);
    assert_eq!(resume.await.unwrap(), Ok(CommandOutcome::Accepted));
    assert_eq!(store.calls(), ["stt"]);
}
