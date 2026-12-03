//! Supervision of llama-server against a fake server: no binary, no GPU.
//!
//! The fake launcher answers `/health` on the requested port as scripted and
//! lets a test make the "process" crash.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "test support code outside #[test] functions"
)]

use std::io;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use async_trait::async_trait;
use jarvis_model::{
    LaunchSpec, Launcher, LlamaServerConfig, LlamaServerManager, ServerProcess, Timings,
};
use jarvis_protocol::{
    ModelError, ModelHealth, ModelProfile, ModelProfileId, ModelServer, ProfileKind,
};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio::sync::{oneshot, watch};
use tokio::task::JoinHandle;

/// What the fake `/health` answers once the loading polls are used up.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Answer {
    Ok,
    Loading,
    Broken,
    /// Accepts the connection and never answers, like a frozen server.
    Hang,
}

#[derive(Debug)]
struct FakeState {
    launches: Vec<LaunchSpec>,
    /// 503 answers before `answer`, for each launch.
    loading_polls: u32,
    answer: Answer,
    /// Launches after this many exit at once.
    exit_after: Option<usize>,
    kills: u32,
    crash: Option<oneshot::Sender<()>>,
    polls_left: u32,
}

#[derive(Debug, Clone)]
struct FakeLauncher(Arc<Mutex<FakeState>>);

impl FakeLauncher {
    fn new() -> Self {
        Self(Arc::new(Mutex::new(FakeState {
            launches: Vec::new(),
            loading_polls: 2,
            answer: Answer::Ok,
            exit_after: None,
            kills: 0,
            crash: None,
            polls_left: 0,
        })))
    }

    fn state(&self) -> std::sync::MutexGuard<'_, FakeState> {
        self.0.lock().unwrap()
    }

    fn launches(&self) -> usize {
        self.state().launches.len()
    }

    /// Makes the current process exit.
    fn crash(&self) {
        let crash = self.state().crash.take().expect("no running process");
        crash.send(()).unwrap();
    }
}

#[async_trait]
impl Launcher for FakeLauncher {
    async fn launch(&self, spec: &LaunchSpec) -> io::Result<Box<dyn ServerProcess>> {
        let exits_at_once = {
            let mut state = self.state();
            state.launches.push(spec.clone());
            state.polls_left = state.loading_polls;
            state
                .exit_after
                .is_some_and(|after| state.launches.len() > after)
        };
        if exits_at_once {
            return Ok(Box::new(FakeProcess {
                crashed: None,
                server: None,
            }));
        }
        let listener = TcpListener::bind(("127.0.0.1", spec.port)).await?;
        let state = Arc::clone(&self.0);
        let server = tokio::spawn(async move {
            while let Ok((mut stream, _)) = listener.accept().await {
                let mut request = [0_u8; 1024];
                let _ = stream.read(&mut request).await;
                let status = {
                    let mut state = state.lock().unwrap();
                    if state.polls_left > 0 {
                        state.polls_left -= 1;
                        Some("503 Service Unavailable")
                    } else {
                        match state.answer {
                            Answer::Ok => Some("200 OK"),
                            Answer::Loading => Some("503 Service Unavailable"),
                            Answer::Broken => Some("500 Internal Server Error"),
                            Answer::Hang => None,
                        }
                    }
                };
                let Some(status) = status else {
                    // Keeps the connection open without answering.
                    tokio::spawn(async move {
                        let _stream = stream;
                        std::future::pending::<()>().await;
                    });
                    continue;
                };
                let response = format!(
                    "HTTP/1.1 {status}\r\ncontent-length: 2\r\nconnection: close\r\n\r\n{{}}"
                );
                let _ = stream.write_all(response.as_bytes()).await;
            }
        });
        let (crash, crashed) = oneshot::channel();
        self.state().crash = Some(crash);
        Ok(Box::new(FakeProcess {
            crashed: Some(crashed),
            server: Some((server, Arc::clone(&self.0))),
        }))
    }
}

