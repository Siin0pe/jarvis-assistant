//! A manager over the fake launcher, with short timings, and the waits its
//! tests use. Shared by the supervision test files through `#[path]`.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "test support code outside #[test] functions"
)]
#![allow(
    dead_code,
    reason = "each test file uses a different part of the support"
)]

use std::fs::{self, File, OpenOptions, TryLockError};
use std::io;
use std::path::PathBuf;
use std::sync::{Arc, OnceLock};
use std::time::Duration;

use jarvis_model::{LlamaServerConfig, LlamaServerManager, Timings};
use jarvis_protocol::{ModelHealth, ModelProfile, ModelProfileId, ProfileKind};
use parking_lot::Mutex;
use tokio::sync::watch;

use crate::fake_server::FakeLauncher;

pub(crate) fn timings() -> Timings {
    Timings {
        start_timeout: Duration::from_secs(2),
        start_poll: Duration::from_millis(20),
        health_interval: Duration::from_millis(50),
        max_health_failures: 3,
        max_restarts: 3,
        stable_after: Duration::from_secs(3600),
    }
}

pub(crate) struct Setup {
    pub(crate) manager: LlamaServerManager,
    pub(crate) fake: FakeLauncher,
    pub(crate) profile: ModelProfile,
    pub(crate) _models: tempfile::TempDir,
}

pub(crate) fn setup(timings: Timings) -> Setup {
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

pub(crate) fn profile(port: u16) -> ModelProfile {
    ModelProfile {
        name: ModelProfileId::new("local"),
        kind: ProfileKind::Standard,
        base_url: format!("http://127.0.0.1:{port}"),
        model: "model.gguf".into(),
        mmproj: None,
        model_id: None,
        mmproj_id: None,
        ctx_size: 32_768,
        local: true,
    }
}

/// The ports claimed by this process, each by a file lock under the system's
/// temporary folder, shared with the shell's test support: another test
/// process cannot pick one meanwhile (JAR-263).
static CLAIMED: OnceLock<Mutex<Vec<File>>> = OnceLock::new();

fn claim_port(port: u16) -> io::Result<bool> {
    let folder = std::env::temp_dir().join("jarvis-test-ports");
    fs::create_dir_all(&folder)?;
    let path: PathBuf = folder.join(format!("{port}.lock"));
    let file = OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(false)
        .open(path)?;
    match file.try_lock() {
        Ok(()) => {
            CLAIMED
                .get_or_init(|| Mutex::new(Vec::new()))
                .lock()
                .push(file);
            Ok(true)
        }
        Err(TryLockError::WouldBlock) => Ok(false),
        Err(TryLockError::Error(err)) => Err(err),
    }
}

pub(crate) fn free_port() -> u16 {
    loop {
        let listener = match std::net::TcpListener::bind("127.0.0.1:0") {
            Ok(listener) => listener,
            Err(_) => continue,
        };
        let port = match listener.local_addr() {
            Ok(addr) => addr.port(),
            Err(_) => continue,
        };
        drop(listener);
        match claim_port(port) {
            Ok(true) => return port,
            Ok(false) => continue,
            // A system without working file locks: the ephemeral port is
            // still the best choice available.
            Err(_) => return port,
        }
    }
}

/// Waits until the published state matches.
pub(crate) async fn wait_for(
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
pub(crate) async fn wait_relaunched(
    s: &Setup,
    updates: &mut watch::Receiver<ModelHealth>,
    launches: usize,
) {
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
