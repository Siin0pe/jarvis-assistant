//! What short texts mean, asked of a llama-server launched for it
//! (`/v1/embeddings`).

use jarvis_protocol::{ChatError, Embedding, ModelEndpoint};
use reqwest::header::CONTENT_TYPE;
use serde::Deserialize;
use serde_json::json;

use super::LlamaClient;

impl LlamaClient {
    /// What each of `texts` means, in their order; `None` when the answer does
    /// not say it of every one.
    ///
    /// # Errors
    ///
    /// [`ChatError::Connection`] when the server cannot be reached, answers
    /// with an error status or stops before the end.
    pub(crate) async fn embeddings(
        &self,
        endpoint: &ModelEndpoint,
        texts: &[String],
    ) -> Result<Option<Vec<Embedding>>, ChatError> {
        let mut request = self
            .client
            .post(format!("{}/v1/embeddings", endpoint.base_url))
            .header(CONTENT_TYPE, "application/json")
            .body(json!({ "input": texts }).to_string());
        if let Some(key) = &endpoint.api_key {
            request = request.bearer_auth(key);
        }
        let answer = async { request.send().await?.error_for_status()?.bytes().await };
        let body = answer
            .await
            .map_err(|err| ChatError::Connection(err.to_string()))?;
        Ok(read(&body).filter(|meanings| meanings.len() == texts.len()))
    }
}

fn read(body: &[u8]) -> Option<Vec<Embedding>> {
    let Answer { mut data } = serde_json::from_slice(body).ok()?;
    data.sort_by_key(|item| item.index);
    data.into_iter()
        .map(|item| Embedding::new(item.embedding))
        .collect()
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
