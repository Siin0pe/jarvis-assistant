//! [`LocalEmbedder`]: what short texts mean, read by a second llama-server on
//! the processor, so the graphics card stays to the language model
//! (ADR-0236).

use std::net::{Ipv4Addr, TcpListener};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use async_trait::async_trait;
use jarvis_protocol::{
    Embedding, GraphicsChoice, LaunchSettings, ModelError, ModelHealth, ModelProfile,
    ModelProfileId, ModelServer, ProfileOrigin, TextEmbedder,
};

use crate::chat::LlamaClient;
use crate::launch::ServerRole;
use crate::manager::{LlamaServerConfig, LlamaServerManager};
use crate::process::Launcher;
use tokio::sync::Mutex;
use tokio::time::Instant;

/// The model's whole context, which a text and its batch fit: 512 tokens for
/// each of the four slots llama-server shares it between.
const CONTEXT: u32 = 4 * 512;

/// The longest wait for an answer, which the user's turn waits for too: past
/// it the server is taken as frozen (proposed; measure:
/// `docs/architecture/core.md`).
const ANSWER_LIMIT: Duration = Duration::from_secs(2);

/// Reads texts with the embedding model at `models_dir/<model_id>/<file>`.
///
/// Off until [`switch`](Self::switch) turns it on. The server then starts once
/// its model is installed, which may be while Jarvis runs; until it answers,
/// and once it is down, [`embed`](TextEmbedder::embed) gives nothing.
#[derive(Debug)]
pub struct LocalEmbedder {
    client: LlamaClient,
    search: Arc<Search>,
}

/// The server and whether it is wanted.
#[derive(Debug)]
struct Search {
    server: LlamaServerManager,
    model_id: String,
    file: String,
    path: PathBuf,
    on: AtomicBool,
    /// When the server was last asked to start: it restarts by itself then,
    /// until it is given up. Held while it starts or stops, so that the last
    /// choice wins.
    started: Mutex<Option<Instant>>,
    /// How long after its start a server given up is started again, at a
    /// request: the time its own count of restarts is kept
    /// (`Timings::stable_after`).
    retry_after: Duration,
}

impl LocalEmbedder {
    /// An embedder that runs `config`'s llama-server through `launcher`.
    ///
    /// # Errors
    ///
    /// [`ModelError::Start`] when the HTTP client cannot be built.
    pub fn new(
        config: LlamaServerConfig,
        launcher: Arc<dyn Launcher>,
        model_id: &str,
        file: &str,
    ) -> Result<Self, ModelError> {
        let path = config.models_dir.join(model_id).join(file);
        let retry_after = config.timings.stable_after;
        let server =
            LlamaServerManager::with_launcher(config.with_role(ServerRole::Embeddings), launcher)?;
        server.launch_with(LaunchSettings {
            graphics: GraphicsChoice::Processor,
            ..LaunchSettings::default()
        });
        let client = LlamaClient::new().map_err(|err| ModelError::Start(err.to_string()))?;
        Ok(Self {
            client,
            search: Arc::new(Search {
                server,
                model_id: model_id.to_owned(),
                file: file.to_owned(),
                path,
                on: AtomicBool::new(false),
                started: Mutex::new(None),
                retry_after,
            }),
        })
    }

    /// Turns the search on or off: its server starts, when its model is
    /// installed, or stops, on a task of its own. Returns at once.
    pub fn switch(&self, on: bool) {
        self.search.on.store(on, Ordering::Release);
        self.follow();
    }

    fn follow(&self) {
        let search = Arc::clone(&self.search);
        tokio::spawn(async move { search.follow().await });
    }

    /// Stops the server for good.
    ///
    /// # Errors
    ///
    /// Those of [`LlamaServerManager::close`].
    pub async fn close(&self) -> Result<(), ModelError> {
        self.search.server.close().await
    }
}

impl Search {
    /// Brings the server to what is wanted now.
    async fn follow(&self) {
        let mut started = self.started.lock().await;
        let on = self.on.load(Ordering::Acquire);
        let running = match *started {
            Some(since) => since.elapsed() < self.retry_after || !self.given_up().await,
            None => false,
        };
        // The installer puts a file at this path only once it is checked.
        if on == running || (on && !self.path.is_file()) {
            return;
        }
        *started = on.then(Instant::now);
        let followed = if on {
            self.start().await
        } else {
            self.server.stop().await
        };
        match followed {
            Ok(()) | Err(ModelError::Cancelled) => {}
            Err(error) => tracing::warn!(%error, on, "the tools' search did not follow its switch"),
        }
    }

    /// Whether the server does not run and will not start by itself.
    async fn given_up(&self) -> bool {
        matches!(
            self.server.health().await,
            ModelHealth::Down { .. } | ModelHealth::Stopped
        )
    }

    async fn start(&self) -> Result<(), ModelError> {
        let port = free_port().map_err(|err| ModelError::Start(format!("no free port: {err}")))?;
        let profile = profile(self.model_id.clone(), self.file.clone(), port);
        self.server.start(&profile).await
    }
}

#[async_trait]
impl TextEmbedder for LocalEmbedder {
    async fn embed(&self, texts: &[String]) -> Option<Vec<Embedding>> {
        let Some(endpoint) = self.search.server.endpoint().await else {
            self.follow();
            return None;
        };
        let asked = self.client.embeddings(&endpoint, texts);
        match tokio::time::timeout(ANSWER_LIMIT, asked).await {
            Ok(Ok(Some(meanings))) => Some(meanings),
            Ok(Ok(None)) => {
                tracing::warn!("the tools' search gave an unreadable answer");
                None
            }
            Ok(Err(error)) => {
                // The address holds no text of the user, and the key is a header.
                tracing::warn!(%error, "the tools' search did not answer");
                None
            }
            Err(_elapsed) => {
                tracing::warn!("the tools' search is stuck");
                // Its health check may go on answering meanwhile.
                self.search.server.restart_silent(&endpoint);
                None
            }
        }
    }
}

/// A port nothing listens on now. Another program may take it before
/// llama-server does: the start then fails, and the tools wait as before.
fn free_port() -> std::io::Result<u16> {
    Ok(TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?
        .local_addr()?
        .port())
}

fn profile(model_id: String, file: String, port: u16) -> ModelProfile {
    ModelProfile {
        name: ModelProfileId::new("tools"),
        origin: ProfileOrigin::Catalogue {
            model_id,
            mmproj_id: None,
        },
        base_url: format!("http://{}:{port}", Ipv4Addr::LOCALHOST),
        model: file,
        mmproj: None,
        ctx_size: CONTEXT,
        local: true,
    }
}
