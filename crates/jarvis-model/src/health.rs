//! The `GET /health` check of llama-server.

use std::time::Duration;

use reqwest::{Client, StatusCode};

/// Asks llama-server whether it is ready.
///
/// llama-server answers 200 once the model is loaded and 503 while it loads
/// ([README](https://github.com/ggml-org/llama.cpp/blob/master/tools/server/README.md)).
/// `/health` needs no API key. Returns why it is not ready.
pub(crate) async fn probe(
    client: &Client,
    base_url: &str,
    timeout: Duration,
) -> Result<(), String> {
    let response = client
        .get(format!("{base_url}/health"))
        .timeout(timeout)
        .send()
        .await
        .map_err(|err| format!("health check failed: {err}"))?;
    match response.status() {
        StatusCode::OK => Ok(()),
        StatusCode::SERVICE_UNAVAILABLE => Err("model still loading".to_owned()),
        status => Err(format!("health check answered {status}")),
    }
}
