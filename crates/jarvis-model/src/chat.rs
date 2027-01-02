//! [`LlamaClient`]: chat requests to llama-server's OpenAI-compatible
//! `/v1/chat/completions`, streamed (spec §6.2), and [`LocalModel`],
//! the [`ChatModel`] the agent loop uses.

use std::fmt;
use std::sync::Arc;

use async_trait::async_trait;
use jarvis_protocol::{
    AnswerStream, ChatError, ChatEvent, ChatMessage, ChatModel, ChatRequest, Lang, ModelEndpoint,
    ModelServer, Sampling, SamplingValues, SpeechJudge, SpokenIntent, Thinking, ToolContent,
};
use reqwest::header::CONTENT_TYPE;
use reqwest::{Client, StatusCode};

mod embeddings;
mod silence;
mod stream;
mod watched;
mod wire;

use silence::{SILENCE_LIMIT, report_silence, silent};
pub use stream::ChatStream;
use watched::WatchedStream;

/// Sends chat requests to llama-server.
#[derive(Debug, Clone)]
pub struct LlamaClient {
    client: Client,
}

impl LlamaClient {
    /// A client for a server on 127.0.0.1.
    ///
    /// # Errors
    ///
    /// [`ChatError::Connection`] when the HTTP client cannot be built.
    pub fn new() -> Result<Self, ChatError> {
        // 127.0.0.1 only: never through a system proxy.
        let client = Client::builder()
            .no_proxy()
            .build()
            .map_err(|err| ChatError::Connection(err.to_string()))?;
        Ok(Self { client })
    }

    /// Sends `request` to the server at `endpoint` and returns its answer as
    /// a stream. Dropping the stream closes the request: that is how a turn
    /// is interrupted.
    ///
    /// # Errors
    ///
    /// [`ChatError::Connection`] when the server cannot be reached or does
    /// not answer within the silence limit,
    /// [`ChatError::Unauthorized`] when it refuses the key,
    /// [`ChatError::ContextFull`] when the request does not fit the context,
    /// and [`ChatError::Status`] for any other error status.
    pub async fn chat(
        &self,
        endpoint: &ModelEndpoint,
        request: &ChatRequest,
    ) -> Result<ChatStream, ChatError> {
        self.post(
            endpoint,
            wire::request_body(request, request.sampling).to_string(),
        )
        .await
    }

    /// Sends `request` whose answer must be one JSON object holding one of
    /// `choices` in its `intent` field (`response_format` with a JSON
    /// schema).
    ///
    /// # Errors
    ///
    /// The same as [`chat`](Self::chat).
    pub async fn chat_choices(
        &self,
        endpoint: &ModelEndpoint,
        request: &ChatRequest,
        choices: &[&str],
    ) -> Result<ChatStream, ChatError> {
        self.post(
            endpoint,
            wire::request_body_choices(request, choices).to_string(),
        )
        .await
    }

    /// Posts `body` to the chat endpoint and reads the start of the answer.
    async fn post(&self, endpoint: &ModelEndpoint, body: String) -> Result<ChatStream, ChatError> {
        let mut builder = self
            .client
            .post(format!("{}/v1/chat/completions", endpoint.base_url))
            .header(CONTENT_TYPE, "application/json")
            .body(body);
        if let Some(key) = &endpoint.api_key {
            builder = builder.bearer_auth(key);
        }
        tokio::time::timeout(SILENCE_LIMIT, async {
            let response = builder
                .send()
                .await
                .map_err(|err| ChatError::Connection(err.to_string()))?;
            Self::read_response(response).await
        })
        .await
        .map_err(|_elapsed| silent())?
    }

    async fn read_response(response: reqwest::Response) -> Result<ChatStream, ChatError> {
        match response.status() {
            StatusCode::OK => Ok(ChatStream::new(response)),
            StatusCode::UNAUTHORIZED => Err(ChatError::Unauthorized),
            status => Err(match response.text().await {
                Ok(body) => status_error(status.as_u16(), body),
                Err(err) => ChatError::Status {
                    status: status.as_u16(),
                    message: format!("unreadable error body: {err}"),
                },
            }),
        }
    }
}

/// The error an answer of status `status` and body `body` says
/// ([`wire::ErrorDetail::into_chat_error`]), with the whole body as the
/// message when it is not the OpenAI error body.
fn status_error(status: u16, body: String) -> ChatError {
    match serde_json::from_str::<wire::ErrorBody>(&body) {
        Ok(body) => body.error.into_chat_error(status),
        Err(_not_the_error_body) => ChatError::Status {
            status,
            message: body,
        },
    }
}

/// The values the author of a profile's model advises, by the profile's name:
/// `None` for a model the catalogue does not know.
pub type AdvisedSampling = fn(&str, Thinking) -> Option<SamplingValues>;

/// The local model for the agent loop: llama-server through
/// [`LlamaClient`], at the address and key its [`ModelServer`] gives while it
/// is ready. A server silent on a request is reported, so it is restarted.
#[derive(Clone)]
pub struct LocalModel {
    client: LlamaClient,
    server: Arc<dyn ModelServer>,
    advised: AdvisedSampling,
}

impl fmt::Debug for LocalModel {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("LocalModel")
            .field("client", &self.client)
            .finish_non_exhaustive()
    }
}

impl LocalModel {
    /// The model served by `server`, whose words are drawn as `advised` says.
    pub fn new(
        client: LlamaClient,
        server: Arc<dyn ModelServer>,
        advised: AdvisedSampling,
    ) -> Self {
        Self {
            client,
            server,
            advised,
        }
    }
}