#[derive(Debug)]
struct FakeProcess {
    /// `None`: a process that has exited (or never ran).
    crashed: Option<oneshot::Receiver<()>>,
    /// `None` once the fake server is shut.
    server: Option<(JoinHandle<()>, Arc<Mutex<FakeState>>)>,
}

impl FakeProcess {
    /// Stops answering and frees the port, as a dead process would.
    ///
    /// Cancel safe like the trait asks: a finished handle is cleared in the
    /// same poll it completes, so it is never awaited twice.
    async fn shut(&mut self) {
        if let Some((server, _)) = self.server.as_mut() {
            server.abort();
            let _ = server.await;
            self.server = None;
        }
    }
}

#[async_trait]
impl ServerProcess for FakeProcess {
    async fn wait(&mut self) -> String {
        // Cleared as soon as it fires: `select!` may drop this future right
        // after, and polling a finished oneshot again panics.
        if let Some(crashed) = self.crashed.as_mut() {
            let _ = crashed.await;
            self.crashed = None;
        }
        self.shut().await;
        "exit code: 3".to_owned()
    }

    async fn kill(&mut self) -> io::Result<()> {
        if let Some((_, state)) = &self.server {
            state.lock().unwrap().kills += 1;
        }
        self.crashed = None;
        self.shut().await;
        Ok(())
    }
}

fn timings() -> Timings {
    Timings {
        start_timeout: Duration::from_secs(2),
        start_poll: Duration::from_millis(20),
        health_interval: Duration::from_millis(50),
        max_health_failures: 3,
        max_restarts: 3,
        stable_after: Duration::from_secs(3600),
    }
}

struct Setup {
    manager: LlamaServerManager,
    fake: FakeLauncher,
    profile: ModelProfile,
    _models: tempfile::TempDir,
}

fn setup(timings: Timings) -> Setup {
    let models = tempfile::tempdir().unwrap();
    std::fs::write(models.path().join("model.gguf"), b"").unwrap();
    let fake = FakeLauncher::new();
    let mut config = LlamaServerConfig::new("llama-server.exe", models.path());
    config.timings = timings;
    let manager = LlamaServerManager::with_launcher(config, Arc::new(fake.clone())).unwrap();
    Setup {
        manager,
        fake,
        profile: profile(free_port()),
        _models: models,
    }
}

fn profile(port: u16) -> ModelProfile {
    ModelProfile {
        name: ModelProfileId::new("local"),
        kind: ProfileKind::Standard,
        base_url: format!("http://127.0.0.1:{port}"),
        model: "model.gguf".into(),
        mmproj: None,
        ctx_size: 32_768,
        local: true,
    }
}

fn free_port() -> u16 {
    std::net::TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port()
}

/// Waits until the published state matches.
async fn wait_for(
    updates: &mut watch::Receiver<ModelHealth>,
    matches: impl Fn(&ModelHealth) -> bool,
) {
    tokio::time::timeout(
        Duration::from_secs(5),
        updates.wait_for(|health| matches(health)),
    )
    .await
    .expect("state never reached")
    .unwrap();
}

