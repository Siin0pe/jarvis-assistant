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
    Embedding, GraphicsChoice, LaunchSettings, ModelEndpoint, ModelError, ModelProfile,
    ModelProfileId, ModelServer, ProfileOrigin, TextEmbedder,
};
use reqwest::Client;
use reqwest::header::CONTENT_TYPE;
use serde::Deserialize;
use serde_json::json;

use crate::launch::ServerRole;
use crate::manager::{LlamaServerConfig, LlamaServerManager};
use crate::process::Launcher;

/// The model's whole context, which a text and its batch fit: 512 tokens for
/// each of the four slots llama-server shares it between.
const CONTEXT: u32 = 4 * 512;

/// The longest wait for an answer, which the user's turn waits for too: past
/// it the server is taken as frozen (proposed; measure:
/// `docs/architecture/core.md`).
const ANSWER_LIMIT: Duration = Duration::from_secs(2);

/// Reads texts with the embedding model at `models_dir/<model_id>/<file>`.
///
/// The server starts once its model is installed, which may be while Jarvis
/// runs; until it answers, and once it is down, [`embed`](TextEmbedder::embed)
/// gives nothing.
#[derive(Debug)]
pub struct LocalEmbedder {
    server: Arc<LlamaServerManager>,
    client: Client,
    model_id: String,
    file: String,
    path: PathBuf,
    /// Whether the server was asked to start: it restarts by itself then.
    started: AtomicBool,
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
        let server =
            LlamaServerManager::with_launcher(config.with_role(ServerRole::Embeddings), launcher)?;
        server.launch_with(LaunchSettings {
            graphics: GraphicsChoice::Processor,
            ..LaunchSettings::default()
        });
        // 127.0.0.1 only: never through a system proxy.
        let client = Client::builder()
            .no_proxy()
            .timeout(ANSWER_LIMIT)
            .build()
            .map_err(|err| ModelError::Start(format!("cannot build the http client: {err}")))?;
        Ok(Self {
            server: Arc::new(server),
            client,
            model_id: model_id.to_owned(),
            file: file.to_owned(),
            path,
            started: AtomicBool::new(false),
        })
    }

    /// Starts the server on its own task, once, when its model is installed.
    /// Returns at once.
    pub fn start(&self) {
        // The installer puts a file at this path only once it is checked.
        if !self.path.is_file() || self.started.swap(true, Ordering::AcqRel) {
            return;
        }
        let server = Arc::clone(&self.server);
        let (model_id, file) = (self.model_id.clone(), self.file.clone());
        tokio::spawn(async move {
            let started = match free_port() {
                Ok(port) => server.start(&profile(model_id, file, port)).await,
                Err(err) => Err(ModelError::Start(format!("no free port: {err}"))),
            };
            match started {
                Ok(()) | Err(ModelError::Cancelled) => {}
                Err(error) => tracing::warn!(%error, "the tools' search did not start"),
            }
        });
    }

    /// Stops the server for good.
    ///
    /// # Errors
    ///
    /// Those of [`LlamaServerManager::close`].
    pub async fn close(&self) -> Result<(), ModelError> {
        self.server.close().await
    }

    async fn ask(
        &self,
        endpoint: &ModelEndpoint,
        texts: &[String],
    ) -> Result<Option<Vec<Embedding>>, reqwest::Error> {
        let mut request = self
            .client
            .post(format!("{}/v1/embeddings", endpoint.base_url))
            .header(CONTENT_TYPE, "application/json")
            .body(json!({ "input": texts }).to_string());
        if let Some(key) = &endpoint.api_key {
            request = request.bearer_auth(key);
        }
        let body = request.send().await?.error_for_status()?.bytes().await?;
        let Ok(Answer { mut data }) = serde_json::from_slice(&body) else {
            return Ok(None);
        };
        data.sort_by_key(|item| item.index);
        Ok(data
            .into_iter()
            .map(|item| Embedding::new(item.embedding))
            .collect())
    }
}

#[async_trait]
impl TextEmbedder for LocalEmbedder {
    async fn embed(&self, texts: &[String]) -> Option<Vec<Embedding>> {
        let Some(endpoint) = self.server.endpoint().await else {
            self.start();
            return None;
        };
        match self.ask(&endpoint, texts).await {
            Ok(Some(meanings)) if meanings.len() == texts.len() => Some(meanings),
            Ok(_) => {
                tracing::warn!("the tools' search gave an unreadable answer");
                None
            }
            Err(error) => {
                // The address holds no text of the user, and the key is a header.
                tracing::warn!(%error, "the tools' search did not answer");
                if error.is_timeout() {
                    // Its health check may go on answering while it is stuck.
                    self.server.restart_silent(&endpoint);
                }
                None
            }
        }
    }
}

/// The answer of `/v1/embeddings`. Other fields are llama-server's own.
#[derive(Deserialize)]
struct Answer {
    data: Vec<Item>,
}

#[derive(Deserialize)]
struct Item {
    index: usize,
    embedding: Vec<f32>,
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