/// How the words of `request` are drawn: as it asks, or as its model's author
/// advises when it leaves that to the server.
fn drawn(request: &ChatRequest, advised: AdvisedSampling) -> Sampling {
    match request.sampling {
        Sampling::Server => {
            advised(&request.model, request.thinking).map_or(Sampling::Server, Sampling::Advised)
        }
        asked @ (Sampling::Advised(_) | Sampling::MostLikely) => asked,
    }
}

#[async_trait]
impl ChatModel for LocalModel {
    async fn chat(&self, request: &ChatRequest) -> Result<Box<dyn AnswerStream>, ChatError> {
        let endpoint = self
            .server
            .endpoint()
            .await
            .ok_or_else(|| ChatError::Connection("the model server is not ready".to_owned()))?;
        let body = wire::request_body(request, drawn(request, self.advised));
        let stream = self
            .client
            .post(&endpoint, body.to_string())
            .await
            .inspect_err(|error| report_silence(&*self.server, &endpoint, error))?;
        Ok(Box::new(WatchedStream::new(
            stream,
            Arc::clone(&self.server),
            endpoint,
        )))
    }
}

/// The four labels of the short intent request, in the words the model must
/// answer with.
const INTENT_LABELS: [&str; 4] = ["stop", "pause", "rien", "demande"];

/// What the short intent request tells the model. It names no phrase of the
/// user: each sentence is read on its own.
const JUDGE_RULES: &str = "You classify one sentence heard by a voice assistant while it is \
     thinking or speaking. Answer only with JSON: {\"intent\":\"...\"}.\n\
     stop: the user tells the assistant to stop now.\n\
     pause: the user tells the assistant to pause or stop listening.\n\
     rien: the sentence is not addressed to the assistant, is background speech or his own \
     voice, or asks nothing.\n\
     demande: the user asks the assistant something new.";

/// Parses the intent answer: a JSON object with only `intent` and one of the
/// four labels.
fn parse_intent(answer: &str) -> Option<SpokenIntent> {
    #[derive(Debug, serde::Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Reply {
        intent: String,
    }
    let reply: Reply = serde_json::from_str(answer.trim()).ok()?;
    match reply.intent.as_str() {
        "stop" => Some(SpokenIntent::Stop),
        "pause" => Some(SpokenIntent::Pause),
        "rien" => Some(SpokenIntent::Nothing),
        "demande" => Some(SpokenIntent::Request),
        _ => None,
    }
}

#[async_trait]
impl SpeechJudge for LocalModel {
    async fn judge(&self, model: &str, text: &str, lang: Lang) -> Option<SpokenIntent> {
        let endpoint = self.server.endpoint().await?;
        let request = ChatRequest {
            // Copies, here and below: the request owns its text, the caller lends it.
            model: model.to_owned(),
            messages: vec![
                ChatMessage::System(format!(
                    "{JUDGE_RULES}\nThe sentence is in {}.",
                    lang.code()
                )),
                ChatMessage::User(vec![ToolContent::Text {
                    text: text.to_owned(),
                }]),
            ],
            tools: Vec::new(),
            thinking: Thinking::Off,
            sampling: Sampling::Server,
        };
        let mut stream = self
            .client
            .chat_choices(&endpoint, &request, &INTENT_LABELS)
            .await
            .ok()?;
        let mut answer = String::new();
        loop {
            match stream.next().await {
                Ok(Some(ChatEvent::Text(text))) => answer.push_str(&text),
                Ok(Some(ChatEvent::Finished(_)) | None) => break,
                Ok(Some(_)) => {}
                Err(_) => return None,
            }
        }
        parse_intent(&answer)
    }
}

#[cfg(test)]
mod tests {
    use jarvis_protocol::{ChatRequest, Sampling, SamplingValues, SpokenIntent, Thinking};

    use super::{drawn, parse_intent};

    #[test]
    fn only_what_is_left_to_the_server_takes_the_advised_values() {
        const VALUES: SamplingValues = SamplingValues {
            temperature: 0.7,
            top_p: 0.8,
            top_k: 20,
            min_p: 0.0,
            presence_penalty: 1.5,
        };
        let asked = |model: &str, sampling| ChatRequest {
            model: model.to_owned(),
            messages: Vec::new(),
            tools: Vec::new(),
            thinking: Thinking::Off,
            sampling,
        };
        let advised = |model: &str, _: Thinking| (model == "8gb").then_some(VALUES);
        for (model, sampling, sent) in [
            ("8gb", Sampling::Server, Sampling::Advised(VALUES)),
            ("custom", Sampling::Server, Sampling::Server),
            ("8gb", Sampling::MostLikely, Sampling::MostLikely),
        ] {
            assert_eq!(drawn(&asked(model, sampling), advised), sent, "{model}");
        }
    }

    #[test]
    fn the_intent_answer_reads_each_label_and_refuses_the_rest() {
        for (answer, intent) in [
            ("{\"intent\":\"stop\"}", SpokenIntent::Stop),
            ("{\"intent\":\"pause\"}", SpokenIntent::Pause),
            ("{\"intent\":\"rien\"}", SpokenIntent::Nothing),
            ("{\"intent\":\"demande\"}", SpokenIntent::Request),
        ] {
            assert_eq!(parse_intent(answer), Some(intent), "{answer}");
        }
        for answer in [
            "",
            "stop",
            "{\"intent\":\"other\"}",
            "{\"intent\":\"stop\",\"why\":\"x\"}",
        ] {
            assert_eq!(parse_intent(answer), None, "{answer}");
        }
    }
}