/// Waits until the server was launched `launches` times and the last launch
/// is ready. `starting` alone cannot be awaited: the channel keeps only the
/// latest state, and a fast restart replaces it with `ready` before a test
/// reads it.
async fn wait_relaunched(s: &Setup, updates: &mut watch::Receiver<ModelHealth>, launches: usize) {
    tokio::time::timeout(Duration::from_secs(5), async {
        while s.fake.launches() < launches {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    })
    .await
    .expect("never relaunched");
    // Launch number `launches` published `starting` first: `ready` from now on is its own.
    wait_for(updates, |h| *h == ModelHealth::Ready).await;
}

#[tokio::test]
async fn start_waits_for_health_and_gives_a_keyed_endpoint() {
    let s = setup(timings());
    s.manager.start(&s.profile).await.unwrap();
    assert_eq!(s.manager.health().await, ModelHealth::Ready);

    let endpoint = s.manager.endpoint().await.unwrap();
    assert_eq!(endpoint.base_url, s.profile.base_url);
    let launched = s.fake.state().launches[0].clone();
    assert_eq!(endpoint.api_key.as_deref(), Some(launched.api_key.as_str()));
    assert_eq!(launched.api_key.len(), 64);
}

#[tokio::test]
async fn start_fails_when_the_process_exits_while_loading() {
    let s = setup(timings());
    s.fake.state().exit_after = Some(0);
    let error = s.manager.start(&s.profile).await.unwrap_err();
    assert!(matches!(error, ModelError::Start(_)), "{error}");
    assert!(matches!(s.manager.health().await, ModelHealth::Down { .. }));
    assert_eq!(s.manager.endpoint().await, None);
}

#[tokio::test]
async fn start_gives_up_when_health_never_answers_and_kills_the_process() {
    let mut timings = timings();
    timings.start_timeout = Duration::from_millis(300);
    let s = setup(timings);
    s.fake.state().answer = Answer::Loading;
    let error = s.manager.start(&s.profile).await.unwrap_err();
    assert!(matches!(error, ModelError::NotReady(_)), "{error}");
    assert_eq!(s.fake.state().kills, 1);
    assert!(matches!(s.manager.health().await, ModelHealth::Down { .. }));
}

#[tokio::test]
async fn a_bad_profile_is_refused_without_launching() {
    let s = setup(timings());
    let mut remote = s.profile.clone();
    remote.base_url = "http://192.168.1.2:8080".into();
    let mut missing = s.profile.clone();
    missing.model = "absent.gguf".into();
    for profile in [remote, missing] {
        assert!(s.manager.start(&profile).await.is_err());
    }
    assert_eq!(s.fake.launches(), 0);
}

#[tokio::test]
async fn a_busy_port_is_refused_without_launching() {
    let s = setup(timings());
    let port = s.profile.base_url.rsplit(':').next().unwrap();
    let _taken = std::net::TcpListener::bind(format!("127.0.0.1:{port}")).unwrap();
    let error = s.manager.start(&s.profile).await.unwrap_err();
    assert!(error.to_string().contains("not free"), "{error}");
    assert_eq!(s.fake.launches(), 0);
}

#[tokio::test]
async fn a_crash_is_restarted_with_a_new_key() {
    let s = setup(timings());
    s.manager.start(&s.profile).await.unwrap();
    let first_key = s.manager.endpoint().await.unwrap().api_key;
    let mut updates = s.manager.health_updates();

    s.fake.crash();
    wait_relaunched(&s, &mut updates, 2).await;

    assert_eq!(s.fake.launches(), 2);
    assert_ne!(s.manager.endpoint().await.unwrap().api_key, first_key);
}

#[tokio::test]
async fn gives_up_after_three_restarts() {
    let s = setup(timings());
    s.manager.start(&s.profile).await.unwrap();
    s.fake.state().exit_after = Some(1);
    let mut updates = s.manager.health_updates();

    s.fake.crash();
    wait_for(&mut updates, |h| matches!(h, ModelHealth::Down { .. })).await;

    // The first launch, then three restarts.
    assert_eq!(s.fake.launches(), 4);
    let ModelHealth::Down { reason } = s.manager.health().await else {
        panic!("not down");
    };
    assert!(reason.contains("gave up after 3 restarts"), "{reason}");
    assert_eq!(s.manager.endpoint().await, None);
}

#[tokio::test]
async fn the_restart_count_starts_again_once_stable() {
    let mut timings = timings();
    timings.stable_after = Duration::from_millis(100);
    let s = setup(timings);
    s.manager.start(&s.profile).await.unwrap();
    let mut updates = s.manager.health_updates();

    // Five crashes, each after a stable period: never down.
    for launches in 2..=6 {
        tokio::time::sleep(Duration::from_millis(250)).await;
        s.fake.crash();
        wait_relaunched(&s, &mut updates, launches).await;
        assert_eq!(s.fake.launches(), launches);
    }
}

#[tokio::test]
async fn a_server_that_stops_answering_is_degraded_then_restarted() {
    let s = setup(timings());
    s.manager.start(&s.profile).await.unwrap();
    let mut updates = s.manager.health_updates();

    s.fake.state().answer = Answer::Broken;
    wait_for(&mut updates, |h| matches!(h, ModelHealth::Degraded { .. })).await;
    // Keeps its endpoint while degraded.
    assert!(s.manager.endpoint().await.is_some());

    // Three failed checks in a row: killed and launched again, healthy.
    wait_for(&mut updates, |h| *h == ModelHealth::Starting).await;
    s.fake.state().answer = Answer::Ok;
    wait_for(&mut updates, |h| *h == ModelHealth::Ready).await;
    assert_eq!(s.fake.launches(), 2);
    assert!(s.fake.state().kills >= 1);
}

#[tokio::test]
async fn one_failed_check_only_degrades() {
    let s = setup(timings());
    s.manager.start(&s.profile).await.unwrap();
    let mut updates = s.manager.health_updates();

    s.fake.state().polls_left = 1;
    wait_for(&mut updates, |h| matches!(h, ModelHealth::Degraded { .. })).await;
    wait_for(&mut updates, |h| *h == ModelHealth::Ready).await;
    assert_eq!(s.fake.launches(), 1);
}

#[tokio::test]
async fn stop_kills_the_server() {
    let s = setup(timings());
    s.manager.start(&s.profile).await.unwrap();
    s.manager.stop().await.unwrap();
    assert_eq!(s.manager.health().await, ModelHealth::Stopped);
    assert_eq!(s.manager.endpoint().await, None);
    assert_eq!(s.fake.state().kills, 1);
    // Stopping again is fine.
    s.manager.stop().await.unwrap();
}

#[tokio::test]
async fn starting_another_profile_replaces_the_running_server() {
    let s = setup(timings());
    s.manager.start(&s.profile).await.unwrap();
    let other = profile(free_port());
    s.manager.start(&other).await.unwrap();

    assert_eq!(s.fake.state().kills, 1);
    assert_eq!(s.fake.launches(), 2);
    assert_eq!(s.manager.endpoint().await.unwrap().base_url, other.base_url);
}

#[tokio::test]
async fn every_change_is_published() {
    let s = setup(timings());
    let mut updates = s.manager.health_updates();
    assert_eq!(*updates.borrow_and_update(), ModelHealth::Stopped);
    s.manager.start(&s.profile).await.unwrap();
    assert!(updates.has_changed().unwrap());
    assert_eq!(*updates.borrow_and_update(), ModelHealth::Ready);
}

#[tokio::test]
async fn stop_cancels_a_start_still_loading() {
    let mut timings = timings();
    timings.start_timeout = Duration::from_secs(30);
    let s = setup(timings);
    s.fake.state().answer = Answer::Loading;
    let manager = Arc::new(s.manager);

    let starting = {
        let manager = Arc::clone(&manager);
        let profile = s.profile.clone();
        tokio::spawn(async move { manager.start(&profile).await })
    };
    let mut updates = manager.health_updates();
    wait_for(&mut updates, |h| *h == ModelHealth::Starting).await;
    while s.fake.launches() == 0 {
        tokio::time::sleep(Duration::from_millis(10)).await;
    }

    tokio::time::timeout(Duration::from_secs(2), manager.stop())
        .await
        .expect("stop waited for the start to finish")
        .unwrap();
    assert!(starting.await.unwrap().is_err());
    assert_eq!(manager.health().await, ModelHealth::Stopped);
    assert_eq!(s.fake.state().kills, 1);
}

#[tokio::test]
async fn stop_does_not_wait_for_a_frozen_server() {
    let mut timings = timings();
    timings.health_interval = Duration::from_secs(2);
    let s = setup(timings);
    s.manager.start(&s.profile).await.unwrap();

    // The next check starts within 2 s and gets no answer for 2 s.
    s.fake.state().answer = Answer::Hang;
    tokio::time::sleep(Duration::from_millis(2300)).await;

    tokio::time::timeout(Duration::from_millis(500), s.manager.stop())
        .await
        .expect("stop waited for the health check")
        .unwrap();
    assert_eq!(s.manager.health().await, ModelHealth::Stopped);
}
